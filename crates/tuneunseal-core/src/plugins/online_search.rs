//! `online-search` capability v1 JSON contract and host-side validation.

use crate::plugins::manifest::{is_http_url, CAPABILITY_ONLINE_SEARCH};
use crate::CoreError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const DEFAULT_SEARCH_LIMIT: u32 = 20;
pub const MAX_SEARCH_LIMIT: u32 = 50;
pub const MAX_QUERY_CHARS: usize = 200;
pub const MAX_TRACK_ID_CHARS: usize = 128;
pub const MAX_TEXT_CHARS: usize = 256;
pub const MAX_FORMAT_CHARS: usize = 16;
pub const MAX_URL_CHARS: usize = 2048;
pub const MAX_REASON_CHARS: usize = 64;
pub const MAX_PLUGIN_DATA_BYTES: usize = 64 * 1024;

fn default_true() -> bool {
    true
}

/// Track object exchanged with `online-search` plugins.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PluginTrack {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_url: Option<String>,
    #[serde(default = "default_true")]
    pub playable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin_data: Option<Value>,
    /// Filled by the host from the calling plugin's manifest id.
    #[serde(default)]
    pub source_id: String,
}

impl Default for PluginTrack {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            duration_ms: 0,
            format: String::new(),
            size_bytes: 0,
            cover_url: None,
            stream_url: None,
            playable: true,
            hidden_reason: None,
            plugin_data: None,
            source_id: String::new(),
        }
    }
}

/// Parsed `search` request parameters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchParams {
    pub query: String,
    pub limit: u32,
}

/// Resolve response payload (all fields optional per the v1 contract).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ResolveResult {
    #[serde(default)]
    pub stream_url: Option<String>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    #[serde(default)]
    pub cover_url: Option<String>,
}

/// Build validated `search` params for a plugin call.
pub fn build_search_params(query: &str, limit: u32) -> Result<Value, CoreError> {
    let query = query.trim();
    let len = query.chars().count();
    if len == 0 {
        return Err(CoreError::InvalidInput("搜索关键词不能为空".into()));
    }
    if len > MAX_QUERY_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "搜索关键词过长（最多 {MAX_QUERY_CHARS} 个字符）"
        )));
    }
    let limit = if limit == 0 {
        DEFAULT_SEARCH_LIMIT
    } else {
        limit.min(MAX_SEARCH_LIMIT)
    };
    Ok(json!({ "query": query, "limit": limit }))
}

/// Validate `search` params (mirrors the contract documented for plugins).
pub fn parse_search_params(value: &Value) -> Result<SearchParams, CoreError> {
    let Some(obj) = value.as_object() else {
        return Err(CoreError::InvalidInput("search 参数必须是 JSON 对象".into()));
    };
    let Some(query) = obj.get("query").and_then(|v| v.as_str()) else {
        return Err(CoreError::InvalidInput("search 参数缺少字符串字段 query".into()));
    };
    let query = query.trim();
    let len = query.chars().count();
    if len == 0 || len > MAX_QUERY_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "query 长度必须在 1-{MAX_QUERY_CHARS} 个字符之间"
        )));
    }
    let limit = match obj.get("limit") {
        None | Some(Value::Null) => DEFAULT_SEARCH_LIMIT,
        Some(v) => v
            .as_u64()
            .filter(|n| (1..=MAX_SEARCH_LIMIT as u64).contains(n))
            .ok_or_else(|| {
                CoreError::InvalidInput(format!(
                    "limit 必须是 1-{MAX_SEARCH_LIMIT} 之间的整数"
                ))
            })? as u32,
    };
    Ok(SearchParams {
        query: query.to_string(),
        limit,
    })
}

/// Validate `{"tracks":[...]}` returned by `search`; fills `source_id` with
/// `plugin_id` and rejects oversized track lists, overlong strings and
/// non-http(s) URLs.
pub fn parse_search_response(
    value: &Value,
    plugin_id: &str,
    limit: u32,
) -> Result<Vec<PluginTrack>, CoreError> {
    parse_search_response_with_policy(value, plugin_id, limit, false)
}

