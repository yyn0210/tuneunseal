//! Real-time spectrum sampling and 32-band FFT analysis.
//!
//! The audio thread only appends mono samples to a bounded ring buffer.  FFT
//! work happens later when a snapshot is requested, so the audio callback never
//! waits for the transform.

use rustfft::num_complex::Complex32;
use rustfft::FftPlanner;

/// Number of frequency bars exposed by the engine.
pub const SPECTRUM_BANDS: usize = 32;
/// Number of most recent samples used by one FFT snapshot.
pub const FFT_SIZE: usize = 2048;
/// Size of the ring buffer fed by the audio source.
pub const RING_CAPACITY: usize = 16_384;
/// Lowest centre edge of the logarithmic spectrum display.
pub const SPECTRUM_MIN_HZ: f32 = 30.0;
/// Highest edge of the logarithmic spectrum display.
pub const SPECTRUM_MAX_HZ: f32 = 16_000.0;

const DB_FLOOR: f32 = -60.0;

/// Returns the 33 logarithmic band edges in Hz: `30 * (16000 / 30)^(i / 32)`.
///
/// Band `i` covers `[edges[i], edges[i + 1])`.
pub fn band_edges() -> [f32; SPECTRUM_BANDS + 1] {
    let mut edges = [0.0_f32; SPECTRUM_BANDS + 1];
    let ratio = (SPECTRUM_MAX_HZ as f64) / (SPECTRUM_MIN_HZ as f64);
    for (i, edge) in edges.iter_mut().enumerate() {
        let value = SPECTRUM_MIN_HZ as f64 * ratio.powf(i as f64 / SPECTRUM_BANDS as f64);
        *edge = value as f32;
    }
    edges[0] = SPECTRUM_MIN_HZ;
    edges[SPECTRUM_BANDS] = SPECTRUM_MAX_HZ;
    edges
}

fn band_edges_f64() -> [f64; SPECTRUM_BANDS + 1] {
    let mut edges = [0.0_f64; SPECTRUM_BANDS + 1];
    let ratio = (SPECTRUM_MAX_HZ as f64) / (SPECTRUM_MIN_HZ as f64);
    for (i, edge) in edges.iter_mut().enumerate() {
        *edge = SPECTRUM_MIN_HZ as f64 * ratio.powf(i as f64 / SPECTRUM_BANDS as f64);
    }
    edges[0] = SPECTRUM_MIN_HZ as f64;
    edges[SPECTRUM_BANDS] = SPECTRUM_MAX_HZ as f64;
    edges
}

/// Maps a frequency in Hz to its logarithmic band.
///
/// Frequencies outside `[30, 16000]` return `None`.  The upper edge `16000 Hz`
/// is included in the last band for lookup convenience.
pub fn band_index_for_frequency(frequency_hz: f32) -> Option<usize> {
    if !frequency_hz.is_finite() || frequency_hz < SPECTRUM_MIN_HZ || frequency_hz > SPECTRUM_MAX_HZ
    {
        return None;
    }
    if frequency_hz == SPECTRUM_MAX_HZ {
        return Some(SPECTRUM_BANDS - 1);
    }
    let edges = band_edges();
    edges
        .windows(2)
        .position(|pair| frequency_hz >= pair[0] && frequency_hz < pair[1])
}

/// Returns the half-open FFT-bin range `[start, end)` belonging to a band.
///
/// Only non-negative frequencies up to and including Nyquist are considered.
/// `None` means the band has no representable FFT bin at this sample rate (for
/// example when it starts beyond Nyquist or falls between bins).
pub fn band_bin_range(band: usize, sample_rate: u32) -> Option<(usize, usize)> {
    if band >= SPECTRUM_BANDS || sample_rate == 0 {
        return None;
    }
    let edges = band_edges_f64();
    let nyquist = sample_rate as f64 / 2.0;
    let low = edges[band];
    if low >= nyquist {
        return None;
    }
    let high = edges[band + 1];
    let bin_hz = sample_rate as f64 / FFT_SIZE as f64;
    let start = (low / bin_hz).ceil() as isize;
    // `k * bin_hz < high`  <=>  `k < high / bin_hz`.
    let end = (high / bin_hz).ceil() as isize;
    let start = start.max(1); // skip the DC bin
    let end = end.min((FFT_SIZE / 2 + 1) as isize);
    if start >= end {
        None
    } else {
        Some((start as usize, end as usize))
    }
}

/// Computes the 32 band levels for the most recent [`FFT_SIZE`] samples.
///
/// The input is the mono sample stream, oldest first.  If fewer than 2048
/// samples are available they are right-aligned (zero padded at the beginning).
/// Each band takes the maximum magnitude of the FFT bins whose frequencies lie
/// in `[edge_i, edge_{i + 1})`.  Silence, empty input and bands beyond Nyquist
/// produce `0.0`.
pub fn compute_spectrum(samples: &[f32], sample_rate: u32) -> [f32; SPECTRUM_BANDS] {
    let mut levels = [0.0_f32; SPECTRUM_BANDS];
    if samples.is_empty() || sample_rate == 0 {
        return levels;
    }

    let take = samples.len().min(FFT_SIZE);
    let source = &samples[samples.len() - take..];
    let mut has_signal = false;
    let mut buffer = vec![Complex32::new(0.0, 0.0); FFT_SIZE];
    let offset = FFT_SIZE - take;
    for sample in source.iter() {
        if sample.is_finite() && *sample != 0.0 {
            has_signal = true;
        }
    }
    if !has_signal {
        return levels;
    }

    let two_pi = std::f64::consts::TAU;
    for (i, sample) in source.iter().enumerate() {
        let n = offset + i;
        let window = 0.5 - 0.5 * (two_pi * n as f64 / FFT_SIZE as f64).cos();
        let value = if sample.is_finite() {
            *sample as f64
        } else {
            0.0
        };
        buffer[n] = Complex32::new((value * window) as f32, 0.0);
    }

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT_SIZE);
    fft.process(&mut buffer);

    let norm = 4.0_f32 / FFT_SIZE as f32;
    let nyquist_bin = FFT_SIZE / 2;
    let magnitudes: Vec<f32> = buffer[..=nyquist_bin]
        .iter()
        .map(|c| c.norm() * norm)
        .collect();

    for (band, level) in levels.iter_mut().enumerate() {
        let Some((start, end)) = band_bin_range(band, sample_rate) else {
            continue;
        };
        let mut max_mag = 0.0_f32;
        for magnitude in &magnitudes[start.min(magnitudes.len())..end.min(magnitudes.len())] {
            if magnitude.is_finite() && *magnitude > max_mag {
                max_mag = *magnitude;
            }
        }
        let db = 20.0 * max_mag.max(1.0e-6).log10();
        *level = ((db - DB_FLOOR) / -DB_FLOOR).clamp(0.0, 1.0);
    }
    levels
}

