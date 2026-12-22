//! TuneUnseal core domain types shared by the player, UI and tests.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const APP_NAME: &str = "TuneUnseal";
pub const APP_VERSION: &str = "0.1.0";
pub const APP_USER_AGENT: &str = "TuneUnseal/0.1.0";
pub const DEFAULT_UPDATE_URL: &str = "https://updates.tuneunseal.app/latest.json";

pub const EQ_FREQUENCIES_HZ: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
pub const EQ_BAND_COUNT: usize = 10;
pub const EQ_GAIN_MIN_DB: f32 = -12.0;
pub const EQ_GAIN_MAX_DB: f32 = 12.0;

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
    pub encrypted: bool,
    #[serde(default)]
    pub cover_path: Option<PathBuf>,
    #[serde(default)]
    pub lyrics: Option<String>,
    #[serde(default)]
    pub added_at_ms: u64,
}

/// One playable entry in the playback queue (path must already be decrypted/playable).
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
            auto_check_updates: true,
            update_url: DEFAULT_UPDATE_URL.into(),
            close_to_tray: true,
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
        if !is_valid_http_url(self.update_url.trim()) {
            self.update_url = DEFAULT_UPDATE_URL.into();
        }
        self.update_url = self.update_url.trim().to_string();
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

/// Custom source manifest (`tuneunseal.source.v1`).
pub const SOURCE_SCHEMA: &str = "tuneunseal.source.v1";
pub const SOURCE_ID_MIN_LEN: usize = 2;
pub const SOURCE_ID_MAX_LEN: usize = 64;
pub const SOURCE_NAME_MAX_LEN: usize = 80;

fn default_tracks_path() -> String {
    "tracks".into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceManifest {
    pub schema: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    pub search: SourceSearch,
    pub stream: SourceStream,
    #[serde(default)]
    pub response: SourceResponse,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceSearch {
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceStream {
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceResponse {
    #[serde(default = "default_tracks_path")]
    pub tracks_path: String,
    #[serde(default)]
    pub field_map: BTreeMap<String, String>,
}

impl Default for SourceResponse {
    fn default() -> Self {
        Self {
            tracks_path: default_tracks_path(),
            field_map: BTreeMap::new(),
        }
    }
}

/// A source returned from a search request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceTrack {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub stream_url: Option<String>,
}

/// A persisted source configuration (`sources.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StoredSource {
    pub origin_url: String,
    pub manifest: SourceManifest,
}

/// Update manifest (`tuneunseal.update.v1`).
pub const UPDATE_SCHEMA: &str = "tuneunseal.update.v1";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub schema: String,
    pub version: String,
    #[serde(default)]
    pub notes: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: Option<u64>,
}

pub fn is_valid_http_url(value: &str) -> bool {
    match url::Url::parse(value.trim()) {
        Ok(url) => matches!(url.scheme(), "http" | "https") && url.host_str().is_some(),
        Err(_) => false,
    }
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
