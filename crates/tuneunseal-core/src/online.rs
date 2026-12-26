//! Built-in online search across five sources: Kuwo, NetEase, Kugou, QQ Music
//! and Yinyueku.
//!
//! Protocol details (search endpoints, response fields, direct-link fallbacks,
//! filter syntax and trial-clip heuristics) are ported from LenoMusic
//! (Apache-2.0). This module is a standalone Rust rewrite: no LenoLang runtime,
//! scripts, audio files or account credentials are included.

mod crypto;
mod providers;
#[cfg(test)]
mod tests;

use crate::sources;
use crate::CoreError;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub const ONLINE_LIMIT_MIN: u32 = 5;
pub const ONLINE_LIMIT_MAX: u32 = 50;
pub const ONLINE_LIMIT_DEFAULT: u32 = 20;

/// Number of parallel probe workers during search stage B.
pub const PROBE_THREADS: usize = 12;

/// Minimum size of a downloaded full track; anything shorter is treated as an
/// error prompt / preview clip.
pub const MIN_DOWNLOADED_BYTES: u64 = 32 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnlineSourceDef {
    pub id: &'static str,
    pub name: &'static str,
}

/// Built-in online sources (`migu` is intentionally not included).
pub const ONLINE_SOURCES: [OnlineSourceDef; 5] = [
    OnlineSourceDef { id: "kuwo", name: "酷我" },
    OnlineSourceDef { id: "netease", name: "网易云" },
    OnlineSourceDef { id: "kugou", name: "酷狗" },
    OnlineSourceDef { id: "qq", name: "QQ 音乐" },
    OnlineSourceDef { id: "yinyueku", name: "音乐库" },
];

pub fn online_source_exists(id: &str) -> bool {
    ONLINE_SOURCES.iter().any(|source| source.id == id)
}

pub fn online_source_name(id: &str) -> String {
    ONLINE_SOURCES
        .iter()
        .find(|source| source.id == id)
        .map(|source| source.name.to_string())
        .unwrap_or_else(|| id.to_string())
}

pub fn online_source_ids() -> Vec<String> {
    ONLINE_SOURCES.iter().map(|s| s.id.to_string()).collect()
}

/// Keep known source IDs in registry order, removing duplicates.
pub fn canonical_online_sources(ids: &[String]) -> Vec<String> {
    ONLINE_SOURCES
        .iter()
        .filter(|source| ids.iter().any(|id| id == source.id))
        .map(|source| source.id.to_string())
        .collect()
}

/// Clamp the per-source result limit into `ONLINE_LIMIT_MIN..=ONLINE_LIMIT_MAX`.
pub fn clamp_online_limit(limit: u32) -> u32 {
    limit.clamp(ONLINE_LIMIT_MIN, ONLINE_LIMIT_MAX)
}

/// Why a track is hidden from the default result list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiddenReason {
    NoLink,
    TrialClip,
}

impl HiddenReason {
    pub fn label(self) -> &'static str {
        match self {
            HiddenReason::NoLink => "未找到直链",
            HiddenReason::TrialClip => "仅试听片段",
        }
    }
}

/// One normalized online search row.
#[derive(Clone, Debug, PartialEq)]
pub struct OnlineTrack {
    pub source_id: String,
    /// Source-specific identifier (hash, composite id, etc.).
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    /// Lowercase audio container extension (`mp3`, `flac`, ...); empty if unknown.
    pub format: String,
    pub size_bytes: u64,
    pub cover_url: Option<String>,
    /// Direct stream URL already resolved during probing (may be reused at playback).
    pub stream_url: Option<String>,
    /// Whether the track can be played as a full song (has size and is not a trial clip).
    pub playable: bool,
    /// Set when `playable` is false.
    pub hidden_reason: Option<HiddenReason>,
}

impl OnlineTrack {
    pub fn has_size(&self) -> bool {
        !self.format.trim().is_empty() && self.size_bytes > 0
    }

    pub fn is_trial(&self) -> bool {
        is_trial_clip(self.duration_ms, self.size_bytes, &self.format)
    }

