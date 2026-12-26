//! Endpoint implementations for the five built-in online sources.
//!
//! All request/response behavior is a Rust rewrite of the protocols used by
//! LenoMusic (Apache-2.0): Kuwo official + third-party fallback, NetEase weapi,
//! Kugou mobile search + CDN, QQ Music musicu.fcg, Yinyueku aggregate API.

use super::crypto::{kuwo_encrypt_query, md5_hex, netease_weapi_body};
use super::{ext_from_url, OnlineConfig, OnlineTrack};
use crate::CoreError;
use reqwest::blocking::{Client, RequestBuilder};
use reqwest::header::{
    HeaderMap, HeaderValue, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, LOCATION, ORIGIN,
    RANGE, REFERER, USER_AGENT,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/148.0.0.0 Safari/537.36";
const KUWO_OFFICIAL_UA: &str = "okhttp/3.10.0";
const FALLBACK_Q36: &str = "6c9d3cd110abca9b16311cee10001e717614";

const SEARCH_RESPONSE_MAX_BYTES: u64 = 4 * 1024 * 1024;
const JSON_RESPONSE_MAX_BYTES: u64 = 2 * 1024 * 1024;
const AUDIO_HEAD_MAX_BYTES: u64 = 256 * 1024;
const MIN_AUDIO_BYTES: u64 = 131_072;

const KUWO_SIGNED_SOURCES: [&str; 4] = [
    "kwplayerhd_ar_4.3.0.8_tianbao_T1A_qirui.apk",
    "kwplayercar_ar_6.0.0.9_B_jiakong_vh.apk",
    "kwplayercar_ar_6.0.1.0_apk_keluze.apk",
    "kwplayer_ar_4.4.2.7_B_nuoweida_vh.apk",
];
const NETEASE_LEVELS: [&str; 5] = ["jymaster", "hires", "lossless", "exhigh", "standard"];
const QQ_QUALITIES: [&str; 6] = ["14", "13", "12", "11", "10", "9"];
const KUGOU_BRS: [&str; 2] = ["2000", "999000"];

// ------------------------------------------------------------------ small helpers

fn json_err(err: serde_json::Error) -> CoreError {
    CoreError::InvalidInput(format!("响应不是有效的 JSON：{err}"))
}

fn map_req_err(context: &str, err: reqwest::Error) -> CoreError {
    if err.is_timeout() {
        CoreError::Network("请求超时".into())
    } else if err.is_connect() {
        CoreError::Network(format!("{context}：无法连接服务器"))
    } else {
        CoreError::Network(format!("{context}：{err}"))
    }
}

fn read_text(response: &mut reqwest::blocking::Response, limit: u64) -> Result<String, CoreError> {
    let body = crate::read_limited(response, limit)?;
    String::from_utf8(body).map_err(|_| CoreError::InvalidInput("响应不是有效的 UTF-8 文本".into()))
}

fn ensure_ok(response: &reqwest::blocking::Response) -> Result<(), CoreError> {
    if response.status().is_success() {
        Ok(())
    } else {
        Err(CoreError::Http(format!(
            "HTTP {}",
            response.status().as_u16()
        )))
    }
}

fn build_url(base: &str, pairs: &[(&str, &str)]) -> String {
    match url::Url::parse(base) {
        Ok(mut url) => {
            {
                let mut query = url.query_pairs_mut();
                for (key, value) in pairs {
                    query.append_pair(key, value);
                }
            }
            url.to_string()
        }
        Err(_) => base.to_string(),
    }
}

fn form_encode(pairs: &[(&str, &str)]) -> String {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    for (key, value) in pairs {
        serializer.append_pair(key, value);
    }
    serializer.finish()
}

fn val_str(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(num)) => num.to_string(),
        _ => String::new(),
    }
}

fn val_i64(value: &Value, key: &str) -> i64 {
    match value.get(key) {
        Some(Value::Number(num)) => num
            .as_i64()
            .or_else(|| num.as_f64().map(|f| f as i64))
            .unwrap_or(0),
        Some(Value::String(text)) => text.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

fn audio_request(client: &Client, url: &str, ua: &str) -> RequestBuilder {
    client.get(url).header(USER_AGENT, ua)
}

/// Timeout for the next HTTP request: capped by `cap` and by the shared stage-B
/// deadline. Returns `None` once the deadline is exhausted.
fn request_timeout(deadline: Option<Instant>, cap: Duration) -> Option<Duration> {
    let timeout = match deadline {
        Some(deadline) => {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return None;
            }
            cap.min(remaining)
        }
        None => cap,
    };
    if timeout.is_zero() {
        None
    } else {
        Some(timeout)
    }
}

// ------------------------------------------------------------------ Kuwo parsing

/// Parse a Kuwo MINFO style size string (`43.64Mb`, `999.06Kb`, ...).
pub(super) fn parse_cell_size(raw: &str) -> Option<u64> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    let (number, factor) = if let Some(rest) = lower.strip_suffix("kb") {
        (rest, 1024f64)
    } else if let Some(rest) = lower.strip_suffix("mb") {
        (rest, 1_048_576f64)
    } else if let Some(rest) = lower.strip_suffix("gb") {
        (rest, 1_073_741_824f64)
    } else if let Some(rest) = lower.strip_suffix('b') {
        (rest, 1f64)
    } else {
        return None;
    };
    let number = number.trim();
    if number.is_empty() {
        return None;
    }
    let mut dots = 0;
    for byte in number.bytes() {
        if byte == b'.' {
            dots += 1;
            if dots > 1 {
                return None;
            }
        } else if !byte.is_ascii_digit() {
            return None;
        }
    }
    let parsed: f64 = number.parse().ok()?;
    if !parsed.is_finite() || parsed < 0.0 {
        return None;
    }
    Some((parsed * factor) as u64)
}

fn minfo_field<'a>(level: &'a str, key: &str) -> &'a str {
    let needle = format!("{key}:");
    let Some(pos) = level.find(&needle) else {
        return "";
    };
    let rest = &level[pos + needle.len()..];
    let end = rest
        .find(|ch| ch == ',' || ch == ';')
        .unwrap_or(rest.len());
    rest[..end].trim()
}

fn parse_kuwo_minfo(minfo: &str) -> (String, u64) {
    let mut best: Option<u64> = None;
    let mut best_format = String::new();
    for level in minfo.split(';') {
        let size = parse_cell_size(minfo_field(level, "size"));
        if let Some(size) = size {
            if best.is_none_or(|current| size > current) {
                best = Some(size);
                best_format = minfo_field(level, "format").to_ascii_lowercase();
            }
        }
    }
    (best_format, best.unwrap_or(0))
}

fn kuwo_cover(short: &str) -> Option<String> {
    let trimmed = short.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized = if let Some(rest) = trimmed.strip_prefix("120/") {
        format!("500/{rest}")
    } else {
        trimmed.to_string()
    };
    if normalized.starts_with("http://") || normalized.starts_with("https://") {
        Some(normalized)
    } else {
        Some(format!("https://img2.kuwo.cn/star/albumcover/{normalized}"))
    }
}

