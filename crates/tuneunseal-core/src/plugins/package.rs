//! `.tupkg` package validation and installed-plugin management.
//!
//! A `.tupkg` is a ZIP archive with `plugin.json` and the entry wasm at the
//! root plus optional `icon.png`, `README.md` and `LICENSE`. Installation
//! always extracts into a hidden temporary directory next to the target and
//! only swaps it into `<data_dir>/plugins/<id>/` after every check passed.

use crate::model::Settings;
use crate::plugins::audit::{AuditEntry, AuditLog};
use crate::plugins::config::PluginConfigStore;
use crate::plugins::manifest::{
    is_plain_filename, parse_manifest, validate_plugin_id, PluginManifest, CAPABILITY_CLI,
    DEFAULT_ENTRY,
};
use crate::plugins::permissions::PluginPermissionStore;
use crate::plugins::runtime::validate_wasm_bytes;
use crate::CoreError;
use serde_json;
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Required package file extension.
pub const PACKAGE_EXTENSION: &str = "tupkg";
/// Maximum number of files inside a package (including directories entries).
pub const MAX_PACKAGE_FILES: usize = 64;
/// Maximum compressed package file size on disk.
pub const MAX_PACKAGE_BYTES: u64 = 64 * 1024 * 1024;
/// Maximum uncompressed size of any single file in a package.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// Maximum total uncompressed size of a package.
pub const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024;
/// Maximum size of `plugin.json`.
pub const MAX_MANIFEST_BYTES: u64 = 512 * 1024;
/// Optional root-level documentation/asset files.
pub const ALLOWED_OPTIONAL_FILES: &[&str] = &["icon.png", "README.md", "LICENSE"];
const MANIFEST_FILE: &str = "plugin.json";

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// State of an installed plugin directory as found by [`PluginManager::scan`].
#[derive(Clone, Debug, PartialEq)]
pub struct InstalledPlugin {
    /// Plugin ID for valid entries; directory name for broken entries.
    pub id: String,
    /// Directory under `<data_dir>/plugins/`.
    pub dir: PathBuf,
    /// Parsed manifest when valid.
    pub manifest: Option<PluginManifest>,
    /// Readable Chinese error when the directory is invalid.
    pub error: Option<String>,
    /// Enabled state from `settings.json` (default: enabled).
    pub enabled: bool,
}

impl InstalledPlugin {
    pub fn is_valid(&self) -> bool {
        self.manifest.is_some() && self.error.is_none()
    }

    pub fn is_duplicate_id(&self) -> bool {
        self.error
            .as_deref()
            .is_some_and(|e| e.starts_with("插件 ID 重复"))
    }
}

#[derive(Clone, Debug)]
pub struct PluginManager {
    data_dir: PathBuf,
    plugins_dir: PathBuf,
}

