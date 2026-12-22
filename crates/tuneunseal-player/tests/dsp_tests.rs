//! Acceptance coverage for the 10-band EQ, loudness levelling and DspSource.

use rodio::buffer::SamplesBuffer;
use rodio::Source;
use std::f32::consts::TAU;
use std::num::NonZero;
use std::sync::{Arc, Mutex};
use tuneunseal_core::model::{
    clamp_eq_gain, eq_preset, DspSettings, EQ_FREQUENCIES_HZ, EQ_PRESETS,
};
use tuneunseal_player::dsp::{
    process_interleaved, process_mono, DspProcessor, DspSource, SharedDsp, LOUDNESS_LIMIT,
    LOUDNESS_THRESHOLD,
};
use tuneunseal_player::spectrum::{SpectrumTap, SPECTRUM_BANDS};

const SAMPLE_RATE: u32 = 48_000;

fn sine(frequency_hz: f32, amplitude: f32, seconds: f32) -> Vec<f32> {
    let count = (SAMPLE_RATE as f32 * seconds) as usize;
    (0..count)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            amplitude * (TAU * frequency_hz * t).sin()
        })
        .collect()
}

fn rms(samples: &[f32]) -> f64 {
    let sum: f64 = samples.iter().map(|s| (*s as f64) * (*s as f64)).sum();
    (sum / samples.len() as f64).sqrt()
}

fn rms_after_settle(samples: &[f32], settle: f32) -> f64 {
    let skip = (SAMPLE_RATE as f32 * settle) as usize;
    rms(&samples[skip.min(samples.len())..])
}

fn db_ratio(processed: &[f32], reference: &[f32], settle: f32) -> f64 {
    20.0 * (rms_after_settle(processed, settle) / rms_after_settle(reference, settle)).log10()
}

fn band_index(frequency_hz: f32) -> usize {
    EQ_FREQUENCIES_HZ
        .iter()
        .position(|candidate| (*candidate - frequency_hz).abs() < 0.5)
        .expect("frequency must be one of the ten EQ bands")
}

fn eq_only(band: usize, gain_db: f32) -> DspSettings {
    let mut gains = [0.0_f32; 10];
    gains[band] = gain_db;
    DspSettings {
        eq_enabled: true,
        eq_preset: "custom".into(),
        eq_gains_db: gains,
        loudness_enabled: false,
    }
}

fn bypass_settings() -> DspSettings {
    DspSettings {
        eq_enabled: false,
        eq_preset: "flat".into(),
        eq_gains_db: [0.0; 10],
        loudness_enabled: false,
    }
}

fn loudness_only() -> DspSettings {
    DspSettings {
        eq_enabled: false,
        eq_preset: "flat".into(),
        eq_gains_db: [0.0; 10],
        loudness_enabled: true,
    }
}

fn assert_bit_exact(input: &[f32], output: &[f32]) {
    assert_eq!(input.len(), output.len());
    for (index, (a, b)) in input.iter().zip(output).enumerate() {
        assert_eq!(a.to_bits(), b.to_bits(), "sample {index}: {a} != {b}");
    }
}

#[test]
fn bypass_is_bit_exact_for_default_settings() {
    let input = sine(1_000.0, 0.9, 0.2);
    let output = process_mono(&input, SAMPLE_RATE, &DspSettings::default());
    assert_bit_exact(&input, &output);
}

#[test]
fn bypass_is_bit_exact_when_eq_is_disabled_even_with_gains() {
    let mut input = sine(62.0, 0.8, 0.1);
    input.extend(sine(8_000.0, 0.7, 0.1));
    input.extend([0.0, -1.0, 1.0, 0.25]);
    let settings = DspSettings {
        eq_enabled: false,
        eq_preset: "rock".into(),
        eq_gains_db: [12.0, -12.0, 6.0, -6.0, 3.0, -3.0, 0.5, -0.5, 1.0, -1.0],
        loudness_enabled: false,
    };
    let mono = process_mono(&input, SAMPLE_RATE, &settings);
    assert_bit_exact(&input, &mono);

    let stereo: Vec<f32> = input
        .iter()
        .flat_map(|sample| [*sample, -*sample * 0.5])
        .collect();
    let processed = process_interleaved(&stereo, SAMPLE_RATE, 2, &settings);
    assert_bit_exact(&stereo, &processed);
}

