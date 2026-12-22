//! Acceptance coverage for 32-band spectrum analysis and the ring buffer.

use std::f32::consts::TAU;
use tuneunseal_player::spectrum::{
    band_bin_range, band_edges, band_index_for_frequency, compute_spectrum, SpectrumTap, FFT_SIZE,
    RING_CAPACITY, SPECTRUM_BANDS,
};

fn sine(frequency_hz: f32, amplitude: f32, sample_rate: u32, seconds: f32) -> Vec<f32> {
    let count = (sample_rate as f32 * seconds) as usize;
    (0..count)
        .map(|i| {
            let t = i as f32 / sample_rate as f32;
            amplitude * (TAU * frequency_hz * t).sin()
        })
        .collect()
}

fn peak_band(levels: &[f32; SPECTRUM_BANDS]) -> usize {
    levels
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(index, _)| index)
        .unwrap()
}

#[test]
fn one_khz_sine_is_loudest_in_the_one_khz_band() {
    let sample_rate = 48_000;
    let samples = sine(1_000.0, 0.8, sample_rate, 0.25);
    let levels = compute_spectrum(&samples, sample_rate);
    let expected = band_index_for_frequency(1_000.0).unwrap();
    let strongest = peak_band(&levels);

    assert_eq!(strongest, expected, "levels={levels:?}");
    assert!(levels[expected] > 0.5, "1 kHz level={}", levels[expected]);
    assert!(levels.iter().all(|v| v.is_finite()));
    assert!(levels.iter().all(|v| (0.0..=1.0).contains(v)));

    let edges = band_edges();
    for (band, level) in levels.iter().enumerate() {
        // Far-away bands must stay low; Hann leakage is limited to neighbours.
        if edges[band + 1] < 300.0 || edges[band] > 3_000.0 {
            assert!(*level < 0.2, "band {band} ({level}) should be quiet");
        }
    }
}

#[test]
fn silence_empty_and_padding_produce_zero_levels() {
    let zero = [0.0_f32; SPECTRUM_BANDS];
    assert_eq!(compute_spectrum(&[], 48_000), zero);
    assert_eq!(compute_spectrum(&[0.0; 4096], 48_000), zero);
    assert_eq!(compute_spectrum(&sine(1_000.0, 0.8, 48_000, 0.1), 0), zero);
    assert_eq!(compute_spectrum(&[f32::NAN; 512], 48_000), zero);
}

#[test]
fn short_input_is_zero_padded_at_the_beginning() {
    let sample_rate = 48_000;
    let short = sine(1_000.0, 0.8, sample_rate, 1_024.0 / 48_000.0);
    let levels = compute_spectrum(&short, sample_rate);
    let expected = band_index_for_frequency(1_000.0).unwrap();
    assert_eq!(peak_band(&levels), expected);
    assert!(levels[expected] > 0.2, "levels={levels:?}");

    let mut padded = vec![0.0_f32; FFT_SIZE - short.len()];
    padded.extend_from_slice(&short);
    assert_eq!(levels, compute_spectrum(&padded, sample_rate));
}

#[test]
fn only_the_latest_2048_samples_are_used() {
    let sample_rate = 48_000;
    let old = sine(1_000.0, 0.8, sample_rate, 0.25);
    let mut combined = old;
    combined.extend(std::iter::repeat_n(0.0, 2048));
    let levels = compute_spectrum(&combined, sample_rate);
    assert_eq!(levels, [0.0; SPECTRUM_BANDS]);
}

#[test]
fn bands_beyond_nyquist_are_zero() {
    let sample_rate = 8_000;
    let samples = sine(1_000.0, 0.8, sample_rate, 0.25);
    let levels = compute_spectrum(&samples, sample_rate);
    let edges = band_edges();
    let mut saw_zero_high_band = false;
    for band in 0..SPECTRUM_BANDS {
        if edges[band] >= sample_rate as f32 / 2.0 {
            assert_eq!(levels[band], 0.0, "band {band} beyond Nyquist");
            saw_zero_high_band = true;
        }
        if band_bin_range(band, sample_rate).is_none() {
            assert_eq!(levels[band], 0.0, "band {band} has no FFT bins");
        }
    }
    assert!(saw_zero_high_band);
    assert!(
        levels.iter().any(|v| *v > 0.4),
        "the 1 kHz band should exist"
    );
}

#[test]
fn band_mapping_midpoints_land_in_their_own_band() {
    let edges = band_edges();
    assert_eq!(edges[0], 30.0);
    assert_eq!(edges[SPECTRUM_BANDS], 16_000.0);
    assert!(edges.windows(2).all(|pair| pair[1] > pair[0]));
    for band in 0..SPECTRUM_BANDS {
        let midpoint = (edges[band] + edges[band + 1]) / 2.0;
        assert_eq!(band_index_for_frequency(midpoint), Some(band));
    }
    assert_eq!(band_index_for_frequency(30.0), Some(0));
    assert_eq!(band_index_for_frequency(16_000.0), Some(31));
    assert_eq!(band_index_for_frequency(29.0), None);
    assert_eq!(band_index_for_frequency(16_001.0), None);
}

#[test]
fn ring_buffer_keeps_the_latest_samples_and_has_enough_capacity() {
    let mut tap = SpectrumTap::new();
    assert!(tap.capacity() >= 8192);
    assert!(tap.is_empty());

    let total = RING_CAPACITY + 123;
    for i in 0..total {
        tap.push(i as f32);
    }
    assert_eq!(tap.len(), tap.capacity());
    let tail = tap.recent(5);
    assert_eq!(
        tail,
        (total - 5..total).map(|i| i as f32).collect::<Vec<_>>()
    );
    assert_eq!(tap.recent(1), vec![(total - 1) as f32]);
    assert!(tap.recent(0).is_empty());

    tap.clear();
    assert!(tap.is_empty());
    assert!(tap.recent(16).is_empty());
}

#[test]
fn tap_mixes_channels_and_ignores_non_finite_values() {
    let mut tap = SpectrumTap::new();
    tap.push_frame(&[1.0, 0.0]);
    tap.push_frame(&[0.5, 0.5]);
    tap.push_frame(&[f32::NAN, 0.0]);
    tap.push_frame(&[]);
    assert_eq!(tap.recent(10), vec![0.5, 0.5, 0.0]);
    tap.push(f32::INFINITY);
    assert_eq!(tap.recent(1), vec![0.0]);
}

#[test]
fn tap_snapshot_matches_direct_fft_of_recent_samples() {
    let sample_rate = 48_000;
    let samples = sine(1_000.0, 0.8, sample_rate, 0.2);
    let mut tap = SpectrumTap::new();
    for sample in &samples {
        tap.push(*sample);
    }
    let snapshot = tap.snapshot(sample_rate);
    assert_eq!(snapshot, compute_spectrum(&samples, sample_rate));
    let expected = band_index_for_frequency(1_000.0).unwrap();
    assert_eq!(peak_band(&snapshot), expected);
    assert!(snapshot[expected] > 0.5);
}
