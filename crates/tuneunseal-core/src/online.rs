//! Plugin-driven online search: sources come from installed, enabled plugins
//! declaring the `online-search` capability.
//!
//! Search stage A runs each plugin's `search` method in parallel and stage B
//! resolves missing size/stream metadata through the plugin's `resolve`
//! method under a shared time budget, and playback/download resolve through
//! the same plugin contract while host code performs all audio transfers.

#[cfg(test)]
mod tests;

use crate::model::Settings;
use crate::plugins::online_search::{
    build_resolve_params, build_search_params, ensure_online_search_capability,
    parse_resolve_response_with_policy, parse_search_response_with_policy,
    validate_url_with_policy, PluginTrack, ResolveResult,
};
use crate::plugins::{
    PluginCallResponse, PluginManager, PluginRuntime, CAPABILITY_ONLINE_SEARCH,
};
use crate::CoreError;
use reqwest::header::{HeaderMap, CONTENT_LENGTH, CONTENT_TYPE};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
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

/// Maximum accepted size of an online track reported by a plugin and of any
/// audio transfer performed by the host.
pub const AUDIO_MAX_BYTES: u64 = 100 * 1024 * 1024;

/// Minimum audio size accepted from stage-B / stream resolution.
const MIN_AUDIO_BYTES: u64 = 131_072;

/// One available online-search plugin source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnlinePluginSource {
    pub id: String,
    pub name: String,
    pub version: String,
}

/// Sort online sources deterministically by plugin ID and display name.
pub fn sort_online_sources(sources: &mut [OnlinePluginSource]) {
    sources.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.name.cmp(&b.name)));
}

/// Available online sources: valid installed plugins that are enabled and
/// declare the `online-search` capability, in deterministic order (plugin ID).
pub fn online_sources(data_dir: &Path, settings: &Settings) -> Vec<OnlinePluginSource> {
    let manager = PluginManager::new(data_dir);
    let mut sources: Vec<OnlinePluginSource> = manager
        .scan(settings)
        .into_iter()
        .filter(|plugin| plugin.is_valid() && plugin.enabled)
        .filter_map(|plugin| plugin.manifest)
        .filter(|manifest| manifest.has_capability(CAPABILITY_ONLINE_SEARCH))
        .map(|manifest| OnlinePluginSource {
            id: manifest.id,
            name: manifest.name,
            version: manifest.version,
        })
        .collect();
    sort_online_sources(&mut sources);
    sources
}

/// Trim, drop empty and deduplicate source IDs while preserving input order.
/// Unknown / legacy IDs are kept so an installed plugin can match them later.
pub fn normalize_online_source_ids(ids: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        let trimmed = id.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out.iter().any(|existing| existing == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    out
}

/// Clamp the per-source result limit into `ONLINE_LIMIT_MIN..=ONLINE_LIMIT_MAX`.
pub fn clamp_online_limit(limit: u32) -> u32 {
    limit.clamp(ONLINE_LIMIT_MIN, ONLINE_LIMIT_MAX)
}

/// Why a track is hidden from the default result list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    /// Opaque plugin-owned JSON forwarded back to `resolve`.
    #[serde(default)]
    pub plugin_data: Option<Value>,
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
        if !self.has_size() || self.size_bytes > AUDIO_MAX_BYTES {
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

// ------------------------------------------------------------------ config

/// Network and plugin budgets for online search, probing and audio acquisition.
#[derive(Clone, Debug)]
pub struct OnlineTimeouts {
    pub connect: Duration,
    pub search: Duration,
    /// Per-row resolve timeout during stage B probing.
    pub probe: Duration,
    /// Total stage B time budget.
    pub probe_budget: Duration,
    /// Timeout for stream resolution at playback / download time.
    pub resolve: Duration,
    /// Timeout for the small Range/HEAD audio probe.
    pub audio_probe: Duration,
    /// Timeout for the final audio download.
    pub download: Duration,
}

impl Default for OnlineTimeouts {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(10),
            search: Duration::from_secs(20),
            probe: Duration::from_secs(6),
            probe_budget: Duration::from_secs(15),
            resolve: Duration::from_secs(15),
            audio_probe: Duration::from_secs(8),
            download: Duration::from_secs(120),
        }
    }
}

