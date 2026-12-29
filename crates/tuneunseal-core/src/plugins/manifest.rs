//! Plugin manifest schema v2, validation and host allow-list matching.

use crate::model::APP_VERSION;
use crate::plugins::cli::{validate_cli_block, PluginCli};
use crate::plugins::config::{validate_config_schema, UiConfigSchema};
use crate::CoreError;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// Required value of `plugin.json`'s `schema` field.
pub const PLUGIN_SCHEMA: &str = "tuneunseal.plugin.v2";
/// Host/plugin ABI version implemented by this build.
pub const PLUGIN_API_VERSION: u32 = 2;
/// Default entry wasm filename inside a `.tupkg` package.
pub const DEFAULT_ENTRY: &str = "plugin.wasm";
/// Capability exposing the `online-search` v1 JSON contract.
pub const CAPABILITY_ONLINE_SEARCH: &str = "online-search";
/// Capability exposing host-rendered UI slots, page actions and config forms.
pub const CAPABILITY_UI: &str = "ui";
/// Capability exposing plugin CLI subcommands.
pub const CAPABILITY_CLI: &str = "cli";

const MAX_HOST_PATTERNS: usize = 64;
const MAX_PAGE_ACTIONS: usize = 16;

/// Parsed `plugin.json` for an installed or packaged plugin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginManifest {
    pub schema: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u32,
    pub min_app_version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default = "default_entry")]
    pub entry: String,
    #[serde(default)]
    pub permissions: PluginPermissions,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui: Option<PluginUi>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli: Option<PluginCli>,
}

fn default_entry() -> String {
    DEFAULT_ENTRY.to_string()
}

/// Permissions declared by a plugin manifest.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginPermissions {
    /// Hosts the plugin may reach through the host `http_request` import.
    /// Supports exact hosts and `*.example.com` subdomain wildcards.
    pub network_hosts: Vec<String>,
    /// Whether the plugin may request read access to files and directories.
    pub file_read: bool,
    /// Whether the plugin may request write access to files and directories.
    pub file_write: bool,
}

/// Fixed host-owned UI slots a plugin page can be mounted into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiPlacement {
    #[serde(rename = "sidebar")]
    Sidebar,
    #[serde(rename = "toolbar")]
    Toolbar,
    #[serde(rename = "settings.section")]
    SettingsSection,
    #[serde(rename = "tools.page")]
    ToolsPage,
}

impl UiPlacement {
    pub fn as_str(self) -> &'static str {
        match self {
            UiPlacement::Sidebar => "sidebar",
            UiPlacement::Toolbar => "toolbar",
            UiPlacement::SettingsSection => "settings.section",
            UiPlacement::ToolsPage => "tools.page",
        }
    }
}

/// Host-rendered UI declaration. Plugins never provide HTML, JavaScript or
/// a WebView: the host renders pages, action buttons and config forms from
/// this declarative block.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginUi {
    pub placement: UiPlacement,
    /// Optional page title; defaults to the plugin name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<UiPage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<UiConfigSchema>,
}

impl PluginUi {
    pub fn display_title<'a>(&'a self, fallback: &'a str) -> &'a str {
        self.title.as_deref().unwrap_or(fallback)
    }
}

/// Declarative page body: a list of host-rendered action buttons.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiPage {
    #[serde(default)]
    pub actions: Vec<UiPageAction>,
}

/// One host-rendered action button. Clicking it invokes `method` (defaults
/// to `id`) on the plugin with `{"action":"<id>","config":{...}}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiPageAction {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirm: Option<String>,
}

impl UiPageAction {
    pub fn method_name(&self) -> &str {
        self.method.as_deref().unwrap_or(&self.id)
    }
}

impl PluginManifest {
    pub fn has_capability(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|c| c == capability)
    }
}

/// Parse and validate a manifest from raw JSON text.
pub fn parse_manifest(json: &str) -> Result<PluginManifest, CoreError> {
    let manifest: PluginManifest = serde_json::from_str(json)
        .map_err(|e| CoreError::InvalidInput(format!("插件清单不是有效的 JSON：{e}")))?;
    validate_manifest(manifest)
}

