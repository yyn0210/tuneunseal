//! Declarative custom source manifests (`tuneunseal.source.v1`), search and audio acquisition.

use crate::model::{
    is_valid_http_url, SourceManifest, SourceTrack, SOURCE_ID_MAX_LEN, SOURCE_ID_MIN_LEN,
    SOURCE_NAME_MAX_LEN, SOURCE_SCHEMA,
};
use crate::{http_client, read_limited, CoreError};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_LENGTH, CONTENT_TYPE};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const MANIFEST_MAX_BYTES: u64 = 512 * 1024;
pub const SEARCH_RESPONSE_MAX_BYTES: u64 = 4 * 1024 * 1024;
pub const AUDIO_MAX_BYTES: u64 = 100 * 1024 * 1024;
pub const MANIFEST_TIMEOUT: Duration = Duration::from_secs(10);
pub const SEARCH_TIMEOUT: Duration = Duration::from_secs(15);
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(120);

/// Validate a user-supplied source URL (http/https only).
pub fn validate_source_url(url: &str) -> Result<(), CoreError> {
    if is_valid_http_url(url) {
        Ok(())
    } else {
        Err(CoreError::InvalidInput("音源地址必须是有效的 http/https URL".into()))
    }
}

/// Percent-encode a value for use in a URL query or path placeholder.
pub fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Replace `{name}` placeholders with percent-encoded values. Unknown placeholders stay intact.
pub fn expand_template(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (key, value) in vars {
        out = out.replace(&format!("{{{key}}}"), &percent_encode(value));
    }
    out
}

fn validate_header_map(map: &BTreeMap<String, String>, label: &str) -> Result<(), CoreError> {
    for (name, value) in map {
        HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| CoreError::InvalidInput(format!("{label} 包含非法请求头名称：{name}")))?;
        HeaderValue::from_str(value)
            .map_err(|_| CoreError::InvalidInput(format!("{label} 包含非法请求头值：{name}")))?;
    }
    Ok(())
}

fn validate_url_template(template: &str, required: Option<&str>, label: &str) -> Result<(), CoreError> {
    if template.trim().is_empty() {
        return Err(CoreError::InvalidInput(format!("{label} 不能为空")));
    }
    if let Some(token) = required {
        if !template.contains(token) {
            return Err(CoreError::InvalidInput(format!("{label} 必须包含占位符 {token}")));
        }
    }
    // Replace placeholders with a harmless value so the URL structure can be parsed.
    let mut probe = String::new();
    let mut rest = template;
    loop {
        if let Some(start) = rest.find('{') {
            probe.push_str(&rest[..start]);
            if let Some(end) = rest[start..].find('}') {
                probe.push('x');
                rest = &rest[start + end + 1..];
            } else {
                probe.push_str(&rest[start..]);
                break;
            }
        } else {
            probe.push_str(rest);
            break;
        }
    }
    if !is_valid_http_url(&probe) {
        return Err(CoreError::InvalidInput(format!("{label} 必须是 http/https URL")));
    }
    Ok(())
}