impl PluginManager {
    pub fn new(data_dir: impl Into<PathBuf>) -> Self {
        let data_dir = data_dir.into();
        let plugins_dir = data_dir.join("plugins");
        Self {
            data_dir,
            plugins_dir,
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn plugins_dir(&self) -> &Path {
        &self.plugins_dir
    }

    pub fn plugin_dir(&self, plugin_id: &str) -> PathBuf {
        self.plugins_dir.join(plugin_id)
    }

    /// Install a `.tupkg` from disk. Refuses to overwrite an existing plugin
    /// unless `allow_overwrite` is true (the caller must have asked the user).
    pub fn install_from_path(
        &self,
        package_path: &Path,
        allow_overwrite: bool,
    ) -> Result<PluginManifest, CoreError> {
        let ext_ok = package_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case(PACKAGE_EXTENSION));
        if !ext_ok {
            return Err(CoreError::InvalidInput(format!(
                "插件包扩展名必须为 .{PACKAGE_EXTENSION}"
            )));
        }
        let meta = fs::metadata(package_path).map_err(|e| {
            CoreError::InvalidInput(format!("无法读取插件包 {}：{e}", package_path.display()))
        })?;
        if !meta.is_file() {
            return Err(CoreError::InvalidInput("插件包路径不是文件".into()));
        }
        if meta.len() > MAX_PACKAGE_BYTES {
            return Err(CoreError::InvalidInput(format!(
                "插件包文件过大（{} 字节，上限 {} MB）",
                meta.len(),
                MAX_PACKAGE_BYTES / (1024 * 1024)
            )));
        }
        let bytes = fs::read(package_path)
            .map_err(|e| CoreError::InvalidInput(format!("读取插件包失败：{e}")))?;
        self.install_bytes(&bytes, allow_overwrite)
    }

    /// Read and validate a package's manifest for the install wizard without
    /// extracting or installing anything.
    pub fn preview_from_path(&self, package_path: &Path) -> Result<PluginManifest, CoreError> {
        let ext_ok = package_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case(PACKAGE_EXTENSION));
        if !ext_ok {
            return Err(CoreError::InvalidInput(format!(
                "插件包扩展名必须为 .{PACKAGE_EXTENSION}"
            )));
        }
        let meta = fs::metadata(package_path).map_err(|e| {
            CoreError::InvalidInput(format!("无法读取插件包 {}：{e}", package_path.display()))
        })?;
        if !meta.is_file() {
            return Err(CoreError::InvalidInput("插件包路径不是文件".into()));
        }
        if meta.len() > MAX_PACKAGE_BYTES {
            return Err(CoreError::InvalidInput(format!(
                "插件包文件过大（{} 字节，上限 {} MB）",
                meta.len(),
                MAX_PACKAGE_BYTES / (1024 * 1024)
            )));
        }
        let bytes = fs::read(package_path)
            .map_err(|e| CoreError::InvalidInput(format!("读取插件包失败：{e}")))?;
        self.preview_bytes(&bytes)
    }