/// Validate semantic rules that serde cannot express. Returns a normalized
/// manifest (lower-cased hosts, deduplicated capabilities/hosts).
pub fn validate_manifest(mut manifest: PluginManifest) -> Result<PluginManifest, CoreError> {
    if manifest.schema.trim() != PLUGIN_SCHEMA {
        return Err(CoreError::InvalidInput(format!(
            "不支持的插件清单格式：schema 必须为 {PLUGIN_SCHEMA}"
        )));
    }
    validate_plugin_id(&manifest.id).map_err(|msg| {
        CoreError::InvalidInput(format!("插件 ID 无效：{msg}"))
    })?;

    let name = manifest.name.trim();
    if name.is_empty() {
        return Err(CoreError::InvalidInput("插件名称不能为空".into()));
    }
    if name.chars().count() > 100 {
        return Err(CoreError::InvalidInput("插件名称过长（最多 100 个字符）".into()));
    }
    manifest.name = name.to_string();

    parse_semver(&manifest.version).map_err(|msg| {
        CoreError::InvalidInput(format!("插件版本号无效：{msg}（需要 semver，例如 1.0.0）"))
    })?;

    if manifest.api_version != PLUGIN_API_VERSION {
        return Err(CoreError::InvalidInput(format!(
            "插件 api_version 无效：必须为 {PLUGIN_API_VERSION}（当前为 {}）",
            manifest.api_version
        )));
    }

    let min_app = parse_semver(&manifest.min_app_version).map_err(|msg| {
        CoreError::InvalidInput(format!(
            "插件 min_app_version 无效：{msg}（需要 semver，例如 0.4.0）"
        ))
    })?;
    let current = parse_semver(APP_VERSION)
        .map_err(|msg| CoreError::InvalidInput(format!("当前应用版本号无效：{msg}")))?;
    if min_app > current {
        return Err(CoreError::InvalidInput(format!(
            "插件要求应用版本至少 {}，当前应用版本为 {APP_VERSION}",
            manifest.min_app_version
        )));
    }

    if manifest.description.chars().count() > 2000 {
        return Err(CoreError::InvalidInput("插件描述过长（最多 2000 个字符）".into()));
    }
    if manifest.author.chars().count() > 200 {
        return Err(CoreError::InvalidInput("插件作者过长（最多 200 个字符）".into()));
    }

    if let Some(homepage) = manifest.homepage.take() {
        let homepage = homepage.trim();
        if homepage.is_empty() {
            manifest.homepage = None;
        } else {
            if homepage.len() > 500 {
                return Err(CoreError::InvalidInput("插件 homepage 过长（最多 500 个字符）".into()));
            }
            if !is_http_url(homepage) {
                return Err(CoreError::InvalidInput(
                    "插件 homepage 无效：必须是 http 或 https 地址".into(),
                ));
            }
            manifest.homepage = Some(homepage.to_string());
        }
    }

    if let Some(license) = manifest.license.take() {
        let license = license.trim();
        if license.is_empty() {
            manifest.license = None;
        } else if license.chars().count() > 64 {
            return Err(CoreError::InvalidInput("插件 license 过长（最多 64 个字符）".into()));
        } else {
            manifest.license = Some(license.to_string());
        }
    }

    if let Some(icon) = manifest.icon.take() {
        let icon = icon.trim();
        if icon.is_empty() {
            manifest.icon = None;
        } else {
            if icon.len() > 64 || !is_plain_filename(icon) {
                return Err(CoreError::InvalidInput(format!(
                    "插件 icon 无效：必须是根目录下的文件名（当前为 {icon}）"
                )));
            }
            manifest.icon = Some(icon.to_string());
        }
    }

    if manifest.capabilities.len() > 16 {
        return Err(CoreError::InvalidInput("插件能力列表过长（最多 16 项）".into()));
    }
    let mut capabilities = Vec::new();
    for capability in &manifest.capabilities {
        match capability.as_str() {
            CAPABILITY_ONLINE_SEARCH | CAPABILITY_UI | CAPABILITY_CLI => {
                if !capabilities.iter().any(|c| c == capability) {
                    capabilities.push(capability.clone());
                }
            }
            other => {
                return Err(CoreError::InvalidInput(format!(
                    "不支持的插件能力：{other}（支持 online-search、ui、cli）"
                )));
            }
        }
    }
    manifest.capabilities = capabilities;

    if manifest.ui.is_some() && !manifest.has_capability(CAPABILITY_UI) {
        return Err(CoreError::InvalidInput(format!(
            "插件声明了 ui 区块，但 capabilities 缺少 {CAPABILITY_UI}"
        )));
    }
    if manifest.ui.is_none() && manifest.has_capability(CAPABILITY_UI) {
        return Err(CoreError::InvalidInput(
            "插件 capabilities 声明了 ui，但缺少 ui 区块".into(),
        ));
    }
    if let Some(ui) = &mut manifest.ui {
        validate_ui(ui)?;
    }

    if manifest.cli.is_some() && !manifest.has_capability(CAPABILITY_CLI) {
        return Err(CoreError::InvalidInput(format!(
            "插件声明了 cli 区块，但 capabilities 缺少 {CAPABILITY_CLI}"
        )));
    }
    if manifest.cli.is_none() && manifest.has_capability(CAPABILITY_CLI) {
        return Err(CoreError::InvalidInput(
            "插件 capabilities 声明了 cli，但缺少 cli 区块".into(),
        ));
    }
    if let Some(cli) = &mut manifest.cli {
        validate_cli_block(cli)?;
    }

    let entry = manifest.entry.trim().to_string();
    if entry.is_empty() {
        return Err(CoreError::InvalidInput("插件 entry 不能为空".into()));
    }
    if entry.len() > 64 || !is_plain_filename(&entry) {
        return Err(CoreError::InvalidInput(format!(
            "插件入口文件名无效：{entry}（必须位于包根目录）"
        )));
    }
    if !entry.to_ascii_lowercase().ends_with(".wasm") {
        return Err(CoreError::InvalidInput(format!(
            "插件入口必须是 .wasm 文件：{entry}"
        )));
    }
    if entry.eq_ignore_ascii_case("plugin.json") {
        return Err(CoreError::InvalidInput("插件入口不能是 plugin.json".into()));
    }
    manifest.entry = entry;

    if manifest.permissions.network_hosts.len() > MAX_HOST_PATTERNS {
        return Err(CoreError::InvalidInput(format!(
            "插件 permissions.network_hosts 过多（最多 {MAX_HOST_PATTERNS} 项）"
        )));
    }
    let mut hosts: Vec<String> = Vec::new();
    for raw in &manifest.permissions.network_hosts {
        let pattern = validate_host_pattern(raw)
            .map_err(|msg| CoreError::InvalidInput(format!("network_hosts 无效：{msg}")))?;
        if !hosts.iter().any(|h| h == &pattern) {
            hosts.push(pattern);
        }
    }
    manifest.permissions.network_hosts = hosts;

    Ok(manifest)
}

