//! Self-update manifest signature verification, package verification and installer launch.
//!
//! Security model (see `SECURITY.md`):
//! - Update endpoints and package URLs are HTTPS-only; no built-in endpoint is shipped.
//! - Every manifest is signed with Ed25519 by the built-in release key. The signature
//!   covers schema, version, url, sha256, size and key_id.
//! - Only a strictly newer version is offered; downgrades are rejected.
//! - Downloaded packages must match the declared size and SHA-256.
//! - Before launching an installer, the package hash is re-checked, the OS installer
//!   signature is verified (Windows Authenticode, macOS Developer ID + notarization),
//!   and the caller must pass an explicit user confirmation.
//! - Transitional policy: release signing certificates are not configured yet, so
//!   [`AUTO_INSTALL_ENABLED`] is `false` and automatic installation is refused.

use crate::model::{
    is_valid_https_url, UpdateManifest, APP_VERSION, APP_USER_AGENT, DEFAULT_UPDATE_URL,
    UPDATE_SCHEMA,
};
use crate::{http_client, read_limited, CoreError};
use ring::signature::{UnparsedPublicKey, ED25519};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const UPDATE_MANIFEST_MAX_BYTES: u64 = 256 * 1024;
pub const UPDATE_DOWNLOAD_MAX_BYTES: u64 = 200 * 1024 * 1024;
pub const UPDATE_MANIFEST_TIMEOUT: Duration = Duration::from_secs(15);
pub const UPDATE_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
pub const UPDATE_DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

/// Identifier of the built-in Ed25519 release signing key.
pub const UPDATE_KEY_ID: &str = "tuneunseal-release-2026";

/// Built-in Ed25519 public key (32 bytes, hex) used to verify update manifests.
/// The matching private key is kept out of the repository in the release secret
/// store; see `SECURITY.md` for rotation and custody rules.
pub const UPDATE_PUBLIC_KEY_HEX: &str =
    "cf5e5666ea678b0e977d091eec503dbb32a789152cedb45bd8a604f09127c938";

/// Transitional policy switch for automatic update installation.
///
/// Release signing certificates (Windows Authenticode, macOS Developer ID +
/// notarization) are not configured yet. Until they are, the application must
/// not launch downloaded installers automatically: users verify and run the
/// package manually. Flip this constant to `true` only together with a signed,
/// notarized release pipeline (see `SECURITY.md` and `docs/release-checklist.md`).
pub const AUTO_INSTALL_ENABLED: bool = false;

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

/// Resolve the endpoint from explicit inputs: env var > setting > built-in default
/// (empty since no update host is shipped).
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

/// Whether `value` is acceptable as an update endpoint or package URL.
///
/// Production builds accept HTTPS only. Unit tests additionally allow plain
/// HTTP to loopback (`127.0.0.1` / `localhost` / `::1`) so `MockServer` can be
/// used without TLS; this relaxation is compiled only under `cfg(test)`.
fn is_allowed_update_url(value: &str) -> bool {
    let trimmed = value.trim();
    if is_valid_https_url(trimmed) {
        return true;
    }
    #[cfg(test)]
    {
        if let Ok(parsed) = url::Url::parse(trimmed) {
            if parsed.scheme() == "http"
                && matches!(
                    parsed.host_str(),
                    Some("127.0.0.1") | Some("localhost") | Some("::1")
                )
            {
                return true;
            }
        }
    }
    let _ = trimmed;
    false
}

/// Build an HTTP client for update endpoints and package downloads.
///
/// Every redirect hop is re-checked against [`is_allowed_update_url`] so an
/// HTTPS endpoint cannot downgrade to plain HTTP or redirect to a non-HTTPS
/// scheme.
fn update_http_client(
    connect_timeout: Duration,
    total_timeout: Duration,
) -> Result<reqwest::blocking::Client, CoreError> {
    ensure_crypto_provider();
    let redirect = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.error(std::io::Error::other("更新请求重定向次数超过上限"));
        }
        if !is_allowed_update_url(attempt.url().as_str()) {
            return attempt.error(std::io::Error::other(
                "更新请求重定向目标必须是有效的 HTTPS URL",
            ));
        }
        attempt.follow()
    });
    reqwest::blocking::Client::builder()
        .connect_timeout(connect_timeout)
        .timeout(total_timeout)
        .user_agent(APP_USER_AGENT)
        .redirect(redirect)
        .build()
        .map_err(|e| CoreError::Network(format!("创建更新 HTTP 客户端失败：{e}")))
}

/// Canonical bytes covered by the manifest Ed25519 signature.
///
/// Covers schema, version, url, sha256, size and key_id (newline-separated,
/// `key=value` lines). `notes` is display-only and intentionally unsigned.
pub fn manifest_signing_payload(manifest: &UpdateManifest) -> Vec<u8> {
    format!(
        "{}\nversion={}\nurl={}\nsha256={}\nsize={}\nkey_id={}\n",
        UPDATE_SCHEMA,
        manifest.version.trim(),
        manifest.url.trim(),
        manifest.sha256.trim().to_ascii_lowercase(),
        manifest.size,
        manifest.key_id.trim(),
    )
    .into_bytes()
}

fn decode_hex(value: &str) -> Option<Vec<u8>> {
    let bytes = value.trim().as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Some(out)
}

