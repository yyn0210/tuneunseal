//! Tests for playback speed, sleep timer, queue editing and restore.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use tuneunseal_core::model::{DspSettings, PlayMode, QueueItem};
use tuneunseal_player::engine::{player_seek_from_media_position, EngineCore, FakeOutput};

fn item(index: usize, duration_ms: u64) -> QueueItem {
    QueueItem {
        id: format!("track-{index}"),
        title: format!("Track {index}"),
        artist: "Artist".into(),
        album: "Album".into(),
        path: PathBuf::from(format!("C:/music/track-{index}.mp3")),
        duration_ms,
        source_label: None,
    }
}

fn items(count: usize, duration_ms: u64) -> Vec<QueueItem> {
    (0..count).map(|i| item(i, duration_ms)).collect()
}

fn core_with(fake: &FakeOutput, mode: PlayMode) -> EngineCore {
    fake.set_duration(Duration::from_millis(1_000));
    EngineCore::with_seed(
        Box::new(fake.clone()),
        0.8,
        false,
        mode,
        DspSettings::default(),
        42,
    )
}

#[test]
fn speed_updates_snapshot_output_and_sanitizes() {
    let fake = FakeOutput::with_duration(Duration::from_secs(10));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_secs(10));
    core.play_queue(items(2, 10_000), 0);
    assert_eq!(core.snapshot().speed, 1.0);
    assert_eq!(fake.speed(), 1.0);

    core.set_speed(1.5);
    assert_eq!(core.snapshot().speed, 1.5);
    assert_eq!(fake.speed(), 1.5);
    // Speed changes never reload the stream nor reset the position.
    assert_eq!(fake.load_count(), 1);
    fake.advance(Duration::from_secs(2));
    core.tick();
    assert_eq!(core.snapshot().position, Duration::from_secs(2));

    core.set_speed(2.0);
    assert_eq!(fake.speed(), 2.0);
    core.next();
    assert_eq!(core.snapshot().speed, 2.0);
    assert_eq!(fake.speed(), 2.0);

    core.set_speed(9.0);
    assert_eq!(core.snapshot().speed, 1.0);
    assert_eq!(fake.speed(), 1.0);
    core.set_speed(f32::NAN);
    assert_eq!(core.snapshot().speed, 1.0);
}

#[test]
fn sleep_countdown_pauses_at_deadline_and_clears() {
    let fake = FakeOutput::with_duration(Duration::from_secs(30));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_secs(30));
    core.play_queue(items(2, 30_000), 0);
    let base = Instant::now();
    core.set_sleep_countdown_at(Duration::from_secs(10), base);
    assert_eq!(core.snapshot().sleep_remaining_ms, Some(10_000));
    assert!(!core.snapshot().sleep_after_current);

    fake.advance(Duration::from_secs(3));
    core.tick_at(base + Duration::from_secs(3));
    assert_eq!(core.snapshot().sleep_remaining_ms, Some(7_000));
    assert!(core.snapshot().is_playing);

    core.tick_at(base + Duration::from_secs(10));
    let snapshot = core.snapshot();
    assert!(!snapshot.is_playing);
    assert_eq!(snapshot.sleep_remaining_ms, None);
    assert_eq!(snapshot.position, Duration::from_secs(3));
    assert_eq!(snapshot.queue_index, Some(0));
    assert!(!fake.is_playing());

    // While already paused, the deadline only clears the timer.
    core.set_sleep_countdown_at(Duration::from_secs(5), base + Duration::from_secs(20));
    core.tick_at(base + Duration::from_secs(30));
    assert_eq!(core.snapshot().sleep_remaining_ms, None);
    assert!(!core.snapshot().is_playing);
    assert_eq!(core.snapshot().position, Duration::from_secs(3));
}

