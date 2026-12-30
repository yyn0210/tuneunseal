use super::http::{execute_http_request, HttpPolicy};
use super::manifest::{
    host_allowed, host_matches, parse_manifest, validate_host_pattern, validate_manifest,
    PluginManifest, PLUGIN_SCHEMA,
};
use super::online_search::{
    build_resolve_params, build_search_params, parse_resolve_params, parse_resolve_response,
    parse_search_params, parse_search_response, PluginTrack,
};
use super::package::{PluginManager, ALLOWED_OPTIONAL_FILES, MAX_PACKAGE_FILES};
use super::runtime::{PluginRuntime, RuntimeLimits};
use crate::model::Settings;
use crate::store::Store;
use crate::test_support::{resp, MockServer};
use serde_json::{json, Value};
use std::io::{Cursor, Write};
use std::path::Path;
use std::time::{Duration, Instant};
use tempfile::TempDir;

const VALID_MANIFEST_WASM: &str = r#"(module (memory (export "memory") 1))"#;

fn manifest_json(id: &str, version: &str) -> String {
    json!({
        "schema": PLUGIN_SCHEMA,
        "id": id,
        "name": "演示插件",
        "version": version,
        "api_version": 2,
        "min_app_version": "0.6.0",
        "description": "用于测试的插件",
        "author": "TuneUnseal",
        "capabilities": ["online-search"],
        "permissions": { "network_hosts": ["example.com", "*.mock.test"] }
    })
    .to_string()
}

fn manifest_for(id: &str) -> PluginManifest {
    parse_manifest(&manifest_json(id, "1.0.0")).unwrap()
}

fn build_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in files {
        writer.start_file(*name, opts).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn package_bytes(manifest: &str, wasm: &[u8]) -> Vec<u8> {
    build_zip(&[("plugin.json", manifest.as_bytes()), ("plugin.wasm", wasm)])
}

fn write_package(dir: &TempDir, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn minimal_wasm() -> Vec<u8> {
    wat::parse_str(VALID_MANIFEST_WASM).unwrap()
}

fn wat_quote(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

/// Build a WAT guest with standard ABI exports. `script` is the body of
/// `tuneunseal_call`; the result JSON is placed at offset 1028 with its length
/// prefix at 1024. `extra_data` may add data segments below offset 16384.
fn guest_wat(result_json: &str, script: &str, extra_data: &str) -> Vec<u8> {
    let quoted = wat_quote(result_json);
    let src = format!(
        r#"(module
  (import "tuneunseal" "log" (func $log (param i32 i32 i32)))
  (import "tuneunseal" "http_request" (func $http (param i32 i32) (result i32)))
  (import "tuneunseal" "config_get" (func $config_get (param i32 i32) (result i32)))
  (import "tuneunseal" "secret_get" (func $secret_get (param i32 i32) (result i32)))
  (import "tuneunseal" "file_request" (func $file (param i32 i32) (result i32)))
  (memory (export "memory") 4)
  (global $heap (mut i32) (i32.const 16384))
  (data (i32.const 1028) {quoted})
  {extra_data}
  (func (export "alloc") (param $size i32) (result i32)
    (local $ptr i32)
    (local.set $ptr (global.get $heap))
    (global.set $heap (i32.add (global.get $heap) (local.get $size)))
    (local.get $ptr))
  (func (export "free") (param i32 i32))
  (func (export "tuneunseal_call") (param $mptr i32) (param $mlen i32) (param $pptr i32) (param $plen i32) (result i32)
    {script})
)"#
    );
    wat::parse_str(src).expect("valid wat")
}

fn return_result_script(result_json: &str) -> String {
    format!(
        "(i32.store (i32.const 1024) (i32.const {})) (i32.const 1024)",
        result_json.as_bytes().len()
    )
}

fn simple_runtime(result_json: &str) -> PluginRuntime {
    let wasm = guest_wat(result_json, &return_result_script(result_json), "");
    PluginRuntime::new(manifest_for("demo"), &wasm).unwrap()
}

// ---------------------------------------------------------------------------
// Manifest & settings

#[test]
fn manifest_accepts_valid_and_defaults() {
    let raw = manifest_json("demo_plugin-1", "1.2.3-beta.1+build");
    let manifest = parse_manifest(&raw).unwrap();
    assert_eq!(manifest.id, "demo_plugin-1");
    assert_eq!(manifest.entry, "plugin.wasm");
    assert_eq!(manifest.capabilities, vec!["online-search".to_string()]);
    assert_eq!(
        manifest.permissions.network_hosts,
        vec!["example.com".to_string(), "*.mock.test".to_string()]
    );

    // Minimal required fields; entry defaults to plugin.wasm.
    let minimal = json!({
        "schema": PLUGIN_SCHEMA,
        "id": "mini",
        "name": "Mini",
        "version": "0.1.0",
        "api_version": 2,
        "min_app_version": "0.6.0"
    });
    let manifest = validate_manifest(serde_json::from_value(minimal).unwrap()).unwrap();
    assert_eq!(manifest.entry, "plugin.wasm");
    assert!(manifest.capabilities.is_empty());
    assert!(manifest.permissions.network_hosts.is_empty());
}

#[test]
fn manifest_rejects_invalid_fields() {
    let base: Value = serde_json::from_str(&manifest_json("demo", "1.0.0")).unwrap();
    let cases: Vec<(&str, Value)> = vec![
        ("schema", json!("tuneunseal.plugin.v1")),
        ("id", json!("A")),
        ("id", json!("-bad")),
        ("id", json!("bad..id")),
        ("id", json!("has space")),
        ("version", json!("1.0")),
        ("version", json!("1.0.0.0")),
        ("api_version", json!(1)),
        ("min_app_version", json!("9.0.0")),
        ("min_app_version", json!("latest")),
        ("capabilities", json!(["telepathy"])),
        ("homepage", json!("ftp://example.com")),
        ("entry", json!("../plugin.wasm")),
        ("entry", json!("plugin.txt")),
        ("permissions", json!({"network_hosts": ["http://example.com"]})),
        ("permissions", json!({"network_hosts": ["*.*.example.com"]})),
        ("permissions", json!({"network_hosts": ["example.com:8080"]})),
        ("name", json!("   ")),
    ];
    for (field, bad) in cases {
        let mut obj = base.clone();
        obj[field] = bad.clone();
        let manifest: PluginManifest = serde_json::from_value(obj).unwrap();
        let err = validate_manifest(manifest).unwrap_err();
        let msg = err.to_string();
        assert!(
            !msg.is_empty() && msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)),
            "expected readable Chinese error for {field}={bad}, got: {msg}"
        );
    }
    assert!(parse_manifest("{not json").unwrap_err().to_string().contains("JSON"));
}

#[test]
fn host_patterns_and_matching() {
    assert_eq!(validate_host_pattern("API.Example.COM").unwrap(), "api.example.com");
    assert_eq!(validate_host_pattern("*.example.com").unwrap(), "*.example.com");
    assert!(validate_host_pattern("").is_err());
    assert!(validate_host_pattern("a*b.example.com").is_err());
    assert!(validate_host_pattern("http://example.com").is_err());
    assert!(validate_host_pattern("*.example.com/path").is_err());

    let allowed = vec![
        validate_host_pattern("example.com").unwrap(),
        validate_host_pattern("*.mock.test").unwrap(),
    ];
    assert!(host_matches("example.com", "example.com"));
    assert!(!host_matches("api.example.com", "example.com"));
    assert!(host_matches("api.mock.test", "*.mock.test"));
    assert!(host_matches("a.b.mock.test", "*.mock.test"));
    assert!(!host_matches("mock.test", "*.mock.test"));
    assert!(!host_matches("evil-mock.test", "*.mock.test"));
    assert!(!host_matches("mock.test.evil.com", "*.mock.test"));
    assert!(host_allowed("EXAMPLE.com", &allowed));
    assert!(!host_allowed("other.com", &allowed));
}