#[cfg(test)]
fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Verify the Ed25519 manifest signature against `public_key_hex`.
pub fn verify_manifest_signature(
    manifest: &UpdateManifest,
    public_key_hex: &str,
) -> Result<(), CoreError> {
    let public_key = decode_hex(public_key_hex)
        .filter(|bytes| bytes.len() == 32)
        .ok_or_else(|| CoreError::InvalidInput("内置更新签名公钥无效".into()))?;
    let signature = decode_hex(&manifest.signature)
        .filter(|bytes| bytes.len() == 64)
        .ok_or_else(|| {
            CoreError::InvalidInput("更新清单签名无效：signature 必须是 128 位十六进制 Ed25519 签名".into())
        })?;
    let payload = manifest_signing_payload(manifest);
    UnparsedPublicKey::new(&ED25519, public_key)
        .verify(&payload, &signature)
        .map_err(|_| {
            CoreError::InvalidInput("更新清单签名校验失败：签名无效或清单内容已被篡改".into())
        })
}

/// Validate a parsed update manifest with an explicit verification key.
pub fn validate_manifest_with_key(
    manifest: &UpdateManifest,
    public_key_hex: &str,
    expected_key_id: &str,
) -> Result<(), CoreError> {
    if manifest.schema != UPDATE_SCHEMA {
        return Err(CoreError::InvalidInput(format!(
            "更新清单 schema 必须为 {UPDATE_SCHEMA}"
        )));
    }
    if let Err(e) = semver::Version::parse(manifest.version.trim()) {
        return Err(CoreError::InvalidInput(format!(
            "更新版本号不是有效的 semver：{e}"
        )));
    }
    if manifest.version.trim() != manifest.version || manifest.version.starts_with('v') {
        return Err(CoreError::InvalidInput(
            "更新版本号必须为标准 semver（不带前导 v）".into(),
        ));
    }
    if !is_allowed_update_url(&manifest.url) {
        return Err(CoreError::InvalidInput(
            "更新包 url 必须是有效的 HTTPS URL（不支持明文 HTTP）".into(),
        ));
    }
    let sha = manifest.sha256.trim();
    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(CoreError::InvalidInput(
            "更新清单 sha256 必须是 64 位十六进制".into(),
        ));
    }
    if manifest.size == 0 || manifest.size > UPDATE_DOWNLOAD_MAX_BYTES {
        return Err(CoreError::InvalidInput(
            "更新包 size 必须在 1 字节到 200 MiB 之间".into(),
        ));
    }
    if manifest.key_id.trim() != expected_key_id || manifest.key_id != expected_key_id {
        return Err(CoreError::InvalidInput(format!(
            "更新清单签名密钥不受信任：未知 key_id“{}”",
            manifest.key_id
        )));
    }
    verify_manifest_signature(manifest, public_key_hex)?;
    Ok(())
}

/// Validate a parsed update manifest against the built-in release key.
pub fn validate_manifest(manifest: &UpdateManifest) -> Result<(), CoreError> {
    validate_manifest_with_key(manifest, UPDATE_PUBLIC_KEY_HEX, UPDATE_KEY_ID)
}

/// Parse and validate update manifest JSON text against the built-in release key.
pub fn parse_manifest_json(text: &str) -> Result<UpdateManifest, CoreError> {
    parse_manifest_json_with_key(text, UPDATE_PUBLIC_KEY_HEX, UPDATE_KEY_ID)
}

fn parse_manifest_json_with_key(
    text: &str,
    public_key_hex: &str,
    key_id: &str,
) -> Result<UpdateManifest, CoreError> {
    let manifest: UpdateManifest = serde_json::from_str(text)
        .map_err(|e| CoreError::InvalidInput(format!("更新清单 JSON 无效：{e}")))?;
    validate_manifest_with_key(&manifest, public_key_hex, key_id)?;
    Ok(manifest)
}

/// Validate an endpoint URL (HTTPS-only; empty is rejected because no default
/// endpoint is built in).
pub fn validate_endpoint(endpoint: &str) -> Result<(), CoreError> {
    let trimmed = endpoint.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidInput(
            "未配置更新清单地址：请在设置中填写 HTTPS 地址".into(),
        ));
    }
    if is_allowed_update_url(trimmed) {
        Ok(())
    } else {
        Err(CoreError::InvalidInput(
            "更新清单地址必须是有效的 HTTPS URL（不支持明文 HTTP）".into(),
        ))
    }
}

fn fetch_manifest_text(endpoint: &str) -> Result<String, CoreError> {
    validate_endpoint(endpoint)?;
    let client = update_http_client(UPDATE_CONNECT_TIMEOUT, UPDATE_MANIFEST_TIMEOUT)?;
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
    String::from_utf8(body).map_err(|_| CoreError::InvalidInput("更新清单不是有效的 UTF-8".into()))
}

/// Fetch and validate the signed update manifest (15s timeout, 256 KiB limit).
pub fn fetch_manifest(endpoint: &str) -> Result<UpdateManifest, CoreError> {
    let text = fetch_manifest_text(endpoint)?;
    parse_manifest_json(&text)
}

