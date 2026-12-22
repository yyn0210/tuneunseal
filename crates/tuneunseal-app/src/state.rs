//! Pure UI state types, shortcut resolution and formatting helpers.

use std::path::PathBuf;
use tuneunseal_core::{SourceTrack, UpdateManifest};

/// Playback source list used to build the queue when a row is clicked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayContext {
    Library,
    Favorites,
    Recent,
    Search,
    Playlist(String),
    Album(String),
    Artist(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum View {
    Home,
    Library,
    Recent,
    Favorites,
    Search,
    Playlist(String),
    Album(String),
    Artist(String),
    Sources,
    Equalizer,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawerTab {
    Queue,
    Lyrics,
    Spectrum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryTab {
    Songs,
    Albums,
    Artists,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusMessage {
    pub kind: StatusKind,
    pub text: String,
}

impl StatusMessage {
    pub fn info(text: impl Into<String>) -> Self {
        Self { kind: StatusKind::Info, text: text.into() }
    }
    pub fn success(text: impl Into<String>) -> Self {
        Self { kind: StatusKind::Success, text: text.into() }
    }
    pub fn error(text: impl Into<String>) -> Self {
        Self { kind: StatusKind::Error, text: text.into() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Modal {
    NewPlaylist,
    AddToPlaylist { track_id: String, track_title: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum UpdateUiState {
    Idle,
    Checking,
    UpToDate(String),
    Available { version: String, notes: String, manifest: UpdateManifest },
    Downloading { version: String },
    Installing { version: String, path: PathBuf },
    Failed(String),
}

impl Default for UpdateUiState {
    fn default() -> Self {
        UpdateUiState::Idle
    }
}

/// Keyboard actions resolved from a key event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    TogglePlay,
    SeekBackward,
    SeekForward,
    VolumeUp,
    VolumeDown,
    OpenFolder,
    FocusSearch,
    ToggleLyrics,
    Escape,
}

/// Resolve a keyboard shortcut from a key + modifiers + whether a text field is focused.
pub fn resolve_shortcut(
    key: &str,
    ctrl: bool,
    shift: bool,
    alt: bool,
    text_input_focused: bool,
) -> Option<Shortcut> {
    let key = key.to_ascii_lowercase();
    if alt {
        return None;
    }
    if ctrl && !shift {
        return match key.as_str() {
            "o" => Some(Shortcut::OpenFolder),
            "f" => Some(Shortcut::FocusSearch),
            "l" => Some(Shortcut::ToggleLyrics),
            _ => None,
        };
    }
    if key == "escape" {
        return Some(Shortcut::Escape);
    }
    if text_input_focused || ctrl || shift {
        return None;
    }
    match key.as_str() {
        "space" => Some(Shortcut::TogglePlay),
        "left" => Some(Shortcut::SeekBackward),
        "right" => Some(Shortcut::SeekForward),
        "up" => Some(Shortcut::VolumeUp),
        "down" => Some(Shortcut::VolumeDown),
        _ => None,
    }
}

/// Format milliseconds as `m:ss` (or `h:mm:ss` for >= 1 hour).
pub fn format_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    let secs = total_secs % 60;
    let mins = (total_secs / 60) % 60;
    let hours = total_secs / 3600;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02}")
    } else {
        format!("{mins}:{secs:02}")
    }
}

pub fn format_duration(duration: std::time::Duration) -> String {
    format_ms(duration.as_millis() as u64)
}

/// Deterministic accent index for a title (used for placeholder cover gradients).
pub fn title_hash(title: &str) -> usize {
    let mut hash: u32 = 2166136261;
    for b in title.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    hash as usize
}

/// Build a queue item for a remote source track whose audio was downloaded to `path`.
pub fn remote_queue_item(source_id: &str, source_name: &str, track: &SourceTrack, path: PathBuf) -> tuneunseal_core::QueueItem {
    tuneunseal_core::QueueItem {
        id: format!("source:{source_id}:{}", track.id),
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        path,
        duration_ms: track.duration_ms,
        source_label: Some(source_name.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_respect_focus_and_modifiers() {
        assert_eq!(resolve_shortcut("space", false, false, false, false), Some(Shortcut::TogglePlay));
        assert_eq!(resolve_shortcut("space", false, false, false, true), None);
        assert_eq!(resolve_shortcut("left", false, false, false, false), Some(Shortcut::SeekBackward));
        assert_eq!(resolve_shortcut("right", false, false, false, false), Some(Shortcut::SeekForward));
        assert_eq!(resolve_shortcut("left", false, false, false, true), None);
        assert_eq!(resolve_shortcut("up", false, false, false, false), Some(Shortcut::VolumeUp));
        assert_eq!(resolve_shortcut("down", false, false, false, false), Some(Shortcut::VolumeDown));
        assert_eq!(resolve_shortcut("o", true, false, false, false), Some(Shortcut::OpenFolder));
        assert_eq!(resolve_shortcut("O", true, false, false, true), Some(Shortcut::OpenFolder));
        assert_eq!(resolve_shortcut("f", true, false, false, true), Some(Shortcut::FocusSearch));
        assert_eq!(resolve_shortcut("l", true, false, false, true), Some(Shortcut::ToggleLyrics));
        assert_eq!(resolve_shortcut("escape", false, false, false, true), Some(Shortcut::Escape));
        assert_eq!(resolve_shortcut("escape", false, false, false, false), Some(Shortcut::Escape));
        assert_eq!(resolve_shortcut("space", true, false, false, false), None);
        assert_eq!(resolve_shortcut("a", false, false, false, false), None);
        assert_eq!(resolve_shortcut("f", false, true, false, false), None);
    }

    #[test]
    fn formats_durations() {
        assert_eq!(format_ms(0), "0:00");
        assert_eq!(format_ms(61_000), "1:01");
        assert_eq!(format_ms(3_600_000 + 61_000), "1:01:01");
        assert_eq!(format_duration(std::time::Duration::from_millis(125_500)), "2:05");
    }
}