    /// Recompute `playable` / `hidden_reason` from size, format and duration.
    pub fn finalize(&mut self) {
        if !self.has_size() || self.size_bytes > sources::AUDIO_MAX_BYTES {
            self.playable = false;
            self.hidden_reason = Some(HiddenReason::NoLink);
        } else if self.is_trial() {
            self.playable = false;
            self.hidden_reason = Some(HiddenReason::TrialClip);
        } else {
            self.playable = true;
            self.hidden_reason = None;
        }
    }

    pub fn key(&self) -> String {
        format!("{}:{}", self.source_id, self.id)
    }
}

/// Heuristic for preview-only clips: declared duration vs. actual size is
/// suspiciously low (mp3-like < 5.5 KB/s, lossless < 20 KB/s). Tracks shorter
/// than 60s or with unknown duration/size are never flagged.
pub fn is_trial_clip(duration_ms: u64, size_bytes: u64, format: &str) -> bool {
    let seconds = duration_ms / 1000;
    if seconds < 60 || size_bytes == 0 {
        return false;
    }
    let format = format.trim().to_ascii_lowercase();
    let min_bps: u64 = match format.as_str() {
        "flac" | "wav" | "ape" => 20_000,
        _ => 5_500,
    };
    size_bytes < seconds.saturating_mul(min_bps)
}

/// Human-readable size text used by the result table (`10.32 MB`, `512 KB`).
pub fn format_size_text(bytes: u64) -> String {
    if bytes == 0 {
        return String::new();
    }
    if bytes >= 1_073_741_824 {
        format!("{}.{:02} GB", bytes / 1_073_741_824, (bytes * 100 / 1_073_741_824) % 100)
    } else if bytes >= 1_048_576 {
        format!("{}.{:02} MB", bytes / 1_048_576, (bytes * 100 / 1_048_576) % 100)
    } else {
        format!("{} KB", bytes / 1024)
    }
}

/// Recognized audio extension from a URL path (ignoring query string).
pub fn ext_from_url(link: &str) -> Option<&'static str> {
    let lower = link.to_ascii_lowercase();
    let path = lower.split('?').next().unwrap_or("");
    for ext in ["flac", "mp3", "m4a", "ogg", "wav", "ape"] {
        if path.ends_with(&format!(".{ext}")) {
            return Some(ext);
        }
    }
    None
}

/// In-result filter: case-insensitive, whitespace separated AND terms, with
/// optional `歌名:` / `歌手:` / `专辑:` (or `name`/`title`/`artist`/`album`)
/// prefixes; both ASCII and full-width colons and spaces are accepted.
pub fn online_filter_matches(track: &OnlineTrack, query: &str) -> bool {
    let query = query.trim();
    if query.is_empty() {
        return true;
    }
    let query = query.replace('\u{3000}', " ");
    for word in query.split_whitespace() {
        let one = word.trim();
        if one.is_empty() {
            continue;
        }
        let mut field = String::new();
        let mut value = one;
        if let Some(k) = one.find(':').or_else(|| one.find('：')) {
            if k > 0 {
                field = one[..k].to_ascii_lowercase();
                value = &one[k + one[k..].chars().next().map(|c| c.len_utf8()).unwrap_or(1)..];
            }
        }
        let common = format!("{} {} {}", track.title, track.artist, track.album);
        let haystack = match field.as_str() {
            "歌手" | "artist" => track.artist.as_str(),
            "专辑" | "album" => track.album.as_str(),
            "歌名" | "name" | "title" => track.title.as_str(),
            _ => common.as_str(),
        };
        if !haystack
            .to_lowercase()
            .contains(&value.to_lowercase())
        {
            return false;
        }
    }
    true
}

/// Count hidden rows by reason: `(no_link, trial_clip)`.
pub fn online_hidden_counts(tracks: &[OnlineTrack]) -> (usize, usize) {
    let mut no_link = 0;
    let mut trial = 0;
    for track in tracks {
        if track.playable {
            continue;
        }
        match track.hidden_reason {
            Some(HiddenReason::TrialClip) => trial += 1,
            _ => no_link += 1,
        }
    }
    (no_link, trial)
}

// ------------------------------------------------------------------ endpoints & timeouts