#[test]
fn sleep_after_current_stops_without_advancing() {
    let fake = FakeOutput::with_duration(Duration::from_secs(5));
    let mut core = core_with(&fake, PlayMode::RepeatAll);
    fake.set_duration(Duration::from_secs(5));
    core.play_queue(items(3, 5_000), 1);
    core.set_sleep_after_current(true);
    assert!(core.snapshot().sleep_after_current);
    assert_eq!(core.snapshot().sleep_remaining_ms, None);

    fake.complete();
    core.tick();
    let snapshot = core.snapshot();
    assert!(!snapshot.is_playing);
    assert!(!snapshot.sleep_after_current);
    assert_eq!(snapshot.queue_index, Some(1));
    assert_eq!(snapshot.current.unwrap().id, "track-1");
    assert_eq!(snapshot.position, Duration::ZERO);
}

#[test]
fn manual_track_change_clears_after_current_but_keeps_countdown() {
    let fake = FakeOutput::with_duration(Duration::from_secs(5));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_secs(5));
    core.play_queue(items(3, 5_000), 0);
    core.set_sleep_after_current(true);
    core.next();
    assert!(!core.snapshot().sleep_after_current);
    assert_eq!(core.snapshot().queue_index, Some(1));

    let base = Instant::now();
    core.set_sleep_countdown_at(Duration::from_secs(60), base);
    core.next();
    assert_eq!(core.snapshot().sleep_remaining_ms, Some(60_000));
    assert_eq!(core.snapshot().queue_index, Some(2));

    // Replacing the queue keeps a countdown but cancels after-current.
    core.set_sleep_after_current(true);
    core.play_queue(items(2, 5_000), 0);
    assert!(!core.snapshot().sleep_after_current);
    assert_eq!(core.snapshot().sleep_remaining_ms, None);
}

#[test]
fn play_next_inserts_after_current_and_starts_empty_queue_paused() {
    let fake = FakeOutput::with_duration(Duration::from_secs(5));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_secs(5));
    core.play_queue(items(3, 5_000), 1);
    let before = core.snapshot();
    core.play_next(item(9, 5_000));
    let after = core.snapshot();
    assert_eq!(after.queue_len, 4);
    assert_eq!(after.queue_index, Some(1));
    assert_eq!(after.current.unwrap().id, "track-1");
    assert_eq!(after.is_playing, before.is_playing);
    assert_eq!(after.position, before.position);
    assert_eq!(fake.load_count(), 1);
    assert_eq!(core.queue().items()[2].id, "track-9");

    let fake = FakeOutput::with_duration(Duration::from_secs(5));
    let mut empty = core_with(&fake, PlayMode::Sequential);
    empty.play_next(item(5, 7_000));
    let snapshot = empty.snapshot();
    assert_eq!(snapshot.queue_len, 1);
    assert_eq!(snapshot.queue_index, Some(0));
    assert_eq!(snapshot.current.unwrap().id, "track-5");
    assert!(!snapshot.is_playing);
    assert_eq!(snapshot.position, Duration::ZERO);
    assert_eq!(snapshot.duration, Duration::from_millis(7_000));
    assert_eq!(fake.load_count(), 0);
}

#[test]
fn remove_from_queue_handles_current_and_other_items() {
    let fake = FakeOutput::with_duration(Duration::from_secs(5));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_secs(5));
    core.play_queue(items(3, 5_000), 1);

    // Removing a non-current item keeps playback and current index.
    core.remove_from_queue(0);
    let snapshot = core.snapshot();
    assert_eq!(snapshot.queue_len, 2);
    assert_eq!(snapshot.queue_index, Some(0));
    assert_eq!(snapshot.current.unwrap().id, "track-1");
    assert!(snapshot.is_playing);

    // Removing the current item stops playback and selects the successor.
    core.set_sleep_after_current(true);
    core.remove_from_queue(0);
    let snapshot = core.snapshot();
    assert_eq!(snapshot.queue_len, 1);
    assert_eq!(snapshot.queue_index, Some(0));
    assert_eq!(snapshot.current.unwrap().id, "track-2");
    assert!(!snapshot.is_playing);
    assert!(!snapshot.sleep_after_current);
    assert_eq!(snapshot.position, Duration::ZERO);
    assert_eq!(fake.load_count(), 1);

    // Removing the last current item falls back to the previous one.
    core.play_queue(items(2, 5_000), 1);
    core.remove_from_queue(1);
    let snapshot = core.snapshot();
    assert_eq!(snapshot.queue_len, 1);
    assert_eq!(snapshot.queue_index, Some(0));
    assert_eq!(snapshot.current.unwrap().id, "track-0");
    assert!(!snapshot.is_playing);
    assert_eq!(snapshot.position, Duration::ZERO);
}

