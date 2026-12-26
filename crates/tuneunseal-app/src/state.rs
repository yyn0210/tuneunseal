//! Pure UI state types, shortcut resolution and formatting helpers.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use tuneunseal_core::online::OnlineTrack;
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
    OnlineSearch,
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

/// Build a queue item for a built-in online search track whose audio was cached at `path`.
pub fn online_queue_item(
    track: &OnlineTrack,
    source_name: &str,
    path: PathBuf,
) -> tuneunseal_core::QueueItem {
    tuneunseal_core::QueueItem {
        id: format!("online:{}:{}", track.source_id, track.id),
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        path,
        duration_ms: track.duration_ms,
        source_label: Some(source_name.to_string()),
    }
}

// ------------------------------------------------------------------ immersive playback modes

/// Compact mini-player window size in logical pixels.
pub const MINI_WINDOW_WIDTH: f32 = 480.0;
pub const MINI_WINDOW_HEIGHT: f32 = 220.0;
/// Minimum size enforced while the compact mini-player layout is active.
pub const MINI_MIN_WIDTH: f32 = 420.0;
pub const MINI_MIN_HEIGHT: f32 = 200.0;
/// Minimum size for the full layout (normal and immersive lyrics views).
pub const FULL_MIN_WIDTH: f32 = 1100.0;
pub const FULL_MIN_HEIGHT: f32 = 700.0;

/// Per-row download state for the current online search generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OnlineDownloadState {
    Downloading,
    Downloaded(String),
    Failed(String),
}

/// Compute how many selected keys still exist as playable rows in the current
/// search. Selected keys hidden by the result filter stay selected, while keys
/// left over from previews or previous searches are ignored for the count.
pub fn online_selected_count(
    selected: &BTreeSet<String>,
    current_playable_keys: &[String],
) -> usize {
    current_playable_keys
        .iter()
        .filter(|key| selected.contains(*key))
        .count()
}

/// Toggle one row's checkbox by its stable track key.
pub fn toggle_online_track_selected(selected: &mut BTreeSet<String>, key: &str) {
    if !selected.remove(key) {
        selected.insert(key.to_string());
    }
}

/// Toggle the select-all checkbox, acting only on the currently visible
/// playable rows. Selections hidden by a filter are preserved.
pub fn toggle_online_select_all(selected: &mut BTreeSet<String>, visible_playable_keys: &[String]) {
    if visible_playable_keys.is_empty() {
        return;
    }
    let all_selected = visible_playable_keys
        .iter()
        .all(|key| selected.contains(key));
    if all_selected {
        for key in visible_playable_keys {
            selected.remove(key);
        }
    } else {
        for key in visible_playable_keys {
            selected.insert(key.clone());
        }
    }
}

/// Claim a download task for `track_key`. Returns `false` when the same track
/// already has an in-flight download, so duplicate clicks never spawn another
/// task (including across a filter change or a new search).
pub fn begin_online_download_task(
    in_flight: &mut BTreeSet<String>,
    states: &mut BTreeMap<String, OnlineDownloadState>,
    track_key: &str,
) -> bool {
    if !in_flight.insert(track_key.to_string()) {
        return false;
    }
    states.insert(track_key.to_string(), OnlineDownloadState::Downloading);
    true
}

/// Result of finishing a download task: always release the in-flight key, and
/// update the inline row state only when the task belongs to the current
/// search generation. Global status messages still report the file outcome.
pub fn finish_online_download_task(
    in_flight: &mut BTreeSet<String>,
    states: &mut BTreeMap<String, OnlineDownloadState>,
    current_search_id: u64,
    task_search_id: u64,
    track_key: &str,
    result: &Result<PathBuf, String>,
) -> OnlineDownloadState {
    in_flight.remove(track_key);
    let state = match result {
        Ok(path) => {
            let file_name = path
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| !name.is_empty())
                .unwrap_or("未知文件")
                .to_string();
            OnlineDownloadState::Downloaded(file_name)
        }
        Err(message) => OnlineDownloadState::Failed(message.clone()),
    };
    if task_search_id == current_search_id {
        states.insert(track_key.to_string(), state.clone());
    }
    state
}