/// Injectable endpoint templates used by the online sources. Tests point these
/// to a local `MockServer`; production uses the public LenoMusic endpoints.
#[derive(Clone, Debug)]
pub struct OnlineEndpoints {
    pub kuwo_search: String,
    pub kuwo_signed: String,
    pub kuwo_legacy: String,
    pub kuwo_thirdparty: Vec<String>,
    pub netease_base: String,
    pub kugou_search: String,
    pub kugou_web_search: String,
    pub kugou_cdn: String,
    pub qq_api: String,
    pub yinyueku_api: String,
    pub thirdparty_qinglvai: String,
    pub thirdparty_vkeys: String,
    pub thirdparty_baka: String,
    pub thirdparty_haitangw_wy: String,
}

impl Default for OnlineEndpoints {
    fn default() -> Self {
        Self {
            kuwo_search: "http://www.kuwo.cn/search/searchMusicBykeyWord".into(),
            kuwo_signed: "http://nmobi.kuwo.cn/mobi.s?f=web&type=convert_url_with_sign".into(),
            kuwo_legacy: "http://mobi.kuwo.cn/mobi.s?f=kuwo&q=".into(),
            kuwo_thirdparty: vec![
                "http://music.nxinxz.com/kw.php?id={id}&level=lossless&type=json".into(),
                "https://musicapi.haitangw.net/music/kw.php?id={id}&level=lossless&type=json"
                    .into(),
            ],
            netease_base: "https://music.163.com".into(),
            kugou_search: "https://mobilecdn.kugou.com/api/v3/search/song".into(),
            kugou_web_search: "https://songsearch.kugou.com/song_search_v2".into(),
            kugou_cdn: "https://trackercdn.kugou.com/i/v2/".into(),
            qq_api: "https://u.y.qq.com/cgi-bin/musicu.fcg".into(),
            yinyueku_api: "http://yinyueku.cn/api.php".into(),
            thirdparty_qinglvai: "https://music.qinglvai.top/api/index.php?route=/music/url&id={id}&level={level}&use=play&source=netease".into(),
            thirdparty_vkeys: "https://api.vkeys.cn/music/tencent/song/link?mid={mid}&quality={quality}".into(),
            thirdparty_baka: "https://api.baka.plus/meting/?server={server}&type=url&id={id}&br={br}".into(),
            thirdparty_haitangw_wy: "https://musicapi.haitangw.net/music/wy.php?id={id}&level={level}&type=json".into(),
        }
    }
}

/// Network budget for online search, probing and audio acquisition.
#[derive(Clone, Debug)]
pub struct OnlineTimeouts {
    pub connect: Duration,
    pub search: Duration,
    pub yinyueku_search: Duration,
    /// Per-row direct-link probe timeout for regular sources (stage B).
    pub probe: Duration,
    /// Per-row timeout for yinyueku probes (the aggregate site is slow).
    pub yinyueku_probe: Duration,
    /// Total stage B time budget without / with yinyueku selected.
    pub probe_budget: Duration,
    pub probe_budget_yinyueku: Duration,
    /// Timeout for direct-link resolution at playback time.
    pub resolve: Duration,
    /// Timeout for the small Range/HEAD audio probe.
    pub audio_probe: Duration,
    /// Timeout for the final audio download.
    pub download: Duration,
    /// Delays between QQ search retries (4 attempts total).
    pub qq_retry_delays: [Duration; 3],
}

