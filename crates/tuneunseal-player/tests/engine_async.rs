//! Worker-thread integration tests that do not require an audio device.

use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};
use tuneunseal_core::model::{DspSettings, PlayMode, QueueItem};
use tuneunseal_player::engine::Engine;

fn wait_until<F>(mut predicate: F, timeout: Duration) -> bool
where
    F: FnMut() -> bool,
{
    let started = Instant::now();
    loop {
        if predicate() {
            return true;
        }
        if started.elapsed() >= timeout {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn missing_item(index: usize) -> QueueItem {
    QueueItem {
        id: format!("missing-{index}"),
        title: format!("Missing {index}"),
        artist: "Nobody".into(),
        album: "No Album".into(),
        path: PathBuf::from(format!(
            "C:/tuneunseal/definitely-not-present/fixture-{index}.mp3"
        )),
        duration_ms: 1_000,
        source_label: None,
    }
}

#[test]
fn engine_spawns_publishes_snapshot_and_shuts_down() {
    let engine = Engine::spawn(0.75, false, PlayMode::RepeatAll, DspSettings::default());
    let initial = engine.snapshot();
    assert_eq!(initial.current, None);
    assert_eq!(initial.queue_len, 0);
    assert!(!initial.is_playing);
    assert_eq!(initial.volume, 0.75);
    assert_eq!(initial.mode, PlayMode::RepeatAll);
    assert_eq!(engine.spectrum(), [0.0; 32]);

    // Give the worker time to publish its initial snapshot (no device is opened).
    assert!(wait_until(
        || engine.snapshot().volume == 0.75 && engine.snapshot().last_error.is_none(),
        Duration::from_secs(2)
    ));
    engine.shutdown();
    let after = engine.snapshot();
    assert!(!after.is_playing);
    assert_eq!(engine.spectrum(), [0.0; 32]);
    // Shutdown is idempotent; the second call must not hang or panic.
    engine.shutdown();
}

#[test]
fn missing_track_is_reported_and_worker_keeps_serving_commands() {
    let engine = Engine::spawn(0.8, false, PlayMode::Sequential, DspSettings::default());
    let item = missing_item(0);
    engine.play_queue(vec![item], 0);

    assert!(
        wait_until(
            || engine.snapshot().last_error.is_some(),
            Duration::from_secs(5)
        ),
        "worker did not publish a load error"
    );
    let failed = engine.snapshot();
    assert!(!failed.is_playing);
    assert_eq!(failed.queue_index, Some(0));
    assert_eq!(failed.queue_len, 1);
    assert_eq!(failed.current.map(|item| item.id), Some("missing-0".into()));
    assert_eq!(failed.position, Duration::ZERO);
    let message = failed.last_error.expect("readable error");
    assert!(
        message.contains("不存在") || message.contains("播放"),
        "unexpected error text: {message}"
    );
    assert_eq!(engine.spectrum(), [0.0; 32]);

    // Later commands still work; the engine did not exit after the failure.
    engine.set_volume(0.25);
    engine.set_muted(true);
    engine.set_mode(PlayMode::RepeatAll);
    engine.set_dsp(DspSettings {
        eq_enabled: true,
        eq_preset: "custom".into(),
        eq_gains_db: [20.0, -20.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        loudness_enabled: true,
    });
    assert!(wait_until(
        || {
            let snapshot = engine.snapshot();
            snapshot.volume == 0.25
                && snapshot.muted
                && snapshot.mode == PlayMode::RepeatAll
                && snapshot.dsp.eq_gains_db[0] == 12.0
                && snapshot.dsp.eq_gains_db[1] == -12.0
                && snapshot.dsp.loudness_enabled
        },
        Duration::from_secs(2)
    ));

    // A second missing path is handled again rather than killing the worker.
    engine.set_muted(false);
    engine.play_queue(vec![missing_item(1)], 0);
    assert!(wait_until(
        || {
            let snapshot = engine.snapshot();
            snapshot
                .current
                .as_ref()
                .map(|item| item.id == "missing-1")
                .unwrap_or(false)
                && snapshot
                    .last_error
                    .as_deref()
                    .map(|message| message.contains("Missing 1"))
                    .unwrap_or(false)
        },
        Duration::from_secs(5)
    ));
    engine.shutdown();
}