#[test]
fn bypass_is_bit_exact_for_all_zero_gains() {
    let input = sine(1_000.0, 0.6, 0.05);
    let settings = DspSettings {
        eq_enabled: true,
        eq_preset: "flat".into(),
        eq_gains_db: [0.0; 10],
        loudness_enabled: false,
    };
    assert_bit_exact(&input, &process_mono(&input, SAMPLE_RATE, &settings));
    let mut processor = DspProcessor::new(SAMPLE_RATE, settings);
    let mut frames = input.clone();
    for frame in frames.chunks_mut(1) {
        processor.process_frame(frame);
    }
    assert_bit_exact(&input, &frames);
}

#[test]
fn eq_boost_and_cut_are_significant_at_62hz_1khz_and_8khz() {
    for frequency in [62.0_f32, 1_000.0, 8_000.0] {
        let input = sine(frequency, 0.2, 1.0);
        let reference = process_mono(&input, SAMPLE_RATE, &bypass_settings());
        let band = band_index(frequency);

        let boosted = process_mono(&input, SAMPLE_RATE, &eq_only(band, 6.0));
        let boost_db = db_ratio(&boosted, &reference, 0.15);
        assert!(
            boost_db > 3.5,
            "{frequency} Hz boost only moved {boost_db:.2} dB (expected near +6 dB)"
        );
        assert!(boosted.iter().all(|v| v.is_finite()));

        let cut = process_mono(&input, SAMPLE_RATE, &eq_only(band, -6.0));
        let cut_db = db_ratio(&cut, &reference, 0.15);
        assert!(
            cut_db < -3.5,
            "{frequency} Hz cut only moved {cut_db:.2} dB (expected near -6 dB)"
        );
        assert!(cut.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn eq_boost_reduces_the_other_sampled_frequencies_only_mildly() {
    let input_62 = sine(62.0, 0.2, 0.8);
    let input_8k = sine(8_000.0, 0.2, 0.8);
    let settings = eq_only(band_index(62.0), 6.0);
    let boosted_62 = process_mono(&input_62, SAMPLE_RATE, &settings);
    let boosted_8k = process_mono(&input_8k, SAMPLE_RATE, &settings);
    let db_62 = db_ratio(&boosted_62, &input_62, 0.15);
    let db_8k = db_ratio(&boosted_8k, &input_8k, 0.15);
    assert!(db_62 > 3.5, "62 Hz band gain = {db_62:.2} dB");
    assert!(
        db_8k.abs() < 1.0,
        "8 kHz should be almost untouched ({db_8k:.2} dB)"
    );
}

#[test]
fn eq_operates_at_44k1_48k_and_96k() {
    for sample_rate in [44_100_u32, 48_000, 96_000] {
        let count = sample_rate as usize / 2;
        let input: Vec<f32> = (0..count)
            .map(|i| {
                let t = i as f32 / sample_rate as f32;
                0.2 * (TAU * 1_000.0 * t).sin()
            })
            .collect();
        let band = band_index(1_000.0);
        let mut processor = DspProcessor::new(sample_rate, eq_only(band, 6.0));
        let mut boosted = input.clone();
        processor.process_interleaved_in_place(&mut boosted, 1);
        let skip = sample_rate as usize / 10;
        let in_rms = rms(&input[skip..]);
        let out_rms = rms(&boosted[skip..]);
        let gain_db = 20.0 * (out_rms / in_rms).log10();
        assert!(gain_db > 3.5, "{sample_rate} Hz: gain {gain_db:.2} dB");
    }
}

#[test]
fn presets_match_the_shared_model_and_are_sanitized() {
    let expected: [(&str, [f32; 10]); 7] = [
        ("flat", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        ("pop", [1.5, 3.0, 4.0, 3.0, 1.0, -0.5, -1.0, 1.0, 2.5, 2.0]),
        ("rock", [4.0, 3.5, 2.5, 0.5, -1.5, -1.0, 1.5, 3.0, 4.0, 4.0]),
        ("jazz", [2.5, 2.0, 1.0, 1.5, -1.0, -1.5, 0.0, 1.5, 2.5, 3.0]),
        (
            "classical",
            [3.0, 2.5, 1.0, 0.0, -0.5, 0.0, 1.0, 2.0, 3.0, 3.5],
        ),
        (
            "bass_boost",
            [7.0, 6.0, 4.0, 5.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        ),
        (
            "vocal",
            [-2.0, -1.0, 0.0, 1.5, 3.0, 4.0, 4.0, 3.0, 1.5, 0.0],
        ),
    ];
    assert_eq!(EQ_PRESETS.len(), expected.len());
    for (id, gains) in expected {
        let preset = eq_preset(id).unwrap_or_else(|| panic!("missing preset {id}"));
        assert_eq!(preset.gains_db, gains, "preset {id}");
        let settings = DspSettings {
            eq_enabled: true,
            eq_preset: id.into(),
            eq_gains_db: gains,
            loudness_enabled: false,
        };
        let processor = DspProcessor::new(SAMPLE_RATE, settings);
        assert_eq!(processor.settings().eq_gains_db, gains);
        assert_eq!(processor.settings().eq_preset, id);
    }
    assert_eq!(
        DspSettings::default().eq_gains_db,
        eq_preset("flat").unwrap().gains_db
    );

    // Out-of-range and non-finite gains are normalized before reaching a filter.
    let dirty = DspSettings {
        eq_enabled: true,
        eq_preset: "no_such_preset".into(),
        eq_gains_db: [
            99.0,
            -99.0,
            f32::NAN,
            f32::INFINITY,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
        ],
        loudness_enabled: false,
    };
    let processor = DspProcessor::new(SAMPLE_RATE, dirty);
    assert_eq!(processor.settings().eq_preset, "flat");
    assert_eq!(processor.settings().eq_gains_db[0], 12.0);
    assert_eq!(processor.settings().eq_gains_db[1], -12.0);
    assert_eq!(processor.settings().eq_gains_db[2], 0.0);
    assert_eq!(processor.settings().eq_gains_db[3], 0.0);
    assert_eq!(clamp_eq_gain(42.0), 12.0);
}

#[test]
fn loudness_limits_peaks_and_lowers_rms_for_a_large_sine() {
    let input = sine(1_000.0, 0.8, 2.0);
    let processed = process_mono(&input, SAMPLE_RATE, &loudness_only());
    let peak = processed
        .iter()
        .fold(0.0_f32, |acc, sample| acc.max(sample.abs()));
    assert!(peak <= LOUDNESS_LIMIT + 1.0e-6, "peak {peak}");
    assert!(peak <= 10.0_f32.powf(-1.0 / 20.0) + 1.0e-6);
    assert!(processed.iter().all(|v| v.is_finite()));

    let raw_rms = rms_after_settle(&input, 0.2);
    let processed_rms = rms_after_settle(&processed, 0.2);
    assert!(
        processed_rms < raw_rms * 0.8,
        "RMS did not drop enough: raw={raw_rms}, processed={processed_rms}"
    );
    // Threshold is exposed and consistent with -12 dBFS.
    assert!((LOUDNESS_THRESHOLD - 10.0_f64.powf(-12.0 / 20.0)).abs() < 1.0e-12);
    // Fully clipped peaks above the limiter threshold must be capped, not wrap.
    let burst = [2.0_f32; 256];
    let out = process_mono(&burst, SAMPLE_RATE, &loudness_only());
    assert!(out.iter().all(|v| v.abs() <= LOUDNESS_LIMIT + 1.0e-6));
}

#[test]
fn loudness_leaves_small_signals_essentially_unchanged() {
    let input = sine(1_000.0, 0.05, 1.0);
    let processed = process_mono(&input, SAMPLE_RATE, &loudness_only());
    let max_diff = input
        .iter()
        .zip(&processed)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_diff < 1.0e-6, "small signal changed by {max_diff}");
    assert!(processed.iter().all(|v| v.is_finite()));
}

#[test]
fn loudness_links_channels_and_limits_each_channel() {
    // Left is a loud 1 kHz sine, right is a small 62 Hz sine.  With linked
    // compression the quiet channel is attenuated by the same gain as the loud
    // one while the output limiter caps both.
    let count = SAMPLE_RATE as usize;
    let mut stereo = Vec::with_capacity(count * 2);
    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        stereo.push(0.8 * (TAU * 1_000.0 * t).sin());
        stereo.push(0.05 * (TAU * 62.0 * t).sin());
    }
    let mut settings = loudness_only();
    settings.eq_enabled = false;
    let processed = process_interleaved(&stereo, SAMPLE_RATE, 2, &settings);
    assert!(processed.iter().all(|v| v.is_finite()));

    let left_peak = processed
        .iter()
        .step_by(2)
        .fold(0.0_f32, |acc, sample| acc.max(sample.abs()));
    assert!(left_peak <= LOUDNESS_LIMIT + 1.0e-6);

    // The quiet right channel is below threshold on its own, but the shared
    // envelope from the left channel also compresses it.
    let right_in: Vec<f32> = stereo.iter().skip(1).step_by(2).copied().collect();
    let right_out: Vec<f32> = processed.iter().skip(1).step_by(2).copied().collect();
    let skip = SAMPLE_RATE as usize / 5;
    let ratio = rms(&right_out[skip..]) / rms(&right_in[skip..]);
    assert!(
        ratio < 0.8,
        "linked right channel was not compressed (ratio {ratio})"
    );
}

#[test]
fn dsp_never_emits_non_finite_values_under_rapid_changes() {
    let count = SAMPLE_RATE as usize;
    let mut input: Vec<f32> = (0..count)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            1.4 * (TAU * 62.0 * t).sin()
                + 0.9 * (TAU * 1_000.0 * t).sin()
                + 0.7 * (TAU * 8_000.0 * t).sin()
        })
        .collect();
    input[10] = f32::NAN;
    input[11] = f32::INFINITY;

    let mut processor = DspProcessor::new(SAMPLE_RATE, DspSettings::default());
    let presets = [
        "flat",
        "pop",
        "rock",
        "jazz",
        "classical",
        "bass_boost",
        "vocal",
    ];
    for (chunk_index, chunk) in input.chunks_mut(480).enumerate() {
        let id = presets[chunk_index % presets.len()];
        let gains = eq_preset(id).unwrap().gains_db;
        processor.set_settings(DspSettings {
            eq_enabled: chunk_index % 3 != 0,
            eq_preset: id.into(),
            eq_gains_db: gains,
            loudness_enabled: chunk_index % 2 == 0,
        });
        if chunk_index == 7 {
            processor.set_sample_rate(44_100);
        }
        processor.process_frame(chunk);
        assert!(
            chunk.iter().all(|sample| sample.is_finite()),
            "non-finite output after change {chunk_index}"
        );
    }
}

#[test]
fn dsp_source_applies_live_changes_and_tracks_metadata() {
    let input = sine(1_000.0, 0.2, 1.0);
    let total_duration = std::time::Duration::from_secs(1);
    let inner = SamplesBuffer::new(
        NonZero::new(1).unwrap(),
        NonZero::new(SAMPLE_RATE).unwrap(),
        input.clone(),
    );
    let shared = Arc::new(SharedDsp::new(bypass_settings()));
    let tap = Arc::new(Mutex::new(SpectrumTap::new()));
    let mut source = DspSource::new(inner, Arc::clone(&shared), Arc::clone(&tap));

    assert_eq!(source.channels().get(), 1);
    assert_eq!(source.sample_rate().get(), SAMPLE_RATE);
    assert_eq!(source.total_duration(), Some(total_duration));

    // First half: bypassed, so the source output is bit-identical.
    let first_half: Vec<f32> = source.by_ref().take(SAMPLE_RATE as usize / 2).collect();
    assert_bit_exact(&input[..first_half.len()], &first_half);

    // Flip the EQ on while the source is running; no reload is involved.
    let before_version = shared.version();
    let mut settings = eq_only(band_index(1_000.0), 6.0);
    settings.loudness_enabled = true;
    shared.set(settings);
    assert!(shared.version() > before_version);

    let second_half: Vec<f32> = source.by_ref().take(SAMPLE_RATE as usize / 2).collect();
    assert_eq!(second_half.len(), SAMPLE_RATE as usize / 2);
    assert!(second_half.iter().all(|v| v.is_finite()));

    let first_rms = rms(&first_half[4_000..]);
    let second_rms = rms(&second_half[4_000..]);
    assert!(
        second_rms > first_rms * 1.25,
        "live boost was not applied: first={first_rms}, second={second_rms}"
    );

    // The tap is fed after DSP and mono mixing.
    let snapshot = {
        let guard = tap.lock().unwrap();
        guard.snapshot(SAMPLE_RATE)
    };
    let band = tuneunseal_player::band_index_for_frequency(1_000.0).unwrap();
    assert!(snapshot[band] > 0.4, "tap band={}", snapshot[band]);
    assert!(snapshot.iter().all(|v| (0.0..=1.0).contains(v)));
    assert!(snapshot.iter().any(|v| *v > 0.0));

    // The source ends cleanly and the iterator stays fused.
    assert!(source.next().is_none());
    assert!(source.next().is_none());
}

#[test]
fn dsp_source_seek_clears_state_and_tap() {
    let input = sine(62.0, 0.4, 1.0);
    let inner = SamplesBuffer::new(
        NonZero::new(1).unwrap(),
        NonZero::new(SAMPLE_RATE).unwrap(),
        input,
    );
    let shared = Arc::new(SharedDsp::new(eq_only(band_index(62.0), 6.0)));
    let tap = Arc::new(Mutex::new(SpectrumTap::new()));
    let mut source = DspSource::new(inner, shared, Arc::clone(&tap));
    for _ in 0..4_096 {
        assert!(source.next().unwrap().is_finite());
    }
    assert!(!tap.lock().unwrap().is_empty());

    source
        .try_seek(std::time::Duration::from_millis(500))
        .unwrap();
    assert!(tap.lock().unwrap().is_empty());
    let sample = source.next().unwrap();
    assert!(sample.is_finite());
    assert!(!tap.lock().unwrap().is_empty());
}

#[test]
fn dsp_source_handles_stereo_and_silence_without_non_finite_output() {
    let frames = 4_096;
    let mut stereo = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let t = i as f32 / SAMPLE_RATE as f32;
        stereo.push(0.8 * (TAU * 1_000.0 * t).sin());
        stereo.push(0.05 * (TAU * 62.0 * t).sin());
    }
    let inner = SamplesBuffer::new(
        NonZero::new(2).unwrap(),
        NonZero::new(SAMPLE_RATE).unwrap(),
        stereo,
    );
    let settings = DspSettings {
        eq_enabled: true,
        eq_preset: "custom".into(),
        eq_gains_db: [6.0, 0.0, 0.0, 0.0, 0.0, 6.0, 0.0, 0.0, 6.0, 0.0],
        loudness_enabled: true,
    };
    let shared = Arc::new(SharedDsp::new(settings));
    let tap = Arc::new(Mutex::new(SpectrumTap::new()));
    let source = DspSource::new(inner, shared, Arc::clone(&tap));
    let output: Vec<f32> = source.collect();
    assert_eq!(output.len(), frames * 2);
    assert!(output.iter().all(|v| v.is_finite()));
    assert!(output.iter().all(|v| v.abs() <= LOUDNESS_LIMIT + 1.0e-6));
    let snapshot = tap.lock().unwrap().snapshot(SAMPLE_RATE);
    assert_eq!(snapshot.len(), SPECTRUM_BANDS);
    assert!(snapshot.iter().all(|v| (0.0..=1.0).contains(v)));
}
