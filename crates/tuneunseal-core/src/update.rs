//! Self-update manifest, version check, package download/verification and installer launch.

use crate::model::{
    is_valid_http_url, UpdateManifest, APP_VERSION, APP_USER_AGENT, DEFAULT_UPDATE_URL,
    UPDATE_SCHEMA,
};
use crate::{http_client, read_limited, CoreError};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const UPDATE_MANIFEST_MAX_BYTES: u64 = 256 * 1024;
pub const UPDATE_DOWNLOAD_MAX_BYTES: u64 = 200 * 1024 * 1024;
pub const UPDATE_MANIFEST_TIMEOUT: Duration = Duration::from_secs(15);
pub const UPDATE_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
pub const UPDATE_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

/// Result of an update check.
#[derive(Clone, Debug, PartialEq)]
pub enum UpdateCheck {
    UpToDate { current: String },
    Available {
        version: String,
        notes: String,
        manifest: UpdateManifest,
    },
}

/// Try to install the default rustls crypto provider; safe to call repeatedly.
pub fn ensure_crypto_provider() {
    crate::ensure_rustls_provider();
}

/// Resolve the endpoint from explicit inputs: env var > setting > built-in default.
pub fn resolve_endpoint(env_value: Option<&str>, setting_url: &str) -> String {
    if let Some(env) = env_value.map(str::trim).filter(|s| !s.is_empty()) {
        return env.to_string();
    }
    let setting = setting_url.trim();
    if !setting.is_empty() {
        return setting.to_string();
    }
    DEFAULT_UPDATE_URL.to_string()
}

/// Resolve the endpoint using the process environment variable `TUNEUNSEAL_UPDATE_URL`.
pub fn effective_update_endpoint(setting_url: &str) -> String {
    let env = std::env::var("TUNEUNSEAL_UPDATE_URL").ok();
    resolve_endpoint(env.as_deref(), setting_url)
}

/// Validate a parsed update manifest.
pub fn validate_manifest(manifest: &UpdateManifest) -> Result<(), CoreError> {
    if manifest.schema != UPDATE_SCHEMA {
        return Err(CoreError::InvalidInput(format!(
            "更新清单 schema 必须为 {UPDATE_SCHEMA}"
        )));
    }
    let version = semver::Version::parse(manifest.version.trim())
        .map_err(|e| CoreError::InvalidInput(format!("更新版本号不是有效的 semver：{e}")))?;
    if manifest.version.trim() != manifest.version || manifest.version.starts_with('v') {
        return Err(CoreError::InvalidInput("更新版本号必须为标准 semver（不带前导 v）".into()));
    }
    let _ = version;
    if !is_valid_http_url(&manifest.url) {
        return Err(CoreError::InvalidInput("更新包 url 必须是 http/https URL".into()));
    }
    let sha = manifest.sha256.trim();
    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(CoreError::InvalidInput("更新清单 sha256 必须是 64 位十六进制".into()));
    }
    if let Some(size) = manifest.size {
        if size == 0 || size > UPDATE_DOWNLOAD_MAX_BYTES {
            return Err(CoreError::InvalidInput(
                "更新包 size 必须在 1 字节到 200 MiB 之间".into(),
            ));
        }
    }
    Ok(())
}

