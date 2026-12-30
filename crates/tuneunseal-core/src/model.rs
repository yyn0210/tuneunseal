//! TuneUnseal core domain types shared by the player, UI and tests.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const APP_NAME: &str = "TuneUnseal";
pub const APP_VERSION: &str = "0.6.1";
pub const APP_USER_AGENT: &str = "TuneUnseal/0.6.1";
/// No built-in update endpoint is shipped. Users must explicitly configure an
/// HTTPS update manifest URL (and enable checks), so the app never contacts a
/// hard-coded update host by default.
pub const DEFAULT_UPDATE_URL: &str = "";

pub const EQ_FREQUENCIES_HZ: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
pub const EQ_BAND_COUNT: usize = 10;
pub const EQ_GAIN_MIN_DB: f32 = -12.0;
pub const EQ_GAIN_MAX_DB: f32 = 12.0;

pub const PLAYBACK_SPEEDS: [f32; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];
pub const DEFAULT_PLAYBACK_SPEED: f32 = 1.0;

/// Normalize a playback speed to one of [`PLAYBACK_SPEEDS`], falling back to 1.0.
pub fn sanitize_playback_speed(speed: f32) -> f32 {
    if !speed.is_finite() {
        return DEFAULT_PLAYBACK_SPEED;
    }
    PLAYBACK_SPEEDS
        .iter()
        .copied()
        .find(|preset| (speed - *preset).abs() < 1e-3)
        .unwrap_or(DEFAULT_PLAYBACK_SPEED)
}

pub fn playback_speed_label(speed: f32) -> String {
    let speed = sanitize_playback_speed(speed);
    if (speed.fract() * 100.0).abs() < 0.5 {
        format!("{speed:.1}x")
    } else {
        format!("{speed}x")
    }
}

/// A built-in equalizer preset definition.
#[derive(Clone, Copy, Debug)]
pub struct EqPresetDef {
    pub id: &'static str,
    pub label: &'static str,
    pub gains_db: [f32; 10],
}

pub const EQ_PRESETS: [EqPresetDef; 7] = [
    EqPresetDef { id: "flat", label: "默认", gains_db: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0] },
    EqPresetDef { id: "pop", label: "流行", gains_db: [1.5, 3.0, 4.0, 3.0, 1.0, -0.5, -1.0, 1.0, 2.5, 2.0] },
    EqPresetDef { id: "rock", label: "摇滚", gains_db: [4.0, 3.5, 2.5, 0.5, -1.5, -1.0, 1.5, 3.0, 4.0, 4.0] },
    EqPresetDef { id: "jazz", label: "爵士", gains_db: [2.5, 2.0, 1.0, 1.5, -1.0, -1.5, 0.0, 1.5, 2.5, 3.0] },
    EqPresetDef { id: "classical", label: "古典", gains_db: [3.0, 2.5, 1.0, 0.0, -0.5, 0.0, 1.0, 2.0, 3.0, 3.5] },
    EqPresetDef { id: "bass_boost", label: "低音增强", gains_db: [7.0, 6.0, 4.0, 5.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0] },
    EqPresetDef { id: "vocal", label: "人声", gains_db: [-2.0, -1.0, 0.0, 1.5, 3.0, 4.0, 4.0, 3.0, 1.5, 0.0] },
];

pub fn eq_preset(id: &str) -> Option<&'static EqPresetDef> {
    EQ_PRESETS.iter().find(|p| p.id == id)
}

pub fn clamp_eq_gain(gain: f32) -> f32 {
    if gain.is_finite() {
        gain.clamp(EQ_GAIN_MIN_DB, EQ_GAIN_MAX_DB)
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayMode {
    Sequential,
    RepeatAll,
    RepeatOne,
    Shuffle,
}

impl Default for PlayMode {
    fn default() -> Self {
        PlayMode::RepeatAll
    }
}

impl PlayMode {
    pub fn label(self) -> &'static str {
        match self {
            PlayMode::Sequential => "顺序播放",
            PlayMode::RepeatAll => "列表循环",
            PlayMode::RepeatOne => "单曲循环",
            PlayMode::Shuffle => "随机播放",
        }
    }

    pub fn next(self) -> Self {
        match self {
            PlayMode::Sequential => PlayMode::RepeatAll,
            PlayMode::RepeatAll => PlayMode::RepeatOne,
            PlayMode::RepeatOne => PlayMode::Shuffle,
            PlayMode::Shuffle => PlayMode::Sequential,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Dark,
    Light,
}

impl Default for ThemeMode {
    fn default() -> Self {
        ThemeMode::Dark
    }
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Dark => "深色",
            ThemeMode::Light => "浅色",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        }
    }
}

/// DSP parameters shared between settings, player engine and UI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DspSettings {
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub eq_gains_db: [f32; EQ_BAND_COUNT],
    pub loudness_enabled: bool,
}