    /// Validate a package manifest from raw archive bytes without installing.
    pub fn preview_bytes(&self, bytes: &[u8]) -> Result<PluginManifest, CoreError> {
        if bytes.len() > MAX_PACKAGE_BYTES as usize {
            return Err(CoreError::InvalidInput(format!(
                "插件包文件过大（上限 {} MB）",
                MAX_PACKAGE_BYTES / (1024 * 1024)
            )));
        }
        if bytes.len() < 4 || &bytes[..2] != b"PK" {
            return Err(CoreError::InvalidInput(
                "插件包不是有效的 ZIP 容器（文件头不是 PK）".into(),
            ));
        }
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| CoreError::InvalidInput(format!("插件包不是有效的 ZIP 文件：{e}")))?;
        if archive.len() > MAX_PACKAGE_FILES {
            return Err(CoreError::InvalidInput(format!(
                "插件包文件数量过多（{} 个，上限 {MAX_PACKAGE_FILES} 个）",
                archive.len()
            )));
        }
        let mut manifest_text: Option<String> = None;
        for index in 0..archive.len() {
            let file = archive
                .by_index(index)
                .map_err(|e| CoreError::InvalidInput(format!("读取插件包条目失败：{e}")))?;
            let name = file.name().to_string();
            validate_entry_name(&name)?;
            if file.is_dir() || name.ends_with('/') {
                return Err(CoreError::InvalidInput(format!(
                    "插件包不允许包含目录条目：{name}"
                )));
            }
            if name == MANIFEST_FILE {
                if file.size() > MAX_MANIFEST_BYTES {
                    return Err(CoreError::InvalidInput(format!(
                        "插件清单 plugin.json 过大（上限 {} KB）",
                        MAX_MANIFEST_BYTES / 1024
                    )));
                }
                let mut buf = String::new();
                file.take(MAX_MANIFEST_BYTES + 1)
                    .read_to_string(&mut buf)
                    .map_err(|e| CoreError::InvalidInput(format!("读取 plugin.json 失败：{e}")))?;
                if buf.len() as u64 > MAX_MANIFEST_BYTES {
                    return Err(CoreError::InvalidInput(format!(
                        "插件清单 plugin.json 过大（上限 {} KB）",
                        MAX_MANIFEST_BYTES / 1024
                    )));
                }
                manifest_text = Some(buf);
            }
        }
        let manifest_text = manifest_text
            .ok_or_else(|| CoreError::InvalidInput("插件包缺少根目录的 plugin.json".into()))?;
        let manifest = parse_manifest(&manifest_text)?;
        self.check_cli_conflicts(&manifest)?;
        Ok(manifest)
    }

    /// Validate and install a `.tupkg` archive from memory.
    pub fn install_bytes(
        &self,
        bytes: &[u8],
        allow_overwrite: bool,
    ) -> Result<PluginManifest, CoreError> {
        if bytes.len() as u64 > MAX_PACKAGE_BYTES {
            return Err(CoreError::InvalidInput(format!(
                "插件包文件过大（上限 {} MB）",
                MAX_PACKAGE_BYTES / (1024 * 1024)
            )));
        }
        if bytes.len() < 4 || &bytes[..2] != b"PK" {
            return Err(CoreError::InvalidInput(
                "插件包不是有效的 ZIP 容器（文件头不是 PK）".into(),
            ));
        }

        // Inspect metadata + manifest without extracting anything yet.
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| CoreError::InvalidInput(format!("插件包不是有效的 ZIP 文件：{e}")))?;
        if archive.len() > MAX_PACKAGE_FILES {
            return Err(CoreError::InvalidInput(format!(
                "插件包文件数量过多（{} 个，上限 {MAX_PACKAGE_FILES} 个）",
                archive.len()
            )));
        }
        if archive.is_empty() {
            return Err(CoreError::InvalidInput("插件包为空".into()));
        }

        let mut names: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut total_declared: u64 = 0;
        let mut manifest_bytes: Option<Vec<u8>> = None;

        for index in 0..archive.len() {
            let file = archive
                .by_index(index)
                .map_err(|e| CoreError::InvalidInput(format!("读取插件包条目失败：{e}")))?;
            let name = file.name().to_string();
            validate_entry_name(&name)?;
            if file.is_symlink()
                || file
                    .unix_mode()
                    .is_some_and(|mode| mode & 0o170000 == 0o120000)
            {
                return Err(CoreError::InvalidInput(format!(
                    "插件包不允许包含符号链接：{name}"
                )));
            }
            if file.is_dir() || name.ends_with('/') {
                return Err(CoreError::InvalidInput(format!(
                    "插件包不允许包含目录条目：{name}"
                )));
            }
            let key = name.to_ascii_lowercase();
            if !seen.insert(key) {
                return Err(CoreError::InvalidInput(format!(
                    "插件包包含重复条目：{name}"
                )));
            }
            let size = file.size();
            if size > MAX_FILE_BYTES {
                return Err(CoreError::InvalidInput(format!(
                    "插件包文件 {name} 超过单文件大小上限（{} MB）",
                    MAX_FILE_BYTES / (1024 * 1024)
                )));
            }
            total_declared = total_declared.checked_add(size).ok_or_else(|| {
                CoreError::InvalidInput(format!(
                    "插件包解压后总大小超过上限（{} MB）",
                    MAX_TOTAL_BYTES / (1024 * 1024)
                ))
            })?;
            if total_declared > MAX_TOTAL_BYTES {
                return Err(CoreError::InvalidInput(format!(
                    "插件包解压后总大小超过上限（{} MB）",
                    MAX_TOTAL_BYTES / (1024 * 1024)
                )));
            }
            if name == MANIFEST_FILE {
                if size > MAX_MANIFEST_BYTES {
                    return Err(CoreError::InvalidInput(format!(
                        "插件清单 plugin.json 过大（上限 {} KB）",
                        MAX_MANIFEST_BYTES / 1024
                    )));
                }
                let mut buf = Vec::new();
                file.take(MAX_MANIFEST_BYTES + 1)
                    .read_to_end(&mut buf)
                    .map_err(|e| CoreError::InvalidInput(format!("读取 plugin.json 失败：{e}")))?;
                if buf.len() as u64 > MAX_MANIFEST_BYTES {
                    return Err(CoreError::InvalidInput(format!(
                        "插件清单 plugin.json 过大（上限 {} KB）",
                        MAX_MANIFEST_BYTES / 1024
                    )));
                }
                manifest_bytes = Some(buf);
            }
            names.push(name);
        }

        let manifest_bytes = manifest_bytes
            .ok_or_else(|| CoreError::InvalidInput("插件包缺少根目录的 plugin.json".into()))?;
        let manifest_text = String::from_utf8(manifest_bytes)
            .map_err(|_| CoreError::InvalidInput("plugin.json 不是有效的 UTF-8 文本".into()))?;
        let manifest = parse_manifest(&manifest_text)?;
        self.check_cli_conflicts(&manifest)?;

        let entry = manifest.entry.clone();
        if !names.iter().any(|n| n == &entry) {
            return Err(CoreError::InvalidInput(format!(
                "插件包缺少入口文件：{entry}"
            )));
        }
        let mut allowed: HashSet<String> = HashSet::new();
        allowed.insert(MANIFEST_FILE.to_string());
        allowed.insert(entry.clone());
        for optional in ALLOWED_OPTIONAL_FILES {
            allowed.insert((*optional).to_string());
        }
        if let Some(icon) = &manifest.icon {
            allowed.insert(icon.clone());
        }
        for name in &names {
            if !allowed.contains(name) {
                return Err(CoreError::InvalidInput(format!(
                    "插件包包含不允许的根目录文件：{name}（仅允许 plugin.json、{entry}、icon.png、README.md、LICENSE）"
                )));
            }
        }
        if let Some(icon) = &manifest.icon {
            if !names.iter().any(|n| n == icon) {
                return Err(CoreError::InvalidInput(format!(
                    "插件清单声明了 icon {icon}，但插件包中不存在该文件"
                )));
            }
        }

        // Extract into a hidden temporary directory inside plugins_dir.
        fs::create_dir_all(&self.plugins_dir).map_err(|e| {
            CoreError::Io(std::io::Error::new(
                e.kind(),
                format!("创建插件目录失败：{e}"),
            ))
        })?;
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp_name = format!(
            ".tmp-{}-{}-{seq}",
            std::process::id(),
            crate::model::now_ms()
        );
        let tmp_path = self.plugins_dir.join(tmp_name);
        fs::create_dir(&tmp_path)
            .map_err(|e| CoreError::Io(std::io::Error::new(e.kind(), format!("创建临时目录失败：{e}"))))?;
        let mut temp = TempDir::new(tmp_path);

        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| CoreError::InvalidInput(format!("插件包不是有效的 ZIP 文件：{e}")))?;
        let mut actual_total: u64 = 0;
        for index in 0..archive.len() {
            let mut file = archive
                .by_index(index)
                .map_err(|e| CoreError::InvalidInput(format!("读取插件包条目失败：{e}")))?;
            let name = file.name().to_string();
            validate_entry_name(&name)?;
            if name == MANIFEST_FILE {
                continue;
            }
            let dest = temp.path().join(&name);
            if name == entry {
                let wasm = read_entry_limited(&mut file, MAX_FILE_BYTES)?;
                actual_total = actual_total
                    .checked_add(wasm.len() as u64)
                    .filter(|t| *t <= MAX_TOTAL_BYTES)
                    .ok_or_else(|| {
                        CoreError::InvalidInput(format!(
                            "插件包解压后总大小超过上限（{} MB）",
                            MAX_TOTAL_BYTES / (1024 * 1024)
                        ))
                    })?;
                validate_wasm_bytes(&wasm)?;
                write_new_file(&dest, &wasm)?;
            } else {
                let bytes = read_entry_limited(&mut file, MAX_FILE_BYTES)?;
                actual_total = actual_total
                    .checked_add(bytes.len() as u64)
                    .filter(|t| *t <= MAX_TOTAL_BYTES)
                    .ok_or_else(|| {
                        CoreError::InvalidInput(format!(
                            "插件包解压后总大小超过上限（{} MB）",
                            MAX_TOTAL_BYTES / (1024 * 1024)
                        ))
                    })?;
                write_new_file(&dest, &bytes)?;
            }
        }
        let manifest_out = serde_json::to_vec_pretty(&manifest)
            .map_err(|e| CoreError::Other(format!("序列化插件清单失败：{e}")))?;
        write_new_file(&temp.path().join(MANIFEST_FILE), &manifest_out)?;

        // Atomically move the validated directory into place.
        let target = self.plugin_dir(&manifest.id);
        let mut backup: Option<PathBuf> = None;
        if target.exists() {
            if !allow_overwrite {
                return Err(CoreError::InvalidInput(format!(
                    "插件 {} 已安装；如需覆盖请确认后再安装",
                    manifest.id
                )));
            }
            let backup_name = format!(
                ".backup-{}-{}-{seq}",
                manifest.id,
                std::process::id()
            );
            let backup_path = self.plugins_dir.join(backup_name);
            fs::rename(&target, &backup_path).map_err(|e| {
                CoreError::Io(std::io::Error::new(
                    e.kind(),
                    format!("备份已安装插件失败：{e}"),
                ))
            })?;
            backup = Some(backup_path);
        }
        let tmp_for_rename = temp.take();
        if let Err(err) = fs::rename(&tmp_for_rename, &target) {
            if let Some(backup_path) = &backup {
                // Roll back so the previous installation stays intact.
                let _ = fs::rename(backup_path, &target);
            }
            let _ = fs::remove_dir_all(&tmp_for_rename);
            return Err(CoreError::Io(std::io::Error::new(
                err.kind(),
                format!("安装插件失败：{err}"),
            )));
        }
        if let Some(backup_path) = backup {
            remove_path(&backup_path);
        }
        // Create default grants (or merge newly declared hosts into existing
        // grants on upgrade). The install wizard then saves the user's
        // explicit choices via PluginPermissionStore::save.
        let perm_store = PluginPermissionStore::new(&self.data_dir);
        if perm_store.grants_path(&manifest.id).exists() {
            let merged = perm_store.load(&manifest);
            let _ = perm_store.save(&manifest, &merged);
        } else {
            let _ = perm_store.ensure_defaults(&manifest);
        }
        AuditLog::new(&self.data_dir).record(
            AuditEntry::new(&manifest.id, "install", &manifest.id, "ok")
                .with_detail(format!("version {}", manifest.version)),
        );
        Ok(manifest)
    }

    /// Reject a package whose CLI command names collide with another
    /// installed plugin's commands. Built-in command conflicts are already
    /// rejected by manifest validation.
    fn check_cli_conflicts(&self, manifest: &PluginManifest) -> Result<(), CoreError> {
        if !manifest.has_capability(CAPABILITY_CLI) {
            return Ok(());
        }
        let Some(cli) = &manifest.cli else {
            return Ok(());
        };
        let entries = match fs::read_dir(&self.plugins_dir) {
            Ok(entries) => entries,
            Err(_) => return Ok(()),
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || name == manifest.id {
                continue;
            }
            let path = entry.path();
            let Ok(other) = read_installed_manifest(&path) else {
                continue;
            };
            let Some(other_cli) = &other.cli else {
                continue;
            };
            for command in &cli.commands {
                if other_cli.commands.iter().any(|c| c.name == command.name) {
                    return Err(CoreError::InvalidInput(format!(
                        "CLI 命令名冲突：{} 已被插件 {} 使用，请先停用或卸载该插件",
                        command.name, other.id
                    )));
                }
            }
        }
        Ok(())
    }

    /// Remove an installed plugin directory plus its config, secrets and
    /// permission grants. The audit log keeps an uninstall record.
    pub fn uninstall(&self, plugin_id: &str) -> Result<(), CoreError> {
        validate_plugin_id(plugin_id)
            .map_err(|msg| CoreError::InvalidInput(format!("插件 ID 无效：{msg}")))?;
        let dir = self.plugin_dir(plugin_id);
        if !dir.exists() {
            return Err(CoreError::NotFound(format!("插件 {plugin_id} 未安装")));
        }
        let meta = fs::symlink_metadata(&dir)
            .map_err(|e| CoreError::Io(std::io::Error::new(e.kind(), format!("读取插件目录失败：{e}"))))?;
        if meta.file_type().is_symlink() || meta.is_file() {
            fs::remove_file(&dir)?;
        } else {
            fs::remove_dir_all(&dir)?;
        }
        PluginConfigStore::new(&self.data_dir).remove_plugin_data(plugin_id);
        PluginPermissionStore::new(&self.data_dir).remove_plugin_data(plugin_id);
        AuditLog::new(&self.data_dir).record(AuditEntry::new(
            plugin_id,
            "uninstall",
            plugin_id,
            "ok",
        ));
        Ok(())
    }

    /// Scan `<data_dir>/plugins/*` and return valid plugins, invalid directories
    /// and duplicate-ID errors, with the enabled flag applied from `settings`.
    pub fn scan(&self, settings: &Settings) -> Vec<InstalledPlugin> {
        let mut out: Vec<InstalledPlugin> = Vec::new();
        let entries = match fs::read_dir(&self.plugins_dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return out,
            Err(e) => {
                out.push(InstalledPlugin {
                    id: "plugins".into(),
                    dir: self.plugins_dir.clone(),
                    manifest: None,
                    error: Some(format!("读取插件目录失败：{e}")),
                    enabled: false,
                });
                return out;
            }
        };
        let mut seen_valid_ids: HashSet<String> = HashSet::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let enabled = settings.is_plugin_enabled(&name);
            let meta = match fs::symlink_metadata(&path) {
                Ok(meta) => meta,
                Err(e) => {
                    out.push(InstalledPlugin {
                        id: name,
                        dir: path,
                        manifest: None,
                        error: Some(format!("无法读取插件目录：{e}")),
                        enabled,
                    });
                    continue;
                }
            };
            if meta.file_type().is_symlink() || !meta.is_dir() {
                out.push(InstalledPlugin {
                    id: name,
                    dir: path,
                    manifest: None,
                    error: Some("不是有效的插件目录".into()),
                    enabled,
                });
                continue;
            }
            match read_installed_manifest(&path) {
                Ok(manifest) => {
                    if name != manifest.id {
                        let message = format!(
                            "插件目录名与插件 ID 不一致（目录 {name}，清单 {}）",
                            manifest.id
                        );
                        out.push(InstalledPlugin {
                            id: name,
                            dir: path,
                            manifest: None,
                            error: Some(message),
                            enabled,
                        });
                        continue;
                    }
                    if !seen_valid_ids.insert(manifest.id.clone()) {
                        out.push(InstalledPlugin {
                            id: manifest.id.clone(),
                            dir: path,
                            manifest: None,
                            error: Some(format!("插件 ID 重复：{}", manifest.id)),
                            enabled,
                        });
                        continue;
                    }
                    out.push(InstalledPlugin {
                        id: manifest.id.clone(),
                        dir: path,
                        manifest: Some(manifest),
                        error: None,
                        enabled,
                    });
                }
                Err(error) => {
                    out.push(InstalledPlugin {
                        id: name,
                        dir: path,
                        manifest: None,
                        error: Some(error),
                        enabled,
                    });
                }
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id).then(a.dir.cmp(&b.dir)));
        out
    }

    /// Read an installed plugin's manifest and WASM bytes (used when loading
    /// an enabled plugin into a runtime).
    pub fn load_wasm(&self, plugin_id: &str) -> Result<(PluginManifest, Vec<u8>), CoreError> {
        validate_plugin_id(plugin_id)
            .map_err(|msg| CoreError::InvalidInput(format!("插件 ID 无效：{msg}")))?;
        let dir = self.plugin_dir(plugin_id);
        if !dir.is_dir() {
            return Err(CoreError::NotFound(format!("插件 {plugin_id} 未安装")));
        }
        let manifest = read_installed_manifest(&dir).map_err(CoreError::InvalidInput)?;
        let entry_path = dir.join(&manifest.entry);
        let meta = fs::symlink_metadata(&entry_path).map_err(|e| {
            CoreError::NotFound(format!("读取插件入口 {} 失败：{e}", manifest.entry))
        })?;
        if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
            return Err(CoreError::InvalidInput(format!(
                "插件入口 {} 无效或过大",
                manifest.entry
            )));
        }
        let wasm = fs::read(&entry_path)
            .map_err(|e| CoreError::InvalidInput(format!("读取插件入口失败：{e}")))?;
        validate_wasm_bytes(&wasm)?;
        Ok((manifest, wasm))
    }
}