/// Window presentation mode owned by the application. Not persisted to settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiMode {
    Normal,
    Mini,
    ImmersiveLyrics,
}

/// Logical window rectangle captured before entering the mini player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl WindowRect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }
}

/// Full-layout window state remembered while the mini player is active.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavedFullWindow {
    pub bounds: WindowRect,
    pub maximized: bool,
}

/// View/drawer state restored when leaving the immersive lyrics page.
#[derive(Clone, Debug, PartialEq)]
pub struct ImmersiveReturn {
    pub view: View,
    pub drawer: Option<DrawerTab>,
}

/// Result of a mode transition: the window/view adjustments the caller must apply.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeChange {
    pub mode_changed: bool,
    pub mode: UiMode,
    /// Set when entering mini: full-layout state saved for later restore.
    pub saved_for_mini: Option<SavedFullWindow>,
    /// Set when leaving mini (exit mini or enter immersive lyrics from mini).
    pub restore_window: Option<SavedFullWindow>,
    /// Set when exiting immersive lyrics: previous view and drawer state.
    pub restore_view: Option<ImmersiveReturn>,
}

impl ModeChange {
    fn noop(mode: UiMode) -> Self {
        Self {
            mode_changed: false,
            mode,
            saved_for_mini: None,
            restore_window: None,
            restore_view: None,
        }
    }
}

/// Pure state machine for mini-player / immersive-lyrics mode transitions.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeState {
    mode: UiMode,
    saved_full_window: Option<SavedFullWindow>,
    immersive_return: Option<ImmersiveReturn>,
}

impl Default for ModeState {
    fn default() -> Self {
        Self::new()
    }
}

impl ModeState {
    pub fn new() -> Self {
        Self {
            mode: UiMode::Normal,
            saved_full_window: None,
            immersive_return: None,
        }
    }

    pub fn mode(&self) -> UiMode {
        self.mode
    }

    #[cfg(test)]
    pub fn saved_full_window(&self) -> Option<SavedFullWindow> {
        self.saved_full_window
    }

    #[cfg(test)]
    pub fn immersive_return(&self) -> Option<&ImmersiveReturn> {
        self.immersive_return.as_ref()
    }

    pub fn enter_mini(&mut self, current: SavedFullWindow) -> ModeChange {
        if self.mode == UiMode::Mini {
            return ModeChange::noop(self.mode);
        }
        // Entering mini from immersive lyrics cancels immersive mode; the
        // underlying view/drawer already stay untouched.
        self.immersive_return = None;
        self.saved_full_window = Some(current);
        self.mode = UiMode::Mini;
        ModeChange {
            mode_changed: true,
            mode: UiMode::Mini,
            saved_for_mini: Some(current),
            restore_window: None,
            restore_view: None,
        }
    }

    pub fn exit_mini(&mut self) -> ModeChange {
        if self.mode != UiMode::Mini {
            return ModeChange::noop(self.mode);
        }
        let saved = self.saved_full_window.take();
        self.mode = UiMode::Normal;
        ModeChange {
            mode_changed: true,
            mode: UiMode::Normal,
            saved_for_mini: None,
            restore_window: saved,
            restore_view: None,
        }
    }

    pub fn enter_immersive(&mut self, view: View, drawer: Option<DrawerTab>) -> ModeChange {
        if self.mode == UiMode::ImmersiveLyrics {
            return ModeChange::noop(self.mode);
        }
        let restore_window = if self.mode == UiMode::Mini {
            self.saved_full_window.take()
        } else {
            None
        };
        self.immersive_return = Some(ImmersiveReturn { view, drawer });
        self.mode = UiMode::ImmersiveLyrics;
        ModeChange {
            mode_changed: true,
            mode: UiMode::ImmersiveLyrics,
            saved_for_mini: None,
            restore_window,
            restore_view: None,
        }
    }

