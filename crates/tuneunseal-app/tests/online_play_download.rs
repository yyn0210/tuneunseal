//! End-to-end (host-level) integration for the online search chain:
//! plugin `resolve` -> host download into `remote/` cache -> real decoder ->
//! `EngineCore` + `FakeOutput` playback, and host download into a configured
//! download directory -> real decoder. All network and filesystem work uses a
//! local mock HTTP server, temporary directories and a WAT guest plugin.

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tuneunseal_core::download;
use tuneunseal_core::model::{DspSettings, PlayMode, QueueItem};
use tuneunseal_core::online::{self, OnlineConfig, OnlineTrack};
use tuneunseal_core::plugins::{CAPABILITY_ONLINE_SEARCH, PLUGIN_API_VERSION, PLUGIN_SCHEMA};
use tuneunseal_player::decode::open_decoder_checked;
use tuneunseal_player::engine::{EngineCore, FakeOutput};

struct TestServer {
    addr: String,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl TestServer {
    fn start(body: Vec<u8>, content_type: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        listener.set_nonblocking(true).expect("nonblocking listener");
        let addr = listener.local_addr().expect("local addr").to_string();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            while !stop_flag.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let mut request = [0u8; 4096];
                        let _ = stream.read(&mut request);
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(head.as_bytes());
                        let _ = stream.write_all(&body);
                        let _ = stream.flush();
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            addr,
            stop,
            handle: Some(handle),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{}", self.addr, path)
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            // Unblock the nonblocking accept loop promptly.
            let _ = TcpStream::connect(&self.addr);
            let _ = handle.join();
        }
    }
}

fn guest_wasm(search_envelope: &str, resolve_envelope: &str) -> Vec<u8> {
    let search_quoted = serde_json::to_string(search_envelope).unwrap();
    let resolve_quoted = serde_json::to_string(resolve_envelope).unwrap();
    let search_len = search_envelope.len();
    let resolve_len = resolve_envelope.len();
    let src = format!(
        r#"(module
  (memory (export "memory") 4)
  (global $heap (mut i32) (i32.const 65536))
  (data (i32.const 1028) {search_quoted})
  (data (i32.const 20100) {resolve_quoted})
  (func (export "alloc") (param $size i32) (result i32)
    (local $ptr i32)
    (local.set $ptr (global.get $heap))
    (global.set $heap (i32.add (global.get $heap) (local.get $size)))
    (local.get $ptr))
  (func (export "free") (param i32 i32))
  (func (export "tuneunseal_call") (param $mptr i32) (param $mlen i32) (param $pptr i32) (param $plen i32) (result i32)
    (local $first i32)
    (local.set $first (i32.load8_u (local.get $mptr)))
    (if (i32.eq (local.get $first) (i32.const 114))
      (then
        (i32.store (i32.const 20096) (i32.const {resolve_len}))
        (return (i32.const 20096))))
    (i32.store (i32.const 1024) (i32.const {search_len}))
    (i32.const 1024))
)"#
    );
    wat::parse_str(src).expect("valid guest wat")
}

fn install_plugin(data_dir: &std::path::Path, resolve_envelope: &str) {
    let dir = data_dir.join("plugins").join("demo");
    fs::create_dir_all(&dir).unwrap();
    let manifest = serde_json::json!({
        "schema": PLUGIN_SCHEMA,
        "id": "demo",
        "name": "测试音源",
        "version": "2.0.0",
        "api_version": PLUGIN_API_VERSION,
        "min_app_version": "0.6.0",
        "capabilities": [CAPABILITY_ONLINE_SEARCH],
    });
    fs::write(dir.join("plugin.json"), manifest.to_string()).unwrap();
    let search_envelope =
        serde_json::json!({"ok": true, "data": {"tracks": []}}).to_string();
    fs::write(
        dir.join("plugin.wasm"),
        guest_wasm(&search_envelope, resolve_envelope),
    )
    .unwrap();
}

fn fixture_mp3() -> Vec<u8> {
    fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../tuneunseal-player/tests/fixtures/audio/music.mp3"),
    )
    .expect("read mp3 fixture")
}

fn assert_playable_audio(path: &std::path::Path) {
    let mut decoder = open_decoder_checked(path).expect("cached/downloaded audio must decode");
    let mut samples = 0usize;
    let mut non_zero = 0usize;
    for sample in decoder.by_ref().take(8_192) {
        assert!(sample.is_finite(), "decoded sample must be finite");
        samples += 1;
        if sample != 0.0 {
            non_zero += 1;
        }
    }
    assert!(samples >= 2_048, "too few decoded samples: {samples}");
    assert!(non_zero > 0, "decoded samples must not be silent");
}