/// Runtime configuration for online search, resolving and audio downloads.
#[derive(Clone, Debug, Default)]
pub struct OnlineConfig {
    /// Application data directory containing the installed `plugins/` tree.
    pub data_dir: PathBuf,
    /// Plugin IDs disabled in settings (mirrors `Settings.disabled_plugins`).
    pub disabled_plugins: Vec<String>,
    pub timeouts: OnlineTimeouts,
    /// Escape hatch for local mock servers in tests. Production code keeps
    /// this `false`, which blocks loopback, private, link-local and other
    /// non-public hosts for plugin-returned audio and cover URLs.
    pub allow_private_network: bool,
}

impl OnlineConfig {
    pub fn with_data_dir(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            ..Self::default()
        }
    }

    pub fn with_settings(data_dir: impl Into<PathBuf>, settings: &Settings) -> Self {
        Self {
            data_dir: data_dir.into(),
            disabled_plugins: settings.disabled_plugins.clone(),
            ..Self::default()
        }
    }

    pub fn is_plugin_enabled(&self, plugin_id: &str) -> bool {
        !self.disabled_plugins.iter().any(|id| id == plugin_id)
    }
}

// ------------------------------------------------------------------ plugin helpers

fn plugin_call_data(resp: PluginCallResponse) -> Result<Value, CoreError> {
    if resp.ok {
        Ok(resp.data.unwrap_or(Value::Null))
    } else {
        let (code, message) = match resp.error {
            Some(error) => (error.code, error.message),
            None => ("unknown".to_string(), "未知错误".to_string()),
        };
        Err(CoreError::Other(format!(
            "插件调用失败：{message}（{code}）"
        )))
    }
}

fn missing_plugin_error(source_id: &str) -> CoreError {
    CoreError::InvalidInput(format!("在线搜索插件未安装或已停用：{source_id}"))
}

/// Whether `source_id` names a valid installed, enabled plugin declaring the
/// `online-search` capability.
pub fn is_plugin_source_available(source_id: &str, config: &OnlineConfig) -> bool {
    if !config.is_plugin_enabled(source_id) {
        return false;
    }
    let manager = PluginManager::new(&config.data_dir);
    match manager.load_wasm(source_id) {
        Ok((manifest, _)) => {
            manifest.id == source_id && manifest.has_capability(CAPABILITY_ONLINE_SEARCH)
        }
        Err(_) => false,
    }
}

fn load_plugin_runtime(plugin_id: &str, config: &OnlineConfig) -> Result<PluginRuntime, CoreError> {
    if !config.is_plugin_enabled(plugin_id) {
        return Err(missing_plugin_error(plugin_id));
    }
    let manager = PluginManager::new(&config.data_dir);
    let (manifest, wasm) = manager
        .load_wasm(plugin_id)
        .map_err(|_| missing_plugin_error(plugin_id))?;
    if manifest.id != plugin_id {
        return Err(missing_plugin_error(plugin_id));
    }
    ensure_online_search_capability(&manifest)?;
    Ok(PluginRuntime::new(manifest, &wasm)?.with_data_dir(&config.data_dir))
}

fn hidden_reason_from_plugin(value: Option<&str>) -> HiddenReason {
    match value.map(str::trim) {
        Some("trial_clip") => HiddenReason::TrialClip,
        _ => HiddenReason::NoLink,
    }
}

fn plugin_track_from_online(track: &OnlineTrack) -> PluginTrack {
    PluginTrack {
        id: track.id.clone(),
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        duration_ms: track.duration_ms,
        format: track.format.clone(),
        size_bytes: track.size_bytes,
        cover_url: track.cover_url.clone(),
        stream_url: track.stream_url.clone(),
        playable: track.playable,
        hidden_reason: track.hidden_reason.map(|reason| match reason {
            HiddenReason::TrialClip => "trial_clip".to_string(),
            HiddenReason::NoLink => "no_link".to_string(),
        }),
        plugin_data: track.plugin_data.clone(),
        source_id: track.source_id.clone(),
    }
}