fn validate_ui(ui: &mut PluginUi) -> Result<(), CoreError> {
    if let Some(title) = ui.title.take() {
        let title = title.trim();
        if title.is_empty() {
            ui.title = None;
        } else if title.chars().count() > 100 {
            return Err(CoreError::InvalidInput("插件 ui.title 过长（最多 100 个字符）".into()));
        } else {
            ui.title = Some(title.to_string());
        }
    }
    if let Some(page) = &mut ui.page {
        if page.actions.len() > MAX_PAGE_ACTIONS {
            return Err(CoreError::InvalidInput(format!(
                "插件 ui.page.actions 过多（最多 {MAX_PAGE_ACTIONS} 项）"
            )));
        }
        let mut seen: Vec<String> = Vec::new();
        for action in &mut page.actions {
            let id = action.id.trim().to_string();
            if !is_ui_identifier(&id) {
                return Err(CoreError::InvalidInput(format!(
                    "插件 ui.page.actions.id 无效：{}（需为小写字母/数字开头的 2-32 位标识符）",
                    action.id
                )));
            }
            if seen.iter().any(|s| s == &id) {
                return Err(CoreError::InvalidInput(format!(
                    "插件 ui.page.actions 包含重复的 id：{id}"
                )));
            }
            seen.push(id.clone());
            action.id = id;
            let label = action.label.trim().to_string();
            if label.is_empty() || label.chars().count() > 40 {
                return Err(CoreError::InvalidInput(format!(
                    "插件 ui.page.actions[{:?}].label 无效（长度需为 1-40 个字符）",
                    action.id
                )));
            }
            action.label = label;
            if let Some(method) = action.method.take() {
                let method = method.trim().to_string();
                if !is_plugin_method_name(&method) {
                    return Err(CoreError::InvalidInput(format!(
                        "插件 ui.page.actions[{:?}].method 无效：{method}",
                        action.id
                    )));
                }
                action.method = Some(method);
            }
            if let Some(description) = action.description.take() {
                let description = description.trim().to_string();
                if description.is_empty() {
                    action.description = None;
                } else if description.chars().count() > 200 {
                    return Err(CoreError::InvalidInput(format!(
                        "插件 ui.page.actions[{:?}].description 过长（最多 200 个字符）",
                        action.id
                    )));
                } else {
                    action.description = Some(description);
                }
            }
            if let Some(confirm) = action.confirm.take() {
                let confirm = confirm.trim().to_string();
                if confirm.is_empty() {
                    action.confirm = None;
                } else if confirm.chars().count() > 200 {
                    return Err(CoreError::InvalidInput(format!(
                        "插件 ui.page.actions[{:?}].confirm 过长（最多 200 个字符）",
                        action.id
                    )));
                } else {
                    action.confirm = Some(confirm);
                }
            }
        }
    }
    if let Some(schema) = &mut ui.config {
        validate_config_schema(schema)?;
    }
    Ok(())
}