/// Validate a manifest structure and all templates.
pub fn validate_manifest(manifest: &SourceManifest) -> Result<(), CoreError> {
    if manifest.schema != SOURCE_SCHEMA {
        return Err(CoreError::InvalidInput(format!(
            "音源清单 schema 必须为 {SOURCE_SCHEMA}"
        )));
    }
    let id = manifest.id.trim();
    let id_ok = (SOURCE_ID_MIN_LEN..=SOURCE_ID_MAX_LEN).contains(&id.len())
        && id
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !id_ok {
        return Err(CoreError::InvalidInput(
            "音源 id 必须为 2–64 位小写字母、数字或连字符，并以字母或数字开头".into(),
        ));
    }
    let name = manifest.name.trim();
    if name.is_empty() || name.chars().count() > SOURCE_NAME_MAX_LEN {
        return Err(CoreError::InvalidInput(format!(
            "音源名称不能为空且不超过 {SOURCE_NAME_MAX_LEN} 个字符"
        )));
    }
    if let Some(homepage) = manifest.homepage.as_deref() {
        if !is_valid_http_url(homepage) {
            return Err(CoreError::InvalidInput("homepage 必须是 http/https URL".into()));
        }
    }
    validate_header_map(&manifest.headers, "headers")?;
    validate_header_map(&manifest.search.headers, "search.headers")?;
    validate_header_map(&manifest.stream.headers, "stream.headers")?;
    validate_url_template(&manifest.search.url, Some("{query}"), "search.url")?;
    validate_url_template(&manifest.stream.url, Some("{id}"), "stream.url")?;
    if manifest.response.tracks_path.trim().is_empty() {
        return Err(CoreError::InvalidInput("response.tracks_path 不能为空".into()));
    }
    for key in manifest.response.field_map.keys() {
        if !matches!(
            key.as_str(),
            "id" | "title" | "artist" | "album" | "duration_ms" | "cover_url" | "stream_url"
        ) {
            return Err(CoreError::InvalidInput(format!("response.field_map 包含未知字段：{key}")));
        }
    }
    for (key, value) in &manifest.response.field_map {
        if value.trim().is_empty() {
            return Err(CoreError::InvalidInput(format!("response.field_map.{key} 不能为空")));
        }
    }
    Ok(())
}

/// Parse and validate manifest JSON text.
pub fn parse_manifest_json(text: &str) -> Result<SourceManifest, CoreError> {
    let manifest: SourceManifest = serde_json::from_str(text)
        .map_err(|e| CoreError::InvalidInput(format!("音源清单 JSON 无效：{e}")))?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

/// Fetch a source manifest from a URL (10s timeout, 512 KiB limit).
pub fn fetch_manifest(url: &str) -> Result<SourceManifest, CoreError> {
    validate_source_url(url)?;
    let client = http_client(MANIFEST_TIMEOUT, MANIFEST_TIMEOUT)?;
    let mut response = client
        .get(url.trim())
        .send()
        .map_err(|e| CoreError::Network(format!("获取音源清单失败：{e}")))?;
    if !response.status().is_success() {
        return Err(CoreError::Http(format!(
            "获取音源清单失败：HTTP {}",
            response.status().as_u16()
        )));
    }
    let body = read_limited(&mut response, MANIFEST_MAX_BYTES)?;
    let text = String::from_utf8(body)
        .map_err(|_| CoreError::InvalidInput("音源清单不是有效的 UTF-8".into()))?;
    parse_manifest_json(&text)
}

fn build_headers(
    common: &BTreeMap<String, String>,
    extra: &BTreeMap<String, String>,
) -> Result<HeaderMap, CoreError> {
    let mut headers = HeaderMap::new();
    for map in [common, extra] {
        for (name, value) in map {
            let name = HeaderName::from_bytes(name.as_bytes())
                .map_err(|_| CoreError::InvalidInput(format!("非法请求头名称：{name}")))?;
            let value = HeaderValue::from_str(value)
                .map_err(|_| CoreError::InvalidInput(format!("非法请求头值：{name}")))?;
            headers.insert(name, value);
        }
    }
    Ok(headers)
}

/// Fetch a JSON value by a dot-separated path. Empty path returns the root value.
fn value_at_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    if path.trim().is_empty() {
        return Some(value);
    }
    let mut current = value;
    for segment in path.split('.') {
        if segment.is_empty() {
            return None;
        }
        match current {
            Value::Object(map) => current = map.get(segment)?,
            Value::Array(items) => current = items.get(segment.parse::<usize>().ok()?)?,
            _ => return None,
        }
    }
    Some(current)
}

fn mapped_value<'a>(item: &'a Value, manifest: &SourceManifest, field: &str) -> Option<&'a Value> {
    let path = manifest
        .response
        .field_map
        .get(field)
        .map(String::as_str)
        .unwrap_or(field);
    value_at_path(item, path)
}

