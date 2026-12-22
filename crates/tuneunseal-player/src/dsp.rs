//! Real-time DSP chain: 10-band peaking equalizer, loudness levelling and
//! a spectrum tap.  The chain is exposed both as a pure buffer processor for
//! unit tests and as a Rodio [`Source`] wrapper for live playback.

use rodio::source::{SeekError, Source};
use rodio::{ChannelCount, SampleRate};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tuneunseal_core::model::{clamp_eq_gain, DspSettings, EQ_BAND_COUNT, EQ_FREQUENCIES_HZ};

use crate::spectrum::SpectrumTap;

/// Quality factor of every peaking EQ band.
pub const EQ_Q: f64 = 1.41;
/// Envelope attack time in milliseconds.
pub const LOUDNESS_ATTACK_MS: f64 = 5.0;
/// Envelope release time in milliseconds.
pub const LOUDNESS_RELEASE_MS: f64 = 100.0;
/// Compression threshold in dBFS.
pub const LOUDNESS_THRESHOLD_DB: f64 = -12.0;
/// Compression ratio (4:1).
pub const LOUDNESS_RATIO: f64 = 4.0;
/// Output limiter threshold, `10^(-1/20)` ≈ -1 dBFS.
pub const LOUDNESS_LIMIT: f32 = 0.891_250_94;
/// Linear threshold corresponding to -12 dBFS.
pub const LOUDNESS_THRESHOLD: f64 = 0.251_188_643_150_957_57;

const IDENTITY_EQ: BiquadCoeffs = BiquadCoeffs {
    b0: 1.0,
    b1: 0.0,
    b2: 0.0,
    a1: 0.0,
    a2: 0.0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    /// RBJ cookbook peaking EQ, normalized so that `a0 == 1`.
    fn peaking(sample_rate: f64, frequency: f64, gain_db: f64, q: f64) -> Self {
        if !sample_rate.is_finite()
            || !frequency.is_finite()
            || !gain_db.is_finite()
            || !q.is_finite()
            || sample_rate <= 0.0
            || frequency <= 0.0
            || frequency >= sample_rate / 2.0
            || gain_db.abs() <= 1.0e-9
        {
            return IDENTITY_EQ;
        }
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = std::f64::consts::TAU * frequency / sample_rate;
        let alpha = w0.sin() / (2.0 * q);
        let cos_w0 = w0.cos();
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        if !a0.is_finite() || a0.abs() < 1.0e-12 {
            return IDENTITY_EQ;
        }
        let coeffs = Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        };
        if coeffs.b0.is_finite()
            && coeffs.b1.is_finite()
            && coeffs.b2.is_finite()
            && coeffs.a1.is_finite()
            && coeffs.a2.is_finite()
        {
            coeffs
        } else {
            IDENTITY_EQ
        }
    }
}

/// Shared, real-time-updatable DSP settings and decoded media clock.
///
/// The audio source checks a monotonically increasing version once per frame
/// and rebuilds its filter coefficients only when the settings have changed.
/// The media clock counts frames pulled from the decoder (before playback
/// speed resampling), so it reports media time independent of speed/span
/// boundaries and resets exactly when a media seek is applied.
#[derive(Debug)]
pub struct SharedDsp {
    settings: RwLock<DspSettings>,
    version: AtomicU64,
    clock: Mutex<MediaClockState>,
}

#[derive(Debug, Default)]
struct MediaClockState {
    base: Duration,
    frames: u64,
    sample_rate: u32,
}

impl SharedDsp {
    pub fn new(settings: DspSettings) -> Self {
        Self {
            settings: RwLock::new(settings.sanitized()),
            version: AtomicU64::new(1),
            clock: Mutex::new(MediaClockState::default()),
        }
    }

    /// Reset the media clock to `base` and record the decoder sample rate.
    pub fn reset_media_clock(&self, base: Duration, sample_rate: u32) {
        let mut clock = self
            .clock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clock.base = base;
        clock.frames = 0;
        clock.sample_rate = sample_rate;
    }

    /// Reset the media clock base while keeping the decoder sample rate.
    pub fn reset_media_position(&self, base: Duration) {
        let mut clock = self
            .clock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        clock.base = base;
        clock.frames = 0;
    }