fn check_for_update_with_key(
    endpoint: &str,
    current_version: &str,
    public_key_hex: &str,
    key_id: &str,
) -> Result<UpdateCheck, CoreError> {
    let current = semver::Version::parse(current_version.trim())
        .map_err(|e| CoreError::InvalidInput(format!("当前版本号无效：{e}")))?;
    let text = fetch_manifest_text(endpoint)?;
    let manifest = parse_manifest_json_with_key(&text, public_key_hex, key_id)?;
    let target = semver::Version::parse(manifest.version.trim())
        .map_err(|e| CoreError::InvalidInput(format!("更新版本号无效：{e}")))?;
    if target > current {
        Ok(UpdateCheck::Available {
            version: manifest.version.clone(),
            notes: manifest.notes.clone(),
            manifest,
        })
    } else if target == current {
        Ok(UpdateCheck::UpToDate {
            current: current.to_string(),
        })
    } else {
        Err(CoreError::InvalidInput(format!(
            "更新清单版本 {} 低于当前版本 {}，已拒绝降级",
            target, current
        )))
    }
}

/// Fetch the signed manifest and compare against the current app version.
/// A manifest version lower than `current_version` is rejected as a downgrade.
pub fn check_for_update(endpoint: &str, current_version: &str) -> Result<UpdateCheck, CoreError> {
    check_for_update_with_key(
        endpoint,
        current_version,
        UPDATE_PUBLIC_KEY_HEX,
        UPDATE_KEY_ID,
    )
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
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned.chars().all(|c| c == '.' || c == '_') || cleaned.len() > 120 {
        format!("TuneUnseal-{version}-Setup.exe")
    } else {
        cleaned
    }
}

/// Download the update package into `updates_dir`, verifying the manifest
/// signature, the declared byte size and the SHA-256 digest before the file is
/// moved into place. Temporary `.part` files are removed on any error.
pub fn download_update(manifest: &UpdateManifest, updates_dir: &Path) -> Result<PathBuf, CoreError> {
    download_update_with_key(
        manifest,
        updates_dir,
        UPDATE_PUBLIC_KEY_HEX,
        UPDATE_KEY_ID,
    )
}