fn value_as_string(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn optional_http_url(value: Option<&Value>) -> Option<String> {
    let s = value?.as_str()?.trim();
    if is_valid_http_url(s) {
        Some(s.to_string())
    } else {
        None
    }
}

/// Convert a search response JSON value into tracks, skipping malformed entries.
pub fn parse_search_response(
    manifest: &SourceManifest,
    response: &Value,
) -> Result<Vec<SourceTrack>, CoreError> {
    let tracks_value = value_at_path(response, &manifest.response.tracks_path)
        .ok_or_else(|| CoreError::InvalidInput("响应格式错误：缺少曲目列表".into()))?;
    let items = tracks_value
        .as_array()
        .ok_or_else(|| CoreError::InvalidInput("响应格式错误：曲目列表不是数组".into()))?;
    let mut tracks = Vec::new();
    for item in items {
        if !item.is_object() {
            continue;
        }
        let id = value_as_string(mapped_value(item, manifest, "id"))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let title = value_as_string(mapped_value(item, manifest, "title"))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let (Some(id), Some(title)) = (id, title) else {
            continue;
        };
        let artist = value_as_string(mapped_value(item, manifest, "artist"))
            .unwrap_or_default()
            .trim()
            .to_string();
        let album = value_as_string(mapped_value(item, manifest, "album"))
            .unwrap_or_default()
            .trim()
            .to_string();
        let duration_ms = mapped_value(item, manifest, "duration_ms")
            .and_then(|v| v.as_u64().or_else(|| v.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64)))
            .unwrap_or(0);
        let cover_url = optional_http_url(mapped_value(item, manifest, "cover_url"));
        let stream_url = optional_http_url(mapped_value(item, manifest, "stream_url"));
        tracks.push(SourceTrack {
            id,
            title,
            artist,
            album,
            duration_ms,
            cover_url,
            stream_url,
        });
    }
    Ok(tracks)
}

fn parse_search_body(manifest: &SourceManifest, body: &[u8]) -> Result<Vec<SourceTrack>, CoreError> {
    let value: Value = serde_json::from_slice(body)
        .map_err(|e| CoreError::InvalidInput(format!("响应不是有效的 JSON：{e}")))?;
    parse_search_response(manifest, &value)
}

/// Search a source. Empty queries return an empty list without a request.
pub fn search_source(
    manifest: &SourceManifest,
    query: &str,
    page: u32,
    limit: u32,
) -> Result<Vec<SourceTrack>, CoreError> {
    validate_manifest(manifest)?;
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let page_s = page.max(1).to_string();
    let limit_s = limit.to_string();
    let url = expand_template(
        &manifest.search.url,
        &[("query", query), ("page", &page_s), ("limit", &limit_s)],
    );
    let client = http_client(CONNECT_TIMEOUT, SEARCH_TIMEOUT)?;
    let headers = build_headers(&manifest.headers, &manifest.search.headers)?;
    let mut response = client
        .get(&url)
        .headers(headers)
        .send()
        .map_err(|e| CoreError::Network(format!("音源搜索请求失败：{e}")))?;
    if !response.status().is_success() {
        return Err(CoreError::Http(format!(
            "音源搜索失败：HTTP {}",
            response.status().as_u16()
        )));
    }
    let body = read_limited(&mut response, SEARCH_RESPONSE_MAX_BYTES)?;
    parse_search_body(manifest, &body)
}

/// Resolve the audio URL for a source track (per-track URL takes precedence).
pub fn resolve_stream_url(manifest: &SourceManifest, track: &SourceTrack) -> Result<String, CoreError> {
    if let Some(url) = track.stream_url.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if is_valid_http_url(url) {
            return Ok(url.to_string());
        }
        return Err(CoreError::InvalidInput("曲目的 stream_url 必须是 http/https URL".into()));
    }
    validate_manifest(manifest)?;
    let url = expand_template(
        &manifest.stream.url,
        &[("id", &track.id), ("title", &track.title), ("artist", &track.artist)],
    );
    if is_valid_http_url(&url) {
        Ok(url)
    } else {
        Err(CoreError::InvalidInput("解析得到的音频地址不是有效的 http/https URL".into()))
    }
}

