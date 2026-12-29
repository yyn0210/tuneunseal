//! Per-plugin permission grants (network hosts and file read/write scopes).
//!
//! Grants are stored at `<data_dir>/plugin-permissions/<plugin_id>.json` and
//! reloaded on every permission check so changes made on the plugin
//! management page take effect immediately, including for already running
//! plugin runtime instances.

use crate::plugins::audit::{AuditEntry, AuditLog};
use crate::plugins::manifest::{validate_plugin_id, PluginManifest, PluginPermissions};
use crate::CoreError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

/// Maximum number of granted directories per file capability.
pub const MAX_GRANT_DIRECTORIES: usize = 32;
/// Maximum length of one granted directory path.
pub const MAX_GRANT_DIR_CHARS: usize = 1024;

/// How a permission is handled when a plugin requests it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantMode {
    /// Allowed without prompting (file grants only within `directories`).
    Allow,
    /// Prompt the user every time; non-interactive callers receive
    /// `permission_required` pointing to plugin management.
    #[default]
    Ask,
    /// Always denied.
    Deny,
}

impl GrantMode {
    pub fn as_str(self) -> &'static str {
        match self {
            GrantMode::Allow => "allow",
            GrantMode::Ask => "ask",
            GrantMode::Deny => "deny",
        }
    }
}

/// File read or write grant: a mode plus the allowed directory roots used
/// when the mode is `allow`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileGrant {
    pub mode: GrantMode,
    pub directories: Vec<String>,
}

impl Default for FileGrant {
    fn default() -> Self {
        Self {
            mode: GrantMode::Ask,
            directories: Vec::new(),
        }
    }
}

/// Complete grant set for one plugin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginGrants {
    /// Map from a manifest `network_hosts` pattern to its grant mode.
    pub network: BTreeMap<String, GrantMode>,
    pub file_read: FileGrant,
    pub file_write: FileGrant,
}

impl PluginGrants {
    /// Safe defaults when no grants file exists yet: declared network hosts
    /// are allowed (matching the manifest shown in the install wizard), file
    /// access requires authorization on demand or explicit directory grants.
    pub fn defaults_for(manifest: &PluginManifest) -> Self {
        Self::defaults_for_permissions(&manifest.permissions)
    }

    pub fn defaults_for_permissions(permissions: &PluginPermissions) -> Self {
        let mut network = BTreeMap::new();
        for host in &permissions.network_hosts {
            network.insert(host.clone(), GrantMode::Allow);
        }
        Self {
            network,
            file_read: FileGrant {
                mode: if permissions.file_read {
                    GrantMode::Ask
                } else {
                    GrantMode::Deny
                },
                directories: Vec::new(),
            },
            file_write: FileGrant {
                mode: if permissions.file_write {
                    GrantMode::Ask
                } else {
                    GrantMode::Deny
                },
                directories: Vec::new(),
            },
        }
    }

    /// Mode for one network host pattern (exact manifest pattern key).
    pub fn network_mode(&self, host_pattern: &str) -> GrantMode {
        self.network
            .get(host_pattern)
            .copied()
            .unwrap_or(GrantMode::Deny)
    }
}

/// One permission prompt raised for `GrantMode::Ask`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PermissionRequest {
    Network { plugin_id: String, host: String },
    FileRead { plugin_id: String, path: String },
    FileWrite { plugin_id: String, path: String },
}

impl PermissionRequest {
    pub fn plugin_id(&self) -> &str {
        match self {
            PermissionRequest::Network { plugin_id, .. }
            | PermissionRequest::FileRead { plugin_id, .. }
            | PermissionRequest::FileWrite { plugin_id, .. } => plugin_id,
        }
    }

    pub fn summary(&self) -> String {
        match self {
            PermissionRequest::Network { host, .. } => format!("访问网络主机 {host}"),
            PermissionRequest::FileRead { path, .. } => format!("读取文件 {path}"),
            PermissionRequest::FileWrite { path, .. } => format!("写入文件 {path}"),
        }
    }
}