/// Parse a Kuwo search response into normalized rows.
pub(super) fn parse_kuwo_search(body: &str) -> Result<Vec<OnlineTrack>, CoreError> {
    let root: Value = serde_json::from_str(body).map_err(json_err)?;
    let items = root
        .get("abslist")
        .and_then(Value::as_array)
        .ok_or_else(|| CoreError::InvalidInput("响应格式错误：缺少曲目列表".into()))?;
    let mut rows = Vec::new();
    for item in items {
        if !item.is_object() {
            continue;
        }
        let raw_id = val_str(item, "MUSICRID");
        let id = raw_id.trim().strip_prefix("MUSIC_").unwrap_or(raw_id.trim());
        let title = val_str(item, "SONGNAME").trim().to_string();
        if id.is_empty() || title.is_empty() {
            continue;
        }
        let (format, size_bytes) = parse_kuwo_minfo(&val_str(item, "MINFO"));
        let duration_secs = val_i64(item, "DURATION").max(0) as u64;
        rows.push(OnlineTrack {
            source_id: "kuwo".into(),
            id: id.to_string(),
            title,
            artist: val_str(item, "ARTIST").trim().to_string(),
            album: val_str(item, "ALBUM").trim().to_string(),
            duration_ms: duration_secs.saturating_mul(1000),
            format,
            size_bytes,
            cover_url: kuwo_cover(&val_str(item, "web_albumpic_short")),
            stream_url: None,
            playable: false,
            hidden_reason: None,
        });
    }
    Ok(rows)
}

// ------------------------------------------------------------------ NetEase parsing