#[test]
fn settings_disabled_plugins_persist_and_legacy_defaults() {
    let dir = TempDir::new().unwrap();
    let store = Store::new(dir.path(), dir.path().join("cache"));
    store.ensure_dirs().unwrap();
    // Old settings.json without `disabled_plugins`.
    let legacy = json!({ "theme": "dark", "volume": 0.5 });
    std::fs::write(dir.path().join("settings.json"), legacy.to_string()).unwrap();
    let mut settings = store.load_settings();
    assert!(settings.disabled_plugins.is_empty());
    assert!(settings.is_plugin_enabled("demo"));
    assert_eq!(settings.volume, 0.5);

    settings.set_plugin_enabled("demo", false);
    settings.set_plugin_enabled("other", false);
    settings.set_plugin_enabled("other", true);
    settings.disabled_plugins.push("invalid id!".into());
    settings.disabled_plugins.push("demo".into());
    settings.sanitize();
    assert_eq!(settings.disabled_plugins, vec!["demo".to_string()]);
    assert!(!settings.is_plugin_enabled("demo"));
    store.save_settings(&settings).unwrap();

    let reloaded = Store::new(dir.path(), dir.path().join("cache")).load_settings();
    assert_eq!(reloaded.disabled_plugins, vec!["demo".to_string()]);
    assert!(!reloaded.is_plugin_enabled("demo"));
}

// ---------------------------------------------------------------------------
// Package management

#[test]
fn package_install_scan_uninstall_and_errors() {
    let dir = TempDir::new().unwrap();
    let manager = PluginManager::new(dir.path());
    let settings = Settings::default();
    assert!(manager.scan(&settings).is_empty());

    let pkg = package_bytes(&manifest_json("demo.plugin", "1.0.0"), &minimal_wasm());
    let path = write_package(&dir, "demo.tupkg", &pkg);
    let manifest = manager.install_from_path(&path, false).unwrap();
    assert_eq!(manifest.id, "demo.plugin");
    let installed = manager.plugin_dir("demo.plugin");
    assert!(installed.join("plugin.json").is_file());
    assert!(installed.join("plugin.wasm").is_file());
    // No leftover hidden temp dirs.
    let visible: Vec<_> = std::fs::read_dir(manager.plugins_dir())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(visible, vec!["demo.plugin".to_string()]);

    let scanned = manager.scan(&settings);
    assert_eq!(scanned.len(), 1);
    assert!(scanned[0].is_valid());
    assert!(scanned[0].enabled);
    assert_eq!(scanned[0].manifest.as_ref().unwrap().version, "1.0.0");

    let mut settings = Settings::default();
    settings.set_plugin_enabled("demo.plugin", false);
    let scanned = manager.scan(&settings);
    assert!(!scanned[0].enabled);

    // Invalid installed directory + broken manifest are reported, not skipped.
    std::fs::create_dir_all(manager.plugin_dir("broken")).unwrap();
    std::fs::write(manager.plugin_dir("broken").join("plugin.json"), "{oops").unwrap();
    std::fs::create_dir_all(manager.plugin_dir("empty-dir")).unwrap();
    let scanned = manager.scan(&settings);
    assert_eq!(scanned.len(), 3);
    let broken = scanned.iter().find(|p| p.id == "broken").unwrap();
    assert!(!broken.is_valid());
    assert!(broken.error.as_deref().unwrap().contains("插件清单"));
    let empty = scanned.iter().find(|p| p.id == "empty-dir").unwrap();
    assert!(!empty.is_valid());
    assert!(empty.error.as_deref().unwrap().contains("plugin.json"));

    manager.uninstall("demo.plugin").unwrap();
    assert!(!installed.exists());
    assert!(manager.uninstall("demo.plugin").is_err());

    // Wrong extension / non-zip container.
    let bad_ext = write_package(&dir, "demo.zip", &pkg);
    let err = manager.install_from_path(&bad_ext, false).unwrap_err();
    assert!(err.to_string().contains(".tupkg"), "{err}");
    let not_zip = write_package(&dir, "notzip.tupkg", b"hello world");
    let err = manager.install_from_path(&not_zip, false).unwrap_err();
    assert!(err.to_string().contains("ZIP"), "{err}");
    // Missing manifest / entry / unexpected root file.
    let no_manifest = build_zip(&[("plugin.wasm", &minimal_wasm())]);
    assert!(manager.install_bytes(&no_manifest, false).unwrap_err().to_string().contains("plugin.json"));
    let no_entry = build_zip(&[("plugin.json", manifest_json("noentry", "1.0.0").as_bytes())]);
    assert!(manager.install_bytes(&no_entry, false).unwrap_err().to_string().contains("入口"));
    let extra = build_zip(&[
        ("plugin.json", manifest_json("extra", "1.0.0").as_bytes()),
        ("plugin.wasm", &minimal_wasm()),
        ("evil.exe", b"x"),
    ]);
    assert!(manager.install_bytes(&extra, false).unwrap_err().to_string().contains("不允许"));
    let bad_wasm = build_zip(&[
        ("plugin.json", manifest_json("badwasm", "1.0.0").as_bytes()),
        ("plugin.wasm", b"not wasm at all"),
    ]);
    assert!(manager.install_bytes(&bad_wasm, false).unwrap_err().to_string().contains("WASM"));
    // Optional files are accepted.
    let extra_manifest = manifest_json("with-extra", "1.0.0");
    let extra_wasm = minimal_wasm();
    let mut files: Vec<(&str, &[u8])> = vec![
        ("plugin.json", extra_manifest.as_bytes()),
        ("plugin.wasm", &extra_wasm),
    ];
    for name in ALLOWED_OPTIONAL_FILES {
        files.push((name, b"optional"));
    }
    let ok = build_zip(&files);
    assert_eq!(manager.install_bytes(&ok, false).unwrap().id, "with-extra");
    assert!(manager.plugin_dir("with-extra").join("README.md").is_file());
}