    fn note_decoded_frame(&self, sample_rate: u32) {
        let mut clock = self
            .clock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if clock.sample_rate == 0 {
            clock.sample_rate = sample_rate;
        }
        clock.frames = clock.frames.saturating_add(1);
    }

    /// Media-time position derived from decoded frames plus the seek base.
    pub fn media_position(&self) -> Duration {
        let clock = self
            .clock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let sample_rate = clock.sample_rate.max(1) as f64;
        clock.base + Duration::from_secs_f64(clock.frames as f64 / sample_rate)
    }

    /// Sanitizes and publishes new settings.
    pub fn set(&self, settings: DspSettings) {
        let sanitized = settings.sanitized();
        {
            let mut guard = self
                .settings
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *guard = sanitized;
        }
        // Release pairs with the Acquire load in `version`; the RwLock also
        // publishes the data, so a reader that observes the new version is
        // guaranteed to read the matching settings.
        self.version.fetch_add(1, Ordering::Release);
    }

    pub fn get(&self) -> DspSettings {
        self.settings
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }
}

/// Stateful frame processor for EQ → loudness/limiter.
///
/// Every channel has its own Direct Form II Transposed EQ state.  The loudness
/// compressor uses a single linked peak envelope shared by all channels.
#[derive(Clone, Debug)]
pub struct DspProcessor {
    sample_rate: u32,
    settings: DspSettings,
    eq_active: bool,
    loudness_active: bool,
    coeffs: [BiquadCoeffs; EQ_BAND_COUNT],
    channel_states: Vec<[[f64; 2]; EQ_BAND_COUNT]>,
    envelope: f64,
    attack_coef: f64,
    release_coef: f64,
}

impl DspProcessor {
    pub fn new(sample_rate: u32, settings: DspSettings) -> Self {
        let settings = settings.sanitized();
        let eq_active = settings.eq_effective();
        let loudness_active = settings.loudness_enabled;
        let (attack_coef, release_coef) = envelope_coefficients(sample_rate);
        let mut processor = Self {
            sample_rate,
            coeffs: [IDENTITY_EQ; EQ_BAND_COUNT],
            settings,
            eq_active,
            loudness_active,
            channel_states: Vec::new(),
            envelope: 0.0,
            attack_coef,
            release_coef,
        };
        processor.rebuild_coefficients();
        processor
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn settings(&self) -> &DspSettings {
        &self.settings
    }

    /// Updates the settings, rebuilding coefficients and clearing transient
    /// state only when the effective EQ or loudness configuration changes.
    pub fn set_settings(&mut self, settings: DspSettings) {
        let incoming = settings.sanitized();
        if incoming == self.settings {
            return;
        }
        let next_eq_active = incoming.eq_effective();
        let eq_changed = next_eq_active != self.eq_active
            || (next_eq_active && incoming.eq_gains_db != self.settings.eq_gains_db);
        let next_loudness = incoming.loudness_enabled;
        let loudness_changed = next_loudness != self.loudness_active;

        self.settings = incoming;
        self.eq_active = next_eq_active;
        self.loudness_active = next_loudness;
        if eq_changed {
            self.rebuild_coefficients();
            self.reset_eq_state();
        }
        if loudness_changed {
            self.envelope = 0.0;
        }
    }

    /// Changes the sample rate and rebuilds every frequency-dependent value.
    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        if sample_rate == self.sample_rate {
            return;
        }
        self.sample_rate = sample_rate;
        self.rebuild_coefficients();
        self.reset_eq_state();
        let (attack, release) = envelope_coefficients(sample_rate);
        self.attack_coef = attack;
        self.release_coef = release;
        self.envelope = 0.0;
    }

    /// Clears filter and compressor state (for a seek or a new track).
    pub fn reset(&mut self) {
        self.reset_eq_state();
        self.envelope = 0.0;
    }

    fn reset_eq_state(&mut self) {
        self.channel_states.fill([[0.0; 2]; EQ_BAND_COUNT]);
    }