struct SearchRow {
    track: OnlineTrack,
    forced_hidden: bool,
}

fn convert_plugin_track(source_id: &str, plugin_track: PluginTrack) -> SearchRow {
    let forced_hidden = !plugin_track.playable || plugin_track.hidden_reason.is_some();
    let hidden_reason = if forced_hidden {
        Some(hidden_reason_from_plugin(plugin_track.hidden_reason.as_deref()))
    } else {
        None
    };
    let format = plugin_track.format.trim().to_ascii_lowercase();
    let track = OnlineTrack {
        source_id: source_id.to_string(),
        id: plugin_track.id,
        title: plugin_track.title,
        artist: plugin_track.artist,
        album: plugin_track.album,
        duration_ms: plugin_track.duration_ms,
        format,
        size_bytes: plugin_track.size_bytes,
        cover_url: plugin_track.cover_url,
        stream_url: plugin_track.stream_url,
        playable: !forced_hidden,
        hidden_reason,
        plugin_data: plugin_track.plugin_data,
    };
    SearchRow {
        track,
        forced_hidden,
    }
}

fn search_plugin_source(
    source_id: &str,
    query: &str,
    limit: u32,
    config: &OnlineConfig,
) -> Result<Vec<SearchRow>, String> {
    let runtime = load_plugin_runtime(source_id, config).map_err(|err| err.to_string())?;
    let params = build_search_params(query, limit).map_err(|err| err.to_string())?;
    let response = runtime
        .call_with_timeout("search", &params, config.timeouts.search)
        .map_err(|err| err.to_string())?;
    let data = plugin_call_data(response).map_err(|err| err.to_string())?;
    let plugin_tracks = parse_search_response_with_policy(
        &data,
        source_id,
        limit,
        config.allow_private_network,
    )
    .map_err(|err| err.to_string())?;
    let mut rows: Vec<SearchRow> = Vec::with_capacity(plugin_tracks.len());
    for plugin_track in plugin_tracks {
        let mut row = convert_plugin_track(source_id, plugin_track);
        // Forced-hidden rows keep the plugin's explicit hidden state and are
        // neither probed nor re-finalized; others finalize provisionally.
        if !row.forced_hidden {
            row.track.finalize();
        }
        rows.push(row);
    }
    Ok(rows)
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

fn available_requested_sources(requested: &[String], config: &OnlineConfig) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in requested {
        let id = id.trim();
        if id.is_empty() || out.iter().any(|existing| existing == id) {
            continue;
        }
        if is_plugin_source_available(id, config) {
            out.push(id.to_string());
        }
    }
    out
}