/// Like [`parse_search_response`], but lets callers enable the test-only
/// local mock server escape hatch for `stream_url`/`cover_url` hosts.
pub(crate) fn parse_search_response_with_policy(
    value: &Value,
    plugin_id: &str,
    limit: u32,
    allow_private_network: bool,
) -> Result<Vec<PluginTrack>, CoreError> {
    let Some(obj) = value.as_object() else {
        return Err(CoreError::InvalidInput(
            "search 响应必须是 JSON 对象".into(),
        ));
    };
    let Some(tracks_value) = obj.get("tracks") else {
        return Err(CoreError::InvalidInput("search 响应缺少 tracks 数组".into()));
    };
    let Some(items) = tracks_value.as_array() else {
        return Err(CoreError::InvalidInput("search 响应的 tracks 必须是数组".into()));
    };
    let max_tracks = if limit == 0 {
        DEFAULT_SEARCH_LIMIT
    } else {
        limit.min(MAX_SEARCH_LIMIT)
    } as usize;
    if items.len() > max_tracks {
        return Err(CoreError::InvalidInput(format!(
            "插件返回的曲目数量 {} 超过上限 {max_tracks}",
            items.len()
        )));
    }
    let mut tracks = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let mut track: PluginTrack = serde_json::from_value(item.clone()).map_err(|e| {
            CoreError::InvalidInput(format!("第 {} 条曲目格式无效：{e}", index + 1))
        })?;
        validate_track_with_policy(&mut track, plugin_id, allow_private_network)
            .map_err(|e| CoreError::InvalidInput(format!("第 {} 条曲目无效：{e}", index + 1)))?;
        tracks.push(track);
    }
    Ok(tracks)
}

/// Validate one track and overwrite `source_id` with the host-provided plugin id.
pub fn validate_track(track: &mut PluginTrack, plugin_id: &str) -> Result<(), CoreError> {
    validate_track_with_policy(track, plugin_id, false)
}

fn validate_track_with_policy(
    track: &mut PluginTrack,
    plugin_id: &str,
    allow_private_network: bool,
) -> Result<(), CoreError> {
    validate_track_id(&track.id)?;
    validate_text("title", &track.title, false, MAX_TEXT_CHARS)?;
    validate_text("artist", &track.artist, true, MAX_TEXT_CHARS)?;
    validate_text("album", &track.album, true, MAX_TEXT_CHARS)?;
    validate_text("format", &track.format, false, MAX_FORMAT_CHARS)?;
    if !track
        .format
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(CoreError::InvalidInput(format!(
            "format 只能包含字母、数字、连字符和下划线：{}",
            track.format
        )));
    }
    if let Some(url) = &track.cover_url {
        validate_url_with_policy("cover_url", url, allow_private_network)?;
    }
    if let Some(url) = &track.stream_url {
        validate_url_with_policy("stream_url", url, allow_private_network)?;
    }
    if let Some(reason) = &track.hidden_reason {
        validate_text("hidden_reason", reason, false, MAX_REASON_CHARS)?;
    }
    if let Some(data) = &track.plugin_data {
        let size = serde_json::to_string(data)
            .map(|s| s.len())
            .map_err(|e| CoreError::InvalidInput(format!("plugin_data 无法序列化：{e}")))?;
        if size > MAX_PLUGIN_DATA_BYTES {
            return Err(CoreError::InvalidInput(format!(
                "plugin_data 过大（{size} 字节，上限 {MAX_PLUGIN_DATA_BYTES} 字节）"
            )));
        }
    }
    track.source_id = plugin_id.to_string();
    Ok(())
}

fn validate_track_id(id: &str) -> Result<(), CoreError> {
    if id.trim().is_empty() {
        return Err(CoreError::InvalidInput("id 不能为空".into()));
    }
    if id.chars().count() > MAX_TRACK_ID_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "id 过长（最多 {MAX_TRACK_ID_CHARS} 个字符）"
        )));
    }
    if id.chars().any(|c| c.is_control()) {
        return Err(CoreError::InvalidInput("id 不能包含控制字符".into()));
    }
    Ok(())
}

fn validate_text(
    field: &str,
    value: &str,
    allow_empty: bool,
    max_chars: usize,
) -> Result<(), CoreError> {
    if !allow_empty && value.trim().is_empty() {
        return Err(CoreError::InvalidInput(format!("{field} 不能为空")));
    }
    if value.chars().count() > max_chars {
        return Err(CoreError::InvalidInput(format!(
            "{field} 过长（最多 {max_chars} 个字符）"
        )));
    }
    if value.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        return Err(CoreError::InvalidInput(format!("{field} 不能包含控制字符")));
    }
    Ok(())
}

/// Host-side URL validation: only absolute http/https URLs up to 2048 chars,
/// and (by default) not a literal loopback/private/link-local host.
pub fn validate_url(field: &str, url: &str) -> Result<(), CoreError> {
    validate_url_with_policy(field, url, false)
}

