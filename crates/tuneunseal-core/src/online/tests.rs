use super::*;
use crate::model::Settings;
use crate::plugins::{PluginManager, CAPABILITY_ONLINE_SEARCH};
use crate::test_support::{resp, MockServer};
use lofty::file::TaggedFileExt;
use serde_json::json;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tempfile::TempDir;

fn manifest_json(id: &str, name: &str, capabilities: &[&str]) -> String {
    json!({
        "schema": crate::plugins::PLUGIN_SCHEMA,
        "id": id,
        "name": name,
        "version": "1.2.3",
        "api_version": crate::plugins::PLUGIN_API_VERSION,
        "min_app_version": "0.6.0",
        "capabilities": capabilities,
    })
    .to_string()
}

fn ok_envelope(data: serde_json::Value) -> String {
    json!({ "ok": true, "data": data }).to_string()
}

fn error_envelope(code: &str, message: &str) -> String {
    json!({ "ok": false, "error": { "code": code, "message": message } }).to_string()
}

#[derive(Clone)]
enum ResolveMode {
    Ok,
    Hang,
    RequireNeedle(String),
}

fn guest_wasm(search_envelope: &str, resolve_envelope: &str, resolve_mode: ResolveMode) -> Vec<u8> {
    let search_quoted = serde_json::to_string(search_envelope).unwrap();
    let resolve_quoted = serde_json::to_string(resolve_envelope).unwrap();
    let error_quoted = serde_json::to_string(&error_envelope("missing_data", "缺少插件数据")).unwrap();
    let search_len = search_envelope.len();
    let resolve_len = resolve_envelope.len();
    let error_len = error_envelope("missing_data", "缺少插件数据").len();

    let (needle_data, needle_check) = match &resolve_mode {
        ResolveMode::RequireNeedle(needle) => {
            let quoted = serde_json::to_string(needle).unwrap();
            let check = format!(
                r#"(if (i32.eqz (call $contains (local.get $pptr) (local.get $plen) (i32.const 50000) (i32.const {})))
                     (then
                       (i32.store (i32.const 29996) (i32.const {error_len}))
                       (return (i32.const 29996))))"#,
                needle.len()
            );
            (format!("(data (i32.const 50000) {quoted})"), check)
        }
        _ => (String::new(), String::new()),
    };
    let resolve_body = match resolve_mode {
        ResolveMode::Hang => "(loop $hang (br $hang))".to_string(),
        _ => needle_check,
    };

    let src = format!(
        r#"(module
  (memory (export "memory") 8)
  (global $heap (mut i32) (i32.const 65536))
  (data (i32.const 1028) {search_quoted})
  (data (i32.const 20100) {resolve_quoted})
  (data (i32.const 30000) {error_quoted})
  {needle_data}
  (func $contains (param $hay i32) (param $hay_len i32) (param $needle i32) (param $needle_len i32) (result i32)
    (local $i i32)
    (local $j i32)
    (if (i32.lt_s (local.get $hay_len) (local.get $needle_len))
      (then (return (i32.const 0))))
    (loop $outer
      (if (i32.gt_s (local.get $i) (i32.sub (local.get $hay_len) (local.get $needle_len)))
        (then (return (i32.const 0))))
      (local.set $j (i32.const 0))
      (block $mismatch
        (loop $inner
          (if (i32.ge_s (local.get $j) (local.get $needle_len))
            (then (return (i32.const 1))))
          (if (i32.ne
                (i32.load8_u (i32.add (local.get $hay) (i32.add (local.get $i) (local.get $j))))
                (i32.load8_u (i32.add (local.get $needle) (local.get $j))))
            (then (br $mismatch)))
          (local.set $j (i32.add (local.get $j) (i32.const 1)))
          (br $inner)))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br $outer))
    (i32.const 0))
  (func (export "alloc") (param $size i32) (result i32)
    (local $ptr i32)
    (local.set $ptr (global.get $heap))
    (global.set $heap (i32.add (global.get $heap) (local.get $size)))
    (local.get $ptr))
  (func (export "free") (param i32 i32))
  (func (export "tuneunseal_call") (param $mptr i32) (param $mlen i32) (param $pptr i32) (param $plen i32) (result i32)
    (local $first i32)
    (local.set $first (i32.load8_u (local.get $mptr)))
    (if (i32.eq (local.get $first) (i32.const 115))
      (then
        (i32.store (i32.const 1024) (i32.const {search_len}))
        (return (i32.const 1024))))
    (if (i32.eq (local.get $first) (i32.const 114))
      (then
        {resolve_body}
        (i32.store (i32.const 20096) (i32.const {resolve_len}))
        (return (i32.const 20096))))
    (i32.store (i32.const 1024) (i32.const {search_len}))
    (i32.const 1024))
)"#
    );
    // Search error / hang behavior: swap the script branch by encoding it in
    // a dedicated payload slot selected below.
    wat::parse_str(src).expect("valid guest wat")
}

