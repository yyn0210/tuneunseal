//! Host-mediated file read/write/list API for plugins.
//!
//! Guest import: `tuneunseal.file_request(ptr, len) -> i32` with a JSON
//! request envelope. Every operation is checked against the plugin's
//! persisted grants, directory normalization, canonical-path containment,
//! and written to the audit log. Symlink escapes and `..` traversal are
//! rejected.

use crate::plugins::audit::{AuditEntry, AuditLog};
use crate::plugins::manifest::PluginManifest;
use crate::plugins::permissions::{
    FileGrant, GrantMode, PermissionPrompter, PermissionRequest, PluginGrants,
};
use crate::plugins::PluginErrorInfo;
use serde::Deserialize;
use serde_json::{json, Value};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Maximum raw bytes read or written by one plugin file operation.
pub const MAX_FILE_IO_BYTES: usize = 16 * 1024 * 1024;
/// Maximum entries returned by one `list` operation.
pub const MAX_LIST_ENTRIES: usize = 500;
/// Maximum path length accepted by a file request.
pub const MAX_PATH_CHARS: usize = 1024;

#[derive(Debug, Deserialize)]
struct FileRequest {
    op: String,
    path: String,
    #[serde(default)]
    content_base64: Option<String>,
}

fn err(code: &str, message: impl Into<String>) -> PluginErrorInfo {
    PluginErrorInfo {
        code: code.to_string(),
        message: message.into(),
    }
}

fn management_hint(plugin_id: &str, action: &str, target: &str) -> String {
    format!(
        "插件 {plugin_id} 请求{action} {target} 尚未授权；请在 TuneUnseal 的「设置 → 插件管理」中调整该插件的文件权限后重试"
    )
}

fn audit(
    audit: Option<&AuditLog>,
    plugin_id: &str,
    event: &str,
    target: &str,
    decision: &str,
    detail: Option<&str>,
) {
    if let Some(audit) = audit {
        let mut entry = AuditEntry::new(plugin_id, event, target, decision);
        if let Some(detail) = detail {
            entry = entry.with_detail(detail);
        }
        audit.record(entry);
    }
}

/// Lexically validate a request path: absolute, no `..`, bounded length,
/// no control characters. Returns a path with redundant `.` removed.
fn normalize_request_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("路径不能为空".into());
    }
    if trimmed.chars().count() > MAX_PATH_CHARS {
        return Err(format!("路径过长（最多 {MAX_PATH_CHARS} 个字符）"));
    }
    if trimmed.chars().any(|c| c.is_control() || c == '\0') {
        return Err("路径不能包含控制字符或空字符".into());
    }
    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return Err("路径必须是绝对路径".into());
    }
    if path
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err("路径不能包含 ..".into());
    }
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
            Component::RootDir => normalized.push(component.as_os_str()),
            Component::CurDir => {}
            Component::Normal(part) => normalized.push(part),
            Component::ParentDir => return Err("路径不能包含 ..".into()),
        }
    }
    Ok(normalized)
}

fn is_within(root: &Path, target: &Path) -> bool {
    target.starts_with(root)
}

/// Resolve an existing path for read/list, returning the canonical path.
fn canonical_existing(path: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(path).map_err(|e| format!("文件不存在或无法访问：{e}"))
}

/// Resolve an existing ancestor of `path` and keep the non-existing suffix.
/// Returns `(existing_ancestor_canonical, unresolved_relative_suffix)`.
fn canonical_ancestor(path: &Path) -> Result<(PathBuf, PathBuf), String> {
    let mut current = path.to_path_buf();
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if current.exists() || fs::symlink_metadata(&current).is_ok() {
            let canonical = fs::canonicalize(&current)
                .map_err(|e| format!("路径无法访问（可能为失效符号链接）：{e}"))?;
            let relative: PathBuf = suffix.iter().rev().collect();
            return Ok((canonical, relative));
        }
        let Some(name) = current.file_name().map(|n| n.to_os_string()) else {
            return Err("路径缺少有效的根目录".into());
        };
        suffix.push(name);
        if !current.pop() {
            return Err("路径无效".into());
        }
    }
}