#[test]
fn remove_out_of_bounds_and_clear_queue_reset_state() {
    let fake = FakeOutput::with_duration(Duration::from_secs(5));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_secs(5));
    core.play_queue(items(2, 5_000), 0);
    let before = core.snapshot();
    core.remove_from_queue(99);
    assert_eq!(core.snapshot(), before);

    let base = Instant::now();
    core.set_sleep_countdown_at(Duration::from_secs(30), base);
    core.clear_queue();
    let snapshot = core.snapshot();
    assert_eq!(snapshot.queue_len, 0);
    assert_eq!(snapshot.queue_index, None);
    assert_eq!(snapshot.current, None);
    assert!(!snapshot.is_playing);
    assert_eq!(snapshot.position, Duration::ZERO);
    assert_eq!(snapshot.duration, Duration::ZERO);
    assert_eq!(snapshot.sleep_remaining_ms, None);
    assert!(!snapshot.sleep_after_current);
}

#[test]
fn dsp_source_media_clock_tracks_media_time_across_seek_and_speed_changes() {
    use rodio::buffer::SamplesBuffer;
    use rodio::Source;
    use std::num::{NonZeroU16, NonZeroU32};
    use std::sync::{Arc, Mutex};
    use tuneunseal_player::dsp::{DspSource, SharedDsp};
    use tuneunseal_player::spectrum::SpectrumTap;

    let sample_rate = 48_000u32;
    let channels = NonZeroU16::new(1).unwrap();
    let rate = NonZeroU32::new(sample_rate).unwrap();
    let shared = Arc::new(SharedDsp::new(DspSettings::default()));
    let tap = Arc::new(Mutex::new(SpectrumTap::new()));
    let dsp = DspSource::new(
        SamplesBuffer::new(channels, rate, vec![0.25f32; sample_rate as usize * 60]),
        Arc::clone(&shared),
        tap,
    );
    // Same ordering as Rodio's Player: Speed wraps the decoder source, then TrackPosition.
    let mut chain = dsp.speed(1.0).track_position();
    for _ in 0..(sample_rate as usize * 2) {
        let _ = chain.next();
    }
    let p = shared.media_position();
    assert!((p.as_secs_f64() - 2.0).abs() < 0.02, "clock at 1x: {p:?}");

    // Seek to media 10s at 1x via the Player coordinate (10s / 1x).
    let target1 = Duration::from_secs(10);
    chain
        .try_seek(player_seek_from_media_position(target1, 1.0))
        .unwrap();
    let p = shared.media_position();
    assert!((p.as_secs_f64() - 10.0).abs() < 0.02, "clock after seek: {p:?}");

    // Change speed to 2x mid-track without an intervening seek: the decoded media
    // clock must continue from 10s, not jump by the speed ratio.
    chain.inner_mut().set_factor(2.0);
    for _ in 0..sample_rate as usize {
        let _ = chain.next();
    }
    let p = shared.media_position();
    assert!(
        (p.as_secs_f64() - 11.0).abs() < 0.02,
        "clock after mid-track speed change: {p:?}"
    );

    // Seek at 2x to media 20s: Player coordinate is 10s; Speed multiplies back to 20s.
    let target2 = Duration::from_secs(20);
    chain
        .try_seek(player_seek_from_media_position(target2, 2.0))
        .unwrap();
    let p = shared.media_position();
    assert!((p.as_secs_f64() - 20.0).abs() < 0.02, "clock after 2x seek: {p:?}");

    // Switch to 0.5x and consume 0.5s of decoded media frames; the clock still
    // advances by media frames, independent of the speed factor.
    chain.inner_mut().set_factor(0.5);
    for _ in 0..sample_rate as usize / 2 {
        let _ = chain.next();
    }
    let p = shared.media_position();
    assert!(
        (p.as_secs_f64() - 20.5).abs() < 0.02,
        "clock after half-speed change: {p:?}"
    );
}