impl Default for DspSettings {
    fn default() -> Self {
        Self {
            eq_enabled: true,
            eq_preset: "flat".into(),
            eq_gains_db: [0.0; EQ_BAND_COUNT],
            loudness_enabled: false,
        }
    }
}

impl DspSettings {
    pub fn sanitized(&self) -> Self {
        let mut out = self.clone();
        for gain in &mut out.eq_gains_db {
            *gain = clamp_eq_gain(*gain);
        }
        if out.eq_preset != "custom" && eq_preset(&out.eq_preset).is_none() {
            out.eq_preset = "flat".into();
        }
        out
    }

    pub fn eq_effective(&self) -> bool {
        self.eq_enabled && self.eq_gains_db.iter().any(|g| g.abs() > 1e-6)
    }
}

/// A track in the local library.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub path: PathBuf,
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
    pub cover_path: Option<PathBuf>,
    #[serde(default)]
    pub lyrics: Option<String>,
    #[serde(default)]
    pub added_at_ms: u64,
}

/// One playable entry in the playback queue (path must point at a local playable file).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QueueItem {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    pub path: PathBuf,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub source_label: Option<String>,
}

impl Track {
    pub fn to_queue_item(&self, play_path: PathBuf) -> QueueItem {
        QueueItem {
            id: self.id.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            album: self.album.clone(),
            path: play_path,
            duration_ms: self.duration_ms,
            source_label: None,
        }
    }
}

/// Persisted local library data (`library.json`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryData {
    pub roots: Vec<PathBuf>,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub track_ids: Vec<String>,
    #[serde(default)]
    pub created_at_ms: u64,
}

/// Persisted application settings (`settings.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeMode,
    pub volume: f32,
    pub muted: bool,
    pub play_mode: PlayMode,
    pub eq_enabled: bool,
    pub eq_preset: String,
    pub eq_gains_db: [f32; EQ_BAND_COUNT],
    pub loudness_enabled: bool,
    pub auto_check_updates: bool,
    pub update_url: String,
    pub close_to_tray: bool,
    #[serde(default = "default_playback_speed")]
    pub playback_speed: f32,
    #[serde(default)]
    pub online_sources: Vec<String>,
    #[serde(default)]
    pub online_sources_set: bool,
    #[serde(default = "default_online_limit")]
    pub online_limit: u32,
    /// Custom online-track download directory. Empty selects the default
    /// `<system downloads>/TuneUnseal` (or `<data_dir>/downloads` fallback).
    /// Must be an absolute path when non-empty.
    #[serde(default)]
    pub download_dir: String,
    /// IDs of installed plugins that the user has disabled. Missing from
    /// older settings files, so it defaults to an empty list (all enabled).
    #[serde(default)]
    pub disabled_plugins: Vec<String>,
    /// Whether the user has accepted the first-run legal notice (disclaimer +
    /// links to PRIVACY/TERMS/COPYRIGHT/SECURITY). Defaults to false so the
    /// notice is shown once for new and upgrading users.
    #[serde(default)]
    pub legal_notice_accepted: bool,
}

fn default_playback_speed() -> f32 {
    DEFAULT_PLAYBACK_SPEED
}

fn default_online_limit() -> u32 {
    crate::online::ONLINE_LIMIT_DEFAULT
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            volume: 0.8,
            muted: false,
            play_mode: PlayMode::RepeatAll,
            eq_enabled: true,
            eq_preset: "flat".into(),
            eq_gains_db: [0.0; EQ_BAND_COUNT],
            loudness_enabled: false,
            auto_check_updates: false,
            update_url: DEFAULT_UPDATE_URL.into(),
            close_to_tray: true,
            playback_speed: DEFAULT_PLAYBACK_SPEED,
            online_sources: Vec::new(),
            online_sources_set: false,
            online_limit: crate::online::ONLINE_LIMIT_DEFAULT,
            download_dir: String::new(),
            disabled_plugins: Vec::new(),
            legal_notice_accepted: false,
        }
    }
}

