//! Synchronous tests for the playback state machine (acceptance A2).
//!
//! `FakeOutput` lets every queue/mode/error path run without an audio device.

use std::path::PathBuf;
use std::time::Duration;
use tuneunseal_core::model::{DspSettings, PlayMode, QueueItem};
use tuneunseal_player::engine::{EngineCore, FakeOutput};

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
fn initial_snapshot_reflects_constructor_arguments() {
    let fake = FakeOutput::with_duration(Duration::from_secs(5));
    let mode = PlayMode::RepeatOne;
    let dsp = DspSettings {
        eq_enabled: true,
        eq_preset: "rock".into(),
        eq_gains_db: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0],
        loudness_enabled: true,
    };
    let core = EngineCore::new(Box::new(fake.clone()), 2.5, true, mode, dsp.clone());
    let snapshot = core.snapshot();
    assert_eq!(snapshot.current, None);
    assert_eq!(snapshot.queue_index, None);
    assert_eq!(snapshot.queue_len, 0);
    assert!(!snapshot.is_playing);
    assert_eq!(snapshot.position, Duration::ZERO);
    assert_eq!(snapshot.duration, Duration::ZERO);
    assert_eq!(snapshot.volume, 1.0);
    assert!(snapshot.muted);
    assert_eq!(snapshot.mode, mode);
    assert_eq!(snapshot.dsp, dsp.sanitized());
    assert_eq!(snapshot.last_error, None);
    assert_eq!(fake.volume(), 0.0);
    assert_eq!(fake.dsp(), dsp.sanitized());
    assert_eq!(core.spectrum(), [0.0; 32]);
}

#[test]
fn play_advances_position_pause_resume_and_track_metadata() {
    let fake = FakeOutput::with_duration(Duration::from_secs(10));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_secs(10));
    let queue = items(3, 10_000);

    core.play_queue(queue.clone(), 1);
    let snapshot = core.snapshot();
    assert_eq!(snapshot.current.as_ref().unwrap().id, "track-1");
    assert_eq!(snapshot.queue_index, Some(1));
    assert_eq!(snapshot.queue_len, 3);
    assert!(snapshot.is_playing);
    assert_eq!(snapshot.position, Duration::ZERO);
    assert_eq!(snapshot.duration, Duration::from_secs(10));
    assert_eq!(snapshot.last_error, None);
    assert_eq!(fake.loaded_path(), Some(queue[1].path.clone()));
    assert!(fake.is_playing());
    assert_eq!(fake.load_count(), 1);
    assert_eq!(fake.volume(), 0.8);

    fake.advance(Duration::from_millis(1_500));
    core.tick();
    assert_eq!(core.snapshot().position, Duration::from_millis(1_500));

    core.toggle_pause();
    let paused = core.snapshot();
    assert!(!paused.is_playing);
    assert_eq!(paused.position, Duration::from_millis(1_500));
    assert!(!fake.is_playing());
    let paused_position = paused.position;

    // Advancing a fake that is paused does not move its position.
    fake.advance(Duration::from_secs(2));
    core.tick();
    assert_eq!(core.snapshot().position, paused_position);

    core.toggle_pause();
    core.tick();
    assert!(core.snapshot().is_playing);
    assert!(fake.is_playing());
    fake.advance(Duration::from_millis(500));
    core.tick();
    assert_eq!(core.snapshot().position, Duration::from_secs(2));
}

#[test]
fn toggle_pause_without_a_track_is_a_noop() {
    let fake = FakeOutput::new();
    let mut core = core_with(&fake, PlayMode::RepeatAll);
    let before = core.snapshot();
    core.toggle_pause();
    assert_eq!(core.snapshot(), before);
    assert_eq!(fake.load_count(), 0);
    assert!(!core.is_loaded());
}

#[test]
fn seek_is_clamped_to_zero_and_duration() {
    let fake = FakeOutput::with_duration(Duration::from_secs(5));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_secs(5));
    core.play_queue(items(2, 5_000), 0);

    core.seek(Duration::from_secs(3));
    assert_eq!(core.snapshot().position, Duration::from_secs(3));
    assert_eq!(fake.position(), Duration::from_secs(3));

    // A paused seek also succeeds and is clamped.
    core.toggle_pause();
    core.seek(Duration::from_secs(10));
    assert_eq!(core.snapshot().position, Duration::from_secs(5));
    assert_eq!(fake.position(), Duration::from_secs(5));
    assert!(!core.snapshot().is_playing);

    // Seeking without a current track is a no-op.
    let mut empty = core_with(&FakeOutput::new(), PlayMode::Sequential);
    empty.seek(Duration::from_secs(1));
    assert_eq!(empty.snapshot().position, Duration::ZERO);
}