/// Parse and validate update manifest JSON text.
pub fn parse_manifest_json(text: &str) -> Result<UpdateManifest, CoreError> {
    let manifest: UpdateManifest = serde_json::from_str(text)
        .map_err(|e| CoreError::InvalidInput(format!("更新清单 JSON 无效：{e}")))?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

/// Validate an endpoint URL.
pub fn validate_endpoint(endpoint: &str) -> Result<(), CoreError> {
    if is_valid_http_url(endpoint) {
        Ok(())
    } else {
        Err(CoreError::InvalidInput("更新清单地址必须是有效的 http/https URL".into()))
    }
}

/// Fetch and validate the update manifest (15s timeout, 256 KiB limit).
pub fn fetch_manifest(endpoint: &str) -> Result<UpdateManifest, CoreError> {
    validate_endpoint(endpoint)?;
    let client = http_client(UPDATE_CONNECT_TIMEOUT, UPDATE_MANIFEST_TIMEOUT)?;
    let mut response = client
        .get(endpoint.trim())
        .header(reqwest::header::USER_AGENT, APP_USER_AGENT)
        .send()
        .map_err(|e| CoreError::Network(format!("检查更新失败：{e}")))?;
    if !response.status().is_success() {
        return Err(CoreError::Http(format!(
            "检查更新失败：HTTP {}",
            response.status().as_u16()
        )));
    }
    let body = read_limited(&mut response, UPDATE_MANIFEST_MAX_BYTES)?;
    let text = String::from_utf8(body)
        .map_err(|_| CoreError::InvalidInput("更新清单不是有效的 UTF-8".into()))?;
    parse_manifest_json(&text)
}

/// Fetch the manifest and compare against the current app version.
pub fn check_for_update(endpoint: &str, current_version: &str) -> Result<UpdateCheck, CoreError> {
    let current = semver::Version::parse(current_version.trim())
        .map_err(|e| CoreError::InvalidInput(format!("当前版本号无效：{e}")))?;
    let manifest = fetch_manifest(endpoint)?;
    let target = semver::Version::parse(manifest.version.trim())
        .map_err(|e| CoreError::InvalidInput(format!("更新版本号无效：{e}")))?;
    if target > current {
        Ok(UpdateCheck::Available {
            version: manifest.version.clone(),
            notes: manifest.notes.clone(),
            manifest,
        })
    } else {
        Ok(UpdateCheck::UpToDate {
            current: current.to_string(),
        })
    }
}

fn sanitize_file_name(url: &str, version: &str) -> String {
    let candidate = url::Url::parse(url)
        .ok()
        .and_then(|u| {
            u.path_segments()
                .and_then(|segments| segments.last().map(|s| s.to_string()))
        })
        .unwrap_or_default();
    let cleaned: String = candidate
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect();
    if cleaned.is_empty() || cleaned.chars().all(|c| c == '.' || c == '_') || cleaned.len() > 120 {
        format!("TuneUnseal-{version}-Setup.exe")
    } else {
        cleaned
    }
}

/// Download the update package into `updates_dir`, verifying size and SHA-256.
/// Temporary `.part` files are removed on any error.
pub fn download_update(manifest: &UpdateManifest, updates_dir: &Path) -> Result<PathBuf, CoreError> {
    validate_manifest(manifest)?;
    fs::create_dir_all(updates_dir)?;
    let filename = sanitize_file_name(&manifest.url, manifest.version.trim());
    let final_path = updates_dir.join(&filename);
    let part_path = updates_dir.join(format!("{filename}.part"));
    let _ = fs::remove_file(&part_path);

    let limit = manifest
        .size
        .map(|s| s.min(UPDATE_DOWNLOAD_MAX_BYTES))
        .unwrap_or(UPDATE_DOWNLOAD_MAX_BYTES);

    let cleanup = |part: &Path| {
        let _ = fs::remove_file(part);
    };

    let client = http_client(UPDATE_CONNECT_TIMEOUT, UPDATE_DOWNLOAD_TIMEOUT)?;
    let mut response = match client
        .get(&manifest.url)
        .header(reqwest::header::USER_AGENT, APP_USER_AGENT)
        .send()
    {
        Ok(resp) => resp,
        Err(e) => {
            cleanup(&part_path);
            return Err(CoreError::Network(format!("下载更新失败：{e}")));
        }
    };
    if !response.status().is_success() {
        cleanup(&part_path);
        return Err(CoreError::Http(format!(
            "下载更新失败：HTTP {}",
            response.status().as_u16()
        )));
    }
    let mut file = match fs::File::create(&part_path) {
        Ok(file) => file,
        Err(e) => {
            cleanup(&part_path);
            return Err(e.into());
        }
    };
    let mut hasher = Sha256::new();
    let mut total: u64 = 0;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        use std::io::Read;
        let read = match response.read(&mut buffer) {
            Ok(n) => n,
            Err(e) => {
                drop(file);
                cleanup(&part_path);
                return Err(CoreError::Network(format!("下载更新失败：{e}")));
            }
        };
        if read == 0 {
            break;
        }
        total = total.saturating_add(read as u64);
        if total > limit {
            drop(file);
            cleanup(&part_path);
            return Err(CoreError::InvalidInput(format!(
                "更新包超过大小上限（{} 字节）",
                limit
            )));
        }
        hasher.update(&buffer[..read]);
        if let Err(e) = file.write_all(&buffer[..read]) {
            drop(file);
            cleanup(&part_path);
            return Err(e.into());
        }
    }
    if let Err(e) = file.flush() {
        drop(file);
        cleanup(&part_path);
        return Err(e.into());
    }
    drop(file);

    let digest = format!("{:x}", hasher.finalize());
    let expected = manifest.sha256.trim().to_ascii_lowercase();
    if digest != expected {
        cleanup(&part_path);
        return Err(CoreError::InvalidInput(
            "更新包校验失败：SHA-256 不匹配".into(),
        ));
    }
    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    if let Err(e) = fs::rename(&part_path, &final_path) {
        cleanup(&part_path);
        return Err(e.into());
    }
    Ok(final_path)
}