    pub fn exit_immersive(&mut self) -> ModeChange {
        if self.mode != UiMode::ImmersiveLyrics {
            return ModeChange::noop(self.mode);
        }
        let restore_view = self.immersive_return.take();
        self.mode = UiMode::Normal;
        ModeChange {
            mode_changed: true,
            mode: UiMode::Normal,
            saved_for_mini: None,
            restore_window: None,
            restore_view,
        }
    }
}

/// Minimum window size for the active presentation mode. `full_min` is the
/// full-layout minimum already clamped to the primary display by startup.
pub fn mode_min_size(mode: UiMode, full_min: (f32, f32)) -> (f32, f32) {
    match mode {
        UiMode::Mini => (MINI_MIN_WIDTH, MINI_MIN_HEIGHT),
        UiMode::Normal | UiMode::ImmersiveLyrics => (full_min.0, full_min.1),
    }
}

/// Clamp a requested window size to the minimum of the active mode.
pub fn clamp_window_size_to_mode(
    mode: UiMode,
    width: f32,
    height: f32,
    full_min: (f32, f32),
) -> (f32, f32) {
    let (min_w, min_h) = mode_min_size(mode, full_min);
    (width.max(min_w), height.max(min_h))
}

/// Whether the current size falls below the active mode's minimum.
pub fn window_needs_mode_clamp(
    mode: UiMode,
    width: f32,
    height: f32,
    full_min: (f32, f32),
) -> bool {
    let (min_w, min_h) = mode_min_size(mode, full_min);
    width + 0.5 < min_w || height + 0.5 < min_h
}

/// Visual emphasis of a lyric line in the full-window immersive lyrics page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LyricLineEmphasis {
    Active,
    Adjacent,
    Distant,
}

pub fn lyric_line_emphasis(index: usize, active: Option<usize>) -> LyricLineEmphasis {
    match active {
        Some(active) if index == active => LyricLineEmphasis::Active,
        Some(active) if index.abs_diff(active) == 1 => LyricLineEmphasis::Adjacent,
        _ => LyricLineEmphasis::Distant,
    }
}

pub fn lyric_line_font_size(emphasis: LyricLineEmphasis) -> f32 {
    match emphasis {
        LyricLineEmphasis::Active => 34.0,
        LyricLineEmphasis::Adjacent => 22.0,
        LyricLineEmphasis::Distant => 20.0,
    }
}

/// Playback target (ms) that makes the lyric line at `timestamp_ms` the active
/// line under `offset_ms`. Positive offsets delay lyrics, so the lookup in
/// `Lyrics::active_line_at_with_offset` subtracts the offset from playback
/// position and the seek target must add it. Clamped to non-negative.
pub fn lyric_seek_target(timestamp_ms: u64, offset_ms: i64) -> u64 {
    (timestamp_ms as i128 + offset_ms as i128).clamp(0, u64::MAX as i128) as u64
}

/// Vertical scroll offset (negative when scrolled down) that centers an item.
pub fn lyric_center_scroll_offset(viewport_center_y: f32, item_center_y: f32) -> f32 {
    if !viewport_center_y.is_finite() || !item_center_y.is_finite() {
        return 0.0;
    }
    viewport_center_y - item_center_y
}

