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
    RenamePlaylist { playlist_id: String },
    AddToPlaylist { track_id: String, track_title: String },
    EditTags { track_id: String },
    SpeedPicker,
    SleepTimerPicker,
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

/// A window control rendered in the custom titlebar on Windows/Linux.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowControlButton {
    Minimize,
    Maximize,
    Restore,
    Close,
}

impl WindowControlButton {
    pub fn icon(self) -> &'static str {
        match self {
            WindowControlButton::Minimize => "window-minimize",
            WindowControlButton::Maximize => "window-maximize",
            WindowControlButton::Restore => "window-restore",
            WindowControlButton::Close => "close",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WindowControlButton::Minimize => "最小化",
            WindowControlButton::Maximize => "最大化",
            WindowControlButton::Restore => "还原",
            WindowControlButton::Close => "关闭",
        }
    }
}

/// Whether the current platform/window state renders custom window controls.
/// Windows always uses custom controls; macOS keeps native traffic lights; Linux only
/// renders custom controls when client-side decorations are active.
pub fn uses_custom_window_controls(
    is_windows: bool,
    is_macos: bool,
    client_decorations: bool,
) -> bool {
    is_windows || (!is_macos && client_decorations)
}

/// Ordered titlebar buttons for the current window state and platform capabilities.
pub fn window_control_buttons(
    show_custom_controls: bool,
    maximized: bool,
    can_minimize: bool,
    can_maximize: bool,
) -> Vec<WindowControlButton> {
    if !show_custom_controls {
        return Vec::new();
    }
    let mut buttons = Vec::with_capacity(3);
    if can_minimize {
        buttons.push(WindowControlButton::Minimize);
    }
    if can_maximize {
        buttons.push(if maximized {
            WindowControlButton::Restore
        } else {
            WindowControlButton::Maximize
        });
    }
    buttons.push(WindowControlButton::Close);
    buttons
}

/// How the main window should respond to a close request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowCloseAction {
    HideToTray,
    CloseWindow,
}

/// Decide whether closing the main window hides it to the tray or closes the app window.
pub fn resolve_window_close(
    is_windows: bool,
    close_to_tray: bool,
    quitting: bool,
) -> WindowCloseAction {
    if is_windows && close_to_tray && !quitting {
        WindowCloseAction::HideToTray
    } else {
        WindowCloseAction::CloseWindow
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

/// Format a lyric offset such as `偏移 +0.5s`, `偏移 -0.5s` or `偏移 0.0s`.
pub fn lyric_offset_label(offset_ms: i64) -> String {
    if offset_ms == 0 {
        "偏移 0.0s".to_string()
    } else {
        let seconds = offset_ms as f64 / 1000.0;
        let sign = if offset_ms > 0 { "+" } else { "" };
        format!("偏移 {sign}{seconds:.1}s")
    }
}

/// Format the sleep timer button label from snapshot fields.
pub fn sleep_timer_label(remaining_ms: Option<u64>, after_current: bool) -> String {
    if after_current {
        "播完停止".to_string()
    } else if let Some(remaining) = remaining_ms {
        format!("定时 {}", format_ms(remaining))
    } else {
        "定时".to_string()
    }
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

    #[test]
    fn formats_lyric_offset_and_sleep_labels() {
        assert_eq!(lyric_offset_label(0), "偏移 0.0s");
        assert_eq!(lyric_offset_label(500), "偏移 +0.5s");
        assert_eq!(lyric_offset_label(-1_000), "偏移 -1.0s");
        assert_eq!(sleep_timer_label(None, false), "定时");
        assert_eq!(sleep_timer_label(Some(900_000), false), "定时 15:00");
        assert_eq!(sleep_timer_label(None, true), "播完停止");
        assert_eq!(sleep_timer_label(Some(500), true), "播完停止");
    }

    #[test]
    fn titlebar_custom_controls_follow_platform_policy() {
        assert!(uses_custom_window_controls(true, false, false));
        assert!(!uses_custom_window_controls(false, true, true));
        assert!(!uses_custom_window_controls(false, true, false));
        assert!(uses_custom_window_controls(false, false, true));
        assert!(!uses_custom_window_controls(false, false, false));
    }

    #[test]
    fn titlebar_buttons_order_and_capabilities() {
        assert_eq!(
            window_control_buttons(true, false, true, true),
            vec![
                WindowControlButton::Minimize,
                WindowControlButton::Maximize,
                WindowControlButton::Close,
            ]
        );
        assert_eq!(
            window_control_buttons(true, true, true, true),
            vec![
                WindowControlButton::Minimize,
                WindowControlButton::Restore,
                WindowControlButton::Close,
            ]
        );
        assert_eq!(
            window_control_buttons(true, false, false, true),
            vec![WindowControlButton::Maximize, WindowControlButton::Close]
        );
        assert_eq!(
            window_control_buttons(true, true, true, false),
            vec![WindowControlButton::Minimize, WindowControlButton::Close]
        );
        assert_eq!(
            window_control_buttons(true, false, false, false),
            vec![WindowControlButton::Close]
        );
        assert!(window_control_buttons(false, false, true, true).is_empty());
    }

    #[test]
    fn titlebar_button_icons_and_labels() {
        assert_eq!(WindowControlButton::Minimize.icon(), "window-minimize");
        assert_eq!(WindowControlButton::Minimize.label(), "最小化");
        assert_eq!(WindowControlButton::Maximize.icon(), "window-maximize");
        assert_eq!(WindowControlButton::Maximize.label(), "最大化");
        assert_eq!(WindowControlButton::Restore.icon(), "window-restore");
        assert_eq!(WindowControlButton::Restore.label(), "还原");
        assert_eq!(WindowControlButton::Close.icon(), "close");
        assert_eq!(WindowControlButton::Close.label(), "关闭");
    }

    #[test]
    fn window_close_hides_to_tray_only_on_windows_when_enabled() {
        assert_eq!(
            resolve_window_close(true, true, false),
            WindowCloseAction::HideToTray
        );
        assert_eq!(
            resolve_window_close(true, false, false),
            WindowCloseAction::CloseWindow
        );
        assert_eq!(
            resolve_window_close(true, true, true),
            WindowCloseAction::CloseWindow
        );
        assert_eq!(
            resolve_window_close(false, true, false),
            WindowCloseAction::CloseWindow
        );
        assert_eq!(
            resolve_window_close(false, false, true),
            WindowCloseAction::CloseWindow
        );
    }
}