fn download_update_with_key(
    manifest: &UpdateManifest,
    updates_dir: &Path,
    public_key_hex: &str,
    key_id: &str,
) -> Result<PathBuf, CoreError> {
    validate_manifest_with_key(manifest, public_key_hex, key_id)?;
    fs::create_dir_all(updates_dir)?;
    let filename = sanitize_file_name(&manifest.url, manifest.version.trim());
    let final_path = updates_dir.join(&filename);
    let part_path = updates_dir.join(format!("{filename}.part"));
    let _ = fs::remove_file(&part_path);

    let expected_size = manifest.size;
    let cleanup = |part: &Path| {
        let _ = fs::remove_file(part);
    };

    let client = update_http_client(UPDATE_CONNECT_TIMEOUT, UPDATE_DOWNLOAD_TIMEOUT)?;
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
        if total > expected_size {
            drop(file);
            cleanup(&part_path);
            return Err(CoreError::InvalidInput(format!(
                "更新包超过清单声明大小上限（{} 字节）",
                expected_size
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

    if total != expected_size {
        cleanup(&part_path);
        return Err(CoreError::InvalidInput(format!(
            "更新包大小校验失败：期望 {} 字节，实际 {} 字节",
            expected_size, total
        )));
    }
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

/// Result of verifying an installer's OS-level signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallerVerification {
    /// Verification mechanism, e.g. `windows-authenticode` or `macos-developer-id`.
    pub mechanism: String,
    /// Verified signer identity (certificate subject or Developer ID authority).
    pub signer: String,
    /// Human-readable verification details shown in the confirmation dialog.
    pub detail: String,
}

/// Abstraction for OS-level installer signature verification (injectable for tests).
pub trait InstallerVerifier: Send {
    fn verify(&self, path: &Path) -> Result<InstallerVerification, CoreError>;
}

/// Explicit pre-install user confirmation plus the expected package fingerprint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallConfirmation {
    pub version: String,
    pub source_url: String,
    pub expected_sha256: String,
    pub expected_size: u64,
    /// Must be `true`; set only after the user confirms the pre-install dialog.
    pub user_confirmed: bool,
}

/// Reason why automatic installation is blocked by the transitional policy.
pub fn install_policy_block_reason() -> Option<&'static str> {
    if AUTO_INSTALL_ENABLED {
        None
    } else {
        Some(
            "过渡策略：发布签名证书尚未配置，自动安装更新已禁用；请校验后手动运行下载的安装包。",
        )
    }
}

/// Abstraction for launching a downloaded installer (injectable for tests).
pub trait InstallerLauncher: Send + Sync {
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

/// Windows Authenticode verifier backed by `Get-AuthenticodeSignature`.
/// Requires the signature status to be `Valid` (trusted chain).
pub struct WindowsAuthenticodeVerifier;

#[cfg(windows)]
impl InstallerVerifier for WindowsAuthenticodeVerifier {
    fn verify(&self, path: &Path) -> Result<InstallerVerification, CoreError> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = "$ErrorActionPreference='Stop'; \
            $sig = Get-AuthenticodeSignature -LiteralPath $env:TUNEUNSEAL_VERIFY_PATH; \
            $cert = $sig.SignerCertificate; \
            [pscustomobject]@{ Status = [string]$sig.Status; \
              Subject = if ($cert) { [string]$cert.Subject } else { '' }; \
              Thumbprint = if ($cert) { [string]$cert.Thumbprint } else { '' }; \
              Message = [string]$sig.StatusMessage } | ConvertTo-Json -Compress";
        let output = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                script,
            ])
            .env("TUNEUNSEAL_VERIFY_PATH", path)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| CoreError::Other(format!("无法调用 Windows Authenticode 校验：{e}")))?;
        if !output.status.success() {
            return Err(CoreError::Other(format!(
                "Windows Authenticode 校验工具执行失败：{}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let value: serde_json::Value = serde_json::from_str(text.trim()).map_err(|e| {
            CoreError::Other(format!("无法解析 Authenticode 校验结果：{e}"))
        })?;
        let status = value.get("Status").and_then(|v| v.as_str()).unwrap_or("");
        let subject = value
            .get("Subject")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let thumbprint = value
            .get("Thumbprint")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if status != "Valid" {
            let message = value.get("Message").and_then(|v| v.as_str()).unwrap_or("");
            return Err(CoreError::Other(format!(
                "安装包 Authenticode 签名校验失败（状态：{}，{}）",
                if status.is_empty() { "未知" } else { status },
                if message.is_empty() {
                    "未签名或证书链不受信任"
                } else {
                    message
                }
            )));
        }
        if subject.trim().is_empty() {
            return Err(CoreError::Other(
                "安装包 Authenticode 签名缺少签名者证书".into(),
            ));
        }
        Ok(InstallerVerification {
            mechanism: "windows-authenticode".into(),
            signer: subject,
            detail: format!("Authenticode 状态 Valid，证书指纹 {thumbprint}"),
        })
    }
}

#[cfg(not(windows))]
impl InstallerVerifier for WindowsAuthenticodeVerifier {
    fn verify(&self, _path: &Path) -> Result<InstallerVerification, CoreError> {
        Err(CoreError::Other(
            "当前平台不支持 Windows Authenticode 校验".into(),
        ))
    }
}

/// macOS verifier: requires a valid Developer ID signature (`codesign`) and a
/// Gatekeeper/notarization assessment (`spctl`).
pub struct MacOsNotarizationVerifier;

#[cfg(target_os = "macos")]
impl InstallerVerifier for MacOsNotarizationVerifier {
    fn verify(&self, path: &Path) -> Result<InstallerVerification, CoreError> {
        let run = |program: &str, args: &[&str]| -> Result<std::process::Output, CoreError> {
            std::process::Command::new(program)
                .args(args)
                .arg(path)
                .output()
                .map_err(|e| CoreError::Other(format!("无法调用 {program}：{e}")))
        };
        let codesign = run("/usr/bin/codesign", &["--verify", "--deep", "--strict", "--verbose=2"])?;
        if !codesign.status.success() {
            return Err(CoreError::Other(format!(
                "安装包 Developer ID 签名校验失败：{}",
                String::from_utf8_lossy(&codesign.stderr).trim()
            )));
        }
        let mut assessment = run("/usr/sbin/spctl", &["--assess", "--type", "execute", "--verbose=4"])?;
        if !assessment.status.success() {
            // Disk images / installer packages use the `install` assessment type.
            let alt = run("/usr/sbin/spctl", &["--assess", "--type", "install", "--verbose=4"])?;
            if !alt.status.success() {
                return Err(CoreError::Other(format!(
                    "安装包公证/Gatekeeper 校验失败：{}",
                    String::from_utf8_lossy(&assessment.stderr).trim()
                )));
            }
            assessment = alt;
        }
        let detail = String::from_utf8_lossy(&assessment.stderr);
        let signer = detail
            .lines()
            .find(|line| line.trim_start().starts_with("source="))
            .map(|line| line.trim().trim_start_matches("source=").to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Developer ID（Gatekeeper 已认可）".to_string());
        Ok(InstallerVerification {
            mechanism: "macos-developer-id-notarized".into(),
            signer,
            detail: "codesign 校验通过，spctl 评估通过（已公证/已认可）".into(),
        })
    }
}

#[cfg(not(target_os = "macos"))]
impl InstallerVerifier for MacOsNotarizationVerifier {
    fn verify(&self, _path: &Path) -> Result<InstallerVerification, CoreError> {
        Err(CoreError::Other(
            "当前平台不支持 macOS Developer ID/公证校验".into(),
        ))
    }
}

/// Verifier used on platforms without an installer signature mechanism.
pub struct UnsupportedPlatformVerifier;

impl InstallerVerifier for UnsupportedPlatformVerifier {
    fn verify(&self, _path: &Path) -> Result<InstallerVerification, CoreError> {
        Err(CoreError::Other(
            "当前平台没有可用的安装包签名校验机制（仅支持 Windows Authenticode 与 macOS Developer ID/公证）".into(),
        ))
    }
}

/// Pick the OS-level installer verifier for the current platform.
pub fn platform_installer_verifier() -> Box<dyn InstallerVerifier> {
    #[cfg(windows)]
    {
        Box::new(WindowsAuthenticodeVerifier)
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(MacOsNotarizationVerifier)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Box::new(UnsupportedPlatformVerifier)
    }
}

fn file_sha256(path: &Path) -> Result<String, CoreError> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Install a downloaded update package.
///
/// Enforces, in order: the transitional auto-install policy
/// ([`AUTO_INSTALL_ENABLED`]), explicit user confirmation, the package
/// fingerprint recorded in the signed manifest (size + SHA-256), OS-level
/// installer signature verification, and only then launches the package.
pub fn install_update(
    path: &Path,
    confirmation: &InstallConfirmation,
    verifier: &dyn InstallerVerifier,
    launcher: &dyn InstallerLauncher,
) -> Result<InstallerVerification, CoreError> {
    install_update_with_policy(
        path,
        confirmation,
        verifier,
        launcher,
        AUTO_INSTALL_ENABLED,
    )
}

/// Same as [`install_update`] with an explicit policy flag (tests and future
/// signed-release rollout).
pub fn install_update_with_policy(
    path: &Path,
    confirmation: &InstallConfirmation,
    verifier: &dyn InstallerVerifier,
    launcher: &dyn InstallerLauncher,
    auto_install_enabled: bool,
) -> Result<InstallerVerification, CoreError> {
    if !auto_install_enabled {
        return Err(CoreError::Other(
            install_policy_block_reason()
                .unwrap_or("自动安装更新已禁用")
                .into(),
        ));
    }
    if !confirmation.user_confirmed {
        return Err(CoreError::InvalidInput(
            "安装更新前必须由用户显式确认".into(),
        ));
    }
    let meta = fs::metadata(path)
        .map_err(|e| CoreError::InvalidInput(format!("更新包不可用：{e}")))?;
    if !meta.is_file() || meta.len() == 0 {
        return Err(CoreError::InvalidInput("更新包不存在或为空".into()));
    }
    if meta.len() != confirmation.expected_size {
        return Err(CoreError::InvalidInput(format!(
            "更新包大小校验失败：期望 {} 字节，实际 {} 字节",
            confirmation.expected_size,
            meta.len()
        )));
    }
    let expected = confirmation.expected_sha256.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(CoreError::InvalidInput(
            "更新清单 sha256 必须是 64 位十六进制".into(),
        ));
    }
    let actual = file_sha256(path)?;
    if actual != expected {
        return Err(CoreError::InvalidInput(
            "更新包 SHA-256 校验失败：安装包已被篡改或与清单不匹配".into(),
        ));
    }
    let verification = verifier.verify(path)?;
    launcher.launch(path)?;
    Ok(verification)
}

/// The application version used for update comparisons.
pub fn current_version() -> &'static str {
    APP_VERSION
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Settings, UPDATE_SCHEMA};
    use crate::test_support::{resp, MockServer};
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use std::sync::Mutex;

    const TEST_KEY_ID: &str = "tuneunseal-test-key";
    const TEST_SEED: [u8; 32] = [0x42; 32];

    fn sha256_hex(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    fn test_signer() -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&TEST_SEED).unwrap()
    }

    fn test_pub_hex() -> String {
        hex_encode(test_signer().public_key().as_ref())
    }

    fn sign_with_test_key(manifest: &mut UpdateManifest) {
        manifest.key_id = TEST_KEY_ID.into();
        let payload = manifest_signing_payload(manifest);
        let signature = test_signer().sign(&payload);
        manifest.signature = hex_encode(signature.as_ref());
    }

    fn manifest_for(url: &str, bytes: &[u8]) -> UpdateManifest {
        let mut manifest = UpdateManifest {
            schema: UPDATE_SCHEMA.into(),
            version: "9.9.9".into(),
            notes: "Fun update".into(),
            url: url.to_string(),
            sha256: sha256_hex(bytes),
            size: bytes.len() as u64,
            key_id: String::new(),
            signature: String::new(),
        };
        sign_with_test_key(&mut manifest);
        manifest
    }

    fn validate_test_manifest(manifest: &UpdateManifest) -> Result<(), CoreError> {
        validate_manifest_with_key(manifest, &test_pub_hex(), TEST_KEY_ID)
    }

    fn test_download(manifest: &UpdateManifest, dir: &Path) -> Result<PathBuf, CoreError> {
        download_update_with_key(manifest, dir, &test_pub_hex(), TEST_KEY_ID)
    }

    fn test_check(endpoint: &str, current: &str) -> Result<UpdateCheck, CoreError> {
        check_for_update_with_key(endpoint, current, &test_pub_hex(), TEST_KEY_ID)
    }

    #[test]
    fn manifest_validation_requires_https_signature_and_sane_fields() {
        let ok = manifest_for(
            "https://example.com/TuneUnseal-Setup.exe",
            b"installer-bytes",
        );
        assert!(validate_test_manifest(&ok).is_ok());
        // A test-key manifest must never validate against the production key.
        assert!(validate_manifest(&ok).is_err());

        let mut bad = ok.clone();
        bad.schema = "tuneunseal.update.v1".into();
        assert!(validate_test_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.version = "v9.9.9".into();
        assert!(validate_test_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.version = "not-semver".into();
        assert!(validate_test_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.url = "http://example.com/TuneUnseal-Setup.exe".into();
        assert!(validate_test_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.url = "ftp://example.com/a.exe".into();
        assert!(validate_test_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.sha256 = "xyz".into();
        assert!(validate_test_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.size = 0;
        assert!(validate_test_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.size = UPDATE_DOWNLOAD_MAX_BYTES + 1;
        assert!(validate_test_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.key_id = "other-key".into();
        assert!(validate_test_manifest(&bad).is_err());

        // Unsigned manifest is rejected.
        let mut unsigned = ok.clone();
        unsigned.signature.clear();
        assert!(validate_test_manifest(&unsigned).is_err());

        // Tampering with any signed field breaks the signature.
        for tamper in ["version", "url", "sha256", "size"] {
            let mut bad = ok.clone();
            match tamper {
                "version" => bad.version = "9.9.10".into(),
                "url" => bad.url = "https://example.com/Other-Setup.exe".into(),
                "sha256" => bad.sha256 = "0".repeat(64),
                "size" => bad.size += 1,
                _ => unreachable!(),
            }
            let err = validate_test_manifest(&bad).unwrap_err().to_string();
            assert!(err.contains("签名"), "{tamper}: {err}");
        }

        // Changing notes alone does not break the signature (display-only field).
        let mut notes = ok.clone();
        notes.notes = "Edited notes".into();
        assert!(validate_test_manifest(&notes).is_ok());

        // Tampering with the signature bytes is rejected.
        let mut bad = ok.clone();
        bad.signature = "0".repeat(128);
        assert!(validate_test_manifest(&bad).is_err());

        let text = serde_json::to_string(&ok).unwrap();
        assert_eq!(
            parse_manifest_json_with_key(&text, &test_pub_hex(), TEST_KEY_ID).unwrap(),
            ok
        );
        assert!(parse_manifest_json(&text).is_err());
    }

    #[test]
    fn endpoint_resolution_is_https_only_and_has_no_default() {
        assert_eq!(
            resolve_endpoint(
                Some("https://env.example/latest.json"),
                "https://set.example/a.json"
            ),
            "https://env.example/latest.json"
        );
        assert_eq!(
            resolve_endpoint(Some("  "), "https://set.example/a.json"),
            "https://set.example/a.json"
        );
        assert_eq!(resolve_endpoint(None, "  "), "");
        assert_eq!(DEFAULT_UPDATE_URL, "");
        assert_eq!(
            resolve_endpoint(Some(""), "https://set.example/a.json"),
            "https://set.example/a.json"
        );

        assert!(validate_endpoint("https://updates.example.com/latest.json").is_ok());
        for bad in [
            "",
            "   ",
            "http://updates.example.com/latest.json",
            "http://example.com/latest.json",
            "ftp://example.com/latest.json",
            "not-a-url",
        ] {
            assert!(validate_endpoint(bad).is_err(), "{bad:?} must be rejected");
        }
        // No default endpoint means nothing to check and no request is made.
        assert!(check_for_update("", "0.6.0").is_err());
        assert!(fetch_manifest("http://example.com/latest.json").is_err());
    }

    #[test]
    fn default_settings_do_not_check_or_contact_update_host() {
        let settings = Settings::default();
        assert!(!settings.auto_check_updates);
        assert_eq!(settings.update_url, "");
        let endpoint = resolve_endpoint(None, &settings.update_url);
        assert!(endpoint.is_empty());
        assert!(validate_endpoint(&endpoint).is_err());

        // Legacy hard-coded host and plaintext URLs are cleared on sanitize.
        let mut legacy = Settings::default();
        legacy.auto_check_updates = true;
        legacy.update_url = "https://updates.tuneunseal.app/latest.json".into();
        legacy.sanitize();
        assert_eq!(legacy.update_url, "");
        assert!(!legacy.auto_check_updates);

        let mut plaintext = Settings::default();
        plaintext.auto_check_updates = true;
        plaintext.update_url = "http://updates.example.com/latest.json".into();
        plaintext.sanitize();
        assert_eq!(plaintext.update_url, "");
        assert!(!plaintext.auto_check_updates);

        let mut https = Settings::default();
        https.auto_check_updates = true;
        https.update_url = "  https://updates.example.com/latest.json  ".into();
        https.sanitize();
        assert_eq!(https.update_url, "https://updates.example.com/latest.json");
        assert!(https.auto_check_updates);
    }

    #[test]
    fn check_update_available_uptodate_tampered_and_downgrade() {
        let server = MockServer::start();
        let base = server.base_url();
        let bytes = b"installer".to_vec();
        let manifest = manifest_for(&format!("{base}/download/setup.exe"), &bytes);
        server.add(
            "/latest.json",
            resp(200, "application/json", serde_json::to_vec(&manifest).unwrap()),
        );
        server.add("/bad.json", resp(200, "application/json", b"{oops".to_vec()));
        server.add(
            "/wrong-schema.json",
            resp(
                200,
                "application/json",
                serde_json::to_vec(&{
                    let mut m = manifest.clone();
                    m.schema = "nope".into();
                    m
                })
                .unwrap(),
            ),
        );
        server.add(
            "/tampered.json",
            resp(
                200,
                "application/json",
                serde_json::to_vec(&{
                    let mut m = manifest.clone();
                    m.version = "9.9.10".into();
                    m
                })
                .unwrap(),
            ),
        );
        server.add(
            "/tampered-url.json",
            resp(
                200,
                "application/json",
                serde_json::to_vec(&{
                    let mut m = manifest.clone();
                    m.url = format!("{base}/download/other.exe");
                    m
                })
                .unwrap(),
            ),
        );
        server.add(
            "/downgrade.json",
            resp(
                200,
                "application/json",
                serde_json::to_vec(&{
                    let mut m = manifest.clone();
                    m.version = "0.5.0".into();
                    sign_with_test_key(&mut m);
                    m
                })
                .unwrap(),
            ),
        );

        match test_check(&server.url("/latest.json"), "0.1.0").unwrap() {
            UpdateCheck::Available {
                version,
                notes,
                manifest: m,
            } => {
                assert_eq!(version, "9.9.9");
                assert_eq!(notes, "Fun update");
                assert_eq!(m.url, manifest.url);
            }
            other => panic!("expected available, got {other:?}"),
        }
        assert_eq!(
            test_check(&server.url("/latest.json"), "9.9.9").unwrap(),
            UpdateCheck::UpToDate {
                current: "9.9.9".into()
            }
        );
        // Downgrade: manifest version is lower than the installed version.
        let downgrade = test_check(&server.url("/latest.json"), "10.0.0").unwrap_err();
        assert!(downgrade.to_string().contains("降级"), "{downgrade}");
        assert!(test_check(&server.url("/downgrade.json"), "9.9.9")
            .unwrap_err()
            .to_string()
            .contains("降级"));

        for bad in ["/bad.json", "/wrong-schema.json", "/tampered.json", "/tampered-url.json", "/missing.json"] {
            assert!(
                test_check(&server.url(bad), "0.1.0").is_err(),
                "{bad} must be rejected"
            );
        }
        assert!(test_check("not-a-url", "0.1.0").is_err());
        assert!(test_check("http://example.com/latest.json", "0.1.0").is_err());

        // A manifest signed by the test key is rejected by the production fetch path.
        assert!(fetch_manifest(&server.url("/latest.json")).is_err());
    }

    #[test]
    fn update_client_rejects_http_and_non_https_redirects() {
        let server = MockServer::start();
        server.add(
            "/redirect-to-plain-http.json",
            resp(302, "text/plain", Vec::new())
                .with_header("Location", "http://example.com/latest.json"),
        );
        server.add(
            "/redirect-to-ftp.json",
            resp(302, "text/plain", Vec::new())
                .with_header("Location", "ftp://example.com/latest.json"),
        );
        for path in ["/redirect-to-plain-http.json", "/redirect-to-ftp.json"] {
            let err = fetch_manifest(&server.url(path)).unwrap_err();
            let text = err.to_string();
            assert!(
                text.contains("redirect") || text.contains("重定向"),
                "{path}: {text}"
            );
        }
    }

    #[test]
    fn download_verifies_signature_size_checksum_and_limits() {
        let server = MockServer::start();
        let base = server.base_url();
        let bytes = vec![0x5a; 4096];
        let manifest = manifest_for(&format!("{base}/dl/installer.exe"), &bytes);
        server.add(
            "/dl/installer.exe",
            resp(200, "application/octet-stream", bytes.clone()),
        );

        let dir = tempfile::tempdir().unwrap();
        let path = test_download(&manifest, dir.path()).unwrap();
        assert_eq!(path, dir.path().join("installer.exe"));
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert!(!dir.path().join("installer.exe.part").exists());

        // Overwriting an old download works.
        fs::write(&path, b"old").unwrap();
        let path2 = test_download(&manifest, dir.path()).unwrap();
        assert_eq!(fs::read(&path2).unwrap(), bytes);

        // Signature failure is rejected before any network request is made.
        let mut bad_sig = manifest.clone();
        bad_sig.signature = "0".repeat(128);
        let before = server.requests().len();
        let err = test_download(&bad_sig, dir.path()).unwrap_err();
        assert!(err.to_string().contains("签名"), "{err}");
        assert_eq!(server.requests().len(), before);

        // Checksum mismatch.
        let mut bad = manifest.clone();
        bad.sha256 = "0".repeat(64);
        sign_with_test_key(&mut bad);
        let err = test_download(&bad, dir.path()).unwrap_err();
        assert!(err.to_string().contains("SHA-256"), "{err}");
        assert!(!dir.path().join("installer.exe.part").exists());

        // Declared size smaller than the served body.
        let mut too_small = manifest.clone();
        too_small.size = 1000;
        sign_with_test_key(&mut too_small);
        let err = test_download(&too_small, dir.path()).unwrap_err();
        assert!(err.to_string().contains("大小上限"), "{err}");
        assert!(!dir.path().join("installer.exe.part").exists());

        // Declared size larger than the served body.
        let mut too_large = manifest.clone();
        too_large.size = bytes.len() as u64 + 10;
        sign_with_test_key(&mut too_large);
        let err = test_download(&too_large, dir.path()).unwrap_err();
        assert!(err.to_string().contains("大小校验失败"), "{err}");
        assert!(!dir.path().join("installer.exe.part").exists());

        // HTTP error.
        let missing = manifest_for(&format!("{base}/missing.exe"), &bytes);
        assert!(test_download(&missing, dir.path()).is_err());
        assert!(!dir.path().join("missing.exe.part").exists());

        // Plaintext package URL is rejected even with a valid signature.
        let mut http = manifest.clone();
        http.url = "http://example.com/dl/installer.exe".into();
        sign_with_test_key(&mut http);
        assert!(test_download(&http, dir.path()).is_err());
    }

    struct FakeVerifier {
        result: Result<InstallerVerification, String>,
        calls: Mutex<Vec<PathBuf>>,
    }

    impl InstallerVerifier for FakeVerifier {
        fn verify(&self, path: &Path) -> Result<InstallerVerification, CoreError> {
            self.calls.lock().unwrap().push(path.to_path_buf());
            self.result
                .clone()
                .map_err(CoreError::Other)
        }
    }

    struct FakeLauncher {
        called: Mutex<Vec<PathBuf>>,
    }

    impl FakeLauncher {
        fn new() -> Self {
            Self {
                called: Mutex::new(Vec::new()),
            }
        }
    }

    impl InstallerLauncher for FakeLauncher {
        fn launch(&self, path: &Path) -> Result<(), CoreError> {
            self.called.lock().unwrap().push(path.to_path_buf());
            Ok(())
        }
    }

    fn valid_verification() -> InstallerVerification {
        InstallerVerification {
            mechanism: "test-verifier".into(),
            signer: "CN=TuneUnseal Test Publisher".into(),
            detail: "test signature valid".into(),
        }
    }

    #[test]
    fn install_update_rejects_unconfirmed_tampered_unsigned_and_policy_disabled() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("setup.exe");
        let bytes = b"binary-installer-payload";
        fs::write(&file, bytes).unwrap();
        let confirmation = InstallConfirmation {
            version: "9.9.9".into(),
            source_url: "https://example.com/TuneUnseal-Setup.exe".into(),
            expected_sha256: sha256_hex(bytes),
            expected_size: bytes.len() as u64,
            user_confirmed: true,
        };
        let verifier = FakeVerifier {
            result: Ok(valid_verification()),
            calls: Mutex::new(Vec::new()),
        };
        let launcher = FakeLauncher::new();

        // Transitional policy: AUTO_INSTALL_ENABLED is false, so the public entry
        // point refuses to install even with valid inputs and never launches.
        assert!(!AUTO_INSTALL_ENABLED);
        assert!(install_policy_block_reason().is_some());
        let err = install_update(&file, &confirmation, &verifier, &launcher).unwrap_err();
        assert!(err.to_string().contains("过渡策略"), "{err}");
        assert!(launcher.called.lock().unwrap().is_empty());
        assert!(verifier.calls.lock().unwrap().is_empty());

        // Enabled policy: explicit confirmation is mandatory.
        let mut unconfirmed = confirmation.clone();
        unconfirmed.user_confirmed = false;
        let err = install_update_with_policy(&file, &unconfirmed, &verifier, &launcher, true)
            .unwrap_err();
        assert!(err.to_string().contains("显式确认"), "{err}");
        assert!(launcher.called.lock().unwrap().is_empty());

        // Missing file / empty file.
        let missing = dir.path().join("missing.exe");
        assert!(install_update_with_policy(&missing, &confirmation, &verifier, &launcher, true)
            .is_err());
        let empty = dir.path().join("empty.exe");
        fs::write(&empty, b"").unwrap();
        let empty_confirmation = InstallConfirmation {
            expected_sha256: sha256_hex(b""),
            expected_size: 0,
            ..confirmation.clone()
        };
        assert!(install_update_with_policy(
            &empty,
            &empty_confirmation,
            &verifier,
            &launcher,
            true
        )
        .is_err());

        // Package tampered after download (hash mismatch).
        let tampered_hash = InstallConfirmation {
            expected_sha256: "0".repeat(64),
            ..confirmation.clone()
        };
        let err =
            install_update_with_policy(&file, &tampered_hash, &verifier, &launcher, true)
                .unwrap_err();
        assert!(err.to_string().contains("SHA-256"), "{err}");
        assert!(launcher.called.lock().unwrap().is_empty());

        // Package replaced by a different size.
        let wrong_size = InstallConfirmation {
            expected_size: bytes.len() as u64 + 1,
            ..confirmation.clone()
        };
        let err = install_update_with_policy(&file, &wrong_size, &verifier, &launcher, true)
            .unwrap_err();
        assert!(err.to_string().contains("大小校验失败"), "{err}");
        assert!(launcher.called.lock().unwrap().is_empty());

        // Unsigned / untrusted installer signature is rejected and never launched.
        let rejecting_verifier = FakeVerifier {
            result: Err("安装包 Authenticode 签名校验失败（状态：NotSigned）".into()),
            calls: Mutex::new(Vec::new()),
        };
        let err = install_update_with_policy(
            &file,
            &confirmation,
            &rejecting_verifier,
            &launcher,
            true,
        )
        .unwrap_err();
        assert!(err.to_string().contains("签名校验失败"), "{err}");
        assert_eq!(rejecting_verifier.calls.lock().unwrap().len(), 1);
        assert!(launcher.called.lock().unwrap().is_empty());
        assert!(verifier.calls.lock().unwrap().is_empty());

        // Valid, confirmed, signed package launches after verification.
        let verification =
            install_update_with_policy(&file, &confirmation, &verifier, &launcher, true)
                .unwrap();
        assert_eq!(verification, valid_verification());
        assert_eq!(&*launcher.called.lock().unwrap(), &vec![file.clone()]);
        assert_eq!(&*verifier.calls.lock().unwrap(), &vec![file.clone()]);
    }

    #[cfg(windows)]
    #[test]
    fn windows_authenticode_verifier_rejects_unsigned_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("unsigned-setup.exe");
        fs::write(&file, b"not a signed executable").unwrap();
        let err = WindowsAuthenticodeVerifier
            .verify(&file)
            .expect_err("unsigned file must be rejected");
        assert!(
            err.to_string().contains("签名校验失败")
                || err.to_string().contains("Authenticode"),
            "{err}"
        );
    }

    #[test]
    fn example_manifest_is_valid() {
        let text = include_str!("../../../docs/examples/update-manifest.example.json");
        let manifest = parse_manifest_json(text).expect("example update manifest must be valid");
        assert_eq!(manifest.schema, UPDATE_SCHEMA);
        assert_eq!(manifest.key_id, UPDATE_KEY_ID);
        assert_eq!(current_version(), APP_VERSION);
    }
}