#[test]
fn package_rejects_traversal_symlink_and_duplicates() {
    let dir = TempDir::new().unwrap();
    let manager = PluginManager::new(dir.path());
    let wasm = minimal_wasm();
    let manifest = manifest_json("trav", "1.0.0");
    for bad in ["../evil.txt", "/abs.txt", "sub/evil.txt", "sub\\evil.txt", "C:evil.txt"] {
        let pkg = build_zip(&[
            ("plugin.json", manifest.as_bytes()),
            ("plugin.wasm", &wasm),
            (bad, b"x"),
        ]);
        let err = manager.install_bytes(&pkg, false).unwrap_err().to_string();
        assert!(
            err.contains("非法路径") || err.contains("不允许"),
            "unexpected error for {bad}: {err}"
        );
        assert!(!manager.plugin_dir("trav").exists());
    }
    // Symlink entry.
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    writer.start_file("plugin.json", opts).unwrap();
    writer.write_all(manifest.as_bytes()).unwrap();
    writer.start_file("plugin.wasm", opts).unwrap();
    writer.write_all(&wasm).unwrap();
    writer
        .add_symlink("link", "/etc/passwd", opts)
        .unwrap();
    let pkg = writer.finish().unwrap().into_inner();
    let err = manager.install_bytes(&pkg, false).unwrap_err().to_string();
    assert!(err.contains("符号链接"), "{err}");

    // Duplicate entries are rejected.
    let mut dup_writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    dup_writer.start_file("plugin.json", opts).unwrap();
    dup_writer.write_all(manifest.as_bytes()).unwrap();
    dup_writer.start_file("plugin.wasm", opts).unwrap();
    dup_writer.write_all(&wasm).unwrap();
    dup_writer.start_file("Plugin.json", opts).unwrap();
    dup_writer.write_all(manifest.as_bytes()).unwrap();
    let pkg = dup_writer.finish().unwrap().into_inner();
    let err = manager.install_bytes(&pkg, false).unwrap_err().to_string();
    assert!(err.contains("重复") || err.contains("非法"), "{err}");
    // Nothing left behind.
    assert!(!manager.plugins_dir().exists() || std::fs::read_dir(manager.plugins_dir()).unwrap().count() == 0);
}

#[test]
fn package_rejects_oversized_and_too_many_files() {
    let dir = TempDir::new().unwrap();
    let manager = PluginManager::new(dir.path());
    let manifest = manifest_json("limits", "1.0.0");
    let wasm = minimal_wasm();

    // Too many entries (> MAX_PACKAGE_FILES).
    let mut files: Vec<(String, Vec<u8>)> = vec![
        ("plugin.json".into(), manifest.as_bytes().to_vec()),
        ("plugin.wasm".into(), wasm.clone()),
    ];
    for extra in ALLOWED_OPTIONAL_FILES {
        files.push(((*extra).to_string(), b"x".to_vec()));
    }
    while files.len() <= MAX_PACKAGE_FILES {
        let index = files.len();
        files.push((format!("extra-{index}.wasm"), b"x".to_vec()));
    }
    let refs: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect();
    let pkg = build_zip(&refs);
    let err = manager.install_bytes(&pkg, false).unwrap_err().to_string();
    assert!(err.contains("数量过多") || err.contains("不允许"), "{err}");

    // Single file larger than 64 MB (compressible zeros keep the archive small).
    let mut big = vec![0u8; 64 * 1024 * 1024 + 1];
    big[0] = 1;
    let mut big_manifest: Value = serde_json::from_str(&manifest).unwrap();
    big_manifest["icon"] = json!("big.bin");
    let pkg = build_zip(&[
        ("plugin.json", big_manifest.to_string().as_bytes()),
        ("plugin.wasm", &wasm),
        ("big.bin", &big),
    ]);
    assert!(pkg.len() < 64 * 1024 * 1024);
    let err = manager.install_bytes(&pkg, false).unwrap_err().to_string();
    assert!(err.contains("上限"), "{err}");
    assert!(!manager.plugin_dir("limits").exists());
}

#[test]
fn package_duplicate_id_and_atomic_overwrite_rollback() {
    let dir = TempDir::new().unwrap();
    let manager = PluginManager::new(dir.path());
    let v1 = package_bytes(&manifest_json("dup", "1.0.0"), &minimal_wasm());
    let v2 = package_bytes(&manifest_json("dup", "2.0.0"), &minimal_wasm());

    manager.install_bytes(&v1, false).unwrap();
    let installed_manifest =
        std::fs::read_to_string(manager.plugin_dir("dup").join("plugin.json")).unwrap();
    assert!(installed_manifest.contains("1.0.0"));

    // Duplicate without confirmation fails and keeps old version.
    let err = manager.install_bytes(&v2, false).unwrap_err().to_string();
    assert!(err.contains("已安装") && err.contains("确认"), "{err}");
    let still = std::fs::read_to_string(manager.plugin_dir("dup").join("plugin.json")).unwrap();
    assert!(still.contains("1.0.0"));

    // A failing replacement (invalid wasm) must not touch the existing install.
    let broken = build_zip(&[
        ("plugin.json", manifest_json("dup", "3.0.0").as_bytes()),
        ("plugin.wasm", b"broken"),
    ]);
    assert!(manager.install_bytes(&broken, true).is_err());
    let still = std::fs::read_to_string(manager.plugin_dir("dup").join("plugin.json")).unwrap();
    assert!(still.contains("1.0.0"));
    let entries: Vec<_> = std::fs::read_dir(manager.plugins_dir())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(entries, vec!["dup".to_string()]);

    // Explicit overwrite succeeds atomically.
    manager.install_bytes(&v2, true).unwrap();
    let updated = std::fs::read_to_string(manager.plugin_dir("dup").join("plugin.json")).unwrap();
    assert!(updated.contains("2.0.0"));
    let entries: Vec<_> = std::fs::read_dir(manager.plugins_dir())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(entries, vec!["dup".to_string()]);
    // Duplicate valid directory (manual copy) is reported on scan.
    let copy = manager.plugins_dir().join("dup-copy");
    std::fs::create_dir_all(&copy).unwrap();
    let manifest_copy = manifest_json("dup", "2.0.0");
    std::fs::write(copy.join("plugin.json"), manifest_copy).unwrap();
    std::fs::write(copy.join("plugin.wasm"), minimal_wasm()).unwrap();
    let scanned = manager.scan(&Settings::default());
    // The copy dir name mismatches id and is flagged as invalid.
    assert_eq!(scanned.len(), 2);
    let bad = scanned.iter().find(|p| p.id == "dup-copy").unwrap();
    assert!(!bad.is_valid());
    assert!(bad.error.as_deref().unwrap().contains("目录名"));
}

// ---------------------------------------------------------------------------
// WASM runtime

#[test]
fn runtime_success_error_envelopes_and_logs() {
    let ok_json = json!({"ok": true, "data": {"answer": 42}}).to_string();
    let runtime = simple_runtime(&ok_json);
    let res = runtime.call("search", &json!({"query": "周杰伦"})).unwrap();
    assert!(res.ok);
    assert_eq!(res.data, Some(json!({"answer": 42})));
    assert!(res.error.is_none());

    let err_json = json!({"ok": false, "error": {"code": "not_found", "message": "没有结果"}}).to_string();
    let runtime = simple_runtime(&err_json);
    let res = runtime.call("search", &json!(null)).unwrap();
    assert!(!res.ok);
    assert_eq!(res.error.as_ref().unwrap().code, "not_found");
    assert_eq!(res.error.as_ref().unwrap().message, "没有结果");

    // Malformed envelopes become readable errors.
    let malformed = vec![
        "not json".to_string(),
        "[]".to_string(),
        json!({"ok": true}).to_string(),
        json!({"ok": false, "error": {}}).to_string(),
        json!({"ok": "yes"}).to_string(),
    ];
    for bad in &malformed {
        let runtime = simple_runtime(bad);
        let err = runtime.call("search", &json!(null)).unwrap_err().to_string();
        assert!(!err.is_empty(), "expected error for {bad}");
    }

    // Log import collects lines into the response.
    let ok_json = json!({"ok": true, "data": null}).to_string();
    let msg = "hello 插件";
    let extra = format!(
        "(data (i32.const 2048) {})",
        wat_quote(msg)
    );
    let script = format!(
        "(call $log (i32.const 1) (i32.const 2048) (i32.const {})) {}",
        msg.as_bytes().len(),
        return_result_script(&ok_json)
    );
    let wasm = guest_wat(&ok_json, &script, &extra);
    let runtime = PluginRuntime::new(manifest_for("logger"), &wasm).unwrap();
    let res = runtime.call("ping", &json!(null)).unwrap();
    assert!(res.ok);
    assert_eq!(res.logs, vec!["[info] hello 插件".to_string()]);
}

