//! Optional end-to-end check against the machine's default audio device.
//!
//! Run with:
//! `cargo test -p tuneunseal-player --test real_device -- --ignored --nocapture`

use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};
use tuneunseal_core::model::{DspSettings, PlayMode, QueueItem};
use tuneunseal_player::engine::Engine;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("audio")
        .join(name)
}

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
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
#[ignore = "requires an audio output device"]
fn plays_a_fixture_on_the_default_device_and_advances() {
    let item = QueueItem {
        id: "real-device-check".into(),
        title: "Real device check".into(),
        artist: "TuneUnseal".into(),
        album: "Tests".into(),
        path: fixture("music.flac"),
        duration_ms: 0,
        source_label: None,
    };
    let engine = Engine::spawn(0.05, false, PlayMode::Sequential, DspSettings::default());
    engine.play_queue(vec![item], 0);

    assert!(
        wait_until(
            || {
                let snapshot = engine.snapshot();
                snapshot.is_playing && snapshot.position > Duration::from_millis(150)
            },
            Duration::from_secs(5),
        ),
        "playback did not start/advance, snapshot={:?}",
        engine.snapshot()
    );

    // The spectrum tap is fed after DSP and before the output device, so a
    // playing fixture should produce at least some non-zero band values.
    assert!(
        wait_until(
            || {
                let levels = engine.spectrum();
                levels.iter().any(|value| *value > 0.0)
            },
            Duration::from_secs(3),
        ),
        "spectrum stayed at zero, snapshot={:?}",
        engine.snapshot()
    );

    let before_pause = engine.snapshot().position;
    engine.toggle_pause();
    assert!(wait_until(
        || {
            let snapshot = engine.snapshot();
            !snapshot.is_playing && snapshot.position >= before_pause
        },
        Duration::from_secs(2)
    ));
    let paused_at = engine.snapshot().position;
    thread::sleep(Duration::from_millis(200));
    assert_eq!(
        engine.snapshot().position,
        paused_at,
        "position moved while paused"
    );
    assert_eq!(engine.spectrum(), [0.0; 32]);

    engine.toggle_pause();
    assert!(wait_until(
        || engine.snapshot().is_playing && engine.snapshot().position > paused_at,
        Duration::from_secs(3)
    ));

    engine.seek(Duration::from_secs(1));
    assert!(wait_until(
        || engine.snapshot().position >= Duration::from_millis(900),
        Duration::from_secs(2)
    ));

    engine.set_dsp(DspSettings {
        eq_enabled: true,
        eq_preset: "custom".into(),
        eq_gains_db: [6.0, 0.0, 0.0, 0.0, 0.0, 6.0, 0.0, 0.0, 6.0, 0.0],
        loudness_enabled: true,
    });
    assert!(wait_until(
        || {
            let snapshot = engine.snapshot();
            snapshot.dsp.loudness_enabled && snapshot.dsp.eq_gains_db[0] == 6.0
        },
        Duration::from_secs(2)
    ));
    thread::sleep(Duration::from_millis(150));
    assert!(
        engine.snapshot().is_playing,
        "live DSP update interrupted playback: {:?}",
        engine.snapshot()
    );

    engine.stop();
    assert!(wait_until(
        || {
            let snapshot = engine.snapshot();
            !snapshot.is_playing && snapshot.position == Duration::ZERO
        },
        Duration::from_secs(2)
    ));
    engine.shutdown();
}

#[test]
#[ignore = "requires an audio output device"]
fn real_output_auto_advances_and_stops_at_the_end_of_a_sequential_queue() {
    let make_item = |id: &str, file: &str| QueueItem {
        id: id.into(),
        title: id.into(),
        artist: "TuneUnseal".into(),
        album: "Tests".into(),
        path: fixture(file),
        duration_ms: 0,
        source_label: None,
    };
    let queue = vec![
        make_item("short-1", "beep3.ogg"),
        make_item("short-2", "beep.wav"),
    ];
    let engine = Engine::spawn(0.05, false, PlayMode::Sequential, DspSettings::default());
    engine.play_queue(queue, 0);

    assert!(
        wait_until(
            || engine.snapshot().queue_index == Some(1) && engine.snapshot().is_playing,
            Duration::from_secs(15),
        ),
        "queue did not auto-advance, snapshot={:?}",
        engine.snapshot()
    );
    assert!(
        wait_until(
            || {
                let snapshot = engine.snapshot();
                snapshot.queue_index == Some(1) && !snapshot.is_playing
            },
            Duration::from_secs(20),
        ),
        "sequential queue did not stop at the end, snapshot={:?}",
        engine.snapshot()
    );
    let ended = engine.snapshot();
    assert_eq!(ended.queue_len, 2);
    assert_eq!(ended.position, Duration::ZERO);
    assert_eq!(engine.spectrum(), [0.0; 32]);
    engine.shutdown();
}