/// Run stage A (one thread per plugin source) and stage B (parallel `resolve`
/// probing with a total time budget). Events are emitted incrementally through
/// `on_event`.
pub fn search_online<F>(options: &OnlineSearchOptions, on_event: F) -> OnlineSearchResult
where
    F: Fn(OnlineSearchEvent) + Send + Sync,
{
    let query = options.query.trim().to_string();
    let limit = clamp_online_limit(options.limit);
    let sources = available_requested_sources(&options.sources, &options.config);
    if query.is_empty() || sources.is_empty() {
        let result = OnlineSearchResult::default();
        on_event(OnlineSearchEvent::Done(result.clone()));
        return result;
    }

    let (tx, rx) = mpsc::channel::<(usize, Result<Vec<SearchRow>, String>)>();
    let mut handles = Vec::new();
    for (index, source_id) in sources.iter().enumerate() {
        let tx = tx.clone();
        let source_id = source_id.clone();
        let query = query.clone();
        let config = options.config.clone();
        handles.push(thread::spawn(move || {
            let result = search_plugin_source(&source_id, &query, limit, &config);
            let _ = tx.send((index, result));
        }));
    }
    drop(tx);

    let mut per_source: Vec<Option<Result<Vec<SearchRow>, String>>> =
        (0..sources.len()).map(|_| None).collect();
    let mut received = 0usize;
    while received < sources.len() {
        match rx.recv() {
            Ok((index, result)) => {
                received += 1;
                let source_id = sources[index].clone();
                match &result {
                    Ok(rows) => on_event(OnlineSearchEvent::SourceFinished {
                        source_id,
                        rows: rows.iter().map(|row| row.track.clone()).collect(),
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

    let mut search_rows: Vec<(usize, SearchRow)> = Vec::new();
    let mut errors: Vec<OnlineSourceError> = Vec::new();
    for (source_index, result) in per_source.into_iter().enumerate() {
        let source_id = sources[source_index].clone();
        match result {
            Some(Ok(rows)) => {
                for row in rows {
                    let next = search_rows.len();
                    search_rows.push((next, row));
                }
            }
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

    // Stage A provisional finalize already ran; mark rows needing probing
    // (not explicitly hidden and missing size/format).
    let mut probe_indices: Vec<usize> = Vec::new();
    for (index, row) in search_rows.iter().enumerate() {
        if !row.1.forced_hidden && !row.1.track.has_size() {
            probe_indices.push(index);
        }
    }
    let budget = options.config.timeouts.probe_budget;
    if !probe_indices.is_empty() && !budget.is_zero() {
        probe_rows(&mut search_rows, &probe_indices, budget, &options.config);
    }

    let mut rows: Vec<OnlineTrack> = Vec::with_capacity(search_rows.len());
    for (_, mut row) in search_rows {
        if !row.forced_hidden {
            row.track.finalize();
        }
        rows.push(row.track);
    }
    let result = OnlineSearchResult { tracks: rows, errors };
    on_event(OnlineSearchEvent::Done(result.clone()));
    result
}

fn stage_b_size_ok(size: u64) -> bool {
    size >= MIN_AUDIO_BYTES
        && size <= AUDIO_MAX_BYTES
        && size != 252_992
        && size != 208_879
}

fn probe_rows(
    rows: &mut [(usize, SearchRow)],
    probe_indices: &[usize],
    budget: Duration,
    config: &OnlineConfig,
) {
    let started = Instant::now();
    let deadline = started + budget;

    let jobs: Vec<(usize, String, PluginTrack, OnlineTrack)> = probe_indices
        .iter()
        .filter_map(|&index| {
            let row = &rows[index].1;
            Some((
                index,
                row.track.source_id.clone(),
                plugin_track_from_online(&row.track),
                row.track.clone(),
            ))
        })
        .collect();
    if jobs.is_empty() {
        return;
    }
    let worker_count = PROBE_THREADS.min(jobs.len()).max(1);
    let mut handles = Vec::new();
    for worker in 0..worker_count {
        let worker_jobs: Vec<(usize, String, PluginTrack, OnlineTrack)> = jobs
            .iter()
            .skip(worker)
            .step_by(worker_count)
            .cloned()
            .collect();
        if worker_jobs.is_empty() {
            continue;
        }
        let config = config.clone();
        handles.push(thread::spawn(move || -> Vec<(usize, OnlineTrack)> {
            // Each worker owns its plugin runtimes so concurrent timeout
            // interrupts never affect another worker's in-flight call.
            let mut runtimes: HashMap<String, PluginRuntime> = HashMap::new();
            let mut out = Vec::new();
            for (index, source_id, plugin_track, mut track) in worker_jobs {
                let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                    break;
                };
                if remaining.is_zero() {
                    break;
                }
                let timeout = config.timeouts.probe.min(remaining);
                if timeout.is_zero() {
                    break;
                }
                if !runtimes.contains_key(&source_id) {
                    match load_plugin_runtime(&source_id, &config) {
                        Ok(runtime) => {
                            runtimes.insert(source_id.clone(), runtime);
                        }
                        Err(_) => continue,
                    }
                }
                let Some(runtime) = runtimes.get(&source_id) else {
                    continue;
                };
                let params = build_resolve_params(&plugin_track);
                let Ok(response) = runtime.call_with_timeout("resolve", &params, timeout) else {
                    continue;
                };
                let Ok(data) = plugin_call_data(response) else {
                    continue;
                };
                let Ok(resolved) =
                    parse_resolve_response_with_policy(&data, config.allow_private_network)
                else {
                    continue;
                };
                if apply_probe_result(&mut track, resolved, config.allow_private_network) {
                    out.push((index, track));
                }
            }
            out
        }));
    }
    for handle in handles {
        if let Ok(updates) = handle.join() {
            for (index, track) in updates {
                if let Some((_, row)) = rows.get_mut(index) {
                    row.track = track;
                }
            }
        }
    }
}

fn apply_probe_result(
    track: &mut OnlineTrack,
    result: ResolveResult,
    allow_private_network: bool,
) -> bool {
    let url = match result.stream_url.clone() {
        Some(url) => {
            if validate_url_with_policy("stream_url", &url, allow_private_network).is_err() {
                return false;
            }
            url
        }
        None => return false,
    };
    let size = match result.size_bytes {
        Some(size) => {
            if !stage_b_size_ok(size) {
                return false;
            }
            size
        }
        None => track.size_bytes,
    };
    let format = result
        .format
        .map(|format| format.trim().to_ascii_lowercase())
        .filter(|format| !format.is_empty())
        .or_else(|| ext_from_url(&url).map(str::to_string))
        .unwrap_or_else(|| track.format.clone());
    track.stream_url = Some(url);
    track.size_bytes = size;
    track.format = format;
    if let Some(cover_url) = result.cover_url {
        track.cover_url = Some(cover_url);
    }
    true
}

// ------------------------------------------------------------------ direct link & cache

fn existing_stream_url(
    track: &OnlineTrack,
    allow_private_network: bool,
) -> Result<Option<String>, CoreError> {
    let Some(url) = track
        .stream_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty() && crate::model::is_valid_http_url(url))
    else {
        return Ok(None);
    };
    validate_url_with_policy("stream_url", url, allow_private_network)?;
    Ok(Some(url.to_string()))
}

fn resolve_plugin_track_stream(
    source_id: &str,
    track: &OnlineTrack,
    config: &OnlineConfig,
) -> Result<(String, OnlineTrack), CoreError> {
    let allow_private_network = config.allow_private_network;
    // Missing/disabled plugins never fall back to a previously resolved URL.
    let runtime = load_plugin_runtime(source_id, config)?;
    let plugin_track = plugin_track_from_online(track);
    let params = build_resolve_params(&plugin_track);
    let response = match runtime.call_with_timeout("resolve", &params, config.timeouts.resolve) {
        Ok(response) => response,
        Err(err) => return fallback_to_existing_stream(track, err, allow_private_network),
    };
    let data = match plugin_call_data(response) {
        Ok(data) => data,
        Err(err) => return fallback_to_existing_stream(track, err, allow_private_network),
    };
    let resolved = match parse_resolve_response_with_policy(&data, allow_private_network) {
        Ok(resolved) => resolved,
        Err(err) => return fallback_to_existing_stream(track, err, allow_private_network),
    };

    let url = match resolved.stream_url.clone() {
        Some(url) => {
            validate_url_with_policy("stream_url", &url, allow_private_network)?;
            url
        }
        None => match existing_stream_url(track, allow_private_network)? {
            Some(url) => url,
            None => {
                return fallback_to_existing_stream(
                    track,
                    CoreError::InvalidInput("插件未返回有效的播放地址".into()),
                    allow_private_network,
                )
            }
        },
    };
    let mut updated = track.clone();
    if let Some(size) = resolved.size_bytes {
        if !stage_b_size_ok(size) {
            return Err(CoreError::InvalidInput(format!(
                "解析结果大小无效：{size} 字节"
            )));
        }
        updated.size_bytes = size;
    }
    let format = resolved
        .format
        .map(|format| format.trim().to_ascii_lowercase())
        .filter(|format| !format.is_empty())
        .or_else(|| ext_from_url(&url).map(str::to_string))
        .unwrap_or_else(|| updated.format.clone());
    updated.format = format;
    updated.stream_url = Some(url.clone());
    if let Some(cover_url) = resolved.cover_url {
        updated.cover_url = Some(cover_url);
    }
    Ok((url, updated))
}

fn fallback_to_existing_stream(
    track: &OnlineTrack,
    err: CoreError,
    allow_private_network: bool,
) -> Result<(String, OnlineTrack), CoreError> {
    match existing_stream_url(track, allow_private_network) {
        Ok(Some(url)) => {
            let mut updated = track.clone();
            updated.stream_url = Some(url.clone());
            Ok((url, updated))
        }
        Ok(None) => Err(err),
        Err(blocked) => Err(blocked),
    }
}

/// Resolve a playable direct stream URL and the metadata updated by the
/// plugin's `resolve` response (format, size, cover).
pub fn resolve_online_track_stream(
    source_id: &str,
    track: &OnlineTrack,
    config: &OnlineConfig,
) -> Result<(String, OnlineTrack), CoreError> {
    resolve_plugin_track_stream(source_id, track, config)
}

/// Resolve a direct stream URL for a track from an enabled `online-search`
/// plugin.
pub fn resolve_online_stream_url(
    source_id: &str,
    track: &OnlineTrack,
    config: &OnlineConfig,
) -> Result<String, CoreError> {
    resolve_online_track_stream(source_id, track, config).map(|(url, _)| url)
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
    stream_url: &str,
    headers: HeaderMap,
    dir: &Path,
    hash: &str,
    max_bytes: u64,
    options: crate::net_guard::GuardedGetOptions,
) -> Result<PathBuf, CoreError> {
    let mut response = crate::net_guard::get(stream_url, headers, options)?;
    if !response.status().is_success() {
        return Err(CoreError::Other(format!(
            "HTTP {}",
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
                return Err(CoreError::Network(format!("读取响应失败：{e}")));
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

/// Download (or reuse cached) audio for an online track into
/// `<cache>/remote/<source_id>/<hash>.<ext>`. The cache key depends only on the
/// source ID and track ID, so replaying the same result never re-downloads.
///
/// The audio transfer always runs on the host, never inside the plugin HTTP
/// bridge.
pub fn acquire_online_audio(
    track: &OnlineTrack,
    cache_dir: &Path,
    config: &OnlineConfig,
) -> Result<PathBuf, CoreError> {
    acquire_online_audio_inner(track, cache_dir, config)
        .map_err(|err| CoreError::Other(format!("获取音频失败：{}", err.detail())))
}

fn acquire_online_audio_inner(
    track: &OnlineTrack,
    cache_dir: &Path,
    config: &OnlineConfig,
) -> Result<PathBuf, CoreError> {
    let source_id = track.source_id.as_str();
    if !is_plugin_source_available(source_id, config) {
        return Err(missing_plugin_error(source_id));
    }
    let dir = cache_dir.join("remote").join(source_id);
    fs::create_dir_all(&dir).map_err(|err| {
        CoreError::Other(format!(
            "无法创建缓存目录（{}）：{err}",
            dir.display()
        ))
    })?;
    let hash = format!("{:016x}", fnv1a64(&[source_id, &track.id]));
    if let Some(cached) = find_cached_file(&dir, &hash) {
        return Ok(cached);
    }
    let link = resolve_online_stream_url(source_id, track, config)?;
    let options = crate::net_guard::GuardedGetOptions {
        connect_timeout: config.timeouts.connect,
        total_timeout: config.timeouts.download,
        allow_private_network: config.allow_private_network,
    };
    let path = download_to_cache_with_limit(
        &link,
        HeaderMap::new(),
        &dir,
        &hash,
        AUDIO_MAX_BYTES,
        options,
    )?;
    let len = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
    if len < MIN_DOWNLOADED_BYTES {
        let _ = fs::remove_file(&path);
        return Err(CoreError::Other(
            "音频过短，可能是提示音或试听片段".into(),
        ));
    }
    Ok(path)
}