#[test]
fn dsp_source_spans_allow_mid_track_speed_changes_in_mixer() {
    use rodio::buffer::SamplesBuffer;
    use rodio::mixer::mixer;
    use rodio::{ChannelCount, SampleRate, Source};
    use std::num::{NonZeroU16, NonZeroU32};
    use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use tuneunseal_player::dsp::{DspSource, SharedDsp};
    use tuneunseal_player::spectrum::SpectrumTap;

    struct CountingSource {
        inner: SamplesBuffer,
        consumed: Arc<AtomicUsize>,
    }
    impl Iterator for CountingSource {
        type Item = f32;
        fn next(&mut self) -> Option<f32> {
            let sample = self.inner.next();
            if sample.is_some() {
                self.consumed.fetch_add(1, Ordering::Relaxed);
            }
            sample
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.inner.size_hint()
        }
    }
    impl Source for CountingSource {
        fn current_span_len(&self) -> Option<usize> {
            self.inner.current_span_len()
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
    }

    struct DynamicRateSource<S> {
        inner: S,
        factor_percent: Arc<AtomicU32>,
    }
    impl<S: Source<Item = f32>> Iterator for DynamicRateSource<S> {
        type Item = f32;
        fn next(&mut self) -> Option<f32> {
            self.inner.next()
        }
        fn size_hint(&self) -> (usize, Option<usize>) {
            self.inner.size_hint()
        }
    }
    impl<S: Source<Item = f32>> Source for DynamicRateSource<S> {
        fn current_span_len(&self) -> Option<usize> {
            self.inner.current_span_len()
        }
        fn channels(&self) -> ChannelCount {
            self.inner.channels()
        }
        fn sample_rate(&self) -> SampleRate {
            let base = self.inner.sample_rate().get() as u64;
            let factor = self.factor_percent.load(Ordering::Relaxed) as u64;
            NonZeroU32::new(((base * factor / 100).max(1)) as u32).unwrap()
        }
        fn total_duration(&self) -> Option<Duration> {
            let factor = self.factor_percent.load(Ordering::Relaxed) as f32 / 100.0;
            self.inner.total_duration().map(|d| d.div_f32(factor))
        }
        fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
            self.inner.try_seek(pos)
        }
    }

    let sample_rate = 48_000u32;
    let channels = NonZeroU16::new(1).unwrap();
    let rate = NonZeroU32::new(sample_rate).unwrap();
    let data = vec![0.25f32; sample_rate as usize * 30];
    let consumed = Arc::new(AtomicUsize::new(0));
    let inner = CountingSource {
        inner: SamplesBuffer::new(channels, rate, data),
        consumed: Arc::clone(&consumed),
    };
    let shared = Arc::new(SharedDsp::new(DspSettings::default()));
    let tap = Arc::new(Mutex::new(SpectrumTap::new()));
    let dsp = DspSource::new(inner, Arc::clone(&shared), tap);
    assert_eq!(
        dsp.current_span_len(),
        Some(tuneunseal_player::dsp::DSP_SOURCE_SPAN_FRAMES),
        "DspSource must expose finite frame-aligned spans"
    );
    let factor = Arc::new(AtomicU32::new(100));
    let dynamic = DynamicRateSource {
        inner: dsp,
        factor_percent: Arc::clone(&factor),
    };

    let (mixer_handle, mut output) = mixer(channels, rate);
    mixer_handle.add(dynamic);

    // 1x: 1s of device output consumes ~1s of media samples.
    for _ in 0..sample_rate {
        assert!(output.next().is_some());
    }
    let at_1x = consumed.load(Ordering::Relaxed);
    assert!(
        (47_000..=50_000).contains(&at_1x),
        "1x should consume about 48000 media samples, got {at_1x}"
    );
    let clock_at_1x = shared.media_position();
    assert!(
        (clock_at_1x.as_secs_f64() - 1.0).abs() < 0.1,
        "media clock should be ~1s after 1s at 1x: {clock_at_1x:?}"
    );

    // Switch to 2x mid-track: the mixer resampler must pick up the new sample
    // rate at the next DspSource span boundary and consume ~2x media samples.
    factor.store(200, Ordering::Relaxed);
    for _ in 0..sample_rate {
        assert!(output.next().is_some());
    }
    let delta = consumed.load(Ordering::Relaxed) - at_1x;
    assert!(
        (85_000..=100_000).contains(&delta),
        "2x mid-track should consume about 96000 media samples per output second, got {delta}"
    );
    let clock_at_2x = shared.media_position();
    assert!(
        (clock_at_2x.as_secs_f64() - 3.0).abs() < 0.2,
        "media clock should advance by media time across mid-track speed change: {clock_at_2x:?}"
    );
}