fn install_plugin_raw(
    data_dir: &Path,
    id: &str,
    name: &str,
    capabilities: &[&str],
    wasm: &[u8],
) {
    let dir = data_dir.join("plugins").join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("plugin.json"), manifest_json(id, name, capabilities)).unwrap();
    fs::write(dir.join("plugin.wasm"), wasm).unwrap();
}

fn install_plugin_with_behavior(
    data_dir: &Path,
    id: &str,
    name: &str,
    search_envelope: &str,
    resolve_envelope: &str,
    resolve_mode: ResolveMode,
) {
    let wasm = guest_wasm(search_envelope, resolve_envelope, resolve_mode);
    install_plugin_raw(data_dir, id, name, &[CAPABILITY_ONLINE_SEARCH], &wasm);
}

fn simple_track(id: &str, title: &str) -> serde_json::Value {
    json!({
        "id": id,
        "title": title,
        "artist": "示例歌手",
        "album": "示例专辑",
        "duration_ms": 240_000,
        "format": "mp3",
        "size_bytes": 4_000_000,
    })
}

fn test_config(data_dir: &Path) -> OnlineConfig {
    let mut config = OnlineConfig::with_data_dir(data_dir);
    config.timeouts.search = Duration::from_secs(2);
    config.timeouts.probe = Duration::from_millis(800);
    config.timeouts.probe_budget = Duration::from_secs(2);
    config.timeouts.resolve = Duration::from_secs(2);
    // Local MockServer endpoints use loopback addresses.
    config.allow_private_network = true;
    config
}

fn plugin_source(id: &str, name: &str) -> OnlinePluginSource {
    OnlinePluginSource {
        id: id.to_string(),
        name: name.to_string(),
        version: "1.2.3".to_string(),
    }
}