#[test]
fn runtime_timeout_and_trap_isolated() {
    let ok_json = json!({"ok": true, "data": {"value": 7}}).to_string();
    // Method starting with 'h' loops forever; method starting with 't' traps.
    let script = format!(
        r#"(block $done
          (br_if $done (i32.ne (i32.load8_u (local.get $mptr)) (i32.const 104)))
          (loop $l (br $l)))
        (if (i32.eq (i32.load8_u (local.get $mptr)) (i32.const 116))
          (then unreachable))
        {}"#,
        return_result_script(&ok_json)
    );
    let wasm = guest_wat(&ok_json, &script, "");
    let limits = RuntimeLimits {
        timeout: Duration::from_millis(150),
        ..RuntimeLimits::default()
    };
    let runtime = PluginRuntime::with_limits(manifest_for("isolate"), &wasm, limits).unwrap();

    let started = Instant::now();
    let err = runtime.call("hang", &json!(null)).unwrap_err().to_string();
    assert!(err.contains("超时"), "{err}");
    assert!(started.elapsed() < Duration::from_secs(2));

    let err = runtime.call("trap", &json!(null)).unwrap_err().to_string();
    assert!(err.contains("插件执行出错"), "{err}");

    // Later calls are unaffected by previous timeout/trap.
    let res = runtime.call("ok", &json!(null)).unwrap();
    assert!(res.ok);
    assert_eq!(res.data, Some(json!({"value": 7})));
}