#[test]
fn volume_is_clamped_and_mute_preserves_the_stored_volume() {
    let fake = FakeOutput::with_duration(Duration::from_secs(5));
    let mut core = core_with(&fake, PlayMode::RepeatAll);
    core.play_queue(items(2, 5_000), 0);

    core.set_volume(2.5);
    assert_eq!(core.snapshot().volume, 1.0);
    assert_eq!(fake.volume(), 1.0);

    core.set_volume(-3.0);
    assert_eq!(core.snapshot().volume, 0.0);
    assert_eq!(fake.volume(), 0.0);

    core.set_volume(0.35);
    assert_eq!(core.snapshot().volume, 0.35);
    assert_eq!(fake.volume(), 0.35);

    core.set_muted(true);
    assert!(core.snapshot().muted);
    assert_eq!(core.snapshot().volume, 0.35);
    assert_eq!(fake.volume(), 0.0);

    core.set_volume(0.6);
    assert_eq!(fake.volume(), 0.0, "muted output must stay silent");
    assert_eq!(core.snapshot().volume, 0.6);

    core.set_muted(false);
    assert_eq!(fake.volume(), 0.6);

    core.set_volume(f32::NAN);
    assert!(core.snapshot().volume.is_finite());
    assert_eq!(core.snapshot().volume, 0.0);
}

#[test]
fn sequential_mode_stops_at_the_end_of_the_queue() {
    let fake = FakeOutput::with_duration(Duration::from_secs(1));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_secs(1));
    core.play_queue(items(3, 1_000), 0);

    fake.complete();
    core.tick();
    assert_eq!(core.snapshot().queue_index, Some(1));
    assert!(core.snapshot().is_playing);
    assert_eq!(fake.load_count(), 2);

    fake.complete();
    core.tick();
    assert_eq!(core.snapshot().queue_index, Some(2));
    assert!(core.snapshot().is_playing);

    fake.complete();
    core.tick();
    let ended = core.snapshot();
    assert_eq!(ended.queue_index, Some(2));
    assert_eq!(ended.current.as_ref().unwrap().id, "track-2");
    assert!(!ended.is_playing);
    assert_eq!(ended.position, Duration::ZERO);
    assert!(!core.is_loaded());
    assert!(!fake.is_playing());
    assert_eq!(fake.load_count(), 3);

    // Manual next at the end is a no-op in sequential mode.
    core.next();
    assert_eq!(core.snapshot().queue_index, Some(2));
    assert_eq!(fake.load_count(), 3);
    assert!(!core.snapshot().is_playing);
    assert_eq!(core.spectrum(), [0.0; 32]);
}

#[test]
fn repeat_all_wraps_from_the_last_track_to_the_first() {
    let fake = FakeOutput::with_duration(Duration::from_secs(1));
    let mut core = core_with(&fake, PlayMode::RepeatAll);
    fake.set_duration(Duration::from_secs(1));
    core.play_queue(items(3, 1_000), 2);

    fake.complete();
    core.tick();
    let snapshot = core.snapshot();
    assert_eq!(snapshot.queue_index, Some(0));
    assert_eq!(snapshot.current.as_ref().unwrap().id, "track-0");
    assert!(snapshot.is_playing);
    assert_eq!(snapshot.position, Duration::ZERO);
    assert!(fake.is_playing());
    assert_eq!(fake.load_count(), 2);
}