#[test]
fn online_sources_only_lists_enabled_valid_online_search_plugins_in_deterministic_order() {
    let dir = TempDir::new().unwrap();
    let data_dir = dir.path();
    let minimal = wat::parse_str(r#"(module (memory (export "memory") 1))"#).unwrap();
    install_plugin_raw(data_dir, "alpha", "自定义插件", &[CAPABILITY_ONLINE_SEARCH], &minimal);
    install_plugin_raw(data_dir, "beta", "示例插件甲", &[CAPABILITY_ONLINE_SEARCH], &minimal);
    install_plugin_raw(data_dir, "delta", "示例插件丁", &[CAPABILITY_ONLINE_SEARCH], &minimal);
    install_plugin_raw(data_dir, "gamma", "示例插件丙", &[CAPABILITY_ONLINE_SEARCH], &minimal);
    install_plugin_raw(data_dir, "tool", "无能力插件", &[], &minimal);
    // Broken manifest directory is ignored by the source registry.
    fs::create_dir_all(data_dir.join("plugins").join("broken")).unwrap();
    fs::write(data_dir.join("plugins").join("broken").join("plugin.json"), "{oops").unwrap();

    let mut settings = Settings::default();
    settings.set_plugin_enabled("gamma", false);
    let sources = online_sources(data_dir, &settings);
    assert_eq!(
        sources,
        vec![
            plugin_source("alpha", "自定义插件"),
            plugin_source("beta", "示例插件甲"),
            plugin_source("delta", "示例插件丁"),
        ]
    );

    // Disabling a plugin removes it from the available list.
    settings.set_plugin_enabled("alpha", false);
    let ids: Vec<String> = online_sources(data_dir, &settings)
        .into_iter()
        .map(|source| source.id)
        .collect();
    assert_eq!(ids, vec!["beta".to_string(), "delta".to_string()]);

    // Uninstall removes it too.
    let manager = PluginManager::new(data_dir);
    manager.uninstall("delta").unwrap();
    let ids: Vec<String> = online_sources(data_dir, &settings)
        .into_iter()
        .map(|source| source.id)
        .collect();
    assert_eq!(ids, vec!["beta".to_string()]);
}

#[test]
fn online_track_plugin_data_is_optional_when_deserializing_legacy_json() {
    let legacy = json!({
        "source_id": "alpha",
        "id": "1",
        "title": "旧数据",
        "artist": "",
        "album": "",
        "duration_ms": 0,
        "format": "mp3",
        "size_bytes": 0,
        "cover_url": null,
        "stream_url": null,
        "playable": false,
        "hidden_reason": "NoLink"
    });
    let track: OnlineTrack = serde_json::from_value(legacy).unwrap();
    assert!(track.plugin_data.is_none());
    let roundtrip: OnlineTrack = serde_json::from_value(json!({
        "source_id": "alpha",
        "id": "1",
        "title": "新数据",
        "artist": "",
        "album": "",
        "duration_ms": 0,
        "format": "mp3",
        "size_bytes": 0,
        "cover_url": null,
        "stream_url": null,
        "playable": true,
        "hidden_reason": null,
        "plugin_data": {"token": "abc"}
    }))
    .unwrap();
    assert_eq!(roundtrip.plugin_data, Some(json!({"token": "abc"})));
}

#[test]
fn trial_clip_filter_and_format_helpers_are_source_independent() {
    assert!(is_trial_clip(240_000, 500_000, "mp3"));
    assert!(!is_trial_clip(240_000, 4_000_000, "mp3"));
    assert!(is_trial_clip(240_000, 2_000_000, "flac"));
    assert!(!is_trial_clip(20_000, 1_000, "mp3"));
    assert!(!is_trial_clip(240_000, 0, "mp3"));

    assert_eq!(clamp_online_limit(0), 5);
    assert_eq!(clamp_online_limit(20), 20);
    assert_eq!(clamp_online_limit(999), 50);
    assert_eq!(ext_from_url("https://cdn.example/a.FLAC?x=1"), Some("flac"));
    assert_eq!(ext_from_url("https://cdn.example/a"), None);
    assert_eq!(format_size_text(0), "");
    assert_eq!(format_size_text(2_097_152), "2.00 MB");

    let mut track = OnlineTrack {
        source_id: "alpha".into(),
        id: "1".into(),
        title: "合成曲目".into(),
        artist: "示例歌手".into(),
        album: "示例专辑".into(),
        duration_ms: 240_000,
        format: "mp3".into(),
        size_bytes: 4_000_000,
        cover_url: None,
        stream_url: None,
        playable: true,
        hidden_reason: None,
        plugin_data: None,
    };
    assert!(online_filter_matches(&track, "歌名:合成 歌手:示例"));
    assert!(!online_filter_matches(&track, "专辑:别的"));
    let mut hidden_trial = track.clone();
    hidden_trial.playable = false;
    hidden_trial.hidden_reason = Some(HiddenReason::TrialClip);
    let mut hidden_link = track.clone();
    hidden_link.playable = false;
    hidden_link.hidden_reason = Some(HiddenReason::NoLink);
    assert_eq!(
        online_hidden_counts(&[track.clone(), hidden_trial, hidden_link]),
        (1, 1)
    );
    track.finalize();
    assert!(track.playable);
}

#[test]
fn search_aggregates_two_plugins_and_probes_missing_metadata() {
    let dir = TempDir::new().unwrap();
    let data_dir = dir.path();

    let search_a = ok_envelope(json!({
        "tracks": [
            simple_track("complete", "完整曲目"),
            {
                "id": "needs-probe",
                "title": "待探测曲目",
                "format": "mp3",
                "duration_ms": 200_000,
                "size_bytes": 0,
                "plugin_data": {"token": "plugin-token-xyz"}
            },
            {
                "id": "forced-hidden",
                "title": "明确不可播",
                "format": "mp3",
                "duration_ms": 200_000,
                "size_bytes": 4_000_000,
                "playable": false
            },
            {
                "id": "forced-trial",
                "title": "明确试听",
                "format": "mp3",
                "duration_ms": 200_000,
                "size_bytes": 4_000_000,
                "hidden_reason": "trial_clip"
            }
        ]
    }));
    let resolve_a = ok_envelope(json!({
        "stream_url": "https://cdn.example/needs-probe.flac",
        "format": "flac",
        "size_bytes": 30_000_000,
        "cover_url": "https://cdn.example/cover.jpg"
    }));
    install_plugin_with_behavior(
        data_dir,
        "alpha",
        "示例插件甲",
        &search_a,
        &resolve_a,
        ResolveMode::Ok,
    );

    let search_b = ok_envelope(json!({
        "tracks": [
            {
                "id": "b1",
                "title": "插件二曲目",
                "artist": "歌手二",
                "album": "专辑二",
                "duration_ms": 180_000,
                "format": "mp3",
                "size_bytes": 5_000_000,
                "stream_url": "https://cdn.example/b1.mp3",
                "plugin_data": {"token": "second"}
            }
        ]
    }));
    let resolve_b = ok_envelope(json!({}));
    install_plugin_with_behavior(
        data_dir,
        "beta",
        "示例插件乙",
        &search_b,
        &resolve_b,
        ResolveMode::Ok,
    );

    let config = test_config(data_dir);
    let events: Arc<Mutex<Vec<OnlineSearchEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let events_clone = Arc::clone(&events);
    let options = OnlineSearchOptions {
        sources: vec!["alpha".into(), "beta".into()],
        query: "合成".into(),
        limit: 10,
        config,
    };
    let result = search_online(&options, move |event| {
        events_clone.lock().unwrap().push(event);
    });

    let captured = events.lock().unwrap().clone();
    let source_events: Vec<&OnlineSearchEvent> = captured
        .iter()
        .filter(|event| matches!(event, OnlineSearchEvent::SourceFinished { .. }))
        .collect();
    assert_eq!(source_events.len(), 2);
    assert!(matches!(captured.last(), Some(OnlineSearchEvent::Done(_))));

    assert!(result.errors.is_empty(), "{:?}", result.errors);
    let titles: Vec<&str> = result.tracks.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(
        titles,
        vec![
            "完整曲目",
            "待探测曲目",
            "明确不可播",
            "明确试听",
            "插件二曲目"
        ]
    );
    let complete = &result.tracks[0];
    assert!(complete.playable && complete.source_id == "alpha");
    let probed = &result.tracks[1];
    assert!(probed.playable);
    assert_eq!(probed.format, "flac");
    assert_eq!(probed.size_bytes, 30_000_000);
    assert_eq!(
        probed.stream_url.as_deref(),
        Some("https://cdn.example/needs-probe.flac")
    );
    assert_eq!(
        probed.cover_url.as_deref(),
        Some("https://cdn.example/cover.jpg")
    );
    assert_eq!(probed.plugin_data, Some(json!({"token": "plugin-token-xyz"})));

    let forced_hidden = &result.tracks[2];
    assert!(!forced_hidden.playable);
    assert_eq!(forced_hidden.hidden_reason, Some(HiddenReason::NoLink));
    let forced_trial = &result.tracks[3];
    assert!(!forced_trial.playable);
    assert_eq!(forced_trial.hidden_reason, Some(HiddenReason::TrialClip));

    let second = &result.tracks[4];
    assert!(second.playable);
    assert_eq!(second.source_id, "beta");
    assert_eq!(second.plugin_data, Some(json!({"token": "second"})));

    // SourceFinished for alpha shows provisional rows before stage-B probing.
    let alpha_event = source_events
        .iter()
        .find_map(|event| match event {
            OnlineSearchEvent::SourceFinished {
                source_id,
                rows,
                error,
            } if source_id == "alpha" => Some((rows, error)),
            _ => None,
        })
        .unwrap();
    assert!(alpha_event.1.is_none());
    let provisional = alpha_event
        .0
        .iter()
        .find(|track| track.id == "needs-probe")
        .unwrap();
    assert!(!provisional.playable);
    assert_eq!(provisional.hidden_reason, Some(HiddenReason::NoLink));
}

#[test]
fn search_isolates_plugin_errors_timeouts_and_disabled_sources() {
    let dir = TempDir::new().unwrap();
    let data_dir = dir.path();

    let good_search = ok_envelope(json!({ "tracks": [simple_track("ok1", "正常曲目")] }));
    install_plugin_with_behavior(
        data_dir,
        "good",
        "正常插件",
        &good_search,
        &ok_envelope(json!({})),
        ResolveMode::Ok,
    );
    let bad_search = error_envelope("upstream_down", "上游服务不可用");
    install_plugin_with_behavior(
        data_dir,
        "bad",
        "失败插件",
        &bad_search,
        &ok_envelope(json!({})),
        ResolveMode::Ok,
    );
    // A hanging search guest is built by registering a loop-only payload via
    // the raw guest helper below.
    install_plugin_raw(
        data_dir,
        "hang",
        "超时插件",
        &[CAPABILITY_ONLINE_SEARCH],
        &hanging_guest(),
    );
    let disabled_search = ok_envelope(json!({ "tracks": [simple_track("d1", "停用插件曲目")] }));
    install_plugin_with_behavior(
        data_dir,
        "disabled",
        "停用插件",
        &disabled_search,
        &ok_envelope(json!({})),
        ResolveMode::Ok,
    );

    let mut settings = Settings::default();
    settings.set_plugin_enabled("disabled", false);
    let mut config = test_config(data_dir);
    config.disabled_plugins = settings.disabled_plugins.clone();
    config.timeouts.search = Duration::from_millis(150);

    let started = Instant::now();
    let options = OnlineSearchOptions {
        sources: vec![
            "good".into(),
            "bad".into(),
            "hang".into(),
            "disabled".into(),
            "unknown".into(),
        ],
        query: "合成".into(),
        limit: 10,
        config,
    };
    let result = search_online(&options, |_| {});
    let elapsed = started.elapsed();
    assert!(elapsed < Duration::from_secs(2), "search took {elapsed:?}");
    assert_eq!(result.tracks.len(), 1);
    assert_eq!(result.tracks[0].title, "正常曲目");
    assert_eq!(result.errors.len(), 2, "{:?}", result.errors);
    let bad = result.errors.iter().find(|e| e.source_id == "bad").unwrap();
    assert!(
        bad.message.contains("插件调用失败") && bad.message.contains("上游服务不可用"),
        "{}",
        bad.message
    );
    let hang = result.errors.iter().find(|e| e.source_id == "hang").unwrap();
    assert!(hang.message.contains("超时"), "{}", hang.message);
    assert!(result.errors.iter().all(|e| e.source_id != "disabled"));
    assert!(result.errors.iter().all(|e| e.source_id != "unknown"));
}

fn hanging_guest() -> Vec<u8> {
    // Any call loops forever; the host epoch timeout interrupts it.
    let wat = r#"(module
      (memory (export "memory") 1)
      (func (export "alloc") (param i32) (result i32) (i32.const 1024))
      (func (export "free") (param i32 i32))
      (func (export "tuneunseal_call") (param i32 i32 i32 i32) (result i32)
        (loop $l (br $l))
        (i32.const 1024))
    )"#;
    wat::parse_str(wat).unwrap()
}