/// Host callback used to resolve `GrantMode::Ask` interactively. Returns
/// `true` to allow the single request, `false` to deny it. Non-interactive
/// callers (CLI) pass no callback and receive `permission_required`.
pub type PermissionPrompter = Arc<dyn Fn(&PermissionRequest) -> bool + Send + Sync>;

/// File-backed grants store rooted at `<data_dir>/plugin-permissions`.
#[derive(Clone, Debug)]
pub struct PluginPermissionStore {
    data_dir: PathBuf,
}

impl PluginPermissionStore {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    pub fn grants_dir(&self) -> PathBuf {
        self.data_dir.join("plugin-permissions")
    }

    pub fn grants_path(&self, plugin_id: &str) -> PathBuf {
        self.grants_dir().join(format!("{plugin_id}.json"))
    }

    /// Load grants merged with manifest defaults. Unknown hosts and
    /// capabilities not declared by the manifest are discarded. Corrupt
    /// files are moved aside to `<name>.corrupt` and defaults are returned.
    pub fn load(&self, manifest: &PluginManifest) -> PluginGrants {
        let defaults = PluginGrants::defaults_for(manifest);
        let path = self.grants_path(&manifest.id);
        let saved = match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<PluginGrants>(&text) {
                Ok(grants) => Some(grants),
                Err(_) => {
                    backup_corrupt(&path);
                    None
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => None,
        };
        let Some(saved) = saved else {
            return defaults;
        };
        let mut merged = defaults;
        for host in &manifest.permissions.network_hosts {
            if let Some(mode) = saved.network.get(host) {
                merged.network.insert(host.clone(), *mode);
            }
        }
        if manifest.permissions.file_read {
            merged.file_read = normalize_file_grant(saved.file_read);
        }
        if manifest.permissions.file_write {
            merged.file_write = normalize_file_grant(saved.file_write);
        }
        merged
    }

    /// Validate, normalize and persist grants atomically.
    pub fn save(
        &self,
        manifest: &PluginManifest,
        grants: &PluginGrants,
    ) -> Result<PluginGrants, CoreError> {
        validate_plugin_id(&manifest.id)
            .map_err(|msg| CoreError::InvalidInput(format!("插件 ID 无效：{msg}")))?;
        let mut network = BTreeMap::new();
        for host in &manifest.permissions.network_hosts {
            let mode = grants
                .network
                .get(host)
                .copied()
                .unwrap_or(GrantMode::Allow);
            network.insert(host.clone(), mode);
        }
        for host in grants.network.keys() {
            if !manifest.permissions.network_hosts.iter().any(|h| h == host) {
                return Err(CoreError::InvalidInput(format!(
                    "插件 {} 未在清单中声明网络主机 {host}，不能授权",
                    manifest.id
                )));
            }
        }
        let file_read = validate_file_grant(
            &manifest.id,
            "file_read",
            manifest.permissions.file_read,
            &grants.file_read,
        )?;
        let file_write = validate_file_grant(
            &manifest.id,
            "file_write",
            manifest.permissions.file_write,
            &grants.file_write,
        )?;
        let normalized = PluginGrants {
            network,
            file_read,
            file_write,
        };
        let json = serde_json::to_vec_pretty(&normalized)?;
        fs::create_dir_all(self.grants_dir())?;
        crate::write_file_atomic(&self.grants_path(&manifest.id), &json)?;
        Ok(normalized)
    }

    /// Write default grants if no file exists yet. Existing grants are kept.
    pub fn ensure_defaults(&self, manifest: &PluginManifest) -> Result<PluginGrants, CoreError> {
        let path = self.grants_path(&manifest.id);
        if path.exists() {
            Ok(self.load(manifest))
        } else {
            let defaults = PluginGrants::defaults_for(manifest);
            self.save(manifest, &defaults)
        }
    }

    /// Delete the grants file for a plugin (used on uninstall).
    pub fn remove_plugin_data(&self, plugin_id: &str) {
        let path = self.grants_path(plugin_id);
        if let Err(err) = fs::remove_file(&path) {
            let _ = err;
        }
    }

    /// Save grants and record an audit entry.
    pub fn save_audited(
        &self,
        manifest: &PluginManifest,
        grants: &PluginGrants,
        audit: Option<&AuditLog>,
    ) -> Result<PluginGrants, CoreError> {
        let saved = self.save(manifest, grants)?;
        if let Some(audit) = audit {
            let summary = format!(
                "network={}; file_read={}({}); file_write={}({})",
                saved
                    .network
                    .iter()
                    .map(|(h, m)| format!("{h}:{}", m.as_str()))
                    .collect::<Vec<_>>()
                    .join(","),
                saved.file_read.mode.as_str(),
                saved.file_read.directories.len(),
                saved.file_write.mode.as_str(),
                saved.file_write.directories.len()
            );
            audit.record(
                AuditEntry::new(&manifest.id, "grants", &manifest.id, "ok").with_detail(summary),
            );
        }
        Ok(saved)
    }
}

fn normalize_file_grant(grant: FileGrant) -> FileGrant {
    let mut directories: Vec<String> = Vec::new();
    if grant.mode == GrantMode::Allow {
        for dir in grant.directories {
            let dir = dir.trim().to_string();
            if !dir.is_empty() && !directories.iter().any(|d| d == &dir) {
                directories.push(dir);
            }
        }
    }
    FileGrant {
        mode: grant.mode,
        directories,
    }
}

fn validate_file_grant(
    plugin_id: &str,
    field: &str,
    declared: bool,
    grant: &FileGrant,
) -> Result<FileGrant, CoreError> {
    if !declared {
        if grant.mode == GrantMode::Allow {
            return Err(CoreError::InvalidInput(format!(
                "插件 {plugin_id} 未在清单中声明 {field} 权限，不能授权"
            )));
        }
        return Ok(FileGrant {
            mode: GrantMode::Deny,
            directories: Vec::new(),
        });
    }
    if grant.mode != GrantMode::Allow {
        if grant.mode == GrantMode::Ask && !declared {
            return Ok(FileGrant {
                mode: GrantMode::Deny,
                directories: Vec::new(),
            });
        }
        return Ok(FileGrant {
            mode: grant.mode,
            directories: Vec::new(),
        });
    }
    if grant.directories.is_empty() {
        return Err(CoreError::InvalidInput(format!(
            "插件 {plugin_id} 的 {field} 设为 Allow 时至少需要授权一个目录"
        )));
    }
    if grant.directories.len() > MAX_GRANT_DIRECTORIES {
        return Err(CoreError::InvalidInput(format!(
            "插件 {plugin_id} 的 {field} 授权目录过多（最多 {MAX_GRANT_DIRECTORIES} 个）"
        )));
    }
    let mut directories = Vec::new();
    for raw in &grant.directories {
        let canonical = validate_grant_directory(raw).map_err(|msg| {
            CoreError::InvalidInput(format!("{field} 授权目录无效（{raw}）：{msg}"))
        })?;
        let text = canonical.to_string_lossy().to_string();
        if !directories.iter().any(|d| d == &text) {
            directories.push(text);
        }
    }
    Ok(FileGrant {
        mode: GrantMode::Allow,
        directories,
    })
}

/// Validate and canonicalize a granted directory root. The directory must
/// already exist so symlink resolution is stable.
pub fn validate_grant_directory(raw: &str) -> Result<PathBuf, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("路径不能为空".into());
    }
    if raw.chars().count() > MAX_GRANT_DIR_CHARS {
        return Err(format!("路径过长（最多 {MAX_GRANT_DIR_CHARS} 个字符）"));
    }
    if raw.chars().any(|c| c.is_control() || c == '\0') {
        return Err("路径不能包含控制字符或空字符".into());
    }
    let path = Path::new(raw);
    if !path.is_absolute() {
        return Err("必须是绝对路径".into());
    }
    if path
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err("路径不能包含 ..".into());
    }
    let canonical = fs::canonicalize(path).map_err(|e| format!("目录不存在或无法访问：{e}"))?;
    let meta = fs::metadata(&canonical).map_err(|e| format!("无法读取目录信息：{e}"))?;
    if !meta.is_dir() {
        return Err("授权路径必须是目录".into());
    }
    Ok(canonical)
}