/// Abstraction for launching a downloaded installer (injectable for tests).
pub trait InstallerLauncher {
    fn launch(&self, path: &Path) -> Result<(), CoreError>;
}

/// Production installer launcher using the OS process spawner.
pub struct SystemLauncher;

impl InstallerLauncher for SystemLauncher {
    fn launch(&self, path: &Path) -> Result<(), CoreError> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
        }
        std::process::Command::new(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| CoreError::Other(format!("启动安装包失败：{e}")))
    }
}

/// Install a verified update package by launching it. The caller should exit afterwards.
pub fn install_update(path: &Path, launcher: &dyn InstallerLauncher) -> Result<(), CoreError> {
    let meta = fs::metadata(path)
        .map_err(|e| CoreError::InvalidInput(format!("更新包不可用：{e}")))?;
    if !meta.is_file() || meta.len() == 0 {
        return Err(CoreError::InvalidInput("更新包不存在或为空".into()));
    }
    launcher.launch(path)
}

/// The application version used for update comparisons.
pub fn current_version() -> &'static str {
    APP_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{resp, MockServer};
    use std::sync::Mutex;

    fn sha256_hex(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    fn manifest_for(url: &str, bytes: &[u8]) -> UpdateManifest {
        UpdateManifest {
            schema: UPDATE_SCHEMA.into(),
            version: "9.9.9".into(),
            notes: "Fun update".into(),
            url: url.to_string(),
            sha256: sha256_hex(bytes),
            size: Some(bytes.len() as u64),
        }
    }

    #[test]
    fn manifest_validation() {
        let ok = UpdateManifest {
            schema: UPDATE_SCHEMA.into(),
            version: "9.9.9".into(),
            notes: String::new(),
            url: "https://example.com/TuneUnseal-Setup.exe".into(),
            sha256: "a".repeat(64),
            size: None,
        };
        assert!(validate_manifest(&ok).is_ok());

        let mut bad = ok.clone();
        bad.schema = "nope".into();
        assert!(validate_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.version = "v9.9.9".into();
        assert!(validate_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.version = "not-semver".into();
        assert!(validate_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.url = "ftp://example.com/a.exe".into();
        assert!(validate_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.sha256 = "xyz".into();
        assert!(validate_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.size = Some(0);
        assert!(validate_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.size = Some(UPDATE_DOWNLOAD_MAX_BYTES + 1);
        assert!(validate_manifest(&bad).is_err());

        let text = serde_json::to_string(&ok).unwrap();
        assert_eq!(parse_manifest_json(&text).unwrap(), ok);
    }

    #[test]
    fn endpoint_resolution_order() {
        assert_eq!(resolve_endpoint(Some("https://env.example/latest.json"), "https://set.example/a.json"), "https://env.example/latest.json");
        assert_eq!(resolve_endpoint(Some("  "), "https://set.example/a.json"), "https://set.example/a.json");
        assert_eq!(resolve_endpoint(None, "  "), DEFAULT_UPDATE_URL);
        assert_eq!(resolve_endpoint(Some(""), "https://set.example/a.json"), "https://set.example/a.json");
    }

    #[test]
    fn check_update_available_uptodate_and_errors() {
        let server = MockServer::start();
        let base = server.base_url();
        let bytes = b"installer".to_vec();
        let manifest = manifest_for(&format!("{base}/download/setup.exe"), &bytes);
        server.add("/latest.json", resp(200, "application/json", serde_json::to_vec(&manifest).unwrap()));
        server.add("/bad.json", resp(200, "application/json", b"{oops".to_vec()));
        server.add("/wrong-schema.json", resp(200, "application/json", serde_json::to_vec(&{
            let mut m = manifest.clone();
            m.schema = "nope".into();
            m
        }).unwrap()));

        match check_for_update(&server.url("/latest.json"), "0.1.0").unwrap() {
            UpdateCheck::Available { version, notes, manifest: m } => {
                assert_eq!(version, "9.9.9");
                assert_eq!(notes, "Fun update");
                assert_eq!(m.url, manifest.url);
            }
            other => panic!("expected available, got {other:?}"),
        }
        assert_eq!(
            check_for_update(&server.url("/latest.json"), "9.9.9").unwrap(),
            UpdateCheck::UpToDate { current: "9.9.9".into() }
        );
        assert_eq!(
            check_for_update(&server.url("/latest.json"), "10.0.0").unwrap(),
            UpdateCheck::UpToDate { current: "10.0.0".into() }
        );
        assert!(check_for_update(&server.url("/bad.json"), "0.1.0").is_err());
        assert!(check_for_update(&server.url("/wrong-schema.json"), "0.1.0").is_err());
        assert!(check_for_update(&server.url("/missing.json"), "0.1.0").is_err());
        assert!(check_for_update("not-a-url", "0.1.0").is_err());
    }

    #[test]
    fn download_verifies_checksum_and_limits() {
        let server = MockServer::start();
        let base = server.base_url();
        let bytes = vec![0x5a; 4096];
        let manifest = manifest_for(&format!("{base}/dl/installer.exe"), &bytes);
        server.add("/dl/installer.exe", resp(200, "application/octet-stream", bytes.clone()));

        let dir = tempfile::tempdir().unwrap();
        let path = download_update(&manifest, dir.path()).unwrap();
        assert_eq!(path, dir.path().join("installer.exe"));
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert!(!dir.path().join("installer.exe.part").exists());

        // Overwriting an old download works.
        fs::write(&path, b"old").unwrap();
        let path2 = download_update(&manifest, dir.path()).unwrap();
        assert_eq!(fs::read(&path2).unwrap(), bytes);

        // Checksum mismatch.
        let mut bad = manifest.clone();
        bad.sha256 = "0".repeat(64);
        let err = download_update(&bad, dir.path()).unwrap_err();
        assert!(err.to_string().contains("SHA-256"), "{err}");
        assert!(!dir.path().join("installer.exe.part").exists());

        // Size limit from the manifest.
        let mut too_small = manifest.clone();
        too_small.size = Some(1000);
        let err = download_update(&too_small, dir.path()).unwrap_err();
        assert!(err.to_string().contains("大小上限"), "{err}");
        assert!(!dir.path().join("installer.exe.part").exists());

        // HTTP error.
        let missing = manifest_for(&format!("{base}/missing.exe"), &bytes);
        assert!(download_update(&missing, dir.path()).is_err());
        assert!(!dir.path().join("missing.exe.part").exists());
    }

    #[test]
    fn install_update_launches_verified_package() {
        struct FakeLauncher {
            called: Mutex<Vec<PathBuf>>,
        }
        impl InstallerLauncher for FakeLauncher {
            fn launch(&self, path: &Path) -> Result<(), CoreError> {
                self.called.lock().unwrap().push(path.to_path_buf());
                Ok(())
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("setup.exe");
        let launcher = FakeLauncher { called: Mutex::new(Vec::new()) };
        // Missing file fails and does not call launcher.
        assert!(install_update(&file, &launcher).is_err());
        assert!(launcher.called.lock().unwrap().is_empty());

        fs::write(&file, b"binary").unwrap();
        install_update(&file, &launcher).unwrap();
        assert_eq!(&*launcher.called.lock().unwrap(), &vec![file.clone()]);

        // Empty file fails.
        let empty = dir.path().join("empty.exe");
        fs::write(&empty, b"").unwrap();
        assert!(install_update(&empty, &launcher).is_err());
    }

    #[test]
    fn example_manifest_is_valid() {
        let text = include_str!("../../../docs/examples/update-manifest.example.json");
        let manifest = parse_manifest_json(text).expect("example update manifest must be valid");
        assert_eq!(manifest.schema, UPDATE_SCHEMA);
        assert_eq!(current_version(), APP_VERSION);
    }
}