/// Clamp a scroll offset into the valid `[-max_scroll, 0]` range.
pub fn clamp_scroll_offset_y(offset_y: f32, max_scroll: f32) -> f32 {
    let max_scroll = if max_scroll.is_finite() { max_scroll.max(0.0) } else { 0.0 };
    let offset_y = if offset_y.is_finite() { offset_y } else { 0.0 };
    offset_y.clamp(-max_scroll, 0.0)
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
    fn online_queue_item_keeps_metadata_and_source_label() {
        let track = OnlineTrack {
            source_id: "kuwo".into(),
            id: "1001".into(),
            title: "晴天".into(),
            artist: "周杰伦".into(),
            album: "叶惠美".into(),
            duration_ms: 269_000,
            format: "flac".into(),
            size_bytes: 55_000_000,
            cover_url: None,
            stream_url: None,
            playable: true,
            hidden_reason: None,
        };
        let item = online_queue_item(&track, "酷我", PathBuf::from("C:/cache/remote/kuwo/a.flac"));
        assert_eq!(item.id, "online:kuwo:1001");
        assert_eq!(item.title, "晴天");
        assert_eq!(item.artist, "周杰伦");
        assert_eq!(item.album, "叶惠美");
        assert_eq!(item.duration_ms, 269_000);
        assert_eq!(item.source_label.as_deref(), Some("酷我"));
    }

    #[test]
    fn online_selection_survives_filter_but_select_all_uses_visible_rows() {
        let mut selected = BTreeSet::new();
        let all = vec![
            "kuwo:1".to_string(),
            "netease:2".to_string(),
            "qq:3".to_string(),
        ];
        toggle_online_track_selected(&mut selected, "netease:2");
        // The filtered view only exposes the last row; the hidden selection stays.
        assert_eq!(online_selected_count(&selected, &all), 1);
        assert_eq!(online_selected_count(&selected, &all[2..]), 0);

        toggle_online_select_all(&mut selected, &all[1..]);
        assert!(selected.contains("netease:2"));
        assert!(selected.contains("qq:3"));
        assert!(!selected.contains("kuwo:1"));
        assert_eq!(online_selected_count(&selected, &all), 2);

        toggle_online_select_all(&mut selected, &all[1..]);
        assert!(selected.is_empty());

        toggle_online_select_all(&mut selected, &[]);
        assert!(selected.is_empty());

        // A new search clears the selection instead of reusing stale keys.
        toggle_online_track_selected(&mut selected, "kuwo:1");
        selected.clear();
        assert_eq!(online_selected_count(&selected, &all), 0);
    }

    #[test]
    fn download_task_deduplicates_and_stale_events_do_not_touch_new_search_rows() {
        let mut in_flight = BTreeSet::new();
        let mut states = BTreeMap::new();
        assert!(begin_online_download_task(
            &mut in_flight,
            &mut states,
            "kuwo:1"
        ));
        assert_eq!(
            states.get("kuwo:1"),
            Some(&OnlineDownloadState::Downloading)
        );
        assert!(!begin_online_download_task(
            &mut in_flight,
            &mut states,
            "kuwo:1"
        ));
        assert_eq!(in_flight.len(), 1);

        // New search: inline states and selection are cleared, the old task keeps running.
        states.clear();
        let ok = Ok(PathBuf::from("C:/downloads/晴天 - 周杰伦.flac"));
        let state = finish_online_download_task(
            &mut in_flight,
            &mut states,
            2,
            1,
            "kuwo:1",
            &ok,
        );
        assert_eq!(
            state,
            OnlineDownloadState::Downloaded("晴天 - 周杰伦.flac".into())
        );
        assert!(in_flight.is_empty());
        assert!(states.is_empty(), "stale event must not pollute new search");
        assert!(begin_online_download_task(
            &mut in_flight,
            &mut states,
            "kuwo:1"
        ));

        let failed: Result<PathBuf, String> = Err("下载音频失败：HTTP 500".into());
        let state = finish_online_download_task(
            &mut in_flight,
            &mut states,
            2,
            2,
            "kuwo:1",
            &failed,
        );
        assert_eq!(
            state,
            OnlineDownloadState::Failed("下载音频失败：HTTP 500".into())
        );
        assert_eq!(
            states.get("kuwo:1"),
            Some(&OnlineDownloadState::Failed(
                "下载音频失败：HTTP 500".into()
            ))
        );
        assert!(in_flight.is_empty());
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

    fn saved_window(width: f32, height: f32, maximized: bool) -> SavedFullWindow {
        SavedFullWindow {
            bounds: WindowRect::new(120.0, 80.0, width, height),
            maximized,
        }
    }

    #[test]
    fn mini_mode_saves_and_restores_full_window() {
        let mut state = ModeState::new();
        let full = saved_window(1280.0, 820.0, true);

        let enter = state.enter_mini(full);
        assert!(enter.mode_changed);
        assert_eq!(enter.mode, UiMode::Mini);
        assert_eq!(enter.saved_for_mini, Some(full));
        assert_eq!(enter.restore_window, None);
        assert_eq!(state.mode(), UiMode::Mini);
        assert_eq!(state.saved_full_window(), Some(full));

        // Re-entering mini is a no-op.
        let again = state.enter_mini(saved_window(480.0, 220.0, false));
        assert!(!again.mode_changed);
        assert_eq!(state.saved_full_window(), Some(full));

        let exit = state.exit_mini();
        assert!(exit.mode_changed);
        assert_eq!(exit.mode, UiMode::Normal);
        assert_eq!(exit.restore_window, Some(full));
        assert_eq!(state.mode(), UiMode::Normal);
        assert_eq!(state.saved_full_window(), None);

        let exit_again = state.exit_mini();
        assert!(!exit_again.mode_changed);
        assert_eq!(exit_again.restore_window, None);
    }

    #[test]
    fn immersive_mode_restores_view_and_drawer() {
        let mut state = ModeState::new();
        let enter = state.enter_immersive(View::Library, Some(DrawerTab::Lyrics));
        assert!(enter.mode_changed);
        assert_eq!(enter.mode, UiMode::ImmersiveLyrics);
        assert_eq!(enter.restore_window, None);
        assert_eq!(enter.restore_view, None);
        assert_eq!(
            state.immersive_return(),
            Some(&ImmersiveReturn {
                view: View::Library,
                drawer: Some(DrawerTab::Lyrics),
            })
        );

        // Entering immersive twice is a no-op and keeps the original return state.
        let again = state.enter_immersive(View::Settings, None);
        assert!(!again.mode_changed);
        assert_eq!(
            state.immersive_return().map(|r| r.view.clone()),
            Some(View::Library)
        );

        let exit = state.exit_immersive();
        assert!(exit.mode_changed);
        assert_eq!(exit.mode, UiMode::Normal);
        assert_eq!(
            exit.restore_view,
            Some(ImmersiveReturn {
                view: View::Library,
                drawer: Some(DrawerTab::Lyrics),
            })
        );
        assert_eq!(state.mode(), UiMode::Normal);
        assert_eq!(state.immersive_return(), None);
    }

    #[test]
    fn entering_immersive_from_mini_restores_full_window() {
        let mut state = ModeState::new();
        let full = saved_window(1280.0, 820.0, false);
        state.enter_mini(full);

        let enter = state.enter_immersive(View::Home, Some(DrawerTab::Lyrics));
        assert!(enter.mode_changed);
        assert_eq!(enter.mode, UiMode::ImmersiveLyrics);
        assert_eq!(enter.restore_window, Some(full));
        assert_eq!(enter.saved_for_mini, None);
        assert_eq!(state.mode(), UiMode::ImmersiveLyrics);
        assert_eq!(state.saved_full_window(), None);

        let exit = state.exit_immersive();
        assert_eq!(exit.restore_window, None);
        assert_eq!(
            exit.restore_view,
            Some(ImmersiveReturn {
                view: View::Home,
                drawer: Some(DrawerTab::Lyrics),
            })
        );
    }

    #[test]
    fn entering_mini_from_immersive_switches_modes() {
        let mut state = ModeState::new();
        state.enter_immersive(View::Favorites, None);
        let full = saved_window(1400.0, 900.0, true);

        let enter = state.enter_mini(full);
        assert!(enter.mode_changed);
        assert_eq!(enter.mode, UiMode::Mini);
        assert_eq!(enter.saved_for_mini, Some(full));
        assert_eq!(state.mode(), UiMode::Mini);
        assert_eq!(state.immersive_return(), None);

        let exit = state.exit_mini();
        assert_eq!(exit.restore_window, Some(full));
        assert_eq!(exit.restore_view, None);
    }

    #[test]
    fn mode_specific_minimum_window_sizes() {
        let full_min = (FULL_MIN_WIDTH, FULL_MIN_HEIGHT);
        assert_eq!(mode_min_size(UiMode::Normal, full_min), (1100.0, 700.0));
        assert_eq!(mode_min_size(UiMode::ImmersiveLyrics, full_min), (1100.0, 700.0));
        assert_eq!(mode_min_size(UiMode::Mini, full_min), (420.0, 200.0));

        assert_eq!(clamp_window_size_to_mode(UiMode::Mini, 480.0, 220.0, full_min), (480.0, 220.0));
        assert_eq!(clamp_window_size_to_mode(UiMode::Mini, 300.0, 120.0, full_min), (420.0, 200.0));
        assert_eq!(clamp_window_size_to_mode(UiMode::Normal, 480.0, 220.0, full_min), (1100.0, 700.0));
        assert_eq!(
            clamp_window_size_to_mode(UiMode::ImmersiveLyrics, 900.0, 680.0, full_min),
            (1100.0, 700.0)
        );
        assert!(window_needs_mode_clamp(UiMode::Normal, 1099.0, 700.0, full_min));
        assert!(!window_needs_mode_clamp(UiMode::Normal, 1100.0, 700.0, full_min));
        assert!(!window_needs_mode_clamp(UiMode::Mini, 480.0, 220.0, full_min));
        assert!(window_needs_mode_clamp(UiMode::Mini, 419.0, 220.0, full_min));
    }

    #[test]
    fn lyric_seek_target_applies_offset_and_clamps() {
        assert_eq!(lyric_seek_target(5_000, 0), 5_000);
        assert_eq!(lyric_seek_target(5_000, 500), 5_500);
        assert_eq!(lyric_seek_target(5_000, -1_000), 4_000);
        assert_eq!(lyric_seek_target(200, -500), 0);
        assert_eq!(lyric_seek_target(0, -10_000), 0);
    }

    #[test]
    fn lyric_seek_target_matches_offset_lookup() {
        let lyrics = tuneunseal_core::lyrics::Lyrics::parse("[00:01.00]A\n[00:03.00]B\n[00:05.00]C");
        for offset in [-1_000i64, -500, 0, 500, 1_000] {
            for (index, timestamp) in [1_000u64, 3_000, 5_000].into_iter().enumerate() {
                let target = lyric_seek_target(timestamp, offset);
                assert_eq!(
                    lyrics.active_line_at_with_offset(target, offset),
                    Some(index),
                    "offset={offset} timestamp={timestamp}"
                );
            }
        }
    }

    #[test]
    fn immersive_lyric_helpers_emphasize_active_and_adjacent_lines() {
        assert_eq!(lyric_line_emphasis(3, Some(3)), LyricLineEmphasis::Active);
        assert_eq!(lyric_line_emphasis(2, Some(3)), LyricLineEmphasis::Adjacent);
        assert_eq!(lyric_line_emphasis(4, Some(3)), LyricLineEmphasis::Adjacent);
        assert_eq!(lyric_line_emphasis(0, Some(3)), LyricLineEmphasis::Distant);
        assert_eq!(lyric_line_emphasis(3, None), LyricLineEmphasis::Distant);
        assert!(lyric_line_font_size(LyricLineEmphasis::Active) > lyric_line_font_size(LyricLineEmphasis::Adjacent));
        assert!(lyric_line_font_size(LyricLineEmphasis::Adjacent) > lyric_line_font_size(LyricLineEmphasis::Distant));

        assert_eq!(lyric_center_scroll_offset(300.0, 420.0), -120.0);
        assert_eq!(lyric_center_scroll_offset(300.0, 180.0), 120.0);
        assert_eq!(lyric_center_scroll_offset(f32::NAN, 180.0), 0.0);
        assert_eq!(clamp_scroll_offset_y(-500.0, 400.0), -400.0);
        assert_eq!(clamp_scroll_offset_y(30.0, 400.0), 0.0);
        assert_eq!(clamp_scroll_offset_y(-120.0, 400.0), -120.0);
        assert_eq!(clamp_scroll_offset_y(-120.0, f32::NAN), 0.0);
    }
}