#[test]
fn search_probe_budget_bounds_hanging_resolve_calls() {
    let dir = TempDir::new().unwrap();
    let data_dir = dir.path();
    let search = ok_envelope(json!({
        "tracks": [
            { "id": "slow-1", "title": "慢曲目一", "format": "mp3", "duration_ms": 200_000 },
            { "id": "slow-2", "title": "慢曲目二", "format": "mp3", "duration_ms": 200_000 }
        ]
    }));
    install_plugin_with_behavior(
        data_dir,
        "slow",
        "慢插件",
        &search,
        &ok_envelope(json!({})),
        ResolveMode::Hang,
    );
    let mut config = test_config(data_dir);
    config.timeouts.probe = Duration::from_secs(5);
    config.timeouts.probe_budget = Duration::from_millis(150);
    let options = OnlineSearchOptions {
        sources: vec!["slow".into()],
        query: "慢".into(),
        limit: 10,
        config,
    };
    let started = Instant::now();
    let result = search_online(&options, |_| {});
    let elapsed = started.elapsed();
    assert!(elapsed < Duration::from_secs(2), "probe took {elapsed:?}");
    assert_eq!(result.tracks.len(), 2);
    for track in &result.tracks {
        assert!(!track.playable);
        assert_eq!(track.hidden_reason, Some(HiddenReason::NoLink));
    }
}