#[test]
fn repeat_one_replays_current_on_natural_end_but_manual_next_moves_on() {
    let fake = FakeOutput::with_duration(Duration::from_secs(1));
    let mut core = core_with(&fake, PlayMode::RepeatOne);
    fake.set_duration(Duration::from_secs(1));
    core.play_queue(items(3, 1_000), 1);
    assert_eq!(fake.load_count(), 1);

    fake.complete();
    core.tick();
    let repeated = core.snapshot();
    assert_eq!(repeated.queue_index, Some(1));
    assert_eq!(repeated.current.as_ref().unwrap().id, "track-1");
    assert!(repeated.is_playing);
    assert_eq!(repeated.position, Duration::ZERO);
    assert!(fake.is_playing());
    assert_eq!(fake.load_count(), 2, "repeat-one must reload the same item");

    // Manual next bypasses repeat-one and advances to the next item.
    core.next();
    let next = core.snapshot();
    assert_eq!(next.queue_index, Some(2));
    assert_eq!(next.current.as_ref().unwrap().id, "track-2");
    assert!(next.is_playing);
    assert_eq!(fake.load_count(), 3);

    // Manual previous in repeat-one also steps by index.
    core.previous();
    assert_eq!(core.snapshot().queue_index, Some(1));
    assert_eq!(fake.load_count(), 4);
}

#[test]
fn manual_next_and_previous_wrap_only_in_repeat_modes() {
    let fake = FakeOutput::with_duration(Duration::from_secs(1));
    let mut core = core_with(&fake, PlayMode::RepeatAll);
    fake.set_duration(Duration::from_secs(1));
    core.play_queue(items(3, 1_000), 0);

    core.previous();
    assert_eq!(core.snapshot().queue_index, Some(2));
    core.next();
    assert_eq!(core.snapshot().queue_index, Some(0));
    assert_eq!(fake.load_count(), 3);

    let fake = FakeOutput::with_duration(Duration::from_secs(1));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_secs(1));
    core.play_queue(items(3, 1_000), 0);
    core.previous();
    assert_eq!(
        core.snapshot().queue_index,
        Some(0),
        "first track stays put"
    );
    assert_eq!(fake.load_count(), 1);
    core.play_queue(items(3, 1_000), 2);
    core.next();
    assert_eq!(core.snapshot().queue_index, Some(2), "last track stays put");
    assert_eq!(fake.load_count(), 2);
}

#[test]
fn shuffle_never_repeats_the_current_track_immediately() {
    let fake = FakeOutput::with_duration(Duration::from_secs(1));
    let mut core = core_with(&fake, PlayMode::Shuffle);
    core.set_seed(7);
    fake.set_duration(Duration::from_secs(1));
    core.play_queue(items(4, 1_000), 0);

    let mut previous = core.snapshot().queue_index.unwrap();
    for step in 0..24 {
        fake.complete();
        core.tick();
        let snapshot = core.snapshot();
        let current = snapshot
            .queue_index
            .expect("a current item after auto-advance");
        assert_ne!(
            current, previous,
            "natural advance repeated the current item at step {step}"
        );
        assert_eq!(
            snapshot.current.as_ref().unwrap().id,
            format!("track-{current}")
        );
        assert!(snapshot.is_playing);
        assert_eq!(snapshot.position, Duration::ZERO);
        previous = current;
    }
    assert!(fake.load_count() > 20);
}

#[test]
fn toggle_pause_after_stop_reloads_and_retries_the_current_track() {
    let fake = FakeOutput::with_duration(Duration::from_secs(2));
    let mut core = core_with(&fake, PlayMode::RepeatAll);
    fake.set_duration(Duration::from_secs(2));
    core.play_queue(items(2, 2_000), 0);
    fake.advance(Duration::from_millis(700));
    core.tick();
    assert_eq!(core.snapshot().position, Duration::from_millis(700));

    core.stop();
    let stopped = core.snapshot();
    assert!(!stopped.is_playing);
    assert_eq!(stopped.position, Duration::ZERO);
    assert_eq!(stopped.queue_index, Some(0));
    assert_eq!(stopped.duration, Duration::from_secs(2));
    assert!(!fake.is_playing());
    assert_eq!(fake.position(), Duration::ZERO);

    core.toggle_pause();
    let resumed = core.snapshot();
    assert!(resumed.is_playing);
    assert_eq!(resumed.position, Duration::ZERO);
    assert!(fake.is_playing());
    assert_eq!(fake.load_count(), 2);
    assert_eq!(fake.play_count(), 2);
}