impl Default for OnlineTimeouts {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            search: Duration::from_secs(20),
            yinyueku_search: Duration::from_secs(35),
            probe: Duration::from_secs(6),
            yinyueku_probe: Duration::from_secs(25),
            probe_budget: Duration::from_secs(15),
            probe_budget_yinyueku: Duration::from_secs(60),
            resolve: Duration::from_secs(15),
            audio_probe: Duration::from_secs(8),
            download: Duration::from_secs(120),
            qq_retry_delays: [
                Duration::from_millis(300),
                Duration::from_millis(600),
                Duration::from_millis(1200),
            ],
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct OnlineConfig {
    pub endpoints: OnlineEndpoints,
    pub timeouts: OnlineTimeouts,
}

// ------------------------------------------------------------------ search API

#[derive(Clone, Debug)]
pub struct OnlineSourceError {
    pub source_id: String,
    pub message: String,
}

#[derive(Clone, Debug, Default)]
pub struct OnlineSearchResult {
    /// All rows from every source (playable and hidden), in source order.
    pub tracks: Vec<OnlineTrack>,
    pub errors: Vec<OnlineSourceError>,
}

#[derive(Clone, Debug)]
pub enum OnlineSearchEvent {
    /// One source finished stage A. `rows` are finalized provisionally; stage B
    /// may still fill missing size/format and turn rows playable.
    SourceFinished {
        source_id: String,
        rows: Vec<OnlineTrack>,
        error: Option<String>,
    },
    /// All sources searched and probes finished.
    Done(OnlineSearchResult),
}

#[derive(Clone, Debug)]
pub struct OnlineSearchOptions {
    pub sources: Vec<String>,
    pub query: String,
    pub limit: u32,
    pub config: OnlineConfig,
}

/// Run stage A (one thread per source) and stage B (parallel probing with a
/// total time budget). Events are emitted incrementally through `on_event`.
pub fn search_online<F>(options: &OnlineSearchOptions, on_event: F) -> OnlineSearchResult
where
    F: Fn(OnlineSearchEvent) + Send + Sync,
{
    let query = options.query.trim().to_string();
    let limit = clamp_online_limit(options.limit);
    let sources = canonical_online_sources(&options.sources);
    if query.is_empty() || sources.is_empty() {
        let result = OnlineSearchResult::default();
        on_event(OnlineSearchEvent::Done(result.clone()));
        return result;
    }

    let (tx, rx) = mpsc::channel::<(usize, Result<Vec<OnlineTrack>, String>)>();
    let mut handles = Vec::new();
    for (index, source_id) in sources.iter().enumerate() {
        let tx = tx.clone();
        let source_id = source_id.clone();
        let query = query.clone();
        let config = options.config.clone();
        handles.push(thread::spawn(move || {
            let result = providers::search_source(&source_id, &query, limit, &config)
                .map(|mut rows| {
                    for row in &mut rows {
                        row.finalize();
                    }
                    rows
                })
                .map_err(|err| err.to_string());
            let _ = tx.send((index, result));
        }));
    }
    drop(tx);

    let mut per_source: Vec<Option<Result<Vec<OnlineTrack>, String>>> = vec![None; sources.len()];
    let mut received = 0usize;
    while received < sources.len() {
        match rx.recv() {
            Ok((index, result)) => {
                received += 1;
                let source_id = sources[index].clone();
                match &result {
                    Ok(rows) => on_event(OnlineSearchEvent::SourceFinished {
                        source_id,
                        rows: rows.clone(),
                        error: None,
                    }),
                    Err(err) => on_event(OnlineSearchEvent::SourceFinished {
                        source_id,
                        rows: Vec::new(),
                        error: Some(err.clone()),
                    }),
                }
                per_source[index] = Some(result);
            }
            Err(_) => break,
        }
    }
    for handle in handles {
        let _ = handle.join();
    }

    let mut rows: Vec<OnlineTrack> = Vec::new();
    let mut errors: Vec<OnlineSourceError> = Vec::new();
    for (index, result) in per_source.into_iter().enumerate() {
        let source_id = sources[index].clone();
        match result {
            Some(Ok(list)) => rows.extend(list),
            Some(Err(message)) => errors.push(OnlineSourceError {
                source_id,
                message,
            }),
            None => errors.push(OnlineSourceError {
                source_id,
                message: "搜索线程异常终止".into(),
            }),
        }
    }

    let budget = if sources.iter().any(|id| id == "yinyueku") {
        options.config.timeouts.probe_budget_yinyueku
    } else {
        options.config.timeouts.probe_budget
    };
    let probe_indices: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, track)| !track.has_size())
        .map(|(index, _)| index)
        .collect();
    if !probe_indices.is_empty() && !budget.is_zero() {
        probe_rows(&mut rows, &probe_indices, budget, &options.config);
    }

    for track in &mut rows {
        track.finalize();
    }
    let result = OnlineSearchResult { tracks: rows, errors };
    on_event(OnlineSearchEvent::Done(result.clone()));
    result
}