fn read_installed_manifest(dir: &Path) -> Result<PluginManifest, String> {
    let manifest_path = dir.join(MANIFEST_FILE);
    let meta = fs::symlink_metadata(&manifest_path)
        .map_err(|e| format!("缺少有效的 plugin.json：{e}"))?;
    if !meta.is_file() || meta.len() > MAX_MANIFEST_BYTES {
        return Err("plugin.json 不是有效的文件或过大".into());
    }
    let bytes = fs::read(&manifest_path)
        .map_err(|e| format!("读取 plugin.json 失败：{e}"))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| "plugin.json 不是有效的 UTF-8 文本".to_string())?;
    let manifest = parse_manifest(&text).map_err(|e| e.to_string())?;
    let entry_path = dir.join(&manifest.entry);
    let entry_meta = fs::symlink_metadata(&entry_path)
        .map_err(|_| format!("缺少插件入口文件：{}", manifest.entry))?;
    if entry_meta.file_type().is_symlink() || !entry_meta.is_file() {
        return Err(format!("插件入口文件无效：{}", manifest.entry));
    }
    if entry_meta.len() > MAX_FILE_BYTES {
        return Err(format!("插件入口文件过大：{}", manifest.entry));
    }
    Ok(manifest)
}

fn validate_entry_name(name: &str) -> Result<(), CoreError> {
    if name.is_empty()
        || name.contains('\\')
        || name.starts_with('/')
        || name.contains(':')
        || name.split('/').any(|part| part == ".." || part == ".")
        || !is_plain_filename(name)
    {
        return Err(CoreError::InvalidInput(format!(
            "插件包包含非法路径：{name}（只允许根目录文件，禁止绝对路径、.. 和子目录）"
        )));
    }
    Ok(())
}