fn backup_corrupt(path: &Path) {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let dir = path.parent().unwrap_or(Path::new("."));
    let mut target = dir.join(format!("{name}.corrupt"));
    let mut serial = 2u32;
    while target.exists() && serial < 10_000 {
        target = dir.join(format!("{name}.corrupt.{serial}"));
        serial += 1;
    }
    let _ = fs::rename(path, target);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::manifest::parse_manifest;
    use serde_json::json;
    use tempfile::TempDir;

    fn manifest() -> PluginManifest {
        parse_manifest(
            &json!({
                "schema": crate::plugins::manifest::PLUGIN_SCHEMA,
                "id": "demo",
                "name": "Demo",
                "version": "1.0.0",
                "api_version": 2,
                "min_app_version": "0.6.0",
                "permissions": {
                    "network_hosts": ["example.com", "*.mock.test"],
                    "file_read": true,
                    "file_write": true
                }
            })
            .to_string(),
        )
        .unwrap()
    }

    #[test]
    fn defaults_and_save_roundtrip() {
        let dir = TempDir::new().unwrap();
        let store = PluginPermissionStore::new(dir.path());
        let manifest = manifest();
        let defaults = store.load(&manifest);
        assert_eq!(defaults.network_mode("example.com"), GrantMode::Allow);
        assert_eq!(defaults.network_mode("*.mock.test"), GrantMode::Allow);
        assert_eq!(defaults.file_read.mode, GrantMode::Ask);
        assert_eq!(defaults.file_write.mode, GrantMode::Ask);

        let allowed_dir = dir.path().join("out");
        fs::create_dir_all(&allowed_dir).unwrap();
        let mut grants = defaults.clone();
        grants.file_write = FileGrant {
            mode: GrantMode::Allow,
            directories: vec![allowed_dir.to_string_lossy().to_string()],
        };
        grants.network.insert("example.com".into(), GrantMode::Deny);
        let saved = store.save(&manifest, &grants).unwrap();
        assert_eq!(saved.network["example.com"], GrantMode::Deny);
        assert_eq!(saved.file_write.directories.len(), 1);
        let loaded = store.load(&manifest);
        assert_eq!(loaded.network["example.com"], GrantMode::Deny);
        assert_eq!(loaded.file_write.mode, GrantMode::Allow);
        assert_eq!(loaded.file_write.directories, saved.file_write.directories);
    }

    #[test]
    fn rejects_undeclared_changes_and_empty_allow_dirs() {
        let dir = TempDir::new().unwrap();
        let store = PluginPermissionStore::new(dir.path());
        let manifest = manifest();
        let mut grants = store.load(&manifest);
        grants.network.insert("evil.example".into(), GrantMode::Allow);
        assert!(store.save(&manifest, &grants).is_err());

        let mut grants = PluginGrants::defaults_for(&manifest);
        grants.file_read = FileGrant {
            mode: GrantMode::Allow,
            directories: vec![],
        };
        assert!(store.save(&manifest, &grants).is_err());

        grants.file_read = FileGrant {
            mode: GrantMode::Allow,
            directories: vec!["relative/path".into()],
        };
        assert!(store.save(&manifest, &grants).is_err());

        grants.file_read = FileGrant {
            mode: GrantMode::Allow,
            directories: vec![dir.path().join("missing").to_string_lossy().to_string()],
        };
        assert!(store.save(&manifest, &grants).is_err());
    }

    #[test]
    fn corrupt_grants_file_falls_back_to_defaults() {
        let dir = TempDir::new().unwrap();
        let store = PluginPermissionStore::new(dir.path());
        let manifest = manifest();
        fs::create_dir_all(store.grants_dir()).unwrap();
        fs::write(store.grants_path("demo"), "{not json").unwrap();
        let loaded = store.load(&manifest);
        assert_eq!(loaded.network_mode("example.com"), GrantMode::Allow);
        assert!(store.grants_dir().join("demo.json.corrupt").exists());
    }
}