#[test]
fn resolve_playback_uses_plugin_plugin_data_and_metadata() {
    let dir = TempDir::new().unwrap();
    let data_dir = dir.path();
    let resolve = ok_envelope(json!({
        "stream_url": "https://cdn.example/play.flac",
        "format": "flac",
        "size_bytes": 40_000_000,
        "cover_url": "https://cdn.example/cover-resolved.jpg"
    }));
    install_plugin_with_behavior(
        data_dir,
        "alpha",
        "示例插件甲",
        &ok_envelope(json!({"tracks": []})),
        &resolve,
        ResolveMode::RequireNeedle("plugin-token-xyz".into()),
    );
    let config = test_config(data_dir);
    let mut track = OnlineTrack {
        source_id: "alpha".into(),
        id: "1".into(),
        title: "曲目".into(),
        artist: "歌手".into(),
        album: "专辑".into(),
        duration_ms: 200_000,
        format: "mp3".into(),
        size_bytes: 4_000_000,
        cover_url: None,
        stream_url: None,
        playable: true,
        hidden_reason: None,
        plugin_data: Some(json!({"token": "plugin-token-xyz"})),
    };
    let (url, resolved) = resolve_online_track_stream("alpha", &track, &config).unwrap();
    assert_eq!(url, "https://cdn.example/play.flac");
    assert_eq!(resolved.format, "flac");
    assert_eq!(resolved.size_bytes, 40_000_000);
    assert_eq!(
        resolved.cover_url.as_deref(),
        Some("https://cdn.example/cover-resolved.jpg")
    );

    // Resolve failure falls back to an existing valid stream URL.
    track.plugin_data = None;
    track.stream_url = Some("https://cdn.example/fallback.mp3".into());
    let (url, resolved) = resolve_online_track_stream("alpha", &track, &config).unwrap();
    assert_eq!(url, "https://cdn.example/fallback.mp3");
    assert_eq!(resolved.format, "mp3");

    // Without plugin_data and without a fallback URL the plugin error surfaces.
    track.stream_url = None;
    let err = resolve_online_track_stream("alpha", &track, &config).unwrap_err();
    assert!(err.to_string().contains("缺少插件数据"), "{err}");

    // Invalid resolved size is rejected.
    let bad_size_search = ok_envelope(json!({ "tracks": [] }));
    let bad_size_resolve = ok_envelope(json!({
        "stream_url": "https://cdn.example/too-small.mp3",
        "format": "mp3",
        "size_bytes": 252_992
    }));
    install_plugin_with_behavior(
        data_dir,
        "small",
        "小文件插件",
        &bad_size_search,
        &bad_size_resolve,
        ResolveMode::Ok,
    );
    track.source_id = "small".into();
    let err = resolve_online_track_stream("small", &track, &config).unwrap_err();
    assert!(err.to_string().contains("大小无效"), "{err}");

    // Missing or disabled plugins are rejected with a readable Chinese error.
    track.source_id = "missing".into();
    let err = resolve_online_track_stream("missing", &track, &config).unwrap_err();
    assert!(err.to_string().contains("未安装或已停用"), "{err}");
    let mut disabled_config = config.clone();
    disabled_config.disabled_plugins.push("alpha".into());
    track.source_id = "alpha".into();
    track.stream_url = Some("https://cdn.example/fallback.mp3".into());
    let err = resolve_online_track_stream("alpha", &track, &disabled_config).unwrap_err();
    assert!(err.to_string().contains("未安装或已停用"), "{err}");
}