fn read_entry_limited<R: Read>(reader: &mut R, max: u64) -> Result<Vec<u8>, CoreError> {
    let mut buf = Vec::new();
    reader
        .take(max + 1)
        .read_to_end(&mut buf)
        .map_err(|e| CoreError::InvalidInput(format!("解压插件包条目失败：{e}")))?;
    if buf.len() as u64 > max {
        return Err(CoreError::InvalidInput(format!(
            "插件包条目解压后超过大小上限（{} MB）",
            max / (1024 * 1024)
        )));
    }
    Ok(buf)
}

fn write_new_file(path: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| CoreError::Io(std::io::Error::new(e.kind(), format!("创建插件文件失败：{e}"))))?;
    use std::io::Write;
    file.write_all(bytes)
        .map_err(|e| CoreError::Io(std::io::Error::new(e.kind(), format!("写入插件文件失败：{e}"))))?;
    Ok(())
}

fn remove_path(path: &Path) {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => {
            let _ = fs::remove_dir_all(path);
        }
        Ok(_) => {
            let _ = fs::remove_file(path);
        }
        Err(_) => {}
    }
}

struct TempDir {
    path: Option<PathBuf>,
}

impl TempDir {
    fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    fn path(&self) -> &Path {
        self.path.as_deref().expect("temp dir present")
    }

    fn take(&mut self) -> PathBuf {
        self.path.take().expect("temp dir present")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Some(path) = self.path.take() {
            let _ = fs::remove_dir_all(path);
        }
    }
}

/// Default entry filename used when a manifest omits `entry`.
pub fn default_entry_name() -> &'static str {
    DEFAULT_ENTRY
}