/// Check whether `path` (which may not exist for writes) stays within one of
/// the canonical granted roots. Rejects existing symlink leaves for writes.
fn resolve_in_scope(
    roots: &[PathBuf],
    path: &Path,
    for_write: bool,
) -> Result<PathBuf, PluginErrorInfo> {
    if for_write {
        if let Ok(meta) = fs::symlink_metadata(path) {
            if meta.file_type().is_symlink() {
                return Err(err(
                    "path_not_allowed",
                    "不允许写入符号链接目标，请选择普通文件路径",
                ));
            }
        }
    }
    let resolved = if for_write {
        let (ancestor, suffix) = canonical_ancestor(path)
            .map_err(|msg| err("path_not_allowed", msg))?;
        if suffix
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(err("path_not_allowed", "路径包含非法片段"));
        }
        ancestor.join(&suffix)
    } else {
        canonical_existing(path).map_err(|msg| err("file_not_found", msg))?
    };
    if roots.iter().any(|root| is_within(root, &resolved)) {
        Ok(resolved)
    } else {
        Err(err(
            "path_not_allowed",
            "路径不在已授权的目录范围内",
        ))
    }
}

fn load_roots(grant: &FileGrant) -> Vec<PathBuf> {
    grant
        .directories
        .iter()
        .filter_map(|dir| fs::canonicalize(dir).ok())
        .collect()
}