#[test]
fn acquire_audio_uses_host_download_cache_path_and_validates_size() {
    let server = MockServer::start();
    let body = vec![0x5Au8; MIN_DOWNLOADED_BYTES as usize + 4096];
    server.add("/song.mp3", resp(200, "audio/mpeg", body.clone()));
    let dir = TempDir::new().unwrap();
    let data_dir = dir.path();
    let resolve = ok_envelope(json!({
        "stream_url": server.url("/song.mp3"),
        "format": "mp3",
        "size_bytes": 4_000_000
    }));
    install_plugin_with_behavior(
        data_dir,
        "demo",
        "酷我插件",
        &ok_envelope(json!({"tracks": []})),
        &resolve,
        ResolveMode::Ok,
    );
    let mut config = test_config(data_dir);
    config.timeouts.download = Duration::from_secs(3);
    let track = OnlineTrack {
        source_id: "demo".into(),
        id: "cache-1".into(),
        title: "缓存曲目".into(),
        artist: "歌手".into(),
        album: "专辑".into(),
        duration_ms: 200_000,
        format: "mp3".into(),
        size_bytes: 4_000_000,
        cover_url: None,
        stream_url: None,
        playable: true,
        hidden_reason: None,
        plugin_data: None,
    };
    let cache = TempDir::new().unwrap();
    let cached = acquire_online_audio(&track, cache.path(), &config).unwrap();
    let relative = cached
        .strip_prefix(cache.path())
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    assert!(relative.starts_with("remote/demo/"), "{relative}");
    assert_eq!(fs::read(&cached).unwrap(), body);
    let requests_after_first = server.requests().len();
    // Second call reuses the cache without another HTTP request.
    let again = acquire_online_audio(&track, cache.path(), &config).unwrap();
    assert_eq!(again, cached);
    assert_eq!(server.requests().len(), requests_after_first);

    // Short audio is rejected and removed from the cache.
    server.add("/short.mp3", resp(200, "audio/mpeg", vec![1u8; 1024]));
    let short_resolve = ok_envelope(json!({
        "stream_url": server.url("/short.mp3"),
        "format": "mp3",
        "size_bytes": 4_000_000
    }));
    install_plugin_with_behavior(
        data_dir,
        "short",
        "短视频插件",
        &ok_envelope(json!({"tracks": []})),
        &short_resolve,
        ResolveMode::Ok,
    );
    let mut short_track = track.clone();
    short_track.source_id = "short".into();
    let err = acquire_online_audio(&short_track, cache.path(), &config).unwrap_err();
    let text = err.to_string();
    assert!(text.starts_with("获取音频失败："), "{text}");
    assert_eq!(text.matches("获取音频失败：").count(), 1, "{text}");
    assert!(text.contains("音频过短"), "{text}");
    let short_dir = cache.path().join("remote").join("short");
    assert!(
        !short_dir.exists() || fs::read_dir(&short_dir).unwrap().next().is_none(),
        "short audio must not remain cached"
    );

    // Unknown sources cannot be acquired.
    let mut unknown = track.clone();
    unknown.source_id = "missing".into();
    let err = acquire_online_audio(&unknown, cache.path(), &config).unwrap_err();
    let text = err.to_string();
    assert!(text.starts_with("获取音频失败："), "{text}");
    assert_eq!(text.matches("获取音频失败：").count(), 1, "{text}");
    assert!(text.contains("未安装或已停用"), "{text}");
}