fn probe_rows(
    rows: &mut [OnlineTrack],
    probe_indices: &[usize],
    budget: Duration,
    config: &OnlineConfig,
) {
    let worker_count = PROBE_THREADS.min(probe_indices.len()).max(1);
    let started = Instant::now();
    let deadline = if budget.is_zero() {
        None
    } else {
        Some(started + budget)
    };
    let max_timeout = config
        .timeouts
        .probe
        .max(config.timeouts.yinyueku_probe);
    let mut handles = Vec::new();
    for worker in 0..worker_count {
        let jobs: Vec<(usize, OnlineTrack)> = probe_indices
            .iter()
            .skip(worker)
            .step_by(worker_count)
            .map(|&index| (index, rows[index].clone()))
            .collect();
        if jobs.is_empty() {
            continue;
        }
        let config = config.clone();
        handles.push(thread::spawn(move || -> Vec<(usize, OnlineTrack)> {
            let mut out = Vec::new();
            let Ok(client) = crate::http_client(config.timeouts.connect, max_timeout) else {
                return out;
            };
            for (index, mut track) in jobs {
                if deadline.is_some_and(|limit| Instant::now() >= limit) {
                    break;
                }
                providers::probe_track(&mut track, &config, &client, deadline);
                out.push((index, track));
            }
            out
        }));
    }
    for handle in handles {
        if let Ok(updates) = handle.join() {
            for (index, track) in updates {
                rows[index] = track;
            }
        }
    }
}

// ------------------------------------------------------------------ direct link & cache

/// Request headers required by a source when fetching its audio stream.
pub(crate) fn stream_request_headers(source_id: &str) -> reqwest::header::HeaderMap {
    providers::stream_request_headers(source_id)
}

/// Resolve a playable direct stream URL for a track from a built-in source.
pub fn resolve_online_stream_url(
    source_id: &str,
    track: &OnlineTrack,
    config: &OnlineConfig,
) -> Result<String, CoreError> {
    if !online_source_exists(source_id) {
        return Err(CoreError::InvalidInput(format!("未知音源：{source_id}")));
    }
    if let Some(url) = track
        .stream_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
    {
        if crate::model::is_valid_http_url(url) {
            return Ok(url.to_string());
        }
    }
    let client = crate::http_client(
        config.timeouts.connect,
        config.timeouts.resolve.max(config.timeouts.audio_probe),
    )?;
    providers::resolve_stream_url(source_id, track, config, &client)
}

/// Download (or reuse cached) audio for an online track into
/// `<cache>/remote/<source_id>/<hash>.<ext>`. The cache key depends only on the
/// source ID and track ID, so replaying the same result never re-downloads.
pub fn acquire_online_audio(
    track: &OnlineTrack,
    cache_dir: &Path,
    config: &OnlineConfig,
) -> Result<PathBuf, CoreError> {
    let source_id = track.source_id.as_str();
    if !online_source_exists(source_id) {
        return Err(CoreError::InvalidInput(format!("未知音源：{source_id}")));
    }
    let dir = cache_dir.join("remote").join(source_id);
    fs::create_dir_all(&dir)?;
    let hash = format!("{:016x}", sources::fnv1a64(&[source_id, &track.id]));
    if let Some(cached) = sources::find_cached_file(&dir, &hash) {
        return Ok(cached);
    }
    let link = resolve_online_stream_url(source_id, track, config)?;
    let client = crate::http_client(config.timeouts.connect, config.timeouts.download)?;
    let headers = providers::stream_request_headers(source_id);
    let path = sources::download_to_cache_with_limit(
        &client,
        &link,
        headers,
        &dir,
        &hash,
        sources::AUDIO_MAX_BYTES,
    )?;
    let len = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
    if len < MIN_DOWNLOADED_BYTES {
        let _ = fs::remove_file(&path);
        return Err(CoreError::Other(
            "获取音频失败：音频过短，可能是提示音或试听片段".into(),
        ));
    }
    Ok(path)
}