#[test]
fn runtime_memory_and_result_limits() {
    // Result larger than max_result_bytes.
    let big_json = json!({"ok": true, "data": "0123456789012345678901234567890123456789"}).to_string();
    let wasm = guest_wat(&big_json, &return_result_script(&big_json), "");
    let limits = RuntimeLimits {
        max_result_bytes: 16,
        ..RuntimeLimits::default()
    };
    let runtime = PluginRuntime::with_limits(manifest_for("big"), &wasm, limits).unwrap();
    let err = runtime.call("ok", &json!(null)).unwrap_err().to_string();
    assert!(err.contains("大小上限"), "{err}");

    // A module whose minimum memory exceeds the configured limit fails cleanly.
    let wasm = wat_parse(r#"(module (memory (export "memory") 20))"#);
    let limits = RuntimeLimits {
        memory_limit_bytes: 1024 * 1024,
        ..RuntimeLimits::default()
    };
    let runtime = PluginRuntime::with_limits(manifest_for("mem"), &wasm, limits).unwrap();
    let err = runtime.call("ok", &json!(null)).unwrap_err().to_string();
    assert!(err.contains("插件执行出错"), "{err}");

    // Growing beyond the limiter traps (trap_on_grow_failure) and is reported.
    let ok_json = json!({"ok": true, "data": null}).to_string();
    let grow_script = format!(
        "(drop (memory.grow (i32.const 1))) {}",
        return_result_script(&ok_json)
    );
    // Build guest manually with 16 initial pages (1 MB).
    let src = format!(
        r#"(module
  (memory (export "memory") 16)
  (global $heap (mut i32) (i32.const 16384))
  (data (i32.const 1028) {})
  (func (export "alloc") (param $size i32) (result i32)
    (local $ptr i32)
    (local.set $ptr (global.get $heap))
    (global.set $heap (i32.add (global.get $heap) (local.get $size)))
    (local.get $ptr))
  (func (export "free") (param i32 i32))
  (func (export "tuneunseal_call") (param i32 i32 i32 i32) (result i32)
    {}))"#,
        wat_quote(&ok_json),
        grow_script
    );
    let wasm = wat::parse_str(src).unwrap();
    let limits = RuntimeLimits {
        memory_limit_bytes: 1024 * 1024,
        ..RuntimeLimits::default()
    };
    let runtime = PluginRuntime::with_limits(manifest_for("grow"), &wasm, limits).unwrap();
    let err = runtime.call("ok", &json!(null)).unwrap_err().to_string();
    assert!(err.contains("插件执行出错"), "{err}");

    // Null result pointer / missing exports produce readable errors.
    let null_wasm = guest_wat(&ok_json, "(i32.const 0)", "");
    let runtime = PluginRuntime::new(manifest_for("nullptr"), &null_wasm).unwrap();
    assert!(runtime
        .call("ok", &json!(null))
        .unwrap_err()
        .to_string()
        .contains("空指针"));
    let missing = wat_parse(r#"(module (memory (export "memory") 1))"#);
    let runtime = PluginRuntime::new(manifest_for("missing"), &missing).unwrap();
    let err = runtime.call("ok", &json!(null)).unwrap_err().to_string();
    assert!(err.contains("alloc"), "{err}");
}

fn wat_parse(src: &str) -> Vec<u8> {
    wat::parse_str(src).unwrap()
}

// ---------------------------------------------------------------------------
// HTTP host import & direct policy tests

fn http_guest(request_json: &str) -> Vec<u8> {
    let extra = format!("(data (i32.const 4096) {})", wat_quote(request_json));
    let script = format!(
        "(call $http (i32.const 4096) (i32.const {}))",
        request_json.as_bytes().len()
    );
    guest_wat("{}", &script, &extra)
}

#[test]
fn runtime_http_import_whitelist_and_mockserver() {
    // Blocked host: error envelope reaches the plugin and back to the host.
    let blocked = json!({
        "method": "GET",
        "url": "http://blocked.example/secret"
    })
    .to_string();
    let wasm = http_guest(&blocked);
    let runtime = PluginRuntime::new(manifest_for("http-deny"), &wasm).unwrap();
    let res = runtime.call("fetch", &json!(null)).unwrap();
    assert!(!res.ok);
    let err = res.error.unwrap();
    assert_eq!(err.code, "host_not_allowed");
    assert!(err.message.contains("未获授权") && err.message.contains("blocked.example"), "{}", err.message);

    // Direct file:// request is rejected with unsupported_scheme.
    let file_req = json!({"url": "file:///etc/passwd"}).to_string();
    let wasm = http_guest(&file_req);
    let runtime = PluginRuntime::new(manifest_for("http-file"), &wasm).unwrap();
    let res = runtime.call("fetch", &json!(null)).unwrap();
    assert!(!res.ok);
    assert_eq!(res.error.unwrap().code, "unsupported_scheme");

    // Allowed local MockServer request through the guest import.
    let server = MockServer::start();
    server.add("/ping", resp(200, "application/json", r#"{"pong":true}"#));
    let ok_req = json!({
        "method": "GET",
        "url": server.url("/ping"),
        "headers": {"X-Test": "1"}
    })
    .to_string();
    let mut manifest = manifest_for("http-ok");
    manifest.permissions.network_hosts = vec!["127.0.0.1".into()];
    let wasm = http_guest(&ok_req);
    let limits = RuntimeLimits {
        http: HttpPolicy {
            allow_private_network: true,
            ..HttpPolicy::default()
        },
        ..RuntimeLimits::default()
    };
    let runtime = PluginRuntime::with_limits(manifest, &wasm, limits).unwrap();
    let res = runtime.call("fetch", &json!(null)).unwrap();
    assert!(res.ok, "{:?}", res.error);
    let data = res.data.unwrap();
    assert_eq!(data["status"], 200);
    assert_eq!(data["body"], r#"{"pong":true}"#);
    assert!(data["final_url"].as_str().unwrap().ends_with("/ping"));
    assert!(server.requests().iter().any(|r| r.starts_with("GET /ping")));
}

#[test]
fn http_direct_whitelist_scheme_and_invalid_requests() {
    let policy = HttpPolicy {
        timeout: Duration::from_millis(500),
        ..HttpPolicy::default()
    };
    let hosts = vec!["allowed.example".to_string(), "*.mock.test".to_string()];

    let err = execute_http_request(&policy, &hosts, r#"{"url":"http://evil.example/"}"#).unwrap_err();
    assert_eq!(err.code, "host_not_allowed");
    assert!(err.message.contains("未获授权"), "{}", err.message);

    let err = execute_http_request(&policy, &hosts, r#"{"url":"file:///etc/passwd"}"#).unwrap_err();
    assert_eq!(err.code, "unsupported_scheme");
    assert!(err.message.contains("http/https"), "{}", err.message);
    let err = execute_http_request(&policy, &hosts, r#"{"url":"ftp://allowed.example/x"}"#).unwrap_err();
    assert_eq!(err.code, "unsupported_scheme");

    let err = execute_http_request(&policy, &hosts, r#"{"method":"DELETE","url":"https://allowed.example/"}"#)
        .unwrap_err();
    assert_eq!(err.code, "invalid_request");
    let err = execute_http_request(
        &policy,
        &hosts,
        r#"{"method":"GET","url":"https://allowed.example/","body":"x"}"#,
    )
    .unwrap_err();
    assert_eq!(err.code, "invalid_request");
    let err = execute_http_request(
        &policy,
        &hosts,
        r#"{"url":"https://allowed.example/","headers":{"Host":"evil"}}"#,
    )
    .unwrap_err();
    assert_eq!(err.code, "invalid_request");
    let err = execute_http_request(&policy, &hosts, "not json").unwrap_err();
    assert_eq!(err.code, "invalid_request");
    // Empty whitelist denies everything.
    let err = execute_http_request(&policy, &[], r#"{"url":"http://127.0.0.1:1/"}"#).unwrap_err();
    assert_eq!(err.code, "host_not_allowed");
}

#[test]
fn http_direct_mockserver_success_redirect_timeout_limits() {
    let server = MockServer::start();
    server.add("/hello", resp(200, "text/plain", "hello world").with_header("X-Server", "mock"));
    server.add_body_route("/echo", "field=value", resp(200, "application/json", r#"{"echo":1}"#));
    server.add(
        "/redirect",
        resp(302, "text/plain", "").with_header("Location", "/hello"),
    );
    server.add(
        "/redirect-evil",
        resp(302, "text/plain", "").with_header("Location", "http://evil.example/"),
    );
    server.add(
        "/loop",
        resp(302, "text/plain", "").with_header("Location", "/loop"),
    );
    server.add(
        "/slow",
        resp(200, "text/plain", "too late").with_delay(Duration::from_millis(1200)),
    );
    server.add("/large", resp(200, "text/plain", vec![b'a'; 300]));
    server.add(
        "/declared-large",
        resp(200, "text/plain", "small").with_content_length(10 * 1024 * 1024),
    );

    let policy = HttpPolicy {
        connect_timeout: Duration::from_millis(500),
        timeout: Duration::from_millis(500),
        max_response_bytes: 256,
        allow_private_network: true,
        ..HttpPolicy::default()
    };
    let hosts = vec!["127.0.0.1".to_string()];

    // GET success with response headers.
    let data = execute_http_request(
        &policy,
        &hosts,
        &json!({"url": server.url("/hello"), "headers": {"Accept": "text/plain"}}).to_string(),
    )
    .unwrap();
    assert_eq!(data.status, 200);
    assert_eq!(data.body, "hello world");
    assert_eq!(data.headers.get("x-server").map(String::as_str), Some("mock"));
    assert_eq!(data.final_url, server.url("/hello"));

    // POST body is sent.
    let data = execute_http_request(
        &policy,
        &hosts,
        &json!({
            "method": "POST",
            "url": server.url("/echo"),
            "headers": {"Content-Type": "application/x-www-form-urlencoded"},
            "body": "field=value"
        })
        .to_string(),
    )
    .unwrap();
    assert_eq!(data.body, r#"{"echo":1}"#);

    // HEAD has no body.
    let data = execute_http_request(
        &policy,
        &hosts,
        &json!({"method": "HEAD", "url": server.url("/hello")}).to_string(),
    )
    .unwrap();
    assert_eq!(data.status, 200);
    assert_eq!(data.body, "");

    // Redirect is followed after whitelist re-validation.
    let data = execute_http_request(
        &policy,
        &hosts,
        &json!({"url": server.url("/redirect")}).to_string(),
    )
    .unwrap();
    assert_eq!(data.body, "hello world");
    assert_eq!(data.final_url, server.url("/hello"));

    // Redirect to a non-whitelisted host is blocked.
    let err = execute_http_request(
        &policy,
        &hosts,
        &json!({"url": server.url("/redirect-evil")}).to_string(),
    )
    .unwrap_err();
    assert_eq!(err.code, "host_not_allowed");
    assert!(err.message.contains("重定向目标"), "{}", err.message);

    // Too many redirects.
    let err = execute_http_request(
        &policy,
        &hosts,
        &json!({"url": server.url("/loop")}).to_string(),
    )
    .unwrap_err();
    assert_eq!(err.code, "too_many_redirects");

    // Timeout.
    let started = Instant::now();
    let err = execute_http_request(
        &policy,
        &hosts,
        &json!({"url": server.url("/slow")}).to_string(),
    )
    .unwrap_err();
    assert_eq!(err.code, "timeout");
    assert!(err.message.contains("超时"), "{}", err.message);
    assert!(started.elapsed() < Duration::from_millis(1100));

    // Body size limits (streamed and declared).
    let err = execute_http_request(
        &policy,
        &hosts,
        &json!({"url": server.url("/large")}).to_string(),
    )
    .unwrap_err();
    assert_eq!(err.code, "response_too_large");
    let err = execute_http_request(
        &policy,
        &hosts,
        &json!({"url": server.url("/declared-large")}).to_string(),
    )
    .unwrap_err();
    assert_eq!(err.code, "response_too_large");
}

// ---------------------------------------------------------------------------
// v2: permissions, private network blocking, audit, config/secret/file host APIs, CLI

#[test]
fn http_blocks_loopback_and_private_addresses_by_default() {
    let policy = HttpPolicy::default();
    // Literal loopback and localhost names are rejected even when declared.
    for url in [
        "http://127.0.0.1:9/x",
        "http://localhost:9/x",
        "http://[::1]:9/x",
        "http://10.0.0.1/x",
        "http://192.168.1.1/x",
        "http://169.254.169.254/latest/meta-data",
        "http://0.0.0.0/x",
    ] {
        let err = execute_http_request(&policy, &["127.0.0.1".into(), "localhost".into(), "::1".into(), "10.0.0.1".into(), "192.168.1.1".into(), "169.254.169.254".into(), "0.0.0.0".into()], &json!({"url": url}).to_string())
            .unwrap_err();
        assert_eq!(err.code, "blocked_address", "url {url}: {}", err.message);
    }
    assert!(super::is_blocked_ip("127.0.0.1".parse().unwrap()));
    assert!(super::is_blocked_ip("::ffff:127.0.0.1".parse().unwrap()));
    assert!(super::is_blocked_ip("fe80::1".parse().unwrap()));
    assert!(super::is_blocked_ip("fd00::1".parse().unwrap()));
    assert!(!super::is_blocked_ip("93.184.216.34".parse().unwrap()));
    assert!(!super::is_blocked_ip("2606:2800:220:1:248:1893:25c8:1946".parse().unwrap()));
}

#[test]
fn http_authorized_enforces_grants_prompts_and_audit() {
    use super::audit::AuditLog;
    use super::manifest::parse_manifest;
    use super::permissions::{FileGrant, GrantMode, PluginGrants};
    let server = MockServer::start();
    server.add("/ok", resp(200, "text/plain", "ok"));
    let manifest = parse_manifest(
        &json!({
            "schema": PLUGIN_SCHEMA,
            "id": "net-demo",
            "name": "Net Demo",
            "version": "1.0.0",
            "api_version": 2,
            "min_app_version": "0.6.0",
            "permissions": { "network_hosts": ["127.0.0.1"] }
        })
        .to_string(),
    )
    .unwrap();
    let dir = TempDir::new().unwrap();
    let audit = AuditLog::new(dir.path());
    let policy = HttpPolicy {
        allow_private_network: true,
        timeout: Duration::from_millis(500),
        ..HttpPolicy::default()
    };
    let request = json!({"url": server.url("/ok")}).to_string();

    let mut grants = PluginGrants::defaults_for(&manifest);
    grants.network.insert("127.0.0.1".into(), GrantMode::Deny);
    let err = super::http::execute_http_request_authorized(&policy, &manifest, &grants, None, Some(&audit), &request).unwrap_err();
    assert_eq!(err.code, "permission_denied");
    assert!(err.message.contains("插件管理"), "{}", err.message);

    let mut grants = PluginGrants::defaults_for(&manifest);
    grants.network.insert("127.0.0.1".into(), GrantMode::Ask);
    let err = super::http::execute_http_request_authorized(&policy, &manifest, &grants, None, Some(&audit), &request).unwrap_err();
    assert_eq!(err.code, "permission_required");
    assert!(err.message.contains("插件管理"), "{}", err.message);

    let prompt: super::permissions::PermissionPrompter = std::sync::Arc::new(|req| {
        matches!(req, super::permissions::PermissionRequest::Network { host, .. } if host == "127.0.0.1")
    });
    let data = super::http::execute_http_request_authorized(&policy, &manifest, &grants, Some(&prompt), Some(&audit), &request).unwrap();
    assert_eq!(data.body, "ok");

    // Default grant for a declared host is Allow.
    let grants = PluginGrants::defaults_for(&manifest);
    super::http::execute_http_request_authorized(&policy, &manifest, &grants, None, Some(&audit), &request).unwrap();

    let entries = audit.recent(20);
    assert!(entries.iter().any(|e| e.event == "http" && e.decision == "deny"));
    assert!(entries.iter().any(|e| e.event == "http" && e.decision == "ask_allowed"));
    assert!(entries.iter().any(|e| e.event == "http" && e.decision == "allow"));
    // File grants are denied when the manifest does not declare file access.
    assert_eq!(PluginGrants::defaults_for(&manifest).file_read.mode, GrantMode::Deny);
    assert_eq!(PluginGrants::defaults_for(&manifest).file_write.mode, GrantMode::Deny);
    assert_eq!(FileGrant::default().mode, GrantMode::Ask);
}

#[test]
fn package_rejects_cli_conflicts_reserved_and_manifest_errors() {
    let dir = TempDir::new().unwrap();
    let manager = PluginManager::new(dir.path().join("data"));
    let wasm = minimal_wasm();
    let manifest_cli = |id: &str, command: &str| {
        json!({
            "schema": PLUGIN_SCHEMA,
            "id": id,
            "name": id,
            "version": "1.0.0",
            "api_version": 2,
            "min_app_version": "0.6.0",
            "capabilities": ["cli"],
            "cli": { "commands": [{ "name": command, "description": "Demo command" }] }
        })
        .to_string()
    };
    let pkg = package_bytes(&manifest_cli("first", "convert"), &wasm);
    manager.install_bytes(&pkg, false).unwrap();
    let conflict = package_bytes(&manifest_cli("second", "convert"), &wasm);
    let err = manager.install_bytes(&conflict, false).unwrap_err().to_string();
    assert!(err.contains("冲突") && err.contains("first"), "{err}");

    // Reserved built-in names are rejected at manifest validation.
    let mut manifest: Value = serde_json::from_str(&manifest_cli("third", "help")).unwrap();
    manifest["cli"]["commands"][0]["name"] = json!("help");
    let err = validate_manifest(serde_json::from_value(manifest).unwrap()).unwrap_err().to_string();
    assert!(err.contains("内置"), "{err}");

    // CLI discovery: visible commands include enabled plugins only; hidden ones excluded.
    let mut hidden_pkg: Value = serde_json::from_str(&manifest_cli("hiddenp", "secret-cmd")).unwrap();
    hidden_pkg["cli"]["commands"][0]["hidden"] = json!(true);
    manager.install_bytes(&package_bytes(&hidden_pkg.to_string(), &wasm), false).unwrap();
    let settings = Settings::default();
    let installed = manager.scan(&settings);
    let visible = super::cli::visible_cli_commands(&installed);
    assert!(visible.iter().any(|c| c.command.name == "convert"));
    assert!(!visible.iter().any(|c| c.command.name == "secret-cmd"));
    let resolved = super::cli::resolve_cli_command(&installed, "secret-cmd").unwrap().unwrap();
    assert!(resolved.hidden());
    assert_eq!(resolved.command.method_name(), "cli.secret-cmd");
}

#[test]
fn runtime_v2_config_secret_and_file_host_imports() {
    use super::audit::AuditLog;
    use super::config::PluginConfigStore;
    use super::manifest::parse_manifest;
    let dir = TempDir::new().unwrap();
    let data_dir = dir.path().join("data");
    let allowed = dir.path().join("allowed");
    std::fs::create_dir_all(&allowed).unwrap();
    let manifest = parse_manifest(
        &json!({
            "schema": PLUGIN_SCHEMA,
            "id": "host-demo",
            "name": "Host Demo",
            "version": "1.0.0",
            "api_version": 2,
            "min_app_version": "0.6.0",
            "capabilities": ["ui"],
            "permissions": { "file_read": true, "file_write": true },
            "ui": {
                "placement": "tools.page",
                "config": {
                    "properties": {
                        "greeting": { "type": "string", "default": "hello" },
                        "token": { "type": "secret" }
                    }
                }
            }
        })
        .to_string(),
    )
    .unwrap();
    let store = PluginConfigStore::new(&data_dir);
    let mut values = std::collections::BTreeMap::new();
    values.insert("greeting".into(), json!("hi"));
    store
        .save_values(&manifest.id, manifest.ui.as_ref().unwrap().config.as_ref().unwrap(), &values)
        .unwrap();
    store.set_secret(&manifest, "token", "s3cr3t").unwrap();
    // Plain config file must never contain the secret.
    let raw = std::fs::read_to_string(store.config_path(&manifest.id)).unwrap();
    assert!(!raw.contains("s3cr3t"));
    assert!(!std::fs::read_to_string(store.secrets_path(&manifest.id)).unwrap().contains("s3cr3t"));

    // config_get
    let wasm = guest_wat("{}", "(call $config_get (i32.const 0) (i32.const 0))", "");
    let runtime = PluginRuntime::new(manifest.clone(), &wasm).unwrap().with_data_dir(&data_dir);
    let res = runtime.call("get-config", &json!(null)).unwrap();
    assert!(res.ok, "{:?}", res.error);
    let data = res.data.unwrap();
    assert_eq!(data["config"]["greeting"], "hi");
    assert_eq!(data["secret_keys"][0], "token");
    assert!(data["config"].get("token").is_none());

    // secret_get
    let req = json!({"key": "token"}).to_string();
    let extra = format!("(data (i32.const 4096) {})", wat_quote(&req));
    let script = format!("(call $secret_get (i32.const 4096) (i32.const {}))", req.len());
    let wasm = guest_wat("{}", &script, &extra);
    let runtime = PluginRuntime::new(manifest.clone(), &wasm).unwrap().with_data_dir(&data_dir);
    let res = runtime.call("get-secret", &json!(null)).unwrap();
    assert!(res.ok, "{:?}", res.error);
    assert_eq!(res.data.unwrap()["value"], "s3cr3t");

    // secret_get for undeclared key is denied.
    let req = json!({"key": "greeting"}).to_string();
    let extra = format!("(data (i32.const 4096) {})", wat_quote(&req));
    let script = format!("(call $secret_get (i32.const 4096) (i32.const {}))", req.len());
    let wasm = guest_wat("{}", &script, &extra);
    let runtime = PluginRuntime::new(manifest.clone(), &wasm).unwrap().with_data_dir(&data_dir);
    let res = runtime.call("get-secret", &json!(null)).unwrap();
    assert!(!res.ok);
    assert_eq!(res.error.unwrap().code, "permission_denied");

    // file_request with host-bound grants: write then read.
    let perm_store = super::permissions::PluginPermissionStore::new(&data_dir);
    let mut grants = perm_store.load(&manifest);
    grants.file_write = super::permissions::FileGrant {
        mode: super::permissions::GrantMode::Allow,
        directories: vec![allowed.to_string_lossy().to_string()],
    };
    grants.file_read = grants.file_write.clone();
    perm_store.save(&manifest, &grants).unwrap();
    let target = allowed.join("out.txt");
    let write_req = json!({
        "op": "write",
        "path": target.to_string_lossy(),
        "content_base64": super::files::base64_encode(b"data")
    })
    .to_string();
    let extra = format!("(data (i32.const 4096) {})", wat_quote(&write_req));
    let script = format!("(call $file (i32.const 4096) (i32.const {}))", write_req.len());
    let wasm = guest_wat("{}", &script, &extra);
    let runtime = PluginRuntime::new(manifest.clone(), &wasm).unwrap().with_data_dir(&data_dir);
    let res = runtime.call("write-out", &json!(null)).unwrap();
    assert!(res.ok, "{:?}", res.error);
    assert_eq!(res.data.unwrap()["size"], 4);
    assert_eq!(std::fs::read(&target).unwrap(), b"data");

    let read_req = json!({ "op": "read", "path": target.to_string_lossy() }).to_string();
    let extra = format!("(data (i32.const 4096) {})", wat_quote(&read_req));
    let script = format!("(call $file (i32.const 4096) (i32.const {}))", read_req.len());
    let wasm = guest_wat("{}", &script, &extra);
    let runtime = PluginRuntime::new(manifest.clone(), &wasm).unwrap().with_data_dir(&data_dir);
    let res = runtime.call("read-out", &json!(null)).unwrap();
    assert!(res.ok, "{:?}", res.error);
    let encoded = res.data.unwrap()["content_base64"].as_str().unwrap().to_string();
    assert_eq!(super::files::base64_decode(&encoded).unwrap(), b"data");

    // Audit log captured config/secret/file events.
    let entries = AuditLog::new(&data_dir).recent(50);
    assert!(entries.iter().any(|e| e.event == "config_get" && e.decision == "ok"));
    assert!(entries.iter().any(|e| e.event == "secret_get" && e.decision == "ok"));
    assert!(entries.iter().any(|e| e.event == "file_write" && e.decision == "allow"));
    assert!(entries.iter().any(|e| e.event == "file_read" && e.decision == "allow"));
    assert!(entries.iter().all(|e| !e.target.contains("s3cr3t")));
}

#[test]
fn plugin_cli_invoke_bridge_and_non_interactive_permission_hint() {
    use super::cli::{invoke_plugin_cli, parse_cli_output, PluginCliCommand};
    // Guest returns {"stdout":"done:arg1","stderr":"warn","exit_code":3}.
    let result = json!({"ok": true, "data": {"stdout": "done:arg1", "stderr": "warn", "exit_code": 3}}).to_string();
    let wasm = guest_wat(&result, &return_result_script(&result), "");
    let mut manifest = manifest_for("cli-demo");
    manifest.capabilities = vec!["cli".into()];
    manifest.cli = Some(super::cli::PluginCli {
        commands: vec![PluginCliCommand {
            name: "demo".into(),
            description: "Demo".into(),
            method: None,
            hidden: false,
        }],
    });
    let runtime = PluginRuntime::new(manifest, &wasm).unwrap();
    let command = runtime.manifest().cli.as_ref().unwrap().commands[0].clone();
    let out = invoke_plugin_cli(&runtime, &command, &["arg1".into()], "", None).unwrap();
    assert_eq!(out.stdout, "done:arg1");
    assert_eq!(out.stderr, "warn");
    assert_eq!(out.exit_code, 3);

    // Permission failure maps to a message pointing to plugin management.
    let denied = json!({"ok": false, "error": {"code": "permission_required", "message": "缺少授权"}}).to_string();
    let wasm = guest_wat(&denied, &return_result_script(&denied), "");
    let runtime = PluginRuntime::new(runtime.manifest().clone(), &wasm).unwrap();
    let err = invoke_plugin_cli(&runtime, &command, &[], "", None).unwrap_err().to_string();
    assert!(err.contains("插件管理") && err.contains("demo"), "{err}");
    assert!(parse_cli_output(&json!({"stdout": "x"})).is_ok());
}

// ---------------------------------------------------------------------------
// online-search contract v1

#[test]
fn online_search_contract_validation() {
    let params = build_search_params("  周杰伦  ", 20).unwrap();
    assert_eq!(params, json!({"query": "周杰伦", "limit": 20}));
    assert_eq!(build_search_params("x", 999).unwrap()["limit"], 50);
    assert_eq!(build_search_params("x", 0).unwrap()["limit"], 20);
    assert!(build_search_params("   ", 20).is_err());
    assert!(build_search_params(&"q".repeat(201), 20).is_err());
    let parsed = parse_search_params(&json!({"query": "abc"})).unwrap();
    assert_eq!(parsed.limit, 20);
    assert!(parse_search_params(&json!({"query": "abc", "limit": 0})).is_err());
    assert!(parse_search_params(&json!({"query": "abc", "limit": 51})).is_err());
    assert!(parse_search_params(&json!({"limit": 5})).is_err());

    let ok = json!({"tracks": [{
        "id": "t1",
        "title": "晴天",
        "artist": "周杰伦",
        "album": "叶惠美",
        "duration_ms": 269000,
        "format": "mp3",
        "size_bytes": 1024,
        "cover_url": "https://img.example.com/a.jpg",
        "stream_url": "http://stream.example.com/a.mp3",
        "playable": true,
        "plugin_data": {"rid": 123}
    }]});
    let tracks = parse_search_response(&ok, "alpha", 20).unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].source_id, "alpha");
    assert_eq!(tracks[0].plugin_data, Some(json!({"rid": 123})));
    // Host overwrites any plugin-provided source_id.
    let tracks = parse_search_response(&ok, "beta", 20).unwrap();
    assert_eq!(tracks[0].source_id, "beta");

    // Hidden reasons and defaults.
    let hidden = json!({"tracks": [{"id": "t2", "title": "试听", "format": "mp3", "hidden_reason": "trial_clip", "playable": false}]});
    let tracks = parse_search_response(&hidden, "alpha", 20).unwrap();
    assert_eq!(tracks[0].hidden_reason.as_deref(), Some("trial_clip"));
    assert!(!tracks[0].playable);
    assert!(tracks[0].playable == false);

    // Track count limit (requested limit and hard cap).
    let many = json!({"tracks": vec![json!({"id": "x", "title": "y", "format": "mp3"}); 4]});
    assert!(parse_search_response(&many, "alpha", 3).is_err());
    let too_many = json!({"tracks": vec![json!({"id": "x", "title": "y", "format": "mp3"}); 51]});
    assert!(parse_search_response(&too_many, "alpha", 50).is_err());
    assert!(parse_search_response(&json!({"data": []}), "alpha", 20).is_err());

    // Resolve params/response.
    let track = tracks[0].clone();
    let resolve_params = build_resolve_params(&track);
    let back = parse_resolve_params(&resolve_params, "alpha").unwrap();
    assert_eq!(back.id, "t2");
    assert_eq!(back.source_id, "alpha");
    let resolved = parse_resolve_response(&json!({
        "stream_url": "https://stream.example.com/t2.flac",
        "format": "flac",
        "size_bytes": 2048,
        "cover_url": null
    }))
    .unwrap();
    assert_eq!(resolved.stream_url.as_deref(), Some("https://stream.example.com/t2.flac"));
    assert_eq!(resolved.format.as_deref(), Some("flac"));
    assert_eq!(resolved.size_bytes, Some(2048));
    assert_eq!(resolved.cover_url, None);
    // All fields optional.
    let empty = parse_resolve_response(&json!({})).unwrap();
    assert_eq!(empty, super::online_search::ResolveResult::default());
    let _ = PluginTrack::default();
}

#[test]
fn online_search_track_urls_and_count_validation() {
    for bad_url in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "ftp://example.com/a.mp3",
        "not a url",
        "",
    ] {
        let resp = json!({"tracks": [{
            "id": "t1",
            "title": "x",
            "format": "mp3",
            "stream_url": bad_url
        }]});
        let err = parse_search_response(&resp, "alpha", 20).unwrap_err().to_string();
        assert!(err.contains("stream_url") || err.contains("曲目"), "{bad_url}: {err}");
        let err = parse_resolve_response(&json!({"stream_url": bad_url})).unwrap_err().to_string();
        assert!(err.contains("stream_url"), "{bad_url}: {err}");
    }
    // String length limits and required fields.
    let long_title = json!({"tracks": [{
        "id": "t1",
        "title": "长".repeat(300),
        "format": "mp3"
    }]});
    assert!(parse_search_response(&long_title, "alpha", 20).is_err());
    let bad_format = json!({"tracks": [{"id": "t1", "title": "x", "format": "mp3; rm -rf"}]});
    assert!(parse_search_response(&bad_format, "alpha", 20).is_err());
    let no_id = json!({"tracks": [{"id": "", "title": "x", "format": "mp3"}]});
    assert!(parse_search_response(&no_id, "alpha", 20).is_err());
    let big_data = json!({"tracks": [{
        "id": "t1",
        "title": "x",
        "format": "mp3",
        "plugin_data": "d".repeat(70 * 1024)
    }]});
    assert!(parse_search_response(&big_data, "alpha", 20).is_err());
    let long_url = format!("https://example.com/{}", "a".repeat(2050));
    let err = parse_resolve_response(&json!({"cover_url": long_url})).unwrap_err();
    assert!(err.to_string().contains("cover_url"));
    // Resolve URL null allowed, wrong types rejected.
    assert!(parse_resolve_response(&json!({"size_bytes": -1})).is_err());
    assert!(parse_resolve_response(&json!({"format": 3})).is_err());
    assert!(parse_resolve_response(&json!([])).is_err());
    // Resolve params with non-http URL reject.
    let bad_track = json!({"track": {"id": "t1", "title": "x", "format": "mp3", "stream_url": "ftp://x"}});
    assert!(parse_resolve_params(&bad_track, "alpha").is_err());
    assert!(parse_resolve_params(&json!({}), "alpha").is_err());
}

#[test]
fn online_search_urls_reject_private_and_loopback_hosts() {
    let blocked = [
        "http://127.0.0.1:8080/a.mp3",
        "http://localhost/a.mp3",
        "http://sub.localhost/a.mp3",
        "http://[::1]:8080/a.mp3",
        "http://10.0.0.1/a.mp3",
        "http://192.168.1.10/a.mp3",
        "http://169.254.169.254/latest/meta-data",
        "http://0.0.0.0/a.mp3",
        "http://100.64.0.1/a.mp3",
        "http://[fe80::1]/a.mp3",
        "http://[fd00::1]/a.mp3",
    ];
    for url in blocked {
        for field in ["stream_url", "cover_url"] {
            let search = json!({"tracks": [{
                "id": "t1",
                "title": "x",
                "format": "mp3",
                field: url
            }]});
            let err = parse_search_response(&search, "alpha", 20)
                .unwrap_err()
                .to_string();
            assert!(
                err.contains(field) && err.contains("禁止访问"),
                "{field} {url}: {err}"
            );
            let resolve = json!({ field: url });
            let err = parse_resolve_response(&resolve)
                .unwrap_err()
                .to_string();
            assert!(
                err.contains(field) && err.contains("禁止访问"),
                "{field} {url}: {err}"
            );
        }
        assert!(super::online_search::validate_url("stream_url", url).is_err());
    }
    // Public hosts still pass parse-time validation (DNS is checked before connect).
    assert!(super::online_search::validate_url(
        "stream_url",
        "https://cdn.example.com/a.mp3"
    )
    .is_ok());
    let ok = parse_search_response(
        &json!({"tracks": [{
            "id": "t1",
            "title": "x",
            "format": "mp3",
            "stream_url": "https://cdn.example.com/a.mp3",
            "cover_url": "https://img.example.com/a.jpg"
        }]}),
        "alpha",
        20,
    )
    .unwrap();
    assert_eq!(ok.len(), 1);
}

#[test]
fn hello_example_manifest_is_valid_and_harmless() {
    let json = include_str!("../../../../docs/examples/plugins/hello-plugin/plugin.json");
    let manifest = validate_manifest(parse_manifest(json).unwrap()).unwrap();
    assert_eq!(manifest.id, "example.hello");
    assert_eq!(manifest.schema, PLUGIN_SCHEMA);
    assert!(manifest.permissions.network_hosts.is_empty());
    assert!(!manifest.permissions.file_read);
    assert!(!manifest.permissions.file_write);
    let ui = manifest.ui.as_ref().unwrap();
    assert_eq!(ui.placement, super::manifest::UiPlacement::ToolsPage);
    assert!(ui.page.is_some());
    assert!(ui.config.is_some());
    assert!(manifest.cli.is_some());
}

#[allow(dead_code)]
fn _unused_path_helper(_p: &Path) {}