    fn rebuild_coefficients(&mut self) {
        let fs = self.sample_rate as f64;
        for (band, coeffs) in self.coeffs.iter_mut().enumerate() {
            if !self.eq_active || fs <= 0.0 {
                *coeffs = IDENTITY_EQ;
                continue;
            }
            let gain = clamp_eq_gain(self.settings.eq_gains_db[band]) as f64;
            *coeffs = BiquadCoeffs::peaking(fs, EQ_FREQUENCIES_HZ[band] as f64, gain, EQ_Q);
        }
    }

    /// Processes one interleaved frame in place.
    ///
    /// When both EQ and loudness are bypassed this returns immediately, which
    /// preserves every input sample bit-for-bit.
    pub fn process_frame(&mut self, frame: &mut [f32]) {
        if frame.is_empty() || (!self.eq_active && !self.loudness_active) {
            return;
        }

        if self.eq_active {
            if self.channel_states.len() < frame.len() {
                self.channel_states
                    .resize(frame.len(), [[0.0; 2]; EQ_BAND_COUNT]);
            }
            let mut non_finite = false;
            for (channel, sample) in frame.iter_mut().enumerate() {
                let mut value = if sample.is_finite() {
                    *sample as f64
                } else {
                    0.0
                };
                let state = &mut self.channel_states[channel];
                for (band, coeffs) in self.coeffs.iter().enumerate() {
                    // Direct Form II Transposed.
                    let y = coeffs.b0 * value + state[band][0];
                    state[band][0] = coeffs.b1 * value - coeffs.a1 * y + state[band][1];
                    state[band][1] = coeffs.b2 * value - coeffs.a2 * y;
                    value = y;
                }
                if value.is_finite() {
                    *sample = value as f32;
                } else {
                    *sample = 0.0;
                    non_finite = true;
                }
            }
            if non_finite {
                self.reset_eq_state();
            }
        }

        if self.loudness_active {
            let mut peak = 0.0_f64;
            for sample in frame.iter() {
                let magnitude = (*sample as f64).abs();
                if magnitude.is_finite() && magnitude > peak {
                    peak = magnitude;
                }
            }
            let coefficient = if peak > self.envelope {
                self.attack_coef
            } else {
                self.release_coef
            };
            self.envelope = coefficient * self.envelope + (1.0 - coefficient) * peak;
            if !self.envelope.is_finite() || self.envelope < 0.0 {
                self.envelope = peak;
            }
            let gain = if self.envelope > LOUDNESS_THRESHOLD {
                (LOUDNESS_THRESHOLD + (self.envelope - LOUDNESS_THRESHOLD) / LOUDNESS_RATIO)
                    / self.envelope
            } else {
                1.0
            };
            let limit = LOUDNESS_LIMIT as f64;
            for sample in frame.iter_mut() {
                let value = *sample as f64 * gain;
                let limited = if value.is_finite() {
                    value.clamp(-limit, limit)
                } else {
                    0.0
                };
                *sample = limited as f32;
            }
        }
    }

    /// Processes interleaved samples in place.
    pub fn process_interleaved_in_place(&mut self, samples: &mut [f32], channels: usize) {
        if channels == 0 {
            return;
        }
        for frame in samples.chunks_mut(channels) {
            self.process_frame(frame);
        }
    }
}

fn envelope_coefficients(sample_rate: u32) -> (f64, f64) {
    let fs = sample_rate as f64;
    if fs <= 0.0 {
        return (0.0, 0.0);
    }
    let attack = (-1.0 / (LOUDNESS_ATTACK_MS / 1000.0 * fs)).exp();
    let release = (-1.0 / (LOUDNESS_RELEASE_MS / 1000.0 * fs)).exp();
    (attack, release)
}

/// Convenience wrapper for a complete mono buffer.
pub fn process_mono(samples: &[f32], sample_rate: u32, settings: &DspSettings) -> Vec<f32> {
    let mut out = samples.to_vec();
    let mut processor = DspProcessor::new(sample_rate, settings.clone());
    processor.process_interleaved_in_place(&mut out, 1);
    out
}

/// Convenience wrapper for a complete interleaved buffer.
pub fn process_interleaved(
    samples: &[f32],
    sample_rate: u32,
    channels: usize,
    settings: &DspSettings,
) -> Vec<f32> {
    let mut out = samples.to_vec();
    let mut processor = DspProcessor::new(sample_rate, settings.clone());
    processor.process_interleaved_in_place(&mut out, channels);
    out
}