#[test]
fn online_acquire_plays_via_engine_core_fake_output_and_download_is_playable() {
    let mp3 = fixture_mp3();
    let server = TestServer::start(mp3.clone(), "audio/mpeg");
    let temp = tempfile::tempdir().unwrap();
    let data_dir = temp.path().join("data");
    let cache_dir = temp.path().join("cache");
    let download_dir = temp.path().join("downloads");
    let resolve_envelope = serde_json::json!({
        "ok": true,
        "data": {
            "stream_url": server.url("/song.mp3"),
            "format": "mp3",
            "size_bytes": mp3.len()
        }
    })
    .to_string();
    install_plugin(&data_dir, &resolve_envelope);

    let mut config = OnlineConfig::with_data_dir(&data_dir);
    config.timeouts.connect = Duration::from_secs(2);
    config.timeouts.resolve = Duration::from_secs(2);
    config.timeouts.download = Duration::from_secs(5);
    // The local test server listens on loopback.
    config.allow_private_network = true;

    let track = OnlineTrack {
        source_id: "demo".into(),
        id: "chain-1".into(),
        title: "在线播放链路曲目".into(),
        artist: "示例歌手".into(),
        album: "示例专辑".into(),
        duration_ms: 240_000,
        format: "mp3".into(),
        size_bytes: mp3.len() as u64,
        cover_url: None,
        stream_url: None,
        playable: true,
        hidden_reason: None,
        plugin_data: None,
    };

    // 1. Playback chain: plugin resolve -> host download -> remote/ cache -> decode -> engine.
    let cached = online::acquire_online_audio(&track, &cache_dir, &config)
        .expect("acquire online audio");
    let relative = cached
        .strip_prefix(&cache_dir)
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    assert!(relative.starts_with("remote/demo/"), "{relative}");
    assert_eq!(fs::read(&cached).unwrap(), mp3);
    assert_playable_audio(&cached);

    let fake = FakeOutput::with_duration(Duration::from_secs(10));
    let mut engine = EngineCore::new(
        Box::new(fake.clone()),
        0.8,
        false,
        PlayMode::Sequential,
        DspSettings::default(),
    );
    let item = QueueItem {
        id: format!("online:{}:{}", track.source_id, track.id),
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        path: cached.clone(),
        duration_ms: track.duration_ms,
        source_label: Some("测试音源".into()),
    };
    engine.play_queue(vec![item], 0);
    let snapshot = engine.snapshot();
    assert!(snapshot.is_playing, "engine must enter playing state");
    assert_eq!(snapshot.last_error, None);
    assert_eq!(snapshot.queue_len, 1);
    assert_eq!(fake.loaded_path(), Some(cached.clone()));
    assert!(fake.is_playing());
    assert_eq!(
        snapshot.current.as_ref().unwrap().source_label.as_deref(),
        Some("测试音源")
    );

    // 2. Download chain: plugin resolve -> configured directory -> .part publish -> decode.
    let outcome = download::download_online_track_with_report(&track, &download_dir, &config)
        .expect("download online track");
    assert_eq!(outcome.cover_warning, None);
    assert_eq!(
        outcome.path.file_name().and_then(|name| name.to_str()),
        Some("在线播放链路曲目 - 示例歌手.mp3")
    );
    assert_eq!(outcome.path.parent(), Some(download_dir.as_path()));
    assert_eq!(fs::read(&outcome.path).unwrap(), mp3);
    assert_playable_audio(&outcome.path);
    assert!(cached.exists(), "download must not remove playback cache");
    let leftovers: Vec<_> = fs::read_dir(&download_dir)
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".part"))
        .collect();
    assert!(leftovers.is_empty(), "temp files left behind: {leftovers:?}");

    // 3. Failure paths surface readable Chinese errors with exactly one
    // operation prefix (the UI displays the message as-is).
    let mut missing = track.clone();
    missing.source_id = "missing".into();
    let err = online::acquire_online_audio(&missing, &cache_dir, &config).unwrap_err();
    let text = err.to_string();
    assert!(text.starts_with("获取音频失败："), "{text}");
    assert_eq!(text.matches("获取音频失败：").count(), 1, "{text}");
    assert!(text.contains("未安装或已停用"), "{text}");
    let err = download::download_online_track(&missing, &download_dir, &config).unwrap_err();
    let text = err.to_string();
    assert!(text.starts_with("下载失败："), "{text}");
    assert_eq!(text.matches("下载失败：").count(), 1, "{text}");
    assert!(text.contains("未安装或已停用"), "{text}");
}