impl Settings {
    pub fn sanitize(&mut self) {
        if !self.volume.is_finite() {
            self.volume = 0.8;
        }
        self.volume = self.volume.clamp(0.0, 1.0);
        for gain in &mut self.eq_gains_db {
            *gain = clamp_eq_gain(*gain);
        }
        if self.eq_preset != "custom" && eq_preset(&self.eq_preset).is_none() {
            self.eq_preset = "flat".into();
        }
        // Update endpoints are HTTPS-only. Invalid, legacy plaintext, or the
        // removed built-in placeholder endpoint are cleared (fail closed) and
        // automatic checks are disabled until the user configures a URL.
        let update_url = self.update_url.trim().to_string();
        if is_valid_update_url(&update_url) {
            self.update_url = update_url;
        } else {
            self.update_url = DEFAULT_UPDATE_URL.into();
        }
        if self.update_url.is_empty() {
            self.auto_check_updates = false;
        }
        self.playback_speed = sanitize_playback_speed(self.playback_speed);
        self.online_limit = crate::online::clamp_online_limit(self.online_limit);
        if self.online_sources_set {
            self.online_sources = crate::online::normalize_online_source_ids(&self.online_sources);
        } else {
            self.online_sources.clear();
        }
        self.download_dir = self.download_dir.trim().to_string();
        if !self.download_dir.is_empty()
            && !crate::download::is_absolute_download_dir(&self.download_dir)
        {
            // Illegal or relative paths fall back to the default download dir.
            self.download_dir.clear();
        }
        self.disabled_plugins = crate::plugins::canonical_plugin_ids(&self.disabled_plugins);
    }

    /// Whether an installed plugin is currently enabled (default: enabled).
    pub fn is_plugin_enabled(&self, plugin_id: &str) -> bool {
        !self.disabled_plugins.iter().any(|id| id == plugin_id)
    }

    /// Persist an enable/disable toggle for `plugin_id`.
    pub fn set_plugin_enabled(&mut self, plugin_id: &str, enabled: bool) {
        self.disabled_plugins.retain(|id| id != plugin_id);
        if !enabled {
            self.disabled_plugins.push(plugin_id.to_string());
        }
        self.disabled_plugins = crate::plugins::canonical_plugin_ids(&self.disabled_plugins);
    }

    /// Effective selected plugin source IDs for the currently available
    /// sources (in the available list's deterministic order). Before the user
    /// ever changes the selection (`online_sources_set == false`) all
    /// available sources are selected; once set, an empty list means "none
    /// selected" and persists. Stored unknown/legacy IDs that do not match an
    /// available plugin are ignored.
    pub fn online_selected_sources_for(&self, available: &[String]) -> Vec<String> {
        if self.online_sources_set {
            available
                .iter()
                .filter(|id| self.online_sources.iter().any(|stored| stored == *id))
                .cloned()
                .collect()
        } else {
            available.to_vec()
        }
    }

    /// Persist a user selection (always marks the selection as explicitly set).
    pub fn set_online_selected_sources(&mut self, selected: &[String]) {
        self.online_sources = crate::online::normalize_online_source_ids(selected);
        self.online_sources_set = true;
    }

    pub fn online_source_selected_for(&self, source_id: &str, available: &[String]) -> bool {
        self.online_selected_sources_for(available)
            .iter()
            .any(|id| id == source_id)
    }

    pub fn toggle_online_source(&mut self, source_id: &str, selected: bool, available: &[String]) {
        if !available.iter().any(|id| id == source_id) {
            return;
        }
        let mut current = self.online_selected_sources_for(available);
        current.retain(|id| id != source_id);
        if selected {
            current.push(source_id.to_string());
        }
        let mut normalized = crate::online::normalize_online_source_ids(&current);
        normalized.sort_by_key(|id| {
            available
                .iter()
                .position(|candidate| candidate == id)
                .unwrap_or(usize::MAX)
        });
        self.set_online_selected_sources(&normalized);
    }

    pub fn set_online_limit(&mut self, limit: u32) {
        self.online_limit = crate::online::clamp_online_limit(limit);
    }

    pub fn dsp(&self) -> DspSettings {
        DspSettings {
            eq_enabled: self.eq_enabled,
            eq_preset: self.eq_preset.clone(),
            eq_gains_db: self.eq_gains_db,
            loudness_enabled: self.loudness_enabled,
        }
    }

    pub fn apply_dsp(&mut self, dsp: &DspSettings) {
        let dsp = dsp.sanitized();
        self.eq_enabled = dsp.eq_enabled;
        self.eq_preset = dsp.eq_preset;
        self.eq_gains_db = dsp.eq_gains_db;
        self.loudness_enabled = dsp.loudness_enabled;
    }
}

/// Persisted playback session (`session.json`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionState {
    pub queue: Vec<QueueItem>,
    pub current_index: Option<usize>,
    pub position_ms: u64,
}