#[test]
fn stop_clears_position_and_pause_does_not() {
    let fake = FakeOutput::with_duration(Duration::from_secs(2));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_secs(2));
    core.play_queue(items(2, 2_000), 1);
    fake.advance(Duration::from_millis(900));
    core.tick();
    core.toggle_pause();
    core.stop();
    let snapshot = core.snapshot();
    assert!(!snapshot.is_playing);
    assert_eq!(snapshot.position, Duration::ZERO);
    assert_eq!(snapshot.current.as_ref().unwrap().id, "track-1");
}

#[test]
fn failed_load_sets_last_error_and_a_later_command_recovers() {
    let fake = FakeOutput::with_duration(Duration::from_secs(1));
    let mut core = core_with(&fake, PlayMode::RepeatAll);
    fake.set_duration(Duration::from_secs(1));
    fake.fail_next_load("测试用加载失败");

    core.play_queue(items(3, 1_000), 1);
    let failed = core.snapshot();
    assert!(!failed.is_playing);
    assert_eq!(failed.queue_index, Some(1));
    assert_eq!(failed.current.as_ref().unwrap().id, "track-1");
    assert_eq!(failed.position, Duration::ZERO);
    assert!(!core.is_loaded());
    let message = failed.last_error.expect("load error must be recorded");
    assert!(message.contains("测试用加载失败"), "{message}");
    assert!(message.contains("Track 1"), "{message}");
    assert_eq!(fake.load_count(), 0);
    assert!(!fake.is_playing());

    // The next command that starts playback retries and clears the error.
    core.toggle_pause();
    let recovered = core.snapshot();
    assert!(recovered.is_playing);
    assert_eq!(recovered.last_error, None);
    assert_eq!(fake.load_count(), 1);
    assert!(fake.is_playing());
    fake.advance(Duration::from_millis(250));
    core.tick();
    assert_eq!(core.snapshot().position, Duration::from_millis(250));
}

#[test]
fn play_failure_is_reported_and_toggle_retries() {
    let fake = FakeOutput::with_duration(Duration::from_secs(1));
    let mut core = core_with(&fake, PlayMode::RepeatAll);
    fake.set_duration(Duration::from_secs(1));
    fake.fail_next_play("测试用播放失败");

    core.play_queue(items(2, 1_000), 0);
    let failed = core.snapshot();
    assert!(!failed.is_playing);
    assert!(!core.is_loaded());
    assert_eq!(failed.queue_index, Some(0));
    let message = failed.last_error.clone().unwrap();
    assert!(message.contains("测试用播放失败"), "{message}");
    assert_eq!(fake.load_count(), 1);

    core.toggle_pause();
    assert!(core.snapshot().is_playing);
    assert_eq!(core.snapshot().last_error, None);
    assert_eq!(fake.load_count(), 2);
    assert_eq!(fake.play_count(), 1);
}

#[test]
fn pause_and_seek_errors_are_recorded_without_losing_state() {
    let fake = FakeOutput::with_duration(Duration::from_secs(3));
    let mut core = core_with(&fake, PlayMode::RepeatAll);
    fake.set_duration(Duration::from_secs(3));
    core.play_queue(items(1, 3_000), 0);
    fake.advance(Duration::from_millis(400));
    core.tick();

    fake.fail_next_seek("测试用跳转失败");
    core.seek(Duration::from_secs(2));
    let after_failed_seek = core.snapshot();
    assert_eq!(after_failed_seek.position, Duration::from_millis(400));
    assert!(after_failed_seek
        .last_error
        .unwrap()
        .contains("测试用跳转失败"));
    assert!(after_failed_seek.is_playing);

    fake.fail_next_pause("测试用暂停失败");
    core.toggle_pause();
    let after_failed_pause = core.snapshot();
    assert!(after_failed_pause.is_playing, "failed pause keeps playing");
    assert!(after_failed_pause
        .last_error
        .unwrap()
        .contains("测试用暂停失败"));
    assert!(fake.is_playing());

    core.toggle_pause();
    assert!(!core.snapshot().is_playing);
    assert!(core
        .snapshot()
        .last_error
        .unwrap()
        .contains("测试用暂停失败"));

    fake.fail_next_seek("测试用第二次跳转失败");
    core.seek(Duration::from_secs(1));
    assert_eq!(core.snapshot().position, Duration::from_millis(400));
}