#[test]
fn tag_metadata_update_refreshes_snapshot_and_queue_items() {
    let fake = FakeOutput::with_duration(Duration::from_secs(5));
    let mut core = core_with(&fake, PlayMode::Sequential);
    core.play_queue(items(2, 5_000), 0);
    core.update_track_metadata("track-0", "新标题", "新歌手", "新专辑");
    let current = core.snapshot().current.unwrap();
    assert_eq!(current.title, "新标题");
    assert_eq!(current.artist, "新歌手");
    assert_eq!(current.album, "新专辑");
    assert_eq!(core.queue().item(1).unwrap().title, "Track 1");
    assert!(!core.update_track_metadata("missing", "x", "y", "z"));
}

#[test]
fn restore_queue_is_paused_and_play_resumes_from_saved_position() {
    let fake = FakeOutput::with_duration(Duration::from_secs(10));
    let mut core = core_with(&fake, PlayMode::RepeatAll);
    fake.set_duration(Duration::from_secs(10));
    core.restore_queue(items(3, 10_000), 2, Duration::from_secs(4));
    let snapshot = core.snapshot();
    assert_eq!(snapshot.queue_len, 3);
    assert_eq!(snapshot.queue_index, Some(2));
    assert_eq!(snapshot.current.unwrap().id, "track-2");
    assert!(!snapshot.is_playing);
    assert_eq!(snapshot.position, Duration::from_secs(4));
    assert_eq!(snapshot.duration, Duration::from_secs(10));
    assert_eq!(fake.load_count(), 0);

    core.toggle_pause();
    let playing = core.snapshot();
    assert!(playing.is_playing);
    assert_eq!(playing.position, Duration::from_secs(4));
    assert_eq!(fake.position(), Duration::from_secs(4));
    assert_eq!(fake.load_count(), 1);

    // Position is clamped to the item's duration on restore.
    core.restore_queue(items(2, 5_000), 0, Duration::from_secs(99));
    assert_eq!(core.snapshot().position, Duration::from_secs(5));
    assert!(!core.snapshot().is_playing);

    // Empty restore clears the current item.
    core.restore_queue(Vec::new(), 0, Duration::from_secs(1));
    assert_eq!(core.snapshot().current, None);
    assert_eq!(core.snapshot().position, Duration::ZERO);
}