/// Like [`validate_url`], with an escape hatch for local mock servers in tests.
/// DNS names are also resolved and checked again (and pinned) before connecting.
pub(crate) fn validate_url_with_policy(
    field: &str,
    url: &str,
    allow_private_network: bool,
) -> Result<(), CoreError> {
    if url.is_empty() || url.chars().count() > MAX_URL_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "{field} 无效：长度必须为 1-{MAX_URL_CHARS} 个字符"
        )));
    }
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(CoreError::InvalidInput(format!(
            "{field} 无效：不能包含空白或控制字符"
        )));
    }
    if !is_http_url(url) {
        return Err(CoreError::InvalidInput(format!(
            "{field} 无效：仅允许 http 或 https 地址"
        )));
    }
    if !allow_private_network {
        if let Ok(parsed) = url::Url::parse(url) {
            if let Some(host) = parsed.host_str() {
                if crate::net_guard::host_is_blocked_name(host) {
                    return Err(CoreError::InvalidInput(format!(
                        "{field} 无效：禁止访问本机、内网或链路本地地址：{host}"
                    )));
                }
            }
        }
    }
    Ok(())
}

/// Build validated `resolve` params from a track.
pub fn build_resolve_params(track: &PluginTrack) -> Value {
    json!({ "track": track })
}

/// Parse and validate `{"track":{...}}` passed to `resolve`.
pub fn parse_resolve_params(value: &Value, plugin_id: &str) -> Result<PluginTrack, CoreError> {
    let Some(obj) = value.as_object() else {
        return Err(CoreError::InvalidInput("resolve 参数必须是 JSON 对象".into()));
    };
    let Some(track_value) = obj.get("track") else {
        return Err(CoreError::InvalidInput("resolve 参数缺少 track 对象".into()));
    };
    if !track_value.is_object() {
        return Err(CoreError::InvalidInput("resolve 参数的 track 必须是对象".into()));
    }
    let mut track: PluginTrack = serde_json::from_value(track_value.clone())
        .map_err(|e| CoreError::InvalidInput(format!("resolve 参数的 track 格式无效：{e}")))?;
    validate_track(&mut track, plugin_id)
        .map_err(|e| CoreError::InvalidInput(format!("resolve 参数的 track 无效：{e}")))?;
    Ok(track)
}

/// Validate `resolve` response `{"stream_url","format","size_bytes","cover_url"}`.
pub fn parse_resolve_response(value: &Value) -> Result<ResolveResult, CoreError> {
    parse_resolve_response_with_policy(value, false)
}

/// Like [`parse_resolve_response`], with an escape hatch for local mock
/// servers in tests.
pub(crate) fn parse_resolve_response_with_policy(
    value: &Value,
    allow_private_network: bool,
) -> Result<ResolveResult, CoreError> {
    let Some(obj) = value.as_object() else {
        return Err(CoreError::InvalidInput(
            "resolve 响应必须是 JSON 对象".into(),
        ));
    };
    let stream_url =
        parse_optional_url(obj.get("stream_url"), "stream_url", allow_private_network)?;
    let cover_url = parse_optional_url(obj.get("cover_url"), "cover_url", allow_private_network)?;
    let format = match obj.get("format") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let s = v
                .as_str()
                .ok_or_else(|| CoreError::InvalidInput("resolve 响应的 format 必须是字符串".into()))?;
            if s.trim().is_empty() || s.chars().count() > MAX_FORMAT_CHARS {
                return Err(CoreError::InvalidInput(format!(
                    "resolve 响应的 format 长度必须为 1-{MAX_FORMAT_CHARS} 个字符"
                )));
            }
            if !s
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err(CoreError::InvalidInput(format!(
                    "resolve 响应的 format 无效：{s}"
                )));
            }
            Some(s.to_string())
        }
    };
    let size_bytes = match obj.get("size_bytes") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_u64()
                .ok_or_else(|| CoreError::InvalidInput("resolve 响应的 size_bytes 必须是非负整数".into()))?,
        ),
    };
    Ok(ResolveResult {
        stream_url,
        format,
        size_bytes,
        cover_url,
    })
}

fn parse_optional_url(
    value: Option<&Value>,
    field: &str,
    allow_private_network: bool,
) -> Result<Option<String>, CoreError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let s = v.as_str().ok_or_else(|| {
                CoreError::InvalidInput(format!("resolve 响应的 {field} 必须是字符串或 null"))
            })?;
            validate_url_with_policy(field, s, allow_private_network).map_err(|e| {
                CoreError::InvalidInput(format!("resolve 响应的 {e}"))
            })?;
            Ok(Some(s.to_string()))
        }
    }
}

/// Check that a manifest advertises `online-search` before dispatching calls.
pub fn ensure_online_search_capability(manifest: &crate::plugins::manifest::PluginManifest) -> Result<(), CoreError> {
    if manifest.has_capability(CAPABILITY_ONLINE_SEARCH) {
        Ok(())
    } else {
        Err(CoreError::InvalidInput(format!(
            "插件 {} 未声明 {CAPABILITY_ONLINE_SEARCH} 能力",
            manifest.id
        )))
    }
}