/// Execute one file host request envelope. `grants` must already reflect the
/// current persisted grants for the plugin.
pub fn execute_file_request(
    manifest: &PluginManifest,
    grants: &PluginGrants,
    prompt: Option<&PermissionPrompter>,
    audit_log: Option<&AuditLog>,
    request_json: &str,
) -> Result<Value, PluginErrorInfo> {
    let plugin_id = manifest.id.as_str();
    let request: FileRequest = serde_json::from_str(request_json)
        .map_err(|e| err("invalid_request", format!("文件请求格式无效：{e}")))?;
    let op = request.op.trim().to_ascii_lowercase();
    let (event, for_write, declared, grant) = match op.as_str() {
        "read" => (
            "file_read",
            false,
            manifest.permissions.file_read,
            &grants.file_read,
        ),
        "list" => (
            "file_list",
            false,
            manifest.permissions.file_read,
            &grants.file_read,
        ),
        "write" => (
            "file_write",
            true,
            manifest.permissions.file_write,
            &grants.file_write,
        ),
        other => {
            audit(
                audit_log,
                plugin_id,
                "file",
                &request.path,
                "error",
                Some(&format!("unsupported op {other}")),
            );
            return Err(err(
                "invalid_request",
                format!("不支持的文件操作：{other}（仅支持 read/write/list）"),
            ));
        }
    };
    let action = match op.as_str() {
        "read" => "读取文件",
        "list" => "列出目录",
        _ => "写入文件",
    };
    let normalized = match normalize_request_path(&request.path) {
        Ok(path) => path,
        Err(msg) => {
            audit(
                audit_log,
                plugin_id,
                event,
                &request.path,
                "deny",
                Some(&msg),
            );
            return Err(err("path_not_allowed", format!("路径无效：{msg}")));
        }
    };
    let target_text = normalized.to_string_lossy().to_string();

    if !declared {
        audit(
            audit_log,
            plugin_id,
            event,
            &target_text,
            "deny",
            Some("not declared"),
        );
        return Err(err(
            "permission_denied",
            format!(
                "插件 {plugin_id} 未在清单中声明 {} 权限",
                if for_write { "file_write" } else { "file_read" }
            ),
        ));
    }

    // Resolve the concrete path for the operation.
    let resolved = match grant.mode {
        GrantMode::Allow => {
            let roots = load_roots(grant);
            match resolve_in_scope(&roots, &normalized, for_write) {
                Ok(path) => {
                    audit(audit_log, plugin_id, event, &target_text, "allow", None);
                    path
                }
                Err(e) => {
                    audit(
                        audit_log,
                        plugin_id,
                        event,
                        &target_text,
                        "deny",
                        Some(&e.message),
                    );
                    return Err(err(
                        &e.code,
                        format!("{}（如需调整授权，请前往「设置 → 插件管理」）", e.message),
                    ));
                }
            }
        }
        GrantMode::Deny => {
            audit(audit_log, plugin_id, event, &target_text, "deny", None);
            return Err(err(
                "permission_denied",
                management_hint(plugin_id, action, &target_text),
            ));
        }
        GrantMode::Ask => {
            // Prompt with the canonical path when it exists so the user sees
            // exactly which file would be accessed.
            let display_path = if for_write {
                canonical_ancestor(&normalized)
                    .map(|(ancestor, suffix)| ancestor.join(suffix))
                    .unwrap_or_else(|_| normalized.clone())
            } else {
                canonical_existing(&normalized).unwrap_or_else(|_| normalized.clone())
            };
            let display_text = display_path.to_string_lossy().to_string();
            let permission_request = if for_write {
                PermissionRequest::FileWrite {
                    plugin_id: plugin_id.to_string(),
                    path: display_text.clone(),
                }
            } else {
                PermissionRequest::FileRead {
                    plugin_id: plugin_id.to_string(),
                    path: display_text.clone(),
                }
            };
            let allowed = match prompt {
                Some(prompter) => prompter(&permission_request),
                None => {
                    audit(
                        audit_log,
                        plugin_id,
                        event,
                        &display_text,
                        "deny",
                        Some("permission_required"),
                    );
                    return Err(err(
                        "permission_required",
                        management_hint(plugin_id, action, &display_text),
                    ));
                }
            };
            if !allowed {
                audit(
                    audit_log,
                    plugin_id,
                    event,
                    &display_text,
                    "deny",
                    Some("user denied"),
                );
                return Err(err(
                    "permission_denied",
                    format!("用户拒绝了插件 {plugin_id} {action} {display_text} 的请求"),
                ));
            }
            if for_write {
                if let Ok(meta) = fs::symlink_metadata(&display_path) {
                    if meta.file_type().is_symlink() {
                        audit(
                            audit_log,
                            plugin_id,
                            event,
                            &display_text,
                            "deny",
                            Some("symlink leaf rejected"),
                        );
                        return Err(err(
                            "path_not_allowed",
                            "不允许写入符号链接目标，请选择普通文件路径",
                        ));
                    }
                }
                if !display_path
                    .parent()
                    .map(|parent| parent.is_dir())
                    .unwrap_or(false)
                {
                    audit(
                        audit_log,
                        plugin_id,
                        event,
                        &display_text,
                        "deny",
                        Some("parent directory missing"),
                    );
                    return Err(err(
                        "path_not_allowed",
                        "目标目录不存在；如使用目录授权模式，宿主会在授权目录内自动创建子目录",
                    ));
                }
            }
            audit(
                audit_log,
                plugin_id,
                event,
                &display_text,
                "ask_allowed",
                None,
            );
            display_path
        }
    };

    match op.as_str() {
        "read" => {
            let meta = fs::metadata(&resolved)
                .map_err(|e| err("file_not_found", format!("无法读取文件信息：{e}")))?;
            if !meta.is_file() {
                return Err(err("file_error", "目标不是普通文件"));
            }
            if meta.len() > MAX_FILE_IO_BYTES as u64 {
                return Err(err(
                    "file_too_large",
                    format!(
                        "文件过大（{} 字节，上限 {} MB）",
                        meta.len(),
                        MAX_FILE_IO_BYTES / (1024 * 1024)
                    ),
                ));
            }
            let bytes = fs::read(&resolved)
                .map_err(|e| err("file_error", format!("读取文件失败：{e}")))?;
            Ok(json!({
                "content_base64": base64_encode(&bytes),
                "size": bytes.len(),
            }))
        }
        "write" => {
            let encoded = request
                .content_base64
                .as_deref()
                .ok_or_else(|| err("invalid_request", "write 请求缺少字符串字段 content_base64"))?;
            let bytes = base64_decode(encoded)
                .ok_or_else(|| err("invalid_request", "content_base64 不是有效的 Base64 数据"))?;
            if bytes.len() > MAX_FILE_IO_BYTES {
                return Err(err(
                    "file_too_large",
                    format!(
                        "写入内容过大（{} 字节，上限 {} MB）",
                        bytes.len(),
                        MAX_FILE_IO_BYTES / (1024 * 1024)
                    ),
                ));
            }
            let parent = resolved
                .parent()
                .ok_or_else(|| err("path_not_allowed", "写入路径缺少父目录"))?;
            if !parent.is_dir() {
                // Only Allow-mode writes may create directories, and only
                // after re-validating the parent stays inside granted roots.
                if grant.mode != GrantMode::Allow {
                    return Err(err("path_not_allowed", "目标目录不存在"));
                }
                fs::create_dir_all(parent)
                    .map_err(|e| err("file_error", format!("创建目录失败：{e}")))?;
                let roots = load_roots(grant);
                let canonical_parent = fs::canonicalize(parent)
                    .map_err(|e| err("file_error", format!("无法验证目标目录：{e}")))?;
                if !roots.iter().any(|root| is_within(root, &canonical_parent)) {
                    return Err(err("path_not_allowed", "路径不在已授权的目录范围内"));
                }
            }
            crate::write_file_atomic(&resolved, &bytes)
                .map_err(|e| err("file_error", format!("写入文件失败：{e}")))?;
            Ok(json!({ "size": bytes.len() }))
        }
        "list" => {
            let meta = fs::metadata(&resolved)
                .map_err(|e| err("file_not_found", format!("无法读取目录信息：{e}")))?;
            if !meta.is_dir() {
                return Err(err("file_error", "目标不是目录"));
            }
            let mut entries: Vec<(String, String, u64)> = Vec::new();
            let read_dir = fs::read_dir(&resolved)
                .map_err(|e| err("file_error", format!("读取目录失败：{e}")))?;
            for entry in read_dir.flatten() {
                if entries.len() >= MAX_LIST_ENTRIES {
                    break;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                let kind = match entry.file_type() {
                    Ok(ft) if ft.is_dir() => "dir",
                    Ok(ft) if ft.is_symlink() => "symlink",
                    Ok(_) => "file",
                    Err(_) => "unknown",
                };
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                entries.push((name, kind.to_string(), size));
            }
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            let list: Vec<Value> = entries
                .into_iter()
                .map(|(name, kind, size)| json!({ "name": name, "kind": kind, "size": size }))
                .collect();
            Ok(json!({ "entries": list }))
        }
        _ => Err(err("invalid_request", "不支持的文件操作")),
    }
}

pub fn file_request_envelope(
    manifest: &PluginManifest,
    grants: &PluginGrants,
    prompt: Option<&PermissionPrompter>,
    audit_log: Option<&AuditLog>,
    request_json: &str,
) -> Value {
    match execute_file_request(manifest, grants, prompt, audit_log, request_json) {
        Ok(data) => json!({ "ok": true, "data": data }),
        Err(e) => json!({ "ok": false, "error": e }),
    }
}

const B64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ALPHABET[((triple >> 18) & 0x3f) as usize] as char);
        out.push(B64_ALPHABET[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let cleaned: Vec<u8> = text
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(cleaned.len() / 4 * 3);
    let mut i = 0;
    while i < cleaned.len() {
        let a = b64_val(cleaned[i])?;
        let b = b64_val(cleaned[i + 1])?;
        let c_byte = cleaned[i + 2];
        let d_byte = cleaned[i + 3];
        let c = if c_byte == b'=' { 0 } else { b64_val(c_byte)? };
        let d = if d_byte == b'=' { 0 } else { b64_val(d_byte)? };
        if c_byte == b'=' && d_byte != b'=' {
            return None;
        }
        let triple = ((a as u32) << 18) | ((b as u32) << 12) | ((c as u32) << 6) | d as u32;
        out.push(((triple >> 16) & 0xff) as u8);
        if c_byte != b'=' {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if d_byte != b'=' {
            out.push((triple & 0xff) as u8);
        }
        if (c_byte == b'=' || d_byte == b'=') && i + 4 != cleaned.len() {
            return None;
        }
        i += 4;
    }
    Some(out)
}

fn b64_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::manifest::parse_manifest;
    use crate::plugins::permissions::FileGrant;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use tempfile::TempDir;

    fn manifest(permissions: Value) -> PluginManifest {
        parse_manifest(
            &json!({
                "schema": crate::plugins::manifest::PLUGIN_SCHEMA,
                "id": "file-demo",
                "name": "File Demo",
                "version": "1.0.0",
                "api_version": 2,
                "min_app_version": "0.6.0",
                "permissions": permissions
            })
            .to_string(),
        )
        .unwrap()
    }

    fn grants_with(mode: GrantMode, dir: Option<&Path>) -> PluginGrants {
        let mut grants = PluginGrants::default();
        let directories = dir
            .map(|d| vec![d.to_string_lossy().to_string()])
            .unwrap_or_default();
        grants.file_read = FileGrant {
            mode,
            directories: directories.clone(),
        };
        grants.file_write = FileGrant {
            mode,
            directories,
        };
        grants
    }

    #[test]
    fn base64_roundtrip() {
        for bytes in [&b""[..], b"a", b"ab", b"abc", b"hello world!"] {
            let encoded = base64_encode(bytes);
            assert_eq!(base64_decode(&encoded).as_deref(), Some(bytes));
        }
        assert!(base64_decode("!!!").is_none());
        assert!(base64_decode("a").is_none());
    }

    #[test]
    fn read_write_list_within_granted_directory() {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("granted");
        fs::create_dir_all(&root).unwrap();
        let manifest = manifest(json!({ "file_read": true, "file_write": true }));
        let grants = grants_with(GrantMode::Allow, Some(&root));
        let audit = AuditLog::new(dir.path().join("data"));

        let file = root.join("sub").join("note.txt");
        let write = json!({
            "op": "write",
            "path": file.to_string_lossy(),
            "content_base64": base64_encode(b"hello")
        });
        let out = execute_file_request(&manifest, &grants, None, Some(&audit), &write.to_string()).unwrap();
        assert_eq!(out["size"], 5);
        assert_eq!(fs::read(&file).unwrap(), b"hello");

        let read = json!({ "op": "read", "path": file.to_string_lossy() });
        let out = execute_file_request(&manifest, &grants, None, Some(&audit), &read.to_string()).unwrap();
        assert_eq!(base64_decode(out["content_base64"].as_str().unwrap()).unwrap(), b"hello");

        let list = json!({ "op": "list", "path": root.to_string_lossy() });
        let out = execute_file_request(&manifest, &grants, None, Some(&audit), &list.to_string()).unwrap();
        assert_eq!(out["entries"][0]["name"], "sub");

        let entries = audit.recent(20);
        assert!(entries.iter().any(|e| e.event == "file_write" && e.decision == "allow"));
        assert!(entries.iter().any(|e| e.event == "file_read" && e.decision == "allow"));
    }

    #[test]
    fn rejects_parent_traversal_outside_scope_and_symlink_escape() {
        let dir = TempDir::new().unwrap();
        let root = dir.path().join("granted");
        let outside = dir.path().join("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.txt"), b"top secret").unwrap();
        let manifest = manifest(json!({ "file_read": true, "file_write": true }));
        let grants = grants_with(GrantMode::Allow, Some(&root));
        let audit = AuditLog::new(dir.path().join("data"));

        let traversal = json!({
            "op": "read",
            "path": format!("{}/../outside/secret.txt", root.display())
        });
        let e = execute_file_request(&manifest, &grants, None, Some(&audit), &traversal.to_string()).unwrap_err();
        assert_eq!(e.code, "path_not_allowed");

        let outside_file = outside.join("secret.txt");
        let direct = json!({ "op": "read", "path": outside_file.to_string_lossy() });
        let e = execute_file_request(&manifest, &grants, None, Some(&audit), &direct.to_string()).unwrap_err();
        assert_eq!(e.code, "path_not_allowed");

        // Symlink inside granted root pointing outside must be rejected.
        let link = root.join("link.txt");
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_file(&outside_file, &link).is_ok();
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(&outside_file, &link).is_ok();
        if linked {
            let via_link = json!({ "op": "read", "path": link.to_string_lossy() });
            let e = execute_file_request(&manifest, &grants, None, Some(&audit), &via_link.to_string()).unwrap_err();
            assert_eq!(e.code, "path_not_allowed");

            let write_link = json!({
                "op": "write",
                "path": link.to_string_lossy(),
                "content_base64": base64_encode(b"overwrite")
            });
            let e = execute_file_request(&manifest, &grants, None, Some(&audit), &write_link.to_string()).unwrap_err();
            assert_eq!(e.code, "path_not_allowed");
            assert_eq!(fs::read(&outside_file).unwrap(), b"top secret");
        }
    }

    #[test]
    fn ask_mode_prompts_and_denies_without_prompt() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("note.txt");
        fs::write(&file, b"hi").unwrap();
        let manifest = manifest(json!({ "file_read": true }));
        let grants = grants_with(GrantMode::Ask, None);
        let audit = AuditLog::new(dir.path().join("data"));
        let request = json!({ "op": "read", "path": file.to_string_lossy() });

        let e = execute_file_request(&manifest, &grants, None, Some(&audit), &request.to_string()).unwrap_err();
        assert_eq!(e.code, "permission_required");
        assert!(e.message.contains("插件管理"));

        let calls = Arc::new(AtomicUsize::new(0));
        let calls_clone = calls.clone();
        let prompter: PermissionPrompter = Arc::new(move |_req| {
            calls_clone.fetch_add(1, Ordering::SeqCst);
            true
        });
        let out = execute_file_request(&manifest, &grants, Some(&prompter), Some(&audit), &request.to_string()).unwrap();
        assert_eq!(base64_decode(out["content_base64"].as_str().unwrap()).unwrap(), b"hi");
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        let deny: PermissionPrompter = Arc::new(|_| false);
        let e = execute_file_request(&manifest, &grants, Some(&deny), Some(&audit), &request.to_string()).unwrap_err();
        assert_eq!(e.code, "permission_denied");
    }

    #[test]
    fn deny_and_undeclared_capabilities_fail() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("note.txt");
        fs::write(&file, b"hi").unwrap();
        let request = json!({ "op": "read", "path": file.to_string_lossy() });

        let read_manifest = manifest(json!({ "file_read": true }));
        let grants = grants_with(GrantMode::Deny, Some(dir.path()));
        let e = execute_file_request(&read_manifest, &grants, None, None, &request.to_string()).unwrap_err();
        assert_eq!(e.code, "permission_denied");

        let no_file_manifest = manifest(json!({}));
        let e = execute_file_request(&no_file_manifest, &grants_with(GrantMode::Allow, Some(dir.path())), None, None, &request.to_string()).unwrap_err();
        assert_eq!(e.code, "permission_denied");
    }
}