pub fn is_ui_identifier(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.len() < 2 || bytes.len() > 32 {
        return false;
    }
    if !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-'))
}

pub fn is_plugin_method_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

/// Validate a plugin id: `[a-z0-9][a-z0-9._-]{1,39}` and no `..` sequence.
pub fn validate_plugin_id(id: &str) -> Result<(), String> {
    let bytes = id.as_bytes();
    if bytes.len() < 2 || bytes.len() > 40 {
        return Err("长度必须为 2-40 个字符".into());
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return Err("必须以小写字母或数字开头".into());
    }
    for &b in &bytes[1..] {
        if !(b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-')) {
            return Err("只能包含小写字母、数字、点、下划线和连字符".into());
        }
    }
    if id.contains("..") {
        return Err("不能包含连续的 ..".into());
    }
    Ok(())
}

/// True when `name` is a plain root-level file name (no separators/traversal).
pub fn is_plain_filename(name: &str) -> bool {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.starts_with('.')
        || name.contains("..")
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
        || name.chars().any(|c| c.is_control())
    {
        return false;
    }
    if cfg!(windows) {
        // Reserved Windows device names cannot be created as files.
        let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
        const RESERVED: &[&str] = &[
            "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
            "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8",
            "LPT9",
        ];
        if RESERVED.contains(&stem.as_str()) {
            return false;
        }
    }
    true
}

/// True when `url` parses as an absolute http/https URL with a host.
pub fn is_http_url(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return false;
    };
    matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some()
}

/// Validate and normalize one `network_hosts` entry.
///
/// Exact hosts (`api.example.com`, `127.0.0.1`) match only themselves.
/// A leading `*.` (`*.example.com`) matches any subdomain but not the bare
/// domain. Ports, schemes and paths are not allowed in patterns.
pub fn validate_host_pattern(raw: &str) -> Result<String, String> {
    let pattern = raw.trim().to_ascii_lowercase();
    if pattern.is_empty() {
        return Err("主机不能为空".into());
    }
    if pattern.len() > 253 {
        return Err(format!("主机过长：{raw}"));
    }
    let host = if let Some(suffix) = pattern.strip_prefix("*.") {
        if suffix.is_empty() {
            return Err(format!("通配主机无效：{raw}"));
        }
        suffix
    } else {
        if pattern.contains('*') {
            return Err(format!(
                "通配符只允许出现在开头（*.example.com）：{raw}"
            ));
        }
        pattern.as_str()
    };
    if host.contains(':') || host.contains('/') || host.contains('@') || host.contains(' ') {
        return Err(format!("主机不能包含协议、端口或路径：{raw}"));
    }
    validate_host_name(host).map_err(|msg| format!("{raw}：{msg}"))?;
    Ok(pattern)
}

fn validate_host_name(host: &str) -> Result<(), String> {
    if host.is_empty() {
        return Err("主机为空".into());
    }
    if host.starts_with('.') || host.ends_with('.') {
        return Err("主机不能以点开头或结尾".into());
    }
    for label in host.split('.') {
        if label.is_empty() {
            return Err("主机包含空标签".into());
        }
        if label.len() > 63 {
            return Err("主机标签过长".into());
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err("主机标签不能以连字符开头或结尾".into());
        }
        if !label
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err("主机只能包含字母、数字、连字符和点".into());
        }
    }
    Ok(())
}