#[test]
fn download_embeds_cover_from_resolve_response() {
    let server = MockServer::start();
    let mp3 = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tuneunseal-player/tests/fixtures/audio/music.mp3"),
    )
    .unwrap();
    server.add("/audio", resp(200, "audio/mpeg", mp3.clone()));
    server.add(
        "/cover.png",
        resp(200, "image/png", crate::cover::TEST_PNG_1X1.to_vec()),
    );
    let dir = TempDir::new().unwrap();
    let data_dir = dir.path();
    let resolve = ok_envelope(json!({
        "stream_url": server.url("/audio"),
        "format": "mp3",
        "size_bytes": 4_000_000,
        "cover_url": server.url("/cover.png")
    }));
    install_plugin_with_behavior(
        data_dir,
        "demo",
        "酷我插件",
        &ok_envelope(json!({"tracks": []})),
        &resolve,
        ResolveMode::Ok,
    );
    let mut config = test_config(data_dir);
    config.timeouts.download = Duration::from_secs(3);
    let track = OnlineTrack {
        source_id: "demo".into(),
        id: "download-cover".into(),
        title: "带封面曲目".into(),
        artist: "示例歌手".into(),
        album: "专辑".into(),
        duration_ms: 240_000,
        format: "mp3".into(),
        size_bytes: 4_000_000,
        cover_url: None,
        stream_url: None,
        playable: true,
        hidden_reason: None,
        plugin_data: None,
    };
    let out_dir = TempDir::new().unwrap();
    let outcome =
        crate::download::download_online_track_with_report(&track, out_dir.path(), &config)
            .unwrap();
    assert_eq!(outcome.cover_warning, None);
    assert_eq!(
        outcome.path.extension().and_then(|e| e.to_str()),
        Some("mp3")
    );
    assert!(fs::read(&outcome.path).unwrap().len() >= mp3.len());
    let tagged = lofty::read_from_path(&outcome.path).unwrap();
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag()).unwrap();
    assert_eq!(tag.pictures().len(), 1);
    assert_eq!(tag.pictures()[0].data(), crate::cover::TEST_PNG_1X1);
}