/// Parse a NetEase `/weapi/search/get` response.
pub(super) fn parse_netease_search(body: &str) -> Result<Vec<OnlineTrack>, CoreError> {
    let root: Value = serde_json::from_str(body).map_err(json_err)?;
    if root.get("code").is_some() && val_i64(&root, "code") != 200 {
        return Err(CoreError::InvalidInput(format!(
            "接口返回 code={}",
            val_i64(&root, "code")
        )));
    }
    let result = root
        .get("result")
        .filter(|value| value.is_object())
        .ok_or_else(|| CoreError::InvalidInput("响应格式错误：缺少 result".into()))?;
    let songs = result
        .get("songs")
        .and_then(Value::as_array)
        .ok_or_else(|| CoreError::InvalidInput("响应格式错误：缺少歌曲列表".into()))?;
    let mut rows = Vec::new();
    for song in songs {
        if !song.is_object() {
            continue;
        }
        let id = val_str(song, "id");
        let id = if let Ok(parsed) = id.parse::<i64>() {
            if parsed > 0 {
                parsed.to_string()
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        let title = val_str(song, "name").trim().to_string();
        if id.is_empty() || title.is_empty() {
            continue;
        }
        let artists = song
            .get("artists")
            .and_then(Value::as_array)
            .or_else(|| song.get("ar").and_then(Value::as_array));
        let artist = artists
            .map(|list| {
                list.iter()
                    .filter_map(|entry| entry.get("name").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .unwrap_or_default();
        let album = song
            .get("album")
            .filter(|value| value.is_object())
            .or_else(|| song.get("al").filter(|value| value.is_object()))
            .map(|entry| val_str(entry, "name"))
            .unwrap_or_default();
        let mut duration_ms = val_i64(song, "duration");
        if duration_ms == 0 {
            duration_ms = val_i64(song, "dt");
        }
        rows.push(OnlineTrack {
            source_id: "netease".into(),
            id,
            title,
            artist,
            album,
            duration_ms: duration_ms.max(0) as u64,
            format: String::new(),
            size_bytes: 0,
            cover_url: None,
            stream_url: None,
            playable: false,
            hidden_reason: None,
        });
    }
    Ok(rows)
}

pub(super) fn parse_netease_sizes(body: &str) -> Result<BTreeMap<String, u64>, CoreError> {
    let root: Value = serde_json::from_str(body).map_err(json_err)?;
    let data = root
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| CoreError::InvalidInput("响应格式错误：缺少 data".into()))?;
    let mut out = BTreeMap::new();
    for item in data {
        if !item.is_object() {
            continue;
        }
        let id = val_str(item, "id");
        let size = val_i64(item, "size");
        if !id.is_empty() && id != "0" && size > 0 {
            out.insert(id, size as u64);
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------ Kugou parsing

fn kugou_tier_ok(
    item: &Value,
    hash_key: &str,
    size_key: &str,
    pay_key: &str,
    price_key: &str,
    privilege_key: &str,
) -> bool {
    !val_str(item, hash_key).is_empty()
        && val_i64(item, size_key) > 0
        && val_i64(item, pay_key) == 0
        && val_i64(item, price_key) == 0
        && val_i64(item, privilege_key) == 0
}

/// Parse a Kugou mobile search response into rows.
pub(super) fn parse_kugou_search(body: &str) -> Result<Vec<OnlineTrack>, CoreError> {
    let root: Value = serde_json::from_str(body).map_err(json_err)?;
    let info = root
        .get("data")
        .and_then(|data| data.get("info"))
        .and_then(Value::as_array)
        .ok_or_else(|| CoreError::InvalidInput("响应格式错误：缺少曲目列表".into()))?;
    let mut rows = Vec::new();
    for item in info {
        if !item.is_object() {
            continue;
        }
        let hash128 = val_str(item, "hash");
        if hash128.is_empty() {
            continue;
        }
        let (id, format, size_bytes) = if kugou_tier_ok(
            item,
            "sqhash",
            "sqfilesize",
            "pay_type_sq",
            "price_sq",
            "sqprivilege",
        ) {
            (
                val_str(item, "sqhash"),
                "flac".to_string(),
                val_i64(item, "sqfilesize").max(0) as u64,
            )
        } else if kugou_tier_ok(
            item,
            "320hash",
            "320filesize",
            "pay_type_320",
            "price_320",
            "320privilege",
        ) {
            (
                val_str(item, "320hash"),
                "mp3".to_string(),
                val_i64(item, "320filesize").max(0) as u64,
            )
        } else if kugou_tier_ok(item, "hash", "filesize", "pay_type", "price", "privilege") {
            (
                hash128.clone(),
                "mp3".to_string(),
                val_i64(item, "filesize").max(0) as u64,
            )
        } else {
            (hash128.clone(), String::new(), 0)
        };
        let title = val_str(item, "songname").trim().to_string();
        if title.is_empty() {
            continue;
        }
        rows.push(OnlineTrack {
            source_id: "kugou".into(),
            id,
            title,
            artist: val_str(item, "singername").trim().to_string(),
            album: val_str(item, "album_name").trim().to_string(),
            duration_ms: (val_i64(item, "duration").max(0) as u64).saturating_mul(1000),
            format,
            size_bytes,
            cover_url: None,
            stream_url: None,
            playable: false,
            hidden_reason: None,
        });
    }
    Ok(rows)
}

/// Kugou Web search enrichment: `{uppercase hash -> (ResFileHash, ResFileSize)}`.
pub(super) fn parse_kugou_web_res(body: &str) -> BTreeMap<String, (String, u64)> {
    let mut out = BTreeMap::new();
    let Ok(root) = serde_json::from_str::<Value>(body) else {
        return out;
    };
    let Some(lists) = root
        .get("data")
        .and_then(|data| data.get("lists"))
        .and_then(Value::as_array)
    else {
        return out;
    };
    for item in lists {
        if !item.is_object() {
            continue;
        }
        let hash = val_str(item, "FileHash").to_ascii_uppercase();
        if hash.is_empty() {
            continue;
        }
        let res_hash = val_str(item, "ResFileHash").to_ascii_uppercase();
        let res_size = val_i64(item, "ResFileSize");
        if res_hash.is_empty() || res_size <= 0 {
            continue;
        }
        let entry = (res_hash, res_size as u64);
        for key in ["FileHash", "HQFileHash", "SQFileHash"] {
            let key = val_str(item, key).to_ascii_uppercase();
            if !key.is_empty() {
                out.insert(key, entry.clone());
            }
        }
    }
    out
}

pub(super) fn merge_kugou_web_res(rows: &mut [OnlineTrack], web_map: &BTreeMap<String, (String, u64)>) {
    if web_map.is_empty() {
        return;
    }
    for row in rows {
        if !row.has_size() {
            continue;
        }
        let Some((res_hash, res_size)) = web_map.get(&row.id.to_ascii_uppercase()) else {
            continue;
        };
        if *res_size > row.size_bytes {
            row.id = res_hash.clone();
            row.format = "flac".into();
            row.size_bytes = *res_size;
            row.stream_url = None;
        }
    }
}

/// Kugou Web search enrichment: `{uppercase hash -> 480px cover URL}`.
pub(super) fn parse_kugou_web_images(body: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(root) = serde_json::from_str::<Value>(body) else {
        return out;
    };
    let Some(lists) = root
        .get("data")
        .and_then(|data| data.get("lists"))
        .and_then(Value::as_array)
    else {
        return out;
    };
    for item in lists {
        if !item.is_object() {
            continue;
        }
        let mut image = val_str(item, "Image");
        if image.is_empty() {
            image = val_str(item, "AlbumImage");
        }
        if image.is_empty() || !image.contains("imge.kugou.com/stdmusic") {
            continue;
        }
        let image = image.replace("{size}", "480");
        for key in ["FileHash", "HQFileHash", "SQFileHash", "ResFileHash"] {
            let key = val_str(item, key).to_ascii_uppercase();
            if !key.is_empty() {
                out.insert(key, image.clone());
            }
        }
    }
    out
}

pub(super) fn merge_kugou_web_images(rows: &mut [OnlineTrack], images: &BTreeMap<String, String>) {
    for row in rows {
        if let Some(image) = images.get(&row.id.to_ascii_uppercase()) {
            row.cover_url = Some(image.clone());
        }
    }
}

// ------------------------------------------------------------------ QQ parsing

/// Parse a QQ Music `musicu.fcg` mobile search response.
pub(super) fn parse_qq_search(body: &str) -> Result<Vec<OnlineTrack>, CoreError> {
    let root: Value = serde_json::from_str(body).map_err(json_err)?;
    let module = root
        .get("music.search.SearchCgiService.DoSearchForQQMusicMobile")
        .ok_or_else(|| CoreError::InvalidInput("响应格式错误：缺少搜索结果模块".into()))?;
    let Some(data) = module.get("data").filter(|value| value.is_object()) else {
        return Ok(Vec::new());
    };
    let Some(items) = data
        .get("body")
        .and_then(|body| body.get("item_song"))
        .and_then(Value::as_array)
    else {
        return Ok(Vec::new());
    };
    let tiers: [(&str, &str, &str); 5] = [
        ("F000", "flac", "size_flac"),
        ("A000", "ape", "size_ape"),
        ("M800", "mp3", "size_320mp3"),
        ("O600", "ogg", "size_192ogg"),
        ("M500", "mp3", "size_128mp3"),
    ];
    let mut rows = Vec::new();
    for item in items {
        if !item.is_object() {
            continue;
        }
        let mid = val_str(item, "mid");
        if mid.is_empty() {
            continue;
        }
        let Some(file) = item.get("file").filter(|value| value.is_object()) else {
            continue;
        };
        let pay_down = item
            .get("pay")
            .filter(|value| value.is_object())
            .map(|pay| val_i64(pay, "pay_down"))
            .unwrap_or(0);
        let artist = item
            .get("singer")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|entry| entry.get("name").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .unwrap_or_default();
        let album_obj = item.get("album").filter(|value| value.is_object());
        let album = album_obj.map(|entry| val_str(entry, "name")).unwrap_or_default();
        let mut album_mid = album_obj.map(|entry| val_str(entry, "mid")).unwrap_or_default();
        if album_mid.is_empty() {
            album_mid = album_obj
                .map(|entry| val_str(entry, "albummid"))
                .unwrap_or_default();
        }
        if album_mid.is_empty() {
            album_mid = val_str(item, "albummid");
        }
        let mut prefix = String::new();
        let mut format = String::new();
        let mut size_bytes = 0u64;
        for (tier_prefix, tier_format, size_key) in tiers {
            let size = val_i64(file, size_key);
            if size > 0 && pay_down == 0 {
                prefix = tier_prefix.to_string();
                format = tier_format.to_string();
                size_bytes = size as u64;
                break;
            }
        }
        let title = val_str(item, "name").trim().to_string();
        if title.is_empty() {
            continue;
        }
        let cover_url = if album_mid.trim().is_empty() {
            None
        } else {
            Some(format!(
                "https://y.gtimg.cn/music/photo_new/T002R500x500M000{}.jpg",
                album_mid.trim()
            ))
        };
        rows.push(OnlineTrack {
            source_id: "qq".into(),
            id: format!("{mid}#{prefix}"),
            title,
            artist,
            album,
            duration_ms: (val_i64(item, "interval").max(0) as u64).saturating_mul(1000),
            format,
            size_bytes,
            cover_url,
            stream_url: None,
            playable: false,
            hidden_reason: None,
        });
    }
    Ok(rows)
}

// ------------------------------------------------------------------ Yinyueku parsing

fn make_yinyueku_id(source: &str, id: &str, sign: &str, lyric_id: &str, pic_id: &str) -> String {
    let base = format!("{source}#{id}#{sign}#{lyric_id}");
    if pic_id.is_empty() {
        base
    } else {
        format!("{base}#{pic_id}")
    }
}

fn parse_yinyueku_id(id: &str) -> [String; 5] {
    let mut parts: Vec<String> = id.splitn(5, '#').map(|part| part.to_string()).collect();
    parts.resize(5, String::new());
    [
        parts[0].clone(),
        parts[1].clone(),
        parts[2].clone(),
        parts[3].clone(),
        parts[4].clone(),
    ]
}

/// Parse a Yinyueku search response (top-level JSON array).
pub(super) fn parse_yinyueku_search(body: &str) -> Result<Vec<OnlineTrack>, CoreError> {
    let value: Value = serde_json::from_str(body).map_err(json_err)?;
    let items = value
        .as_array()
        .ok_or_else(|| CoreError::InvalidInput("响应格式错误：曲目列表不是数组".into()))?;
    let mut rows = Vec::new();
    for item in items {
        if !item.is_object() {
            continue;
        }
        let id = val_str(item, "id");
        let source = val_str(item, "source");
        if id.is_empty() || source.is_empty() {
            continue;
        }
        let sign = val_str(item, "sign");
        let mut lyric_id = val_str(item, "lyric_id");
        if lyric_id.is_empty() {
            lyric_id = id.clone();
        }
        let pic_id = val_str(item, "pic_id");
        let artist = item
            .get("artist")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .filter_map(|entry| match entry {
                        Value::String(text) => Some(text.clone()),
                        Value::Number(num) => Some(num.to_string()),
                        _ => None,
                    })
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .unwrap_or_default();
        let title = val_str(item, "name").trim().to_string();
        if title.is_empty() {
            continue;
        }
        rows.push(OnlineTrack {
            source_id: "yinyueku".into(),
            id: make_yinyueku_id(&source, &id, &sign, &lyric_id, &pic_id),
            title,
            artist,
            album: val_str(item, "album").trim().to_string(),
            duration_ms: 0,
            format: String::new(),
            size_bytes: 0,
            cover_url: None,
            stream_url: None,
            playable: false,
            hidden_reason: None,
        });
    }
    Ok(rows)
}

pub(super) fn parse_yinyueku_url(body: &str) -> Option<String> {
    let text = body.trim();
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(map)) => {
            let link = map
                .get("url")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            if link.starts_with("http") {
                Some(link.to_string())
            } else {
                None
            }
        }
        Ok(_) => None,
        Err(_) => {
            if text.starts_with("http") {
                Some(text.to_string())
            } else {
                None
            }
        }
    }
}

// ------------------------------------------------------------------ stage A: search

pub(crate) fn search_source(
    source_id: &str,
    query: &str,
    limit: u32,
    config: &OnlineConfig,
) -> Result<Vec<OnlineTrack>, CoreError> {
    match source_id {
        "kuwo" => search_kuwo(query, limit, config),
        "netease" => search_netease(query, limit, config),
        "kugou" => search_kugou(query, limit, config),
        "qq" => search_qq(query, limit, config),
        "yinyueku" => search_yinyueku(query, limit, config),
        other => Err(CoreError::InvalidInput(format!("未知音源：{other}"))),
    }
}

fn search_kuwo(query: &str, limit: u32, config: &OnlineConfig) -> Result<Vec<OnlineTrack>, CoreError> {
    let client = crate::http_client(config.timeouts.connect, config.timeouts.search)?;
    let rn = limit.to_string();
    let url = build_url(
        &config.endpoints.kuwo_search,
        &[
            ("vipver", "1"),
            ("client", "kt"),
            ("ft", "music"),
            ("cluster", "0"),
            ("strategy", "2012"),
            ("encoding", "utf8"),
            ("rformat", "json"),
            ("mobi", "1"),
            ("issubtitle", "1"),
            ("show_copyright_off", "1"),
            ("pn", "0"),
            ("rn", &rn),
            ("all", query),
        ],
    );
    let mut response = audio_request(&client, &url, BROWSER_UA)
        .timeout(config.timeouts.search)
        .send()
        .map_err(|err| map_req_err("搜索请求失败", err))?;
    ensure_ok(&response)?;
    let body = read_text(&mut response, SEARCH_RESPONSE_MAX_BYTES)?;
    parse_kuwo_search(&body)
}

fn search_netease(query: &str, limit: u32, config: &OnlineConfig) -> Result<Vec<OnlineTrack>, CoreError> {
    let client = crate::http_client(config.timeouts.connect, config.timeouts.search)?;
    let base = config.endpoints.netease_base.trim_end_matches('/');
    let url = format!("{base}/weapi/search/get?csrf_token=");
    let payload = format!(
        "{{\"s\":{},\"type\":\"1\",\"limit\":\"{limit}\",\"offset\":\"0\"}}",
        serde_json::to_string(query).unwrap_or_else(|_| "\"\"".into())
    );
    let mut response = client
        .post(&url)
        .header(USER_AGENT, BROWSER_UA)
        .header(REFERER, format!("{base}/"))
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .timeout(config.timeouts.search)
        .body(netease_weapi_body(&payload))
        .send()
        .map_err(|err| map_req_err("搜索请求失败", err))?;
    ensure_ok(&response)?;
    let body = read_text(&mut response, SEARCH_RESPONSE_MAX_BYTES)?;
    let mut rows = parse_netease_search(&body)?;

    if !rows.is_empty() {
        let ids: Vec<String> = rows.iter().map(|row| row.id.clone()).collect();
        let payload = format!(
            "{{\"ids\":\"[{}]\",\"level\":\"exhigh\",\"encodeType\":\"mp3\"}}",
            ids.join(",")
        );
        let url = format!("{base}/weapi/song/enhance/player/url/v1?csrf_token=");
        let batch = client
            .post(&url)
            .header(USER_AGENT, BROWSER_UA)
            .header(REFERER, format!("{base}/"))
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .timeout(config.timeouts.search)
            .body(netease_weapi_body(&payload))
            .send();
        if let Ok(mut response) = batch {
            if response.status().is_success() {
                if let Ok(body) = read_text(&mut response, SEARCH_RESPONSE_MAX_BYTES) {
                    if let Ok(sizes) = parse_netease_sizes(&body) {
                        for row in &mut rows {
                            if let Some(size) = sizes.get(&row.id) {
                                row.format = "mp3".into();
                                row.size_bytes = *size;
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(rows)
}

fn search_kugou(query: &str, limit: u32, config: &OnlineConfig) -> Result<Vec<OnlineTrack>, CoreError> {
    let client = crate::http_client(config.timeouts.connect, config.timeouts.search)?;
    let pagesize = limit.to_string();
    let url = build_url(
        &config.endpoints.kugou_search,
        &[
            ("format", "json"),
            ("keyword", query),
            ("page", "1"),
            ("pagesize", &pagesize),
            ("showtype", "1"),
        ],
    );
    let mut response = audio_request(&client, &url, BROWSER_UA)
        .timeout(config.timeouts.search)
        .send()
        .map_err(|err| map_req_err("搜索请求失败", err))?;
    ensure_ok(&response)?;
    let body = read_text(&mut response, SEARCH_RESPONSE_MAX_BYTES)?;
    let mut rows = parse_kugou_search(&body)?;
    if !rows.is_empty() {
        let url = build_url(
            &config.endpoints.kugou_web_search,
            &[
                ("format", "json"),
                ("keyword", query),
                ("platform", "WebFilter"),
                ("page", "1"),
                ("pagesize", &pagesize),
            ],
        );
        if let Ok(mut web) = audio_request(&client, &url, BROWSER_UA)
            .timeout(config.timeouts.search)
            .send()
        {
            if web.status().is_success() {
                if let Ok(web_body) = read_text(&mut web, SEARCH_RESPONSE_MAX_BYTES) {
                    merge_kugou_web_res(&mut rows, &parse_kugou_web_res(&web_body));
                    merge_kugou_web_images(&mut rows, &parse_kugou_web_images(&web_body));
                }
            }
        }
    }
    Ok(rows)
}

fn qq_comm(ct: &str) -> Value {
    json!({
        "ct": ct.parse::<u64>().unwrap_or(0),
        "cv": "13020508",
        "v": "13020508",
        "QIMEI36": FALLBACK_Q36,
        "tmeAppID": "qqmusic",
        "format": "json",
        "inCharset": "-utf-8",
        "outCharset": "-utf-8",
        "uid": "3931641530"
    })
}

fn qq_search_once(
    client: &Client,
    query: &str,
    limit: u32,
    config: &OnlineConfig,
) -> Result<Vec<OnlineTrack>, CoreError> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let search_id = format!("{}", now.wrapping_mul(2654435761));
    let payload = json!({
        "searchid": search_id,
        "query": query,
        "search_type": 0,
        "num_per_page": limit,
        "page_num": 1,
        "highlight": 1,
        "grp": 1
    });
    let body = json!({
        "comm": qq_comm("11"),
        "music.search.SearchCgiService.DoSearchForQQMusicMobile": {
            "module": "music.search.SearchCgiService",
            "method": "DoSearchForQQMusicMobile",
            "param": payload
        }
    })
    .to_string();
    let mut response = client
        .post(&config.endpoints.qq_api)
        .header(USER_AGENT, BROWSER_UA)
        .header(REFERER, "https://y.qq.com/")
        .header(ORIGIN, "https://y.qq.com")
        .header(CONTENT_TYPE, "application/json")
        .timeout(config.timeouts.search)
        .body(body)
        .send()
        .map_err(|err| map_req_err("搜索请求失败", err))?;
    ensure_ok(&response)?;
    let body = read_text(&mut response, SEARCH_RESPONSE_MAX_BYTES)?;
    parse_qq_search(&body)
}

fn search_qq(query: &str, limit: u32, config: &OnlineConfig) -> Result<Vec<OnlineTrack>, CoreError> {
    let client = crate::http_client(config.timeouts.connect, config.timeouts.search)?;
    let mut last_error: Option<CoreError> = None;
    for attempt in 0..4 {
        if attempt > 0 {
            let delay = config.timeouts.qq_retry_delays[attempt - 1];
            if !delay.is_zero() {
                std::thread::sleep(delay);
            }
        }
        match qq_search_once(&client, query, limit, config) {
            Ok(rows) if !rows.is_empty() => return Ok(rows),
            Ok(_) => {
                // The latest attempt succeeded with an empty result: clear
                // errors from earlier attempts so the empty list is returned.
                last_error = None;
            }
            Err(err) => {
                last_error = Some(err);
            }
        }
    }
    match last_error {
        Some(err) => Err(err),
        None => Ok(Vec::new()),
    }
}

fn search_yinyueku(query: &str, limit: u32, config: &OnlineConfig) -> Result<Vec<OnlineTrack>, CoreError> {
    let client = crate::http_client(config.timeouts.connect, config.timeouts.yinyueku_search)?;
    let count = limit.to_string();
    let body = form_encode(&[
        ("types", "search"),
        ("count", &count),
        ("pages", "1"),
        ("name", query),
    ]);
    let mut response = client
        .post(&config.endpoints.yinyueku_api)
        .header(USER_AGENT, BROWSER_UA)
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .timeout(config.timeouts.yinyueku_search)
        .body(body)
        .send()
        .map_err(|err| map_req_err("搜索请求失败", err))?;
    ensure_ok(&response)?;
    let text = read_text(&mut response, SEARCH_RESPONSE_MAX_BYTES)?;
    parse_yinyueku_search(&text)
}

// ------------------------------------------------------------------ audio probing helpers

fn range_total(content_range: &str) -> Option<u64> {
    let (_, tail) = content_range.split_once('/')?;
    let tail = tail.trim();
    if tail.is_empty() || !tail.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    tail.parse().ok()
}

fn audio_head_ok(raw: &[u8], want_flac: bool) -> bool {
    if raw.len() < 4 {
        return false;
    }
    if &raw[..4] == b"fLaC" {
        return true;
    }
    if want_flac {
        return false;
    }
    if raw.starts_with(b"ID3") || raw.starts_with(b"OggS") || raw.starts_with(b"RIFF") {
        return true;
    }
    if raw.len() >= 8 && &raw[4..8] == b"ftyp" {
        return true;
    }
    raw[0] == 0xFF && (raw[1] & 0xE0) == 0xE0
}

fn is_trial_preview_size(size: u64) -> bool {
    size == 252_992 || size == 208_879
}

fn audio_link_ok(client: &Client, link: &str, want_flac: bool, config: &OnlineConfig) -> bool {
    if ext_from_url(link).is_none() {
        return false;
    }
    if want_flac && ext_from_url(link) != Some("flac") {
        return false;
    }
    let Ok(mut response) = audio_request(client, link, BROWSER_UA)
        .header(RANGE, "bytes=0-63")
        .timeout(config.timeouts.audio_probe)
        .send()
    else {
        return false;
    };
    let status = response.status().as_u16();
    if status != 200 && status != 206 {
        return false;
    }
    let content_range = response
        .headers()
        .get(CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let Ok(raw) = crate::read_limited(&mut response, AUDIO_HEAD_MAX_BYTES) else {
        return false;
    };
    let total = if status == 206 {
        content_range.as_deref().and_then(range_total)
    } else {
        Some(raw.len() as u64)
    };
    if let Some(total) = total {
        if total > 0 {
            if total < MIN_AUDIO_BYTES {
                return false;
            }
            if total > crate::sources::AUDIO_MAX_BYTES {
                return false;
            }
            if is_trial_preview_size(total) {
                return false;
            }
        }
    }
    audio_head_ok(&raw, want_flac)
}

/// Whether a size reported by stage B probing is acceptable for playback:
/// prevents marking tracks playable when the download would reject them.
fn stage_b_size_ok(size: u64) -> bool {
    size >= MIN_AUDIO_BYTES
        && size <= crate::sources::AUDIO_MAX_BYTES
        && !is_trial_preview_size(size)
}

/// Probe the total byte length of a media link using HEAD only. Never issues a
/// body-carrying GET, so CDNs that ignore Range cannot push the whole file.
/// Falls back to a HEAD request with `Range: bytes=0-0` when the plain HEAD
/// response lacks a usable length header.
fn remote_len(client: &Client, link: &str, deadline: Option<Instant>, cap: Duration) -> u64 {
    if let Some(timeout) = request_timeout(deadline, cap) {
        if let Ok(head) = client
            .head(link)
            .header(USER_AGENT, BROWSER_UA)
            .timeout(timeout)
            .send()
        {
            if head.status().is_success() {
                if let Some(len) = head
                    .headers()
                    .get(CONTENT_LENGTH)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|text| text.trim().parse::<u64>().ok())
                {
                    if len > 0 {
                        return len;
                    }
                }
            }
        }
    }
    if let Some(timeout) = request_timeout(deadline, cap) {
        let range_head = client
            .head(link)
            .header(USER_AGENT, BROWSER_UA)
            .header(RANGE, "bytes=0-0")
            .timeout(timeout)
            .send();
        if let Ok(response) = range_head {
            if response.status().as_u16() == 206 {
                if let Some(total) = response
                    .headers()
                    .get(CONTENT_RANGE)
                    .and_then(|value| value.to_str().ok())
                    .and_then(range_total)
                {
                    if total > 0 {
                        return total;
                    }
                }
            } else if response.status().is_success() {
                if let Some(len) = response
                    .headers()
                    .get(CONTENT_LENGTH)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|text| text.trim().parse::<u64>().ok())
                {
                    return len;
                }
            }
        }
    }
    0
}

fn redirect_target(
    config: &OnlineConfig,
    api: &str,
    deadline: Option<Instant>,
    cap: Duration,
) -> Option<String> {
    let timeout = request_timeout(deadline, cap)?;
    let client =
        crate::http_client_no_redirect(config.timeouts.connect, timeout).ok()?;
    let mut response = audio_request(&client, api, BROWSER_UA)
        .timeout(timeout)
        .send()
        .ok()?;
    let mut link = response
        .headers()
        .get(LOCATION)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim().to_string())
        .unwrap_or_default();
    if link.is_empty() {
        let body = read_text(&mut response, 256 * 1024).unwrap_or_default();
        let trimmed = body.trim();
        if trimmed.starts_with('{') {
            if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
                link = val_str(&value, "url").trim().to_string();
            }
        }
    }
    if !link.starts_with("http") || link == api {
        return None;
    }
    Some(link)
}

// ------------------------------------------------------------------ Kuwo direct link

fn signed_br(format: &str) -> &'static str {
    match format {
        "flac" | "2000kflac" => "2000kflac",
        "mp3128" | "128kmp3" => "128kmp3",
        _ => "320kmp3",
    }
}

fn kuwo_playable_format(format: &str) -> bool {
    matches!(
        format,
        "mp3" | "flac" | "m4a" | "ogg" | "wav" | "ape"
    )
}

fn extract_kuwo_mobi_url(body: &str) -> Option<String> {
    for raw_line in body.lines() {
        let line = raw_line.trim();
        let Some(rest) = line.strip_prefix("url=") else {
            continue;
        };
        let link = rest.trim();
        let cut = link
            .find('$')
            .into_iter()
            .chain(link.find(' '))
            .min()
            .unwrap_or(link.len());
        let candidate = link[..cut].trim();
        if candidate.starts_with("http") {
            return Some(candidate.to_string());
        }
    }
    None
}

fn kuwo_signed_url(
    song_id: &str,
    format: &str,
    config: &OnlineConfig,
    client: &Client,
) -> Option<String> {
    let br = signed_br(format);
    let want_flac = format == "flac";
    for source in KUWO_SIGNED_SOURCES {
        let url = format!(
            "{}&br={}&rid={}&source={}&user=0",
            config.endpoints.kuwo_signed,
            br,
            crate::sources::percent_encode(song_id),
            crate::sources::percent_encode(source),
        );
        let Ok(mut response) = audio_request(client, &url, BROWSER_UA)
            .timeout(config.timeouts.resolve)
            .send()
        else {
            continue;
        };
        if !response.status().is_success() {
            continue;
        }
        let Ok(body) = read_text(&mut response, JSON_RESPONSE_MAX_BYTES) else {
            continue;
        };
        let Ok(root) = serde_json::from_str::<Value>(&body) else {
            continue;
        };
        if val_i64(&root, "code") != 200 {
            continue;
        }
        let Some(data) = root.get("data").filter(|value| value.is_object()) else {
            continue;
        };
        let link = val_str(data, "url");
        if !link.starts_with("http") {
            continue;
        }
        let response_format = val_str(data, "format").to_ascii_lowercase();
        if want_flac && response_format != "flac" {
            continue;
        }
        if !kuwo_playable_format(&response_format) {
            continue;
        }
        if ext_from_url(&link).is_none() {
            continue;
        }
        if val_i64(data, "bitrate") <= 1 {
            continue;
        }
        if !audio_link_ok(client, &link, want_flac, config) {
            continue;
        }
        return Some(link);
    }
    None
}

fn kuwo_legacy_url(
    song_id: &str,
    format: &str,
    config: &OnlineConfig,
    client: &Client,
) -> Option<String> {
    let query = format!(
        "user=0&corp=kuwo&source=kwplayer_ar_5.1.0.0_B_jiakong_vh.apk&p2p=1&type=convert_url2&sig=0&format={format}&rid={}",
        crate::sources::percent_encode(song_id)
    );
    let url = format!(
        "{}{}",
        config.endpoints.kuwo_legacy,
        kuwo_encrypt_query(&query)
    );
    let Ok(mut response) = audio_request(client, &url, KUWO_OFFICIAL_UA)
        .timeout(config.timeouts.resolve)
        .send()
    else {
        return None;
    };
    if !response.status().is_success() {
        return None;
    }
    let Ok(body) = read_text(&mut response, JSON_RESPONSE_MAX_BYTES) else {
        return None;
    };
    let link = extract_kuwo_mobi_url(&body)?;
    let want_flac = format == "flac";
    if ext_from_url(&link).is_none() {
        return None;
    }
    if want_flac && ext_from_url(&link) != Some("flac") {
        return None;
    }
    if !audio_link_ok(client, &link, want_flac, config) {
        return None;
    }
    Some(link)
}

fn kuwo_thirdparty_url(config: &OnlineConfig, client: &Client, song_id: &str) -> Option<String> {
    let id = crate::sources::percent_encode(song_id);
    for template in &config.endpoints.kuwo_thirdparty {
        let url = template.replace("{id}", &id);
        let Ok(mut response) = audio_request(client, &url, BROWSER_UA)
            .timeout(config.timeouts.resolve)
            .send()
        else {
            continue;
        };
        if !response.status().is_success() {
            continue;
        }
        let Ok(body) = read_text(&mut response, JSON_RESPONSE_MAX_BYTES) else {
            continue;
        };
        let Ok(payload) = serde_json::from_str::<Value>(&body) else {
            continue;
        };
        let link = payload
            .get("data")
            .filter(|value| value.is_object())
            .map(|data| val_str(data, "url"))
            .unwrap_or_default();
        if !link.starts_with("http") || ext_from_url(&link).is_none() {
            continue;
        }
        if audio_link_ok(client, &link, false, config) {
            return Some(link);
        }
    }
    None
}

fn resolve_kuwo(track: &OnlineTrack, config: &OnlineConfig, client: &Client) -> Option<String> {
    for format in ["flac", "mp3"] {
        if let Some(link) = kuwo_signed_url(&track.id, format, config, client) {
            return Some(link);
        }
        if let Some(link) = kuwo_legacy_url(&track.id, format, config, client) {
            return Some(link);
        }
    }
    kuwo_thirdparty_url(config, client, &track.id)
}

// ------------------------------------------------------------------ NetEase direct link

fn netease_official_url(id: &str, config: &OnlineConfig, client: &Client) -> Option<String> {
    let base = config.endpoints.netease_base.trim_end_matches('/');
    let url = format!("{base}/weapi/song/enhance/player/url/v1?csrf_token=");
    let payload = format!(
        "{{\"ids\":\"[{id}]\",\"level\":\"exhigh\",\"encodeType\":\"mp3\"}}"
    );
    let Ok(mut response) = client
        .post(&url)
        .header(USER_AGENT, BROWSER_UA)
        .header(REFERER, format!("{base}/"))
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .timeout(config.timeouts.resolve)
        .body(netease_weapi_body(&payload))
        .send()
    else {
        return None;
    };
    if !response.status().is_success() {
        return None;
    }
    let Ok(body) = read_text(&mut response, JSON_RESPONSE_MAX_BYTES) else {
        return None;
    };
    let Ok(root) = serde_json::from_str::<Value>(&body) else {
        return None;
    };
    let data = root.get("data")?.as_array()?;
    for item in data {
        if !item.is_object() {
            continue;
        }
        if val_str(item, "id") != id {
            continue;
        }
        let link = val_str(item, "url");
        if crate::model::is_valid_http_url(&link) {
            return Some(link);
        }
    }
    None
}

fn netease_thirdparty_url(
    id: &str,
    config: &OnlineConfig,
    client: &Client,
    deadline: Option<Instant>,
    cap: Duration,
) -> Option<(String, u64)> {
    let id_enc = crate::sources::percent_encode(id);
    for level in NETEASE_LEVELS {
        let Some(timeout) = request_timeout(deadline, cap) else {
            return None;
        };
        let url = config
            .endpoints
            .thirdparty_qinglvai
            .replace("{id}", &id_enc)
            .replace("{level}", level);
        let Ok(mut response) = audio_request(client, &url, BROWSER_UA)
            .timeout(timeout)
            .send()
        else {
            continue;
        };
        if !response.status().is_success() {
            continue;
        }
        let Ok(body) = read_text(&mut response, JSON_RESPONSE_MAX_BYTES) else {
            continue;
        };
        let Ok(root) = serde_json::from_str::<Value>(&body) else {
            continue;
        };
        let code = val_i64(&root, "code");
        if code == 42903 {
            break;
        }
        if code != 0 {
            continue;
        }
        let Some(song) = root
            .get("data")
            .and_then(|data| data.get("song"))
            .filter(|value| value.is_object())
        else {
            continue;
        };
        let link = val_str(song, "url");
        if !link.starts_with("http") {
            continue;
        }
        let size = val_i64(song, "size").max(0) as u64;
        return Some((link, size));
    }
    let timeout = request_timeout(deadline, cap)?;
    let url = config
        .endpoints
        .thirdparty_haitangw_wy
        .replace("{id}", &id_enc)
        .replace("{level}", "jymaster");
    let mut response = audio_request(client, &url, BROWSER_UA)
        .timeout(timeout)
        .send()
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let body = read_text(&mut response, JSON_RESPONSE_MAX_BYTES).ok()?;
    let root = serde_json::from_str::<Value>(&body).ok()?;
    let link = root
        .get("data")
        .filter(|value| value.is_object())
        .map(|data| val_str(data, "url"))
        .unwrap_or_default();
    if link.starts_with("http") {
        Some((link, 0))
    } else {
        None
    }
}

fn resolve_netease(track: &OnlineTrack, config: &OnlineConfig, client: &Client) -> Option<String> {
    if let Some(link) = netease_official_url(&track.id, config, client) {
        return Some(link);
    }
    netease_thirdparty_url(&track.id, config, client, None, config.timeouts.resolve)
        .map(|(link, _)| link)
}

// ------------------------------------------------------------------ Kugou direct link

fn kugou_cdn_url(hash: &str, config: &OnlineConfig) -> String {
    let key = md5_hex(format!("{hash}kgcloudv2").as_bytes());
    format!(
        "{}?cdnBackup=1&behavior=download&pid=1&cmd=21&appid=1001&hash={}&key={key}",
        config.endpoints.kugou_cdn,
        crate::sources::percent_encode(hash),
    )
}

fn kugou_official_url(hash: &str, config: &OnlineConfig, client: &Client) -> Option<String> {
    if hash.is_empty() {
        return None;
    }
    let url = kugou_cdn_url(hash, config);
    let mut response = audio_request(client, &url, BROWSER_UA)
        .timeout(config.timeouts.resolve)
        .send()
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let body = read_text(&mut response, JSON_RESPONSE_MAX_BYTES).ok()?;
    let root = serde_json::from_str::<Value>(&body).ok()?;
    if val_i64(&root, "status") != 1 {
        return None;
    }
    let urls = root.get("mp3Url")?.as_array()?;
    for entry in urls {
        if let Value::String(link) = entry {
            if link.starts_with("http") {
                return Some(link.clone());
            }
        }
    }
    None
}

fn baka_meting_url(server: &str, id: &str, br: &str, config: &OnlineConfig) -> String {
    config
        .endpoints
        .thirdparty_baka
        .replace("{server}", server)
        .replace("{id}", &crate::sources::percent_encode(id))
        .replace("{br}", br)
}

fn kugou_thirdparty_url(
    hash: &str,
    config: &OnlineConfig,
    deadline: Option<Instant>,
    cap: Duration,
) -> Option<String> {
    for br in KUGOU_BRS {
        // Stop before starting another fallback tier if the shared deadline is spent.
        request_timeout(deadline, cap)?;
        let url = baka_meting_url("kugou", hash, br, config);
        if let Some(link) = redirect_target(config, &url, deadline, cap) {
            return Some(link);
        }
    }
    None
}

fn resolve_kugou(track: &OnlineTrack, config: &OnlineConfig, client: &Client) -> Option<String> {
    if let Some(link) = kugou_official_url(&track.id, config, client) {
        return Some(link);
    }
    kugou_thirdparty_url(&track.id, config, None, config.timeouts.resolve)
}

// ------------------------------------------------------------------ QQ direct link

fn qq_parse_id(song_id: &str) -> (String, String) {
    match song_id.split_once('#') {
        Some((mid, prefix)) => {
            let prefix = if prefix.is_empty() { "M500" } else { prefix };
            (mid.to_string(), prefix.to_string())
        }
        None => (song_id.to_string(), "M500".to_string()),
    }
}

fn qq_ext_from_prefix(prefix: &str) -> &'static str {
    match prefix {
        "F000" => "flac",
        "A000" => "ape",
        "O600" => "ogg",
        _ => "mp3",
    }
}

fn qq_vkey(mid: &str, prefix: &str, config: &OnlineConfig, client: &Client) -> Option<String> {
    let filename = format!("{prefix}{mid}.{}", qq_ext_from_prefix(prefix));
    let param = json!({
        "guid": "1000000000",
        "songmid": [mid],
        "songtype": [0],
        "uin": "0",
        "loginflag": 1,
        "platform": "20",
        "filename": [filename]
    });
    let body = json!({
        "comm": qq_comm("19"),
        "music.vkey.GetVkey.UrlGetVkey": {
            "module": "music.vkey.GetVkey",
            "method": "UrlGetVkey",
            "param": param
        }
    })
    .to_string();
    let mut response = client
        .post(&config.endpoints.qq_api)
        .header(USER_AGENT, BROWSER_UA)
        .header(REFERER, "https://y.qq.com/")
        .header(ORIGIN, "https://y.qq.com")
        .header(CONTENT_TYPE, "application/json")
        .timeout(config.timeouts.resolve)
        .body(body)
        .send()
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let text = read_text(&mut response, JSON_RESPONSE_MAX_BYTES).ok()?;
    let root = serde_json::from_str::<Value>(&text).ok()?;
    let module = root.get("music.vkey.GetVkey.UrlGetVkey")?;
    let data = module.get("data")?;
    let sip = data
        .get("sip")?
        .as_array()?
        .iter()
        .find_map(|entry| entry.as_str())
        .unwrap_or("")
        .to_string();
    let purl = data
        .get("midurlinfo")?
        .as_array()?
        .iter()
        .filter_map(|entry| entry.get("purl").and_then(Value::as_str))
        .find(|text| !text.is_empty())
        .unwrap_or("")
        .to_string();
    if purl.is_empty() || sip.is_empty() {
        return None;
    }
    Some(format!("{sip}{purl}"))
}

fn qq_thirdparty_url(
    mid: &str,
    config: &OnlineConfig,
    client: &Client,
    deadline: Option<Instant>,
    cap: Duration,
) -> Option<(String, u64)> {
    let mid_enc = crate::sources::percent_encode(mid);
    for quality in QQ_QUALITIES {
        let Some(timeout) = request_timeout(deadline, cap) else {
            return None;
        };
        let url = config
            .endpoints
            .thirdparty_vkeys
            .replace("{mid}", &mid_enc)
            .replace("{quality}", quality);
        let Ok(mut response) = audio_request(client, &url, BROWSER_UA)
            .timeout(timeout)
            .send()
        else {
            continue;
        };
        if !response.status().is_success() {
            continue;
        }
        let Ok(body) = read_text(&mut response, JSON_RESPONSE_MAX_BYTES) else {
            continue;
        };
        let Ok(root) = serde_json::from_str::<Value>(&body) else {
            continue;
        };
        let link = root
            .get("data")
            .filter(|value| value.is_object())
            .map(|data| val_str(data, "url"))
            .unwrap_or_default();
        if !link.starts_with("http") || ext_from_url(&link).is_none() {
            continue;
        }
        // High-quality tiers can exceed the 100 MiB download limit (e.g. QQ
        // quality=14 is often 150-197 MB). Skip them and keep degrading.
        let size = remote_len(client, &link, deadline, cap);
        if stage_b_size_ok(size) {
            return Some((link, size));
        }
    }
    if request_timeout(deadline, cap).is_none() {
        return None;
    }
    let baka = baka_meting_url("tencent", mid, "999000", config);
    if let Some(link) = redirect_target(config, &baka, deadline, cap) {
        if ext_from_url(&link).is_some() {
            let size = remote_len(client, &link, deadline, cap);
            if stage_b_size_ok(size) {
                return Some((link, size));
            }
        }
    }
    None
}

fn resolve_qq(track: &OnlineTrack, config: &OnlineConfig, client: &Client) -> Option<String> {
    let (mid, want) = qq_parse_id(&track.id);
    if let Some(link) = qq_vkey(&mid, &want, config, client) {
        return Some(link);
    }
    for lower in ["M800", "M500"] {
        if lower == want {
            continue;
        }
        if let Some(link) = qq_vkey(&mid, lower, config, client) {
            return Some(link);
        }
    }
    qq_thirdparty_url(&mid, config, client, None, config.timeouts.resolve)
        .map(|(link, _)| link)
}

// ------------------------------------------------------------------ Yinyueku direct link

fn yinyueku_direct_url(
    id: &str,
    config: &OnlineConfig,
    client: &Client,
    deadline: Option<Instant>,
    cap: Duration,
) -> Option<String> {
    let timeout = request_timeout(deadline, cap)?;
    let parts = parse_yinyueku_id(id);
    let (source, song_id, sign) = (parts[0].as_str(), parts[1].as_str(), parts[2].as_str());
    if source.is_empty() || song_id.is_empty() {
        return None;
    }
    let body = form_encode(&[
        ("types", "url"),
        ("id", song_id),
        ("source", source),
        ("sign", sign),
    ]);
    let mut response = client
        .post(&config.endpoints.yinyueku_api)
        .header(USER_AGENT, BROWSER_UA)
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .timeout(timeout)
        .body(body)
        .send()
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let text = read_text(&mut response, JSON_RESPONSE_MAX_BYTES).ok()?;
    parse_yinyueku_url(&text)
}

fn resolve_yinyueku(track: &OnlineTrack, config: &OnlineConfig, client: &Client) -> Option<String> {
    let cap = config.timeouts.yinyueku_probe.max(config.timeouts.resolve);
    yinyueku_direct_url(&track.id, config, client, None, cap)
}

// ------------------------------------------------------------------ playback resolution entry

pub(crate) fn resolve_stream_url(
    source_id: &str,
    track: &OnlineTrack,
    config: &OnlineConfig,
    client: &Client,
) -> Result<String, CoreError> {
    let link = match source_id {
        "kuwo" => resolve_kuwo(track, config, client),
        "netease" => resolve_netease(track, config, client),
        "kugou" => resolve_kugou(track, config, client),
        "qq" => resolve_qq(track, config, client),
        "yinyueku" => resolve_yinyueku(track, config, client),
        _ => None,
    };
    link.ok_or_else(|| CoreError::Other("未找到可播放的音频地址".into()))
}

// ------------------------------------------------------------------ stage B: probing

fn probe_netease(
    track: &mut OnlineTrack,
    config: &OnlineConfig,
    client: &Client,
    deadline: Option<Instant>,
    cap: Duration,
) {
    let Some((link, reported_size)) =
        netease_thirdparty_url(&track.id, config, client, deadline, cap)
    else {
        return;
    };
    let Some(ext) = ext_from_url(&link) else {
        return;
    };
    let size = if reported_size > 0 {
        reported_size
    } else {
        remote_len(client, &link, deadline, cap)
    };
    if stage_b_size_ok(size) {
        track.format = ext.to_string();
        track.size_bytes = size;
        track.stream_url = Some(link);
    }
}

fn probe_qq(
    track: &mut OnlineTrack,
    config: &OnlineConfig,
    client: &Client,
    deadline: Option<Instant>,
    cap: Duration,
) {
    let (mid, _) = qq_parse_id(&track.id);
    let Some((link, size)) = qq_thirdparty_url(&mid, config, client, deadline, cap) else {
        return;
    };
    let Some(ext) = ext_from_url(&link) else {
        return;
    };
    if stage_b_size_ok(size) {
        track.format = ext.to_string();
        track.size_bytes = size;
        track.stream_url = Some(link);
    }
}

fn probe_kugou(
    track: &mut OnlineTrack,
    config: &OnlineConfig,
    client: &Client,
    deadline: Option<Instant>,
    cap: Duration,
) {
    if !track.format.is_empty() {
        return;
    }
    let Some(link) = kugou_thirdparty_url(&track.id, config, deadline, cap) else {
        return;
    };
    let Some(ext) = ext_from_url(&link) else {
        return;
    };
    let size = remote_len(client, &link, deadline, cap);
    if stage_b_size_ok(size) {
        track.format = ext.to_string();
        track.size_bytes = size;
        track.stream_url = Some(link);
    }
}

fn probe_yinyueku(
    track: &mut OnlineTrack,
    config: &OnlineConfig,
    client: &Client,
    deadline: Option<Instant>,
    cap: Duration,
) {
    if !track.format.is_empty() {
        return;
    }
    let Some(link) = yinyueku_direct_url(&track.id, config, client, deadline, cap) else {
        return;
    };
    let Some(ext) = ext_from_url(&link) else {
        return;
    };
    let size = remote_len(client, &link, deadline, cap);
    if stage_b_size_ok(size) {
        track.format = ext.to_string();
        track.size_bytes = size;
        track.stream_url = Some(link);
    }
}

pub(crate) fn probe_track(
    track: &mut OnlineTrack,
    config: &OnlineConfig,
    client: &Client,
    deadline: Option<Instant>,
) {
    if track.has_size() {
        return;
    }
    let cap = match track.source_id.as_str() {
        "yinyueku" => config.timeouts.yinyueku_probe,
        _ => config.timeouts.probe,
    };
    if request_timeout(deadline, cap).is_none() {
        return;
    }
    match track.source_id.as_str() {
        "netease" => probe_netease(track, config, client, deadline, cap),
        "qq" => probe_qq(track, config, client, deadline, cap),
        "kugou" => probe_kugou(track, config, client, deadline, cap),
        "yinyueku" => probe_yinyueku(track, config, client, deadline, cap),
        // Kuwo has no third-party fill step in stage B (same as LenoMusic).
        _ => {}
    }
}

// ------------------------------------------------------------------ misc

/// Request headers used when fetching the audio stream itself.
pub(crate) fn stream_request_headers(source_id: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static(BROWSER_UA));
    match source_id {
        "netease" => {
            headers.insert(REFERER, HeaderValue::from_static("https://music.163.com/"));
        }
        "qq" => {
            headers.insert(REFERER, HeaderValue::from_static("https://y.qq.com/"));
        }
        _ => {}
    }
    headers
}