/// Filter a session to queue entries whose files still exist and keep the
/// current index / saved position consistent with the filtered queue.
pub fn sanitize_session<F: Fn(&Path) -> bool>(session: SessionState, exists: F) -> SessionState {
    let original_index = session.current_index;
    let mut queue = Vec::new();
    let mut surviving_current = None;
    for (index, item) in session.queue.into_iter().enumerate() {
        if exists(&item.path) {
            if Some(index) == original_index {
                surviving_current = Some(queue.len());
            }
            queue.push(item);
        }
    }
    if queue.is_empty() {
        return SessionState::default();
    }
    if let Some(current) = surviving_current {
        let duration = queue[current].duration_ms;
        let position_ms = if duration > 0 {
            session.position_ms.min(duration)
        } else {
            session.position_ms
        };
        SessionState {
            queue,
            current_index: Some(current),
            position_ms,
        }
    } else {
        let current_index = match original_index {
            Some(index) => Some(index.min(queue.len() - 1)),
            None => Some(0),
        };
        SessionState {
            queue,
            current_index,
            position_ms: 0,
        }
    }
}

/// Update manifest (`tuneunseal.update.v2`). Every manifest must be signed with
/// the built-in Ed25519 release key over version/url/sha256/size/key_id.
pub const UPDATE_SCHEMA: &str = "tuneunseal.update.v2";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub schema: String,
    pub version: String,
    #[serde(default)]
    pub notes: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub key_id: String,
    /// Hex-encoded Ed25519 signature (128 hex characters) over the canonical
    /// signing payload documented in [`crate::update::manifest_signing_payload`].
    pub signature: String,
}

pub fn is_valid_http_url(value: &str) -> bool {
    match url::Url::parse(value.trim()) {
        Ok(url) => matches!(url.scheme(), "http" | "https") && url.host_str().is_some(),
        Err(_) => false,
    }
}

/// HTTPS-only URL validation used for update endpoints, manifests and packages.
pub fn is_valid_https_url(value: &str) -> bool {
    match url::Url::parse(value.trim()) {
        Ok(url) => url.scheme() == "https" && url.host_str().is_some(),
        Err(_) => false,
    }
}

/// Whether `value` is an acceptable configured update endpoint: HTTPS and not
/// the removed legacy built-in host.
pub fn is_valid_update_url(value: &str) -> bool {
    let trimmed = value.trim();
    if !is_valid_https_url(trimmed) {
        return false;
    }
    url::Url::parse(trimmed)
        .ok()
        .and_then(|url| {
            url.host_str()
                .map(|host| !host.eq_ignore_ascii_case("updates.tuneunseal.app"))
        })
        .unwrap_or(false)
}

/// Stable ID for a local file path (FNV-1a 64-bit over the normalized path string).
pub fn track_id_for_path(path: &std::path::Path) -> String {
    let normalized = path
        .canonicalize()
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .replace('\\', "/");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in normalized.as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_speed_presets_and_labels() {
        for preset in PLAYBACK_SPEEDS {
            assert_eq!(sanitize_playback_speed(preset), preset);
        }
        assert_eq!(sanitize_playback_speed(3.0), 1.0);
        assert_eq!(sanitize_playback_speed(f32::NAN), 1.0);
        assert_eq!(playback_speed_label(1.0), "1.0x");
        assert_eq!(playback_speed_label(0.75), "0.75x");
        assert_eq!(playback_speed_label(1.5), "1.5x");
    }

    #[test]
    fn session_sanitize_filters_missing_tracks_and_fixes_index() {
        let item = |i: usize, duration_ms: u64| QueueItem {
            id: format!("t{i}"),
            title: format!("T{i}"),
            artist: String::new(),
            album: String::new(),
            path: PathBuf::from(format!("C:/music/{i}.mp3")),
            duration_ms,
            source_label: None,
        };
        let session = SessionState {
            queue: vec![item(0, 1000), item(1, 2000), item(2, 3000)],
            current_index: Some(2),
            position_ms: 9000,
        };
        // Current item survives: keep index (adjusted) and clamp position.
        let kept = sanitize_session(session.clone(), |path| {
            path.file_name().and_then(|n| n.to_str()) != Some("1.mp3")
        });
        assert_eq!(kept.queue.len(), 2);
        assert_eq!(kept.current_index, Some(1));
        assert_eq!(kept.queue[1].id, "t2");
        assert_eq!(kept.position_ms, 3000);

        // Current item missing: clamp index and reset position.
        let dropped = sanitize_session(session, |path| {
            path.file_name().and_then(|n| n.to_str()) != Some("2.mp3")
        });
        assert_eq!(dropped.queue.len(), 2);
        assert_eq!(dropped.current_index, Some(1));
        assert_eq!(dropped.queue[1].id, "t1");
        assert_eq!(dropped.position_ms, 0);

        let empty = sanitize_session(
            SessionState {
                queue: vec![item(0, 1000)],
                current_index: Some(0),
                position_ms: 100,
            },
            |_| false,
        );
        assert_eq!(empty, SessionState::default());
    }
}