/// A bounded mono ring buffer shared between the audio source and UI snapshots.
#[derive(Clone, Debug)]
pub struct SpectrumTap {
    buffer: Vec<f32>,
    write: usize,
    filled: usize,
}

impl Default for SpectrumTap {
    fn default() -> Self {
        Self::new()
    }
}

impl SpectrumTap {
    pub fn new() -> Self {
        Self {
            buffer: vec![0.0; RING_CAPACITY],
            write: 0,
            filled: 0,
        }
    }

    /// Ring buffer capacity in samples (always at least 8192).
    pub fn capacity(&self) -> usize {
        self.buffer.len()
    }

    /// Number of valid samples currently stored.
    pub fn len(&self) -> usize {
        self.filled
    }

    pub fn is_empty(&self) -> bool {
        self.filled == 0
    }

    /// Clears all stored history.
    pub fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write = 0;
        self.filled = 0;
    }

    /// Pushes one mono sample.  Non-finite values are stored as silence.
    pub fn push(&mut self, sample: f32) {
        if self.buffer.is_empty() {
            return;
        }
        let value = if sample.is_finite() { sample } else { 0.0 };
        self.buffer[self.write] = value;
        self.write = (self.write + 1) % self.buffer.len();
        self.filled = (self.filled + 1).min(self.buffer.len());
    }

    /// Mixes one interleaved frame to mono (arithmetic mean) and pushes it.
    pub fn push_frame(&mut self, frame: &[f32]) {
        if frame.is_empty() {
            return;
        }
        let sum: f64 = frame
            .iter()
            .map(|sample| {
                if sample.is_finite() {
                    *sample as f64
                } else {
                    0.0
                }
            })
            .sum();
        self.push((sum / frame.len() as f64) as f32);
    }

    /// Returns the most recent `count` samples, oldest first.
    ///
    /// If fewer samples are stored, only the available samples are returned.
    pub fn recent(&self, count: usize) -> Vec<f32> {
        let count = count.min(self.filled).min(self.buffer.len());
        let capacity = self.buffer.len();
        let start = (self.write + capacity - count) % capacity;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            out.push(self.buffer[(start + i) % capacity]);
        }
        out
    }

    /// Computes the 32-band snapshot from the latest 2048 samples.
    pub fn snapshot(&self, sample_rate: u32) -> [f32; SPECTRUM_BANDS] {
        let samples = self.recent(FFT_SIZE);
        compute_spectrum(&samples, sample_rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_edges_are_logarithmic_and_cover_the_range() {
        let edges = band_edges();
        assert_eq!(edges[0], 30.0);
        assert_eq!(edges[SPECTRUM_BANDS], 16_000.0);
        assert!(edges.windows(2).all(|w| w[1] > w[0]));
        let first_ratio = edges[1] / edges[0];
        let last_ratio = edges[32] / edges[31];
        assert!((first_ratio - last_ratio).abs() < 1.0e-4);
    }

    #[test]
    fn frequency_lookup_handles_bounds() {
        assert_eq!(band_index_for_frequency(30.0), Some(0));
        assert_eq!(band_index_for_frequency(16_000.0), Some(31));
        assert_eq!(band_index_for_frequency(29.9), None);
        assert_eq!(band_index_for_frequency(16_000.1), None);
        assert_eq!(band_index_for_frequency(f32::NAN), None);
        let band = band_index_for_frequency(1000.0).unwrap();
        let edges = band_edges();
        assert!(1000.0 >= edges[band] && 1000.0 < edges[band + 1]);
    }

    #[test]
    fn bin_ranges_respect_band_edges_and_nyquist() {
        let sr = 48_000;
        let edges = band_edges_f64();
        let mut saw_1k = false;
        for band in 0..SPECTRUM_BANDS {
            if let Some((start, end)) = band_bin_range(band, sr) {
                for k in start..end {
                    let hz = k as f64 * sr as f64 / FFT_SIZE as f64;
                    assert!(hz >= edges[band] && hz < edges[band + 1], "{band}: {hz}");
                }
                if 1000.0_f64 >= edges[band] && 1000.0_f64 < edges[band + 1] {
                    saw_1k = true;
                }
            }
        }
        assert!(saw_1k);
        assert!(band_bin_range(0, 48_000).is_none());
        assert!(band_bin_range(31, 8_000).is_none());
        assert!(band_bin_range(31, 0).is_none());
        assert!(band_bin_range(32, 48_000).is_none());
    }
}