pub(crate) fn fnv1a64(parts: &[&str]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in parts {
        for byte in part.as_bytes() {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn guess_extension(url: &str, content_type: Option<&str>) -> String {
    const KNOWN: &[&str] = &["mp3", "flac", "ogg", "oga", "wav", "m4a", "mp4", "aac", "aiff", "aif"];
    if let Ok(parsed) = url::Url::parse(url) {
        let path = parsed.path().to_ascii_lowercase();
        if let Some(ext) = path.rsplit('.').next() {
            if KNOWN.contains(&ext) {
                return match ext {
                    "oga" => "ogg".to_string(),
                    other => other.to_string(),
                };
            }
        }
    }
    if let Some(ct) = content_type {
        let ct = ct.to_ascii_lowercase();
        if ct.contains("mpeg") || ct.contains("mp3") {
            return "mp3".into();
        }
        if ct.contains("flac") {
            return "flac".into();
        }
        if ct.contains("ogg") {
            return "ogg".into();
        }
        if ct.contains("wav") {
            return "wav".into();
        }
        if ct.contains("mp4") || ct.contains("m4a") {
            return "m4a".into();
        }
        if ct.contains("aac") {
            return "aac".into();
        }
        if ct.contains("aiff") {
            return "aiff".into();
        }
    }
    "mp3".into()
}

pub(crate) fn find_cached_file(dir: &Path, hash: &str) -> Option<PathBuf> {
    let prefix = format!("{hash}.");
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with(&prefix) && !name.ends_with(".part") {
            return Some(path);
        }
    }
    None
}

/// Stream a response into `<dir>/<hash>.<ext>` enforcing `max_bytes`. On any failure the
/// temporary `.part` file is removed and no cache entry is created.
#[allow(clippy::too_many_arguments)]
pub(crate) fn download_to_cache_with_limit(
    client: &reqwest::blocking::Client,
    stream_url: &str,
    headers: HeaderMap,
    dir: &Path,
    hash: &str,
    max_bytes: u64,
) -> Result<PathBuf, CoreError> {
    let mut response = client
        .get(stream_url)
        .headers(headers)
        .send()
        .map_err(|e| CoreError::Network(format!("获取音频失败：{e}")))?;
    if !response.status().is_success() {
        return Err(CoreError::Http(format!(
            "获取音频失败：HTTP {}",
            response.status().as_u16()
        )));
    }
    if let Some(declared) = response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|text| text.trim().parse::<u64>().ok())
    {
        if declared > max_bytes {
            return Err(CoreError::InvalidInput(format!(
                "音频超过大小上限（{} 字节）",
                max_bytes
            )));
        }
    }
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let ext = guess_extension(stream_url, content_type.as_deref());
    let part_path = dir.join(format!("{hash}.{ext}.part"));
    let final_path = dir.join(format!("{hash}.{ext}"));

    let cleanup = |part: &Path| {
        let _ = fs::remove_file(part);
    };

    let mut file = match fs::File::create(&part_path) {
        Ok(file) => file,
        Err(e) => {
            cleanup(&part_path);
            return Err(e.into());
        }
    };
    let mut total: u64 = 0;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = match response.read(&mut buffer) {
            Ok(n) => n,
            Err(e) => {
                drop(file);
                cleanup(&part_path);
                return Err(CoreError::Network(format!("下载音频失败：{e}")));
            }
        };
        if read == 0 {
            break;
        }
        total = total.saturating_add(read as u64);
        if total > max_bytes {
            drop(file);
            cleanup(&part_path);
            return Err(CoreError::InvalidInput(format!(
                "音频超过大小上限（{} 字节）",
                max_bytes
            )));
        }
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
    if final_path.exists() {
        let _ = fs::remove_file(&final_path);
    }
    if let Err(e) = fs::rename(&part_path, &final_path) {
        cleanup(&part_path);
        return Err(e.into());
    }
    Ok(final_path)
}

/// Download (or reuse cached) source audio into `<cache>/remote/<source_id>/<hash>.<ext>`.
pub fn acquire_track_audio(
    manifest: &SourceManifest,
    track: &SourceTrack,
    cache_dir: &Path,
) -> Result<PathBuf, CoreError> {
    validate_manifest(manifest)?;
    let stream_url = resolve_stream_url(manifest, track)?;
    let dir = cache_dir.join("remote").join(&manifest.id);
    fs::create_dir_all(&dir)?;
    let hash = format!("{:016x}", fnv1a64(&[&manifest.id, &track.id, &stream_url]));
    if let Some(cached) = find_cached_file(&dir, &hash) {
        return Ok(cached);
    }
    let client = http_client(CONNECT_TIMEOUT, DOWNLOAD_TIMEOUT)?;
    let headers = build_headers(&manifest.headers, &manifest.stream.headers)?;
    download_to_cache_with_limit(&client, &stream_url, headers, &dir, &hash, AUDIO_MAX_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{resp, MockServer};
    use std::collections::BTreeMap;

    fn manifest(search_url: &str, stream_url: &str) -> SourceManifest {
        SourceManifest {
            schema: SOURCE_SCHEMA.into(),
            id: "demo".into(),
            name: "示例音源".into(),
            homepage: Some("https://example.com".into()),
            headers: BTreeMap::new(),
            search: crate::model::SourceSearch {
                url: search_url.into(),
                headers: BTreeMap::new(),
            },
            stream: crate::model::SourceStream {
                url: stream_url.into(),
                headers: BTreeMap::new(),
            },
            response: Default::default(),
        }
    }

    #[test]
    fn validates_manifest_and_templates() {
        let ok = manifest("https://example.com/s?q={query}&p={page}", "https://example.com/a/{id}");
        assert!(validate_manifest(&ok).is_ok());

        let mut bad = ok.clone();
        bad.schema = "other".into();
        assert!(validate_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.id = "Bad_ID".into();
        assert!(validate_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.name = "  ".into();
        assert!(validate_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.search.url = "https://example.com/s".into();
        assert!(validate_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.stream.url = "ftp://example.com/a/{id}".into();
        assert!(validate_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.headers.insert("X-Bad".into(), "a\r\nb".into());
        assert!(validate_manifest(&bad).is_err());

        let mut bad = ok.clone();
        bad.homepage = Some("not a url".into());
        assert!(validate_manifest(&bad).is_err());
    }

    #[test]
    fn template_expansion_percent_encodes() {
        let url = expand_template(
            "https://e.com/s?q={query}&page={page}&x={unknown}",
            &[("query", "周杰伦 晴天"), ("page", "2")],
        );
        assert_eq!(
            url,
            "https://e.com/s?q=%E5%91%A8%E6%9D%B0%E4%BC%A6%20%E6%99%B4%E5%A4%A9&page=2&x={unknown}"
        );
    }

    #[test]
    fn parses_response_with_mapping_and_skips_invalid_entries() {
        let mut m = manifest("https://e.com/s?q={query}", "https://e.com/a/{id}");
        m.response.tracks_path = "data.songs".into();
        m.response.field_map.insert("id".into(), "sid".into());
        m.response.field_map.insert("title".into(), "name".into());
        m.response.field_map.insert("artist".into(), "singer".into());
        m.response.field_map.insert("stream_url".into(), "audio.url".into());
        let response = serde_json::json!({
            "data": { "songs": [
                { "sid": 7, "name": "晴天", "singer": "周杰伦", "audio": { "url": "https://cdn.example.com/7.mp3" } },
                { "sid": "", "name": "ignored" },
                { "sid": "9", "name": "no url" },
                { "sid": 8, "name": "暗号", "audio": { "url": "javascript:bad" } },
                "junk"
            ]}
        });
        let tracks = parse_search_response(&m, &response).unwrap();
        assert_eq!(tracks.len(), 3);
        assert_eq!(tracks[0].id, "7");
        assert_eq!(tracks[0].title, "晴天");
        assert_eq!(tracks[0].stream_url.as_deref(), Some("https://cdn.example.com/7.mp3"));
        assert_eq!(tracks[1].id, "9");
        assert!(tracks[1].stream_url.is_none());
        assert_eq!(tracks[2].id, "8");
        assert!(tracks[2].stream_url.is_none());
        assert_eq!(tracks[2].artist, "");

        assert!(parse_search_response(&m, &serde_json::json!({"data": {}})).is_err());
        assert!(parse_search_response(&m, &serde_json::json!({"data": {"songs": {}}})).is_err());
    }

    #[test]
    fn fetch_manifest_handles_success_schema_errors_and_http_errors() {
        let server = MockServer::start();
        let base = server.base_url();
        let valid = manifest(
            &format!("{base}/search?q={{query}}"),
            &format!("{base}/audio/{{id}}"),
        );
        server.add("/source.json", resp(200, "application/json", serde_json::to_vec(&valid).unwrap()));
        let mut wrong = valid.clone();
        wrong.schema = "nope".into();
        server.add("/wrong.json", resp(200, "application/json", serde_json::to_vec(&wrong).unwrap()));
        server.add("/notjson", resp(200, "text/plain", b"hello".to_vec()));

        let fetched = fetch_manifest(&server.url("/source.json")).unwrap();
        assert_eq!(fetched.id, "demo");
        assert!(fetch_manifest(&server.url("/wrong.json")).is_err());
        assert!(fetch_manifest(&server.url("/notjson")).is_err());
        assert!(fetch_manifest(&server.url("/missing.json")).is_err());
        assert!(fetch_manifest("ftp://x/y").is_err());
    }

    #[test]
    fn search_parse_and_download_roundtrip_with_cache() {
        let server = MockServer::start();
        let base = server.base_url();
        let m = manifest(
            &format!("{base}/search?q={{query}}&page={{page}}&limit={{limit}}"),
            &format!("{base}/audio/{{id}}.mp3"),
        );
        let body = serde_json::json!({ "tracks": [
            { "id": "1", "title": "晴天", "artist": "周杰伦", "duration_ms": 1000 },
            { "id": "2", "title": "bad", "stream_url": format!("{base}/audio/2.mp3") }
        ]});
        server.add("/search", resp(200, "application/json", serde_json::to_vec(&body).unwrap()));
        server.add("/audio/1.mp3", resp(200, "audio/mpeg", vec![b'x'; 4096]));
        server.add("/audio/2.mp3", resp(500, "text/plain", b"oops".to_vec()));

        let tracks = search_source(&m, "周杰伦 晴天", 2, 15).unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].title, "晴天");
        let reqs = server.requests();
        assert!(
            reqs.iter().any(|r| r.contains("q=%E5%91%A8%E6%9D%B0%E4%BC%A6%20%E6%99%B4%E5%A4%A9") && r.contains("page=2") && r.contains("limit=15")),
            "requests: {reqs:?}"
        );

        let cache = tempfile::tempdir().unwrap();
        let p1 = acquire_track_audio(&m, &tracks[0], cache.path()).unwrap();
        assert!(p1.exists());
        assert_eq!(fs::metadata(&p1).unwrap().len(), 4096);
        assert!(p1.starts_with(cache.path().join("remote").join("demo")));
        assert_eq!(p1.extension().and_then(|e| e.to_str()), Some("mp3"));
        let p2 = acquire_track_audio(&m, &tracks[0], cache.path()).unwrap();
        assert_eq!(p1, p2);
        let count = server.requests().iter().filter(|r| r.contains("/audio/1.mp3")).count();
        assert_eq!(count, 1, "cached audio must not be downloaded again");

        // Per-track URL precedence; failing download leaves no cache files.
        let err = acquire_track_audio(&m, &tracks[1], cache.path()).unwrap_err();
        assert!(err.to_string().contains("HTTP"), "{err}");
        let dir = cache.path().join("remote").join("demo");
        let leftover = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".part"))
            .count();
        assert_eq!(leftover, 0);
    }

    #[test]
    fn download_limit_aborts_and_cleans_partial_file() {
        let server = MockServer::start();
        let url = server.url("/a.mp3");
        server.add("/a.mp3", resp(200, "audio/mpeg", vec![b'a'; 2048]));
        let client = http_client(Duration::from_secs(5), Duration::from_secs(10)).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let err = download_to_cache_with_limit(&client, &url, HeaderMap::new(), dir.path(), "hash", 1024)
            .unwrap_err();
        assert!(err.to_string().contains("大小上限"), "{err}");
        let names: Vec<_> = fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.file_name()).collect();
        assert!(names.is_empty(), "leftover files: {names:?}");
    }

    #[test]
    fn download_limit_prechecks_content_length() {
        let server = MockServer::start();
        let url = server.url("/big.mp3");
        // Tiny body with an oversized declared length: only the header precheck
        // can reject this with the size-limit error before streaming.
        server.add(
            "/big.mp3",
            resp(200, "audio/mpeg", b"x".to_vec()).with_content_length(4096),
        );
        let client = http_client(Duration::from_secs(5), Duration::from_secs(10)).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let err = download_to_cache_with_limit(&client, &url, HeaderMap::new(), dir.path(), "hash", 1024)
            .unwrap_err();
        assert!(err.to_string().contains("大小上限"), "{err}");
        let names: Vec<_> = fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.file_name()).collect();
        assert!(names.is_empty(), "leftover files: {names:?}");
    }

    #[test]
    fn search_errors_are_readable() {
        let server = MockServer::start();
        let base = server.base_url();
        let m = manifest(&format!("{base}/search?q={{query}}"), &format!("{base}/a/{{id}}"));
        server.add("/search", resp(500, "text/plain", b"boom".to_vec()));
        assert!(search_source(&m, "x", 1, 20).is_err());
        assert!(search_source(&m, "  ", 1, 20).unwrap().is_empty());

        let bad_json = format!("{base}/bad?q={{query}}");
        server.add("/bad", resp(200, "application/json", b"not json".to_vec()));
        let m2 = manifest(&bad_json, &format!("{base}/a/{{id}}"));
        assert!(search_source(&m2, "x", 1, 20).is_err());
    }

    #[test]
    fn stream_resolution_prefers_track_url_and_validates() {
        let m = manifest("https://e.com/s?q={query}", "https://e.com/audio/{id}?t={title}");
        let track = SourceTrack {
            id: "a b".into(),
            title: "晴天".into(),
            artist: "周杰伦".into(),
            album: String::new(),
            duration_ms: 0,
            cover_url: None,
            stream_url: None,
        };
        let resolved = resolve_stream_url(&m, &track).unwrap();
        assert_eq!(resolved, "https://e.com/audio/a%20b?t=%E6%99%B4%E5%A4%A9");

        let mut with_url = track.clone();
        with_url.stream_url = Some("https://cdn.example.com/track.mp3".into());
        assert_eq!(
            resolve_stream_url(&m, &with_url).unwrap(),
            "https://cdn.example.com/track.mp3"
        );
        with_url.stream_url = Some("file:///etc/passwd".into());
        assert!(resolve_stream_url(&m, &with_url).is_err());
    }

    #[test]
    fn example_manifest_document_is_valid() {
        let text = include_str!("../../../docs/examples/source-manifest.example.json");
        let manifest = parse_manifest_json(text).expect("example manifest parses");
        validate_manifest(&manifest).expect("example manifest passes validation");
        assert_eq!(manifest.schema, crate::model::SOURCE_SCHEMA);
        assert_eq!(manifest.id, "demo-source");
        assert!(manifest.search.url.contains("{query}"));
        assert!(manifest.stream.url.contains("{id}"));
    }
}