/// Rodio source wrapper that runs EQ, loudness/limiter and the spectrum tap
/// frame-by-frame before returning samples to the output device.
pub struct DspSource<D> {
    inner: D,
    shared: Arc<SharedDsp>,
    processor: DspProcessor,
    tap: Arc<Mutex<SpectrumTap>>,
    seen_version: u64,
    frame: Vec<f32>,
    frame_pos: usize,
    finished: bool,
    last_channels: usize,
}

impl<D> DspSource<D>
where
    D: Source<Item = f32>,
{
    pub fn new(inner: D, shared: Arc<SharedDsp>, tap: Arc<Mutex<SpectrumTap>>) -> Self {
        let settings = shared.get();
        let sample_rate = inner.sample_rate().get();
        let processor = DspProcessor::new(sample_rate, settings);
        let last_channels = inner.channels().get() as usize;
        let seen_version = shared.version();
        shared.reset_media_clock(Duration::ZERO, sample_rate);
        Self {
            inner,
            shared,
            processor,
            tap,
            seen_version,
            frame: Vec::new(),
            frame_pos: 0,
            finished: false,
            last_channels,
        }
    }

    pub fn inner(&self) -> &D {
        &self.inner
    }

    pub fn inner_mut(&mut self) -> &mut D {
        &mut self.inner
    }

    pub fn into_inner(self) -> D {
        self.inner
    }

    fn fill_frame(&mut self) -> bool {
        let channels = self.inner.channels().get() as usize;
        let sample_rate = self.inner.sample_rate().get();
        if sample_rate != self.processor.sample_rate() {
            self.processor.set_sample_rate(sample_rate);
        }
        if channels != self.last_channels {
            self.processor.reset();
            self.last_channels = channels;
        }
        let version = self.shared.version();
        if version != self.seen_version {
            self.processor.set_settings(self.shared.get());
            self.seen_version = version;
        }

        self.frame.clear();
        self.frame.reserve(channels);
        for _ in 0..channels {
            match self.inner.next() {
                Some(sample) => self.frame.push(sample),
                None => {
                    self.finished = true;
                    return false;
                }
            }
        }
        self.processor.process_frame(&mut self.frame);
        self.shared.note_decoded_frame(sample_rate);
        let mut tap = self
            .tap
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        tap.push_frame(&self.frame);
        self.frame_pos = 0;
        true
    }
}

impl<D> Iterator for DspSource<D>
where
    D: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.frame_pos >= self.frame.len() && (self.finished || !self.fill_frame()) {
            return None;
        }
        let sample = *self.frame.get(self.frame_pos)?;
        self.frame_pos += 1;
        Some(sample)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let pending = self.frame.len().saturating_sub(self.frame_pos);
        let (lower, upper) = self.inner.size_hint();
        (
            lower.saturating_add(pending),
            upper.map(|value| value.saturating_add(pending)),
        )
    }
}

/// Frames per reported Rodio span. Finite frame-aligned spans let the mixer's
/// resampler re-bootstrap periodically, so mid-track speed changes take effect.
pub const DSP_SOURCE_SPAN_FRAMES: usize = 1024;

impl<D> Source for DspSource<D>
where
    D: Source<Item = f32>,
{
    fn current_span_len(&self) -> Option<usize> {
        // A buffered frame is always frame-aligned, and finite spans let Rodio's
        // UniformSourceIterator re-read sample_rate() when playback speed changes.
        if self.finished {
            return Some(0);
        }
        let channels = self.inner.channels().get() as usize;
        Some(channels * DSP_SOURCE_SPAN_FRAMES)
    }

    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let result = self.inner.try_seek(pos);
        if result.is_ok() {
            self.processor.reset();
            self.frame.clear();
            self.frame_pos = 0;
            self.finished = false;
            self.shared
                .reset_media_clock(pos, self.inner.sample_rate().get());
            if let Ok(mut tap) = self.tap.lock() {
                tap.clear();
            }
            self.seen_version = self.shared.version();
            self.processor.set_settings(self.shared.get());
        }
        result
    }
}