/// Normalize a host value coming from a URL before matching.
pub fn normalize_host(host: &str) -> String {
    let mut h = host.trim().to_ascii_lowercase();
    if h.starts_with('[') && h.ends_with(']') && h.len() > 2 {
        h = h[1..h.len() - 1].to_string();
    }
    while h.ends_with('.') {
        h.pop();
    }
    h
}

/// Check a request host against a single validated pattern.
pub fn host_matches(host: &str, pattern: &str) -> bool {
    let host = normalize_host(host);
    let pattern = pattern.trim().to_ascii_lowercase();
    if let Some(suffix) = pattern.strip_prefix("*.") {
        host.len() > suffix.len() + 1
            && host.ends_with(suffix)
            && host.as_bytes()[host.len() - suffix.len() - 1] == b'.'
    } else {
        host == pattern
    }
}

/// Check whether `host` is allowed by any `network_hosts` pattern.
pub fn host_allowed(host: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|pattern| host_matches(host, pattern))
}

/// Canonicalize persisted disabled plugin IDs (valid IDs, sorted, deduped).
pub fn canonical_disabled_plugin_ids(ids: &[String]) -> Vec<String> {
    let mut out: Vec<String> = ids
        .iter()
        .map(|id| id.trim().to_string())
        .filter(|id| validate_plugin_id(id).is_ok())
        .collect();
    out.sort();
    out.dedup();
    out
}

// ---------------------------------------------------------------------------
// Minimal semver implementation (major.minor.patch[-pre][+build])

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<String>,
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
            .then(self.patch.cmp(&other.patch))
            .then_with(|| compare_pre(&self.pre, &other.pre))
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn compare_pre(a: &[String], b: &[String]) -> Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater, // release > pre-release
        (false, true) => Ordering::Less,
        (false, false) => {
            for (left, right) in a.iter().zip(b.iter()) {
                let left_num = left.parse::<u64>();
                let right_num = right.parse::<u64>();
                let ord = match (left_num, right_num) {
                    (Ok(l), Ok(r)) => l.cmp(&r),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => left.cmp(right),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            a.len().cmp(&b.len())
        }
    }
}

pub(crate) fn parse_semver(raw: &str) -> Result<SemVer, String> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 64 {
        return Err("长度必须为 1-64 个字符".into());
    }
    if s.chars().any(|c| c.is_whitespace()) {
        return Err("不能包含空白字符".into());
    }
    let (without_build, build) = match s.split_once('+') {
        Some((core, build)) => (core, Some(build)),
        None => (s, None),
    };
    if let Some(build) = build {
        validate_identifiers(build, false).map_err(|msg| format!("构建元数据无效（{msg}）"))?;
    }
    let (core, pre) = match without_build.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (without_build, None),
    };
    let pre = match pre {
        Some(pre) => {
            validate_identifiers(pre, true).map_err(|msg| format!("预发布标识无效（{msg}）"))?;
            pre.split('.').map(|s| s.to_string()).collect()
        }
        None => Vec::new(),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 {
        return Err("必须为 主版本.次版本.修订号".into());
    }
    let parse_part = |part: &str| -> Result<u64, String> {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
            return Err("版本号必须为数字".into());
        }
        if part.len() > 1 && part.starts_with('0') {
            return Err("版本号不能包含前导零".into());
        }
        part.parse::<u64>().map_err(|_| "版本号超出范围".into())
    };
    Ok(SemVer {
        major: parse_part(parts[0])?,
        minor: parse_part(parts[1])?,
        patch: parse_part(parts[2])?,
        pre,
    })
}

fn validate_identifiers(raw: &str, reject_numeric_leading_zero: bool) -> Result<(), String> {
    if raw.is_empty() {
        return Err("不能为空".into());
    }
    for ident in raw.split('.') {
        if ident.is_empty() {
            return Err("包含空标识".into());
        }
        if !ident
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err("只能包含字母、数字和连字符".into());
        }
        if reject_numeric_leading_zero
            && ident.bytes().all(|b| b.is_ascii_digit())
            && ident.len() > 1
            && ident.starts_with('0')
        {
            return Err("数字标识不能包含前导零".into());
        }
    }
    Ok(())
}