#[test]
fn set_mode_changes_the_next_auto_advance_and_set_dsp_is_live() {
    let fake = FakeOutput::with_duration(Duration::from_secs(1));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_secs(1));
    core.play_queue(items(3, 1_000), 2);

    core.set_mode(PlayMode::RepeatAll);
    assert_eq!(core.snapshot().mode, PlayMode::RepeatAll);
    fake.complete();
    core.tick();
    assert_eq!(core.snapshot().queue_index, Some(0));
    assert_eq!(fake.load_count(), 2);

    let loads_before = fake.load_count();
    let mut dsp = core.snapshot().dsp;
    dsp.eq_enabled = true;
    dsp.eq_preset = "custom".into();
    dsp.eq_gains_db = [20.0, -20.0, 3.5, -3.5, 0.0, 0.0, 1.0, -1.0, 2.0, -2.0];
    dsp.loudness_enabled = true;
    core.set_dsp(dsp.clone());

    let snapshot = core.snapshot();
    assert_eq!(snapshot.dsp, dsp.sanitized());
    assert_eq!(snapshot.dsp.eq_gains_db[0], 12.0);
    assert_eq!(snapshot.dsp.eq_gains_db[1], -12.0);
    assert_eq!(fake.dsp(), dsp.sanitized());
    assert_eq!(
        fake.load_count(),
        loads_before,
        "set_dsp must not reload the track"
    );
    assert!(snapshot.is_playing);
}

#[test]
fn spectrum_is_visible_only_while_playing() {
    let fake = FakeOutput::with_duration(Duration::from_secs(5));
    let mut core = core_with(&fake, PlayMode::RepeatAll);
    fake.set_spectrum([1.0; 32]);
    assert_eq!(core.spectrum(), [0.0; 32], "no track loaded => silence");

    core.play_queue(items(1, 5_000), 0);
    assert_eq!(core.spectrum(), [1.0; 32]);

    fake.set_spectrum([0.5; 32]);
    core.toggle_pause();
    assert_eq!(core.spectrum(), [0.0; 32], "paused => zero spectrum");
    core.toggle_pause();
    assert_eq!(core.spectrum(), [0.5; 32]);

    core.stop();
    assert_eq!(core.spectrum(), [0.0; 32], "stopped => zero spectrum");
}

#[test]
fn empty_and_invalid_queue_replacements_stop_cleanly() {
    let fake = FakeOutput::with_duration(Duration::from_secs(5));
    let mut core = core_with(&fake, PlayMode::RepeatAll);
    fake.set_spectrum([0.9; 32]);
    core.play_queue(items(2, 5_000), 1);
    assert!(core.snapshot().is_playing);

    core.play_queue(Vec::new(), 0);
    let empty = core.snapshot();
    assert_eq!(empty.current, None);
    assert_eq!(empty.queue_index, None);
    assert_eq!(empty.queue_len, 0);
    assert!(!empty.is_playing);
    assert_eq!(empty.position, Duration::ZERO);
    assert_eq!(empty.duration, Duration::ZERO);
    assert_eq!(empty.last_error, None);
    assert_eq!(core.spectrum(), [0.0; 32]);

    // No command may panic when the queue has no current item.
    core.toggle_pause();
    core.next();
    core.previous();
    core.seek(Duration::from_secs(1));
    core.tick();
    assert!(!core.snapshot().is_playing);

    core.play_queue(items(2, 5_000), 5);
    let invalid = core.snapshot();
    assert_eq!(invalid.current, None);
    assert_eq!(invalid.queue_index, None);
    assert_eq!(invalid.queue_len, 2);
    assert!(!invalid.is_playing);
    core.toggle_pause();
    assert!(!core.snapshot().is_playing);
}

#[test]
fn duration_prefers_the_decoded_value_and_falls_back_to_item_metadata() {
    let fake = FakeOutput::new();
    fake.set_duration(Duration::ZERO);
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::ZERO);
    core.play_queue(items(1, 2_500), 0);
    assert_eq!(core.snapshot().duration, Duration::from_millis(2_500));

    let fake = FakeOutput::with_duration(Duration::from_millis(7_000));
    let mut core = core_with(&fake, PlayMode::Sequential);
    fake.set_duration(Duration::from_millis(7_000));
    core.play_queue(items(1, 2_500), 0);
    assert_eq!(core.snapshot().duration, Duration::from_millis(7_000));
}
