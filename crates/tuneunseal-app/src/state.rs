//! Pure UI state types, shortcut resolution and formatting helpers.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::SyncSender;
use tuneunseal_core::online::{HiddenReason, OnlineTrack};
use tuneunseal_core::plugins::{
    FileGrant, GrantMode, PermissionRequest, PluginGrants, PluginManifest, UiConfigSchema,
};
use tuneunseal_core::UpdateManifest;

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
    OnlineSearch,
    Plugins,
    PluginPage(String),
    Equalizer,
    Settings,
}

/// Pending overwrite confirmation after installing a package whose plugin ID
/// is already installed.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingPluginOverwrite {
    pub package_path: PathBuf,
    pub plugin_id: String,
    pub grants: Option<PluginGrants>,
    pub grants_customized: bool,
}

/// Install wizard shown after previewing a `.tupkg` package.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginInstallWizard {
    pub package_path: PathBuf,
    pub manifest: PluginManifest,
    pub grants: PluginGrants,
    /// Whether the user changed any permission while in the wizard. When an
    /// existing plugin is overwritten, untouched grants keep the old values.
    pub grants_customized: bool,
}

/// Whether a file grant controls read or write access.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginFileGrantKind {
    Read,
    Write,
}

/// Where a directory picked via the native dialog should be added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginDirTarget {
    Wizard(PluginFileGrantKind),
    Installed {
        plugin_id: String,
        kind: PluginFileGrantKind,
    },
}

/// Editable non-text values for a plugin's host-rendered config form. Text
/// inputs live in `TuneUnsealApp::plugin_config_inputs` keyed by
/// `(plugin_id, field)`.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginConfigDraft {
    pub plugin_id: String,
    pub values: BTreeMap<String, serde_json::Value>,
}

/// Last result of a host-rendered plugin page action.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginActionResult {
    pub plugin_id: String,
    pub action_label: String,
    pub ok: bool,
    pub output: String,
}

/// A live permission prompt raised by a running plugin call.
pub struct PendingPluginPermission {
    pub request: PermissionRequest,
    pub reply: SyncSender<bool>,
}

/// Helpers shared by the plugin management views.
pub fn grant_mode_label(mode: GrantMode) -> &'static str {
    match mode {
        GrantMode::Allow => "允许",
        GrantMode::Ask => "询问",
        GrantMode::Deny => "拒绝",
    }
}

pub fn file_grant_for<'a>(
    grants: &'a PluginGrants,
    kind: PluginFileGrantKind,
) -> &'a FileGrant {
    match kind {
        PluginFileGrantKind::Read => &grants.file_read,
        PluginFileGrantKind::Write => &grants.file_write,
    }
}

pub fn file_grant_mut(
    grants: &mut PluginGrants,
    kind: PluginFileGrantKind,
) -> &mut FileGrant {
    match kind {
        PluginFileGrantKind::Read => &mut grants.file_read,
        PluginFileGrantKind::Write => &mut grants.file_write,
    }
}

pub fn file_field_name(kind: PluginFileGrantKind) -> &'static str {
    match kind {
        PluginFileGrantKind::Read => "file_read",
        PluginFileGrantKind::Write => "file_write",
    }
}

pub fn file_grant_declared(manifest: &PluginManifest, kind: PluginFileGrantKind) -> bool {
    match kind {
        PluginFileGrantKind::Read => manifest.permissions.file_read,
        PluginFileGrantKind::Write => manifest.permissions.file_write,
    }
}

/// Initialize a draft from schema defaults plus saved values.
pub fn initial_plugin_config_values(
    schema: &UiConfigSchema,
    saved: &BTreeMap<String, serde_json::Value>,
) -> BTreeMap<String, serde_json::Value> {
    let mut values = BTreeMap::new();
    for (key, field) in &schema.properties {
        if matches!(
            field.kind,
            tuneunseal_core::plugins::ConfigFieldKind::Boolean
                | tuneunseal_core::plugins::ConfigFieldKind::Enum
        ) {
            if let Some(value) = saved.get(key).or(field.default.as_ref()) {
                values.insert(key.clone(), value.clone());
            }
        }
    }
    values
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
    LegalNotice,
    LegalDoc { doc: crate::legal::LegalDoc },
    UpdateInstallConfirm,
    ClearAllDataConfirm,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UpdateUiState {
    Idle,
    Checking,
    UpToDate(String),
    Available { version: String, notes: String, manifest: UpdateManifest },
    Downloading { version: String },
    /// Package downloaded and verified against the signed manifest; awaiting
    /// the pre-install confirmation dialog (and signature verification).
    Downloaded { version: String, path: PathBuf, manifest: UpdateManifest },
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
    if text_input_focused {
        // While a text field is focused only Escape is global; all other
        // shortcuts belong to text editing (including Ctrl+O / Ctrl+F / Ctrl+L).
        return (key == "escape").then_some(Shortcut::Escape);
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
    if ctrl || shift {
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

/// Whether a non-modified key activates a focused interactive control.
pub fn is_activation_key(key: &str) -> bool {
    matches!(key.to_ascii_lowercase().as_str(), "enter" | "space")
}

/// Where `Ctrl+F` moves keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusSearchTarget {
    OnlineQuery,
    GlobalSearch,
}

/// `Ctrl+F` is page-scoped on the online search page and global elsewhere.
pub fn focus_search_target(on_online_search_page: bool) -> FocusSearchTarget {
    if on_online_search_page {
        FocusSearchTarget::OnlineQuery
    } else {
        FocusSearchTarget::GlobalSearch
    }
}

/// Result of the online-search-specific key branch before global shortcut
/// resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineKeyAction {
    TabFocus { backwards: bool },
    StartSearch,
    Suppress,
    FallThrough,
}

/// Inputs for deciding how a key press is handled on the online search page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnlineKeyInput {
    pub on_online_page: bool,
    pub modal_open: bool,
    pub key: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub text_focused: bool,
    pub query_focused: bool,
    pub filter_focused: bool,
    pub query_composing: bool,
    pub online_control_focused: bool,
}

/// Pure key-dispatch decision for the online search page: Tab focus cycling,
/// Enter-to-search (IME composition confirms only), filter Enter no-op, and
/// Enter/Space activation claim on focused online controls.
pub fn online_key_action(input: &OnlineKeyInput) -> OnlineKeyAction {
    if !input.on_online_page || input.modal_open {
        return OnlineKeyAction::FallThrough;
    }
    let key = input.key.to_ascii_lowercase();
    if key == "tab" && !input.ctrl && !input.alt {
        return OnlineKeyAction::TabFocus {
            backwards: input.shift,
        };
    }
    if input.text_focused {
        if key == "enter" && !input.ctrl && !input.alt {
            if input.query_focused {
                return if input.query_composing {
                    OnlineKeyAction::Suppress
                } else {
                    OnlineKeyAction::StartSearch
                };
            }
            if input.filter_focused {
                return OnlineKeyAction::Suppress;
            }
        }
        return OnlineKeyAction::FallThrough;
    }
    if is_activation_key(&key)
        && !input.ctrl
        && !input.alt
        && !input.shift
        && input.online_control_focused
    {
        return OnlineKeyAction::Suppress;
    }
    OnlineKeyAction::FallThrough
}

/// Format an epoch timestamp (milliseconds) as `YYYY-MM-DD HH:MM:SS UTC`.
pub fn format_audit_ts(ms: u64) -> String {
    let total_secs = ms / 1000;
    let secs = total_secs % 60;
    let mins = (total_secs / 60) % 60;
    let hours = (total_secs / 3600) % 24;
    let days = (total_secs / 86400) as i64;
    let z = days + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {hours:02}:{mins:02}:{secs:02} UTC")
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

/// Build a queue item for an online search track whose audio was cached at `path`.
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

// ------------------------------------------------------------------ volume / mute helpers

/// Volume restored when unmuting from a zero-volume state.
pub const DEFAULT_UNMUTE_VOLUME: f32 = 0.5;
/// Volumes at or below this threshold are treated as inaudible.
pub const SILENT_VOLUME_THRESHOLD: f32 = 0.001;

/// Whether the player is currently inaudible, either explicitly muted or at
/// zero volume. The mute button's icon and label follow this state so they
/// always match what the next click will do.
pub fn volume_effectively_muted(muted: bool, volume: f32) -> bool {
    muted || volume <= SILENT_VOLUME_THRESHOLD
}

/// Pure transition for the mute button. When the player is effectively muted
/// (including zero volume with `muted == false`), the click unmutes; if the
/// volume is also silent, a usable default volume is restored so the click
/// actually produces sound. Otherwise the click mutes.
pub fn mute_toggle_state(muted: bool, volume: f32) -> (bool, f32) {
    if volume_effectively_muted(muted, volume) {
        let restored = if volume <= SILENT_VOLUME_THRESHOLD {
            DEFAULT_UNMUTE_VOLUME
        } else {
            volume
        };
        (false, restored)
    } else {
        (true, volume)
    }
}

pub fn mute_icon_name(muted: bool, volume: f32) -> &'static str {
    if volume_effectively_muted(muted, volume) {
        "volume-x"
    } else {
        "volume"
    }
}

pub fn mute_action_label(muted: bool, volume: f32) -> &'static str {
    if volume_effectively_muted(muted, volume) {
        "取消静音"
    } else {
        "静音"
    }
}

// ------------------------------------------------------------------ immersive playback modes

/// Compact mini-player window size in logical pixels.
pub const MINI_WINDOW_WIDTH: f32 = 480.0;
pub const MINI_WINDOW_HEIGHT: f32 = 220.0;
/// Minimum size enforced while the compact mini-player layout is active.
pub const MINI_MIN_WIDTH: f32 = 420.0;
pub const MINI_MIN_HEIGHT: f32 = 200.0;
/// Minimum vertical space the mini-player content needs in its regular
/// spacing: top/bottom padding 24 + 64 cover + 20 progress + 42 controls +
/// 16 gaps.
pub const MINI_REGULAR_CONTENT_HEIGHT: f32 = 166.0;
/// Title bar height of the compact mini/immersive chrome.
pub const MINI_TITLE_BAR_HEIGHT: f32 = 38.0;
/// Height reserved for the status bar when it is rendered inside the mini
/// player.
pub const MINI_STATUS_BAR_HEIGHT: f32 = 38.0;
/// Minimum vertical space the mini-player content needs with compact spacing:
/// top/bottom padding 8 + 48 cover + 20 progress + 42 controls + 4 gaps.
#[cfg(test)]
pub const MINI_COMPACT_CONTENT_HEIGHT: f32 = 122.0;

/// Whether the mini player must switch to compact spacing to keep the controls
/// fully visible above the status bar at the current window height.
pub fn mini_uses_compact_layout(window_height: f32, status_visible: bool) -> bool {
    let reserved = MINI_TITLE_BAR_HEIGHT
        + if status_visible {
            MINI_STATUS_BAR_HEIGHT
        } else {
            0.0
        };
    window_height - reserved < MINI_REGULAR_CONTENT_HEIGHT
}
/// Minimum size for the full layout (normal and immersive lyrics views).
pub const FULL_MIN_WIDTH: f32 = 1100.0;
pub const FULL_MIN_HEIGHT: f32 = 700.0;

// ------------------------------------------------------------------ online search UI helpers

/// Main-content width at or above which the online search page uses the
/// standard layout; narrower widths switch to the compact result table.
pub const ONLINE_COMPACT_BREAKPOINT: f32 = 720.0;
/// Content width below which summary/filter labels may wrap.
pub const ONLINE_FILTER_WRAP_BREAKPOINT: f32 = 560.0;

/// Logical content width available to the online search page.
pub fn online_content_width(
    window_width: f32,
    sidebar_collapsed: bool,
    drawer_open: bool,
) -> f32 {
    let sidebar = if sidebar_collapsed {
        crate::theme::SIDEBAR_COLLAPSED_WIDTH
    } else {
        crate::theme::SIDEBAR_WIDTH
    };
    let drawer = if drawer_open {
        crate::theme::DRAWER_WIDTH
    } else {
        0.0
    };
    (window_width - sidebar - drawer - crate::theme::PAGE_PADDING_X * 2.0).max(0.0)
}

/// Whether the online search page should use its compact layout.
pub fn online_uses_compact_layout(
    window_width: f32,
    sidebar_collapsed: bool,
    drawer_open: bool,
) -> bool {
    online_content_width(window_width, sidebar_collapsed, drawer_open) < ONLINE_COMPACT_BREAKPOINT
}

/// Header select-all checkbox state across the visible playable rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectAllState {
    None,
    Partial,
    All,
}

pub fn online_select_all_state(
    selected: &BTreeSet<String>,
    visible_playable_keys: &[String],
) -> SelectAllState {
    if visible_playable_keys.is_empty() {
        return SelectAllState::None;
    }
    let selected_count = visible_playable_keys
        .iter()
        .filter(|key| selected.contains(*key))
        .count();
    if selected_count == 0 {
        SelectAllState::None
    } else if selected_count == visible_playable_keys.len() {
        SelectAllState::All
    } else {
        SelectAllState::Partial
    }
}

/// Whether the result toolbar should be rendered. Clearing the keyword input
/// does not hide the toolbar or clear results; only the submitted search and
/// its in-flight/results/errors state determine it.
pub fn online_has_searched(
    submitted_query: &str,
    result_count: usize,
    error_count: usize,
    searching: bool,
) -> bool {
    searching
        || !submitted_query.trim().is_empty()
        || result_count > 0
        || error_count > 0
}

/// All selected sources failed when no playable row exists and every source
/// reported an error.
pub fn online_all_sources_failed(
    playable_total: usize,
    error_count: usize,
    selected_source_count: usize,
) -> bool {
    playable_total == 0 && error_count > 0 && error_count >= selected_source_count.max(1)
}

/// Playable row count for the current search generation. While searching the
/// visible rows come from the live preview; after completion they come from
/// final results. Error expansion must follow the rows actually shown.
pub fn online_playable_total(
    searching: bool,
    preview: &[OnlineTrack],
    results: &[OnlineTrack],
) -> usize {
    let tracks = if searching { preview } else { results };
    tracks.iter().filter(|track| track.playable).count()
}

/// Default expansion of per-source error details after a search completes:
/// collapsed when playable results exist, expanded when none are playable.
pub fn online_errors_default_expanded(playable_total: usize, error_count: usize) -> bool {
    error_count > 0 && playable_total == 0
}

/// Effective error-detail expansion combining the manual toggle with the
/// per-search default. `manual` resets to `None` on each new search.
pub fn online_errors_effective_expanded(
    manual: Option<bool>,
    playable_total: usize,
    error_count: usize,
) -> bool {
    if error_count == 0 {
        return false;
    }
    manual.unwrap_or_else(|| online_errors_default_expanded(playable_total, error_count))
}

/// Whether the completed/searching summary line should be rendered.
pub fn online_summary_visible(
    searching: bool,
    all_sources_failed: bool,
    playable_total: usize,
    hidden_total: usize,
    show_hidden: bool,
    error_count: usize,
) -> bool {
    if searching {
        return true;
    }
    if all_sources_failed {
        return false;
    }
    if playable_total > 0 {
        return true;
    }
    if hidden_total > 0 {
        return show_hidden;
    }
    error_count > 0
}

/// Plugin availability baseline for the online search page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlinePluginAvailability {
    Ready,
    NotInstalled,
    DisabledOrInvalid,
}

pub fn online_plugin_availability(
    valid_enabled_online: usize,
    installed_online: usize,
    invalid_online: usize,
) -> OnlinePluginAvailability {
    if valid_enabled_online > 0 {
        OnlinePluginAvailability::Ready
    } else if installed_online == 0 && invalid_online == 0 {
        OnlinePluginAvailability::NotInstalled
    } else {
        OnlinePluginAvailability::DisabledOrInvalid
    }
}

/// Best-effort classification of an invalid plugin directory: only raw
/// manifests that still declare the `online-search` capability count as
/// potential online-search plugins. Unrelated broken plugins are ignored.
pub fn manifest_text_may_be_online_search(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|value| value.get("capabilities")?.as_array().cloned())
        .is_some_and(|capabilities| {
            capabilities
                .iter()
                .any(|capability| capability.as_str() == Some("online-search"))
        })
}

/// Format the download-directory hint with only the final directory name.
pub fn online_download_dir_hint(path: &Path) -> String {
    let display = path.to_string_lossy();
    let trimmed = display.trim_end_matches(['\\', '/']);
    let leaf = trimmed
        .rsplit(['\\', '/'])
        .next()
        .filter(|part| !part.is_empty())
        .unwrap_or(trimmed);
    if leaf.is_empty() {
        return "下载到：…".to_string();
    }
    let sep = if display.contains('\\') {
        '\\'
    } else if display.contains('/') {
        '/'
    } else {
        '\\'
    };
    format!("下载到：…{sep}{leaf}")
}

/// Unified empty/loading/result state chosen for the result panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineResultState {
    Searching,
    AllFailed,
    FilterNoHit,
    AllHidden,
    NoResult,
}

pub fn online_result_state(
    searching: bool,
    all_failed: bool,
    filter_active: bool,
    visible_rows: usize,
    playable_total: usize,
    hidden_total: usize,
    show_hidden: bool,
) -> OnlineResultState {
    if searching {
        OnlineResultState::Searching
    } else if all_failed {
        OnlineResultState::AllFailed
    } else if filter_active && visible_rows == 0 {
        OnlineResultState::FilterNoHit
    } else if playable_total == 0 && hidden_total > 0 && !show_hidden {
        OnlineResultState::AllHidden
    } else {
        OnlineResultState::NoResult
    }
}

/// Visual tone for inline row status badges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineBadgeTone {
    Neutral,
    Progress,
    Success,
    Failure,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnlineRowBadge {
    pub text: String,
    pub tone: OnlineBadgeTone,
}

/// Up to two inline status badges in priority order.
pub fn online_row_badges(
    downloading_audio: bool,
    download_state: Option<&OnlineDownloadState>,
    pending_link: bool,
    hidden_reason: Option<HiddenReason>,
) -> Vec<OnlineRowBadge> {
    let mut badges = Vec::new();
    let mut push = |text: &str, tone: OnlineBadgeTone| {
        if badges.len() < 2 {
            badges.push(OnlineRowBadge {
                text: text.to_string(),
                tone,
            });
        }
    };
    if downloading_audio {
        push("获取音频中…", OnlineBadgeTone::Progress);
    }
    if matches!(download_state, Some(OnlineDownloadState::Downloading)) {
        push("下载中…", OnlineBadgeTone::Progress);
    }
    if pending_link {
        push("获取直链中…", OnlineBadgeTone::Neutral);
    }
    if matches!(download_state, Some(OnlineDownloadState::Failed(_))) {
        push("下载失败", OnlineBadgeTone::Failure);
    }
    if matches!(download_state, Some(OnlineDownloadState::Downloaded(_))) {
        push("已下载", OnlineBadgeTone::Success);
    }
    if !pending_link {
        if let Some(reason) = hidden_reason {
            push(reason.label(), OnlineBadgeTone::Neutral);
        }
    }
    badges
}

pub fn online_duration_text(duration_ms: u64) -> String {
    if duration_ms == 0 {
        "—".to_string()
    } else {
        format_ms(duration_ms)
    }
}

pub fn online_quality_text(format: &str, size_bytes: u64) -> String {
    let format = format.trim();
    let size = tuneunseal_core::online::format_size_text(size_bytes);
    let format_text = if format.is_empty() {
        "—".to_string()
    } else {
        format.to_ascii_uppercase()
    };
    let size_text = if size.is_empty() { "—".to_string() } else { size };
    if format.is_empty() && size_text == "—" {
        "—".to_string()
    } else {
        format!("{format_text} · {size_text}")
    }
}

pub fn online_artist_text(artist: &str) -> String {
    let trimmed = artist.trim();
    if trimmed.is_empty() {
        "未知歌手".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn online_album_text(album: &str) -> String {
    let trimmed = album.trim();
    if trimmed.is_empty() {
        "未知专辑".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn online_track_subtitle(track: &OnlineTrack, compact: bool) -> String {
    let artist = online_artist_text(&track.artist);
    let album = online_album_text(&track.album);
    if compact {
        let format = track.format.trim();
        let format_text = if format.is_empty() {
            "—".to_string()
        } else {
            format.to_ascii_uppercase()
        };
        let size = tuneunseal_core::online::format_size_text(track.size_bytes);
        let size_text = if size.is_empty() { "—".to_string() } else { size };
        format!("{artist} · {album} · {format_text} · {size_text}")
    } else {
        format!("{artist} · {album}")
    }
}

/// Focus handle keys for online search controls (cached by `TuneUnsealApp`).
pub const ONLINE_FOCUS_QUERY: &str = "query";
pub const ONLINE_FOCUS_SEARCH: &str = "search";
pub const ONLINE_FOCUS_SETTINGS: &str = "settings";
pub const ONLINE_FOCUS_LIMIT_DEC: &str = "limit-dec";
pub const ONLINE_FOCUS_LIMIT_INC: &str = "limit-inc";
pub const ONLINE_FOCUS_FILTER: &str = "filter";
pub const ONLINE_FOCUS_FILTER_CLEAR: &str = "filter-clear";
pub const ONLINE_FOCUS_SHOW_HIDDEN: &str = "show-hidden";
pub const ONLINE_FOCUS_DOWNLOAD_SELECTED: &str = "download-selected";
pub const ONLINE_FOCUS_SELECT_ALL: &str = "select-all";
pub const ONLINE_FOCUS_ERRORS_TOGGLE: &str = "errors-toggle";
pub const ONLINE_FOCUS_GOTO_PLUGINS: &str = "goto-plugins";
pub const ONLINE_FOCUS_STATE_CLEAR_FILTER: &str = "state-clear-filter";
pub const ONLINE_FOCUS_STATE_SHOW_HIDDEN: &str = "state-show-hidden";

pub fn online_focus_source_key(source_id: &str) -> String {
    format!("source:{source_id}")
}

pub fn online_focus_row_check_key(track_key: &str) -> String {
    format!("row-check:{track_key}")
}

pub fn online_focus_row_play_key(track_key: &str) -> String {
    format!("row-play:{track_key}")
}

pub fn online_focus_row_download_key(track_key: &str) -> String {
    format!("row-download:{track_key}")
}

/// Whether a cached online focus-handle key is still referenced by the current
/// plugin sources or result/preview tracks. Static control keys are retained;
/// dynamic `source:{id}` and `row-*:{source_id}:{id}` keys are pruned once the
/// source or track disappears.
pub fn online_focus_handle_retained(
    key: &str,
    source_ids: &[String],
    track_keys: &[String],
) -> bool {
    if let Some(source_id) = key.strip_prefix("source:") {
        return source_ids.iter().any(|id| id == source_id);
    }
    for prefix in ["row-check:", "row-play:", "row-download:"] {
        if let Some(track_key) = key.strip_prefix(prefix) {
            return track_keys.iter().any(|key| key == track_key);
        }
    }
    true
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnlineFocusRow {
    pub track_key: String,
    pub has_download: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnlineFocusOrderInput {
    pub plugin_ready: bool,
    pub has_toolbar: bool,
    pub settings_expanded: bool,
    pub source_ids: Vec<String>,
    pub has_selection_row: bool,
    pub show_error_toggle: bool,
    pub table_visible: bool,
    pub rows: Vec<OnlineFocusRow>,
    pub state_action: Option<String>,
}

/// Ordered Tab focus keys for the online search page. Disabled controls stay
/// in the order for discoverability; views ignore activation on them.
pub fn online_focus_order(input: &OnlineFocusOrderInput) -> Vec<String> {
    let mut order = Vec::new();
    if !input.plugin_ready {
        order.push(ONLINE_FOCUS_GOTO_PLUGINS.to_string());
        return order;
    }
    order.push(ONLINE_FOCUS_QUERY.to_string());
    order.push(ONLINE_FOCUS_SEARCH.to_string());
    order.push(ONLINE_FOCUS_SETTINGS.to_string());
    if input.settings_expanded {
        for id in &input.source_ids {
            order.push(online_focus_source_key(id));
        }
        order.push(ONLINE_FOCUS_LIMIT_DEC.to_string());
        order.push(ONLINE_FOCUS_LIMIT_INC.to_string());
    }
    if input.has_toolbar {
        order.push(ONLINE_FOCUS_FILTER.to_string());
        order.push(ONLINE_FOCUS_FILTER_CLEAR.to_string());
        order.push(ONLINE_FOCUS_SHOW_HIDDEN.to_string());
        if input.has_selection_row {
            order.push(ONLINE_FOCUS_DOWNLOAD_SELECTED.to_string());
        }
        if input.show_error_toggle {
            order.push(ONLINE_FOCUS_ERRORS_TOGGLE.to_string());
        }
        if input.table_visible {
            order.push(ONLINE_FOCUS_SELECT_ALL.to_string());
            for row in &input.rows {
                order.push(online_focus_row_check_key(&row.track_key));
                order.push(online_focus_row_play_key(&row.track_key));
                if row.has_download {
                    order.push(online_focus_row_download_key(&row.track_key));
                }
            }
        }
        if let Some(action) = &input.state_action {
            order.push(action.clone());
        }
    }
    order
}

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

/// Decision for the immersive lyrics auto-centering state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImmersiveCenterDecision {
    /// New value for the pending flag.
    pub pending: bool,
    /// Whether the active line should be centered in this render.
    pub center_now: bool,
    /// Whether another frame must be requested (because the active styling
    /// changed and its new item bounds are only available after layout).
    pub request_frame: bool,
}

/// Decide what the immersive lyrics page should do when the active line is
/// `active`, the previously rendered line was `prev_active`, and a center pass
/// is `pending`. The first render after an active-line change requests another
/// frame so the newly styled (larger) active line can be measured; the next
/// render centers it. This works while paused as well, because requesting a
/// frame does not depend on playback ticks or pointer movement.
pub fn decide_immersive_center(
    prev_active: Option<usize>,
    active: Option<usize>,
    pending: bool,
) -> ImmersiveCenterDecision {
    if active != prev_active {
        let has_active = active.is_some();
        ImmersiveCenterDecision {
            pending: has_active,
            center_now: false,
            request_frame: has_active,
        }
    } else if pending {
        ImmersiveCenterDecision {
            pending: false,
            center_now: true,
            request_frame: false,
        }
    } else {
        ImmersiveCenterDecision {
            pending: false,
            center_now: false,
            request_frame: false,
        }
    }
}

/// Clamp a scroll offset into the valid `[-max_scroll, 0]` range.
pub fn clamp_scroll_offset_y(offset_y: f32, max_scroll: f32) -> f32 {
    let max_scroll = if max_scroll.is_finite() { max_scroll.max(0.0) } else { 0.0 };
    let offset_y = if offset_y.is_finite() { offset_y } else { 0.0 };
    offset_y.clamp(-max_scroll, 0.0)
}

/// Integrated bottom player bar geometry (logical pixels).
///
/// The bar spans the full window width beneath the sidebar and content column,
/// so its metrics depend only on the window width and its horizontal padding.
pub const PLAYER_BAR_HEIGHT: f32 = 80.0;
pub const PLAYER_BAR_PADDING_X: f32 = 24.0;
pub const PLAYER_COLUMN_GAP: f32 = 16.0;

/// Resolved layout for the bottom player bar at a given window width.
///
/// The left track column and right utility column always share the same width
/// (`side_width`), so the transport controls and progress rail stay centred on
/// the window. `side_width` is never narrower than what the utility cluster
/// needs, and `center_width` is capped on very wide windows so the progress
/// rail stays proportionate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerBarMetrics {
    pub compact: bool,
    pub side_width: f32,
    pub center_width: f32,
    /// Padding around 18px utility icon glyphs (normal = 30px hit area,
    /// compact = 26px hit area).
    pub icon_pad: f32,
    /// Padding around the 20px prev/next glyphs.
    pub transport_icon_pad: f32,
    pub controls_gap: f32,
    pub play_button_size: f32,
    pub volume_width: f32,
    pub speed_width: f32,
    pub time_width: f32,
}

pub fn player_bar_metrics(window_width: f32) -> PlayerBarMetrics {
    let width = if window_width.is_finite() && window_width > 0.0 {
        window_width
    } else {
        FULL_MIN_WIDTH
    };
    let bar_inner = (width - PLAYER_BAR_PADDING_X * 2.0).max(0.0);
    // Below this inner width the compact utility cluster is needed; the
    // threshold also guarantees the normal cluster + minimum transport row fit.
    let compact = bar_inner < 940.0;
    // (right_width, center_min, center_max, icon_pad, transport_icon_pad,
    //  controls_gap, play_button_size, volume_width, speed_width, time_width)
    let (
        right_width,
        center_min,
        center_max,
        icon_pad,
        transport_icon_pad,
        controls_gap,
        play_button_size,
        volume_width,
        speed_width,
        time_width,
    ): (f32, f32, f32, f32, f32, f32, f32, f32, f32, f32) = if compact {
        (287.0, 200.0, 420.0, 4.0, 6.0, 10.0, 42.0, 48.0, 38.0, 32.0)
    } else {
        (331.0, 240.0, 420.0, 6.0, 7.0, 12.0, 44.0, 60.0, 42.0, 36.0)
    };
    let available = (bar_inner - PLAYER_COLUMN_GAP * 2.0).max(0.0);
    let side_hi = ((available - center_min) / 2.0).max(0.0);
    let desired_side = right_width.max((available - center_max) / 2.0);
    let side_width = if side_hi >= right_width {
        desired_side.min(side_hi)
    } else {
        // Window below the full-layout minimum: keep the utility cluster intact.
        right_width
    };
    let center_width = (available - side_width * 2.0).max(0.0);
    PlayerBarMetrics {
        compact,
        side_width,
        center_width,
        icon_pad,
        transport_icon_pad,
        controls_gap,
        play_button_size,
        volume_width,
        speed_width,
        time_width,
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
        assert_eq!(resolve_shortcut("O", true, false, false, false), Some(Shortcut::OpenFolder));
        assert_eq!(resolve_shortcut("f", true, false, false, false), Some(Shortcut::FocusSearch));
        assert_eq!(resolve_shortcut("l", true, false, false, false), Some(Shortcut::ToggleLyrics));
        // Text inputs keep Ctrl+O / Ctrl+F / Ctrl+L for editing/navigation.
        assert_eq!(resolve_shortcut("o", true, false, false, true), None);
        assert_eq!(resolve_shortcut("f", true, false, false, true), None);
        assert_eq!(resolve_shortcut("l", true, false, false, true), None);
        assert_eq!(resolve_shortcut("escape", false, false, false, true), Some(Shortcut::Escape));
        assert_eq!(resolve_shortcut("escape", false, false, false, false), Some(Shortcut::Escape));
        assert_eq!(resolve_shortcut("space", true, false, false, false), None);
        assert_eq!(resolve_shortcut("a", false, false, false, false), None);
        assert_eq!(resolve_shortcut("f", false, true, false, false), None);
        assert!(is_activation_key("enter"));
        assert!(is_activation_key("Space"));
        assert!(!is_activation_key("a"));
    }

    fn online_key_input(key: &str) -> OnlineKeyInput {
        OnlineKeyInput {
            on_online_page: true,
            modal_open: false,
            key: key.to_string(),
            ctrl: false,
            alt: false,
            shift: false,
            text_focused: false,
            query_focused: false,
            filter_focused: false,
            query_composing: false,
            online_control_focused: false,
        }
    }

    #[test]
    fn online_key_action_covers_tab_enter_ime_and_filter() {
        // Tab cycles the page focus order; Ctrl+Tab falls through.
        assert_eq!(
            online_key_action(&online_key_input("tab")),
            OnlineKeyAction::TabFocus { backwards: false }
        );
        let mut input = online_key_input("tab");
        input.shift = true;
        assert_eq!(
            online_key_action(&input),
            OnlineKeyAction::TabFocus { backwards: true }
        );
        input.ctrl = true;
        assert_eq!(online_key_action(&input), OnlineKeyAction::FallThrough);

        // Query Enter triggers search unless IME is composing.
        let mut input = online_key_input("enter");
        input.text_focused = true;
        input.query_focused = true;
        assert_eq!(online_key_action(&input), OnlineKeyAction::StartSearch);
        input.query_composing = true;
        assert_eq!(online_key_action(&input), OnlineKeyAction::Suppress);
        input.query_composing = false;
        input.ctrl = true;
        assert_eq!(online_key_action(&input), OnlineKeyAction::FallThrough);

        // Filter Enter never searches or moves focus.
        let mut input = online_key_input("enter");
        input.text_focused = true;
        input.filter_focused = true;
        assert_eq!(online_key_action(&input), OnlineKeyAction::Suppress);

        // Enter/Space activation is claimed only on focused online controls.
        let mut input = online_key_input("space");
        input.online_control_focused = true;
        assert_eq!(online_key_action(&input), OnlineKeyAction::Suppress);
        let mut input = online_key_input("enter");
        input.online_control_focused = true;
        assert_eq!(online_key_action(&input), OnlineKeyAction::Suppress);
        input.shift = true;
        assert_eq!(online_key_action(&input), OnlineKeyAction::FallThrough);
        let mut input = online_key_input("space");
        input.online_control_focused = false;
        assert_eq!(online_key_action(&input), OnlineKeyAction::FallThrough);

        // Other pages and open modals skip the online page branch entirely.
        let mut input = online_key_input("tab");
        input.on_online_page = false;
        assert_eq!(online_key_action(&input), OnlineKeyAction::FallThrough);
        let mut input = online_key_input("enter");
        input.text_focused = true;
        input.query_focused = true;
        input.modal_open = true;
        assert_eq!(online_key_action(&input), OnlineKeyAction::FallThrough);

        // Ctrl+F is page-scoped on the online page and global elsewhere.
        assert_eq!(
            focus_search_target(true),
            FocusSearchTarget::OnlineQuery
        );
        assert_eq!(
            focus_search_target(false),
            FocusSearchTarget::GlobalSearch
        );
        // A focused text input blocks Ctrl+F from becoming a global shortcut.
        assert_eq!(resolve_shortcut("f", true, false, false, true), None);
    }

    #[test]
    fn online_searching_errors_follow_preview_playable_rows() {
        let track = OnlineTrack {
            source_id: "demo".into(),
            id: "1".into(),
            title: "晴天".into(),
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
        };
        let preview = vec![track.clone()];
        let results: Vec<OnlineTrack> = Vec::new();
        let searching_total = online_playable_total(true, &preview, &results);
        assert_eq!(searching_total, 1);
        // Playable preview rows keep per-source errors collapsed while searching.
        assert!(!online_errors_effective_expanded(None, searching_total, 1));
        let empty_preview_total = online_playable_total(true, &[], &results);
        assert_eq!(empty_preview_total, 0);
        assert!(online_errors_effective_expanded(None, empty_preview_total, 1));
        // Completed searches use final results, not the discarded preview.
        assert_eq!(online_playable_total(false, &preview, &results), 0);
    }

    #[test]
    fn online_focus_handles_drop_stale_source_and_row_keys() {
        let sources = vec!["demo".to_string()];
        let tracks = vec!["demo:1".to_string()];
        assert!(online_focus_handle_retained(
            ONLINE_FOCUS_SEARCH,
            &sources,
            &tracks
        ));
        assert!(online_focus_handle_retained(
            &online_focus_source_key("demo"),
            &sources,
            &tracks
        ));
        assert!(!online_focus_handle_retained(
            &online_focus_source_key("removed"),
            &sources,
            &tracks
        ));
        for key in [
            online_focus_row_check_key("demo:1"),
            online_focus_row_play_key("demo:1"),
            online_focus_row_download_key("demo:1"),
        ] {
            assert!(online_focus_handle_retained(&key, &sources, &tracks));
        }
        for key in [
            online_focus_row_check_key("old:9"),
            online_focus_row_play_key("old:9"),
            online_focus_row_download_key("old:9"),
        ] {
            assert!(!online_focus_handle_retained(&key, &sources, &tracks));
        }
    }

    #[test]
    fn invalid_plugin_manifest_classification_checks_online_search_capability() {
        assert!(manifest_text_may_be_online_search(
            r#"{"capabilities":["ui","online-search"]}"#
        ));
        assert!(!manifest_text_may_be_online_search(
            r#"{"capabilities":["cli"]}"#
        ));
        assert!(!manifest_text_may_be_online_search("{oops"));
    }

    #[test]
    fn online_layout_width_and_compact_breakpoint() {
        assert!((online_content_width(1920.0, false, false) - 1628.0).abs() < 0.01);
        assert!(!online_uses_compact_layout(1920.0, false, false));
        assert!(!online_uses_compact_layout(1920.0, false, true));
        assert!((online_content_width(1280.0, false, true) - 668.0).abs() < 0.01);
        assert!(online_uses_compact_layout(1280.0, false, true));
        assert!(!online_uses_compact_layout(1280.0, false, false));
        assert!((online_content_width(1100.0, false, true) - 488.0).abs() < 0.01);
        assert!(online_uses_compact_layout(1100.0, false, true));
        assert!(!online_uses_compact_layout(1100.0, false, false));
        assert!(ONLINE_FILTER_WRAP_BREAKPOINT < ONLINE_COMPACT_BREAKPOINT);
    }

    #[test]
    fn online_select_all_state_is_tri_state() {
        let empty: BTreeSet<String> = BTreeSet::new();
        let all = vec!["a".to_string(), "b".to_string()];
        assert_eq!(online_select_all_state(&empty, &[]), SelectAllState::None);
        assert_eq!(online_select_all_state(&empty, &all), SelectAllState::None);

        let mut selected = BTreeSet::from(["a".to_string()]);
        assert_eq!(online_select_all_state(&selected, &all), SelectAllState::Partial);
        selected.insert("b".to_string());
        assert_eq!(online_select_all_state(&selected, &all), SelectAllState::All);
        selected.remove("a");
        assert_eq!(online_select_all_state(&selected, &all), SelectAllState::Partial);
    }

    #[test]
    fn online_toolbar_summary_and_state_priority() {
        assert!(!online_has_searched("", 0, 0, false));
        assert!(online_has_searched("晴天", 0, 0, false));
        assert!(online_has_searched("", 1, 0, false));
        assert!(online_has_searched("", 0, 1, false));
        assert!(online_has_searched("", 0, 0, true));

        assert!(online_all_sources_failed(0, 2, 2));
        assert!(online_all_sources_failed(0, 1, 0));
        assert!(!online_all_sources_failed(0, 1, 2));
        assert!(!online_all_sources_failed(1, 2, 2));

        assert!(!online_errors_default_expanded(3, 1));
        assert!(online_errors_default_expanded(0, 1));
        assert!(!online_errors_effective_expanded(None, 3, 1));
        assert!(online_errors_effective_expanded(Some(true), 3, 1));
        assert!(!online_errors_effective_expanded(Some(false), 0, 1));
        assert!(!online_errors_effective_expanded(Some(true), 0, 0));

        // All failed / pure no result / all hidden collapsed need no summary.
        assert!(!online_summary_visible(false, true, 0, 0, false, 2));
        assert!(!online_summary_visible(false, false, 0, 0, false, 0));
        assert!(!online_summary_visible(false, false, 0, 4, false, 0));
        // All-hidden stays summary-free even when some sources failed.
        assert!(!online_summary_visible(false, false, 0, 4, false, 1));
        // Partial failure with no playable rows still shows the summary.
        assert!(online_summary_visible(false, false, 0, 0, false, 1));
        // All hidden with toggle on shows summary (hidden counts + 0 playable).
        assert!(online_summary_visible(false, false, 0, 4, true, 0));
        assert!(online_summary_visible(false, false, 2, 4, false, 0));
        assert!(online_summary_visible(true, false, 0, 0, false, 0));

        assert_eq!(
            online_result_state(true, false, false, 0, 0, 0, false),
            OnlineResultState::Searching
        );
        assert_eq!(
            online_result_state(false, true, true, 0, 0, 0, false),
            OnlineResultState::AllFailed
        );
        assert_eq!(
            online_result_state(false, false, true, 0, 2, 0, false),
            OnlineResultState::FilterNoHit
        );
        assert_eq!(
            online_result_state(false, false, false, 0, 0, 3, false),
            OnlineResultState::AllHidden
        );
        assert_eq!(
            online_result_state(false, false, false, 0, 0, 0, false),
            OnlineResultState::NoResult
        );
        assert_eq!(
            online_result_state(false, false, false, 3, 0, 3, true),
            OnlineResultState::NoResult
        );
    }

    #[test]
    fn online_plugin_availability_distinguishes_missing_and_disabled() {
        assert_eq!(
            online_plugin_availability(0, 0, 0),
            OnlinePluginAvailability::NotInstalled
        );
        assert_eq!(
            online_plugin_availability(0, 1, 0),
            OnlinePluginAvailability::DisabledOrInvalid
        );
        assert_eq!(
            online_plugin_availability(0, 0, 1),
            OnlinePluginAvailability::DisabledOrInvalid
        );
        assert_eq!(
            online_plugin_availability(2, 2, 0),
            OnlinePluginAvailability::Ready
        );
    }

    #[test]
    fn online_badges_priority_and_cap() {
        let downloaded = OnlineDownloadState::Downloaded("a.flac".into());
        let badges = online_row_badges(true, Some(&downloaded), false, None);
        assert_eq!(badges.len(), 2);
        assert_eq!(badges[0].text, "获取音频中…");
        assert_eq!(badges[0].tone, OnlineBadgeTone::Progress);
        assert_eq!(badges[1].text, "已下载");
        assert_eq!(badges[1].tone, OnlineBadgeTone::Success);

        let downloading = OnlineDownloadState::Downloading;
        let badges = online_row_badges(false, Some(&downloading), true, Some(HiddenReason::NoLink));
        assert_eq!(badges.len(), 2);
        assert_eq!(badges[0].text, "下载中…");
        assert_eq!(badges[1].text, "获取直链中…");
        assert_eq!(badges[1].tone, OnlineBadgeTone::Neutral);

        let failed = OnlineDownloadState::Failed("boom".into());
        let badges = online_row_badges(false, Some(&failed), false, Some(HiddenReason::TrialClip));
        assert_eq!(badges[0].text, "下载失败");
        assert_eq!(badges[0].tone, OnlineBadgeTone::Failure);
        assert_eq!(badges[1].text, "仅试听片段");
        assert_eq!(badges[1].tone, OnlineBadgeTone::Neutral);
    }

    #[test]
    fn online_formatting_and_download_hint() {
        assert_eq!(online_duration_text(0), "—");
        assert_eq!(online_duration_text(269_000), "4:29");
        assert_eq!(online_quality_text("", 0), "—");
        assert_eq!(online_quality_text("flac", 0), "FLAC · —");
        assert_eq!(online_quality_text("", 1_048_576), "— · 1.00 MB");
        assert_eq!(online_quality_text("flac", 32 * 1_048_576), "FLAC · 32.00 MB");

        let mut track = OnlineTrack {
            source_id: "demo".into(),
            id: "1".into(),
            title: "晴天".into(),
            artist: "".into(),
            album: "".into(),
            duration_ms: 0,
            format: "".into(),
            size_bytes: 0,
            cover_url: None,
            stream_url: None,
            playable: true,
            hidden_reason: None,
            plugin_data: None,
        };
        assert_eq!(online_track_subtitle(&track, false), "未知歌手 · 未知专辑");
        assert_eq!(
            online_track_subtitle(&track, true),
            "未知歌手 · 未知专辑 · — · —"
        );
        track.artist = "周杰伦".into();
        track.album = "叶惠美".into();
        track.format = "flac".into();
        track.size_bytes = 32 * 1_048_576;
        assert_eq!(online_track_subtitle(&track, false), "周杰伦 · 叶惠美");
        assert_eq!(
            online_track_subtitle(&track, true),
            "周杰伦 · 叶惠美 · FLAC · 32.00 MB"
        );

        assert_eq!(
            online_download_dir_hint(Path::new(r"C:\Users\me\Music\TuneUnseal")),
            r"下载到：…\TuneUnseal"
        );
        assert_eq!(
            online_download_dir_hint(Path::new("/home/me/Music/TuneUnseal/")),
            "下载到：…/TuneUnseal"
        );
    }

    #[test]
    fn online_focus_order_follows_visual_order() {
        let mut input = OnlineFocusOrderInput {
            plugin_ready: false,
            ..Default::default()
        };
        assert_eq!(
            online_focus_order(&input),
            vec![ONLINE_FOCUS_GOTO_PLUGINS.to_string()]
        );

        input.plugin_ready = true;
        input.settings_expanded = true;
        input.source_ids = vec!["demo".into(), "demo2".into()];
        input.has_toolbar = true;
        input.has_selection_row = true;
        input.show_error_toggle = true;
        input.table_visible = true;
        input.rows = vec![
            OnlineFocusRow {
                track_key: "a:1".into(),
                has_download: true,
            },
            OnlineFocusRow {
                track_key: "b:2".into(),
                has_download: false,
            },
        ];
        let order = online_focus_order(&input);
        let expected = vec![
            ONLINE_FOCUS_QUERY,
            ONLINE_FOCUS_SEARCH,
            ONLINE_FOCUS_SETTINGS,
            "source:demo",
            "source:demo2",
            ONLINE_FOCUS_LIMIT_DEC,
            ONLINE_FOCUS_LIMIT_INC,
            ONLINE_FOCUS_FILTER,
            ONLINE_FOCUS_FILTER_CLEAR,
            ONLINE_FOCUS_SHOW_HIDDEN,
            ONLINE_FOCUS_DOWNLOAD_SELECTED,
            ONLINE_FOCUS_ERRORS_TOGGLE,
            ONLINE_FOCUS_SELECT_ALL,
            "row-check:a:1",
            "row-play:a:1",
            "row-download:a:1",
            "row-check:b:2",
            "row-play:b:2",
        ];
        assert_eq!(order, expected);
    }

    #[test]
    fn online_queue_item_keeps_metadata_and_source_label() {
        let track = OnlineTrack {
            source_id: "demo".into(),
            id: "1001".into(),
            title: "合成曲目".into(),
            artist: "示例歌手".into(),
            album: "示例专辑".into(),
            duration_ms: 269_000,
            format: "flac".into(),
            size_bytes: 55_000_000,
            cover_url: None,
            stream_url: None,
            playable: true,
            hidden_reason: None,
            plugin_data: None,
        };
        let item = online_queue_item(&track, "示例音源", PathBuf::from("C:/cache/remote/demo/a.flac"));
        assert_eq!(item.id, "online:demo:1001");
        assert_eq!(item.title, "合成曲目");
        assert_eq!(item.artist, "示例歌手");
        assert_eq!(item.album, "示例专辑");
        assert_eq!(item.duration_ms, 269_000);
        assert_eq!(item.source_label.as_deref(), Some("示例音源"));
    }

    #[test]
    fn online_selection_survives_filter_but_select_all_uses_visible_rows() {
        let mut selected = BTreeSet::new();
        let all = vec![
            "demo:1".to_string(),
            "demo2:2".to_string(),
            "demo3:3".to_string(),
        ];
        toggle_online_track_selected(&mut selected, "demo2:2");
        // The filtered view only exposes the last row; the hidden selection stays.
        assert_eq!(online_selected_count(&selected, &all), 1);
        assert_eq!(online_selected_count(&selected, &all[2..]), 0);

        toggle_online_select_all(&mut selected, &all[1..]);
        assert!(selected.contains("demo2:2"));
        assert!(selected.contains("demo3:3"));
        assert!(!selected.contains("demo:1"));
        assert_eq!(online_selected_count(&selected, &all), 2);

        toggle_online_select_all(&mut selected, &all[1..]);
        assert!(selected.is_empty());

        toggle_online_select_all(&mut selected, &[]);
        assert!(selected.is_empty());

        // A new search clears the selection instead of reusing stale keys.
        toggle_online_track_selected(&mut selected, "demo:1");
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
            "demo:1"
        ));
        assert_eq!(
            states.get("demo:1"),
            Some(&OnlineDownloadState::Downloading)
        );
        assert!(!begin_online_download_task(
            &mut in_flight,
            &mut states,
            "demo:1"
        ));
        assert_eq!(in_flight.len(), 1);

        // New search: inline states and selection are cleared, the old task keeps running.
        states.clear();
        let ok = Ok(PathBuf::from("C:/downloads/合成曲目 - 示例歌手.flac"));
        let state = finish_online_download_task(
            &mut in_flight,
            &mut states,
            2,
            1,
            "demo:1",
            &ok,
        );
        assert_eq!(
            state,
            OnlineDownloadState::Downloaded("合成曲目 - 示例歌手.flac".into())
        );
        assert!(in_flight.is_empty());
        assert!(states.is_empty(), "stale event must not pollute new search");
        assert!(begin_online_download_task(
            &mut in_flight,
            &mut states,
            "demo:1"
        ));

        let failed: Result<PathBuf, String> = Err("下载失败：HTTP 500".into());
        let state = finish_online_download_task(
            &mut in_flight,
            &mut states,
            2,
            2,
            "demo:1",
            &failed,
        );
        assert_eq!(
            state,
            OnlineDownloadState::Failed("下载失败：HTTP 500".into())
        );
        assert_eq!(
            states.get("demo:1"),
            Some(&OnlineDownloadState::Failed(
                "下载失败：HTTP 500".into()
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
    fn player_bar_metrics_center_controls_and_fit_all_controls() {
        for width in [
            FULL_MIN_WIDTH,
            1140.0,
            1180.0,
            1200.0,
            1280.0,
            1366.0,
            1440.0,
            1600.0,
            1920.0,
            2560.0,
        ] {
            let m = player_bar_metrics(width);
            let bar_inner = width - PLAYER_BAR_PADDING_X * 2.0;
            assert!(
                (m.side_width * 2.0 + m.center_width + PLAYER_COLUMN_GAP * 2.0 - bar_inner).abs() < 0.01,
                "width {width}: columns must fill the bar inner width"
            );
            assert!(m.side_width > 0.0 && m.center_width > 0.0, "width {width}");
            let icon = 18.0 + m.icon_pad * 2.0;
            // speed + 7 utility icons + volume slider + 1px divider + 9x 2px gaps.
            let right = m.speed_width + 7.0 * icon + m.volume_width + 1.0 + 9.0 * 2.0;
            assert!(
                right <= m.side_width + 0.01,
                "width {width}: right cluster {right} overflows side {}",
                m.side_width
            );
            // Mode button + matching spacer on the right keep the play button
            // exactly on the window centre.
            let transport = 20.0 + m.transport_icon_pad * 2.0;
            let controls =
                icon * 2.0 + transport * 2.0 + m.play_button_size + m.controls_gap * 4.0;
            assert!(
                controls <= m.center_width,
                "width {width}: transport controls {controls} overflow center {}",
                m.center_width
            );
            // Two time labels, two 8px gaps and a usable progress rail.
            let progress_min = m.time_width * 2.0 + 16.0 + 60.0;
            assert!(
                progress_min <= m.center_width,
                "width {width}: progress row {progress_min} overflows center {}",
                m.center_width
            );
            // Left track column: 50px cover + gap + favorite button + minimum title width.
            let left_min = 50.0 + 10.0 + icon + 80.0;
            assert!(left_min <= m.side_width, "width {width}: track column too narrow");
            assert!(m.center_width <= 420.0 + 0.01, "width {width}: center cap");
        }

        let min = player_bar_metrics(FULL_MIN_WIDTH);
        assert!(!min.compact);
        assert!(min.center_width >= 240.0);
        assert!(min.side_width >= 331.0);

        let default = player_bar_metrics(1280.0);
        assert!(!default.compact);
        assert_eq!(default.side_width, 390.0);
        assert_eq!(default.center_width, 420.0);

        assert!(player_bar_metrics(980.0).compact);
        assert!(!player_bar_metrics(988.0).compact);

        let wide = player_bar_metrics(1920.0);
        assert_eq!(wide.center_width, 420.0);
        assert_eq!(wide.side_width, 710.0);

        // Degenerate inputs must not produce negative or NaN geometry.
        for width in [0.0, f32::NAN, f32::INFINITY, 320.0] {
            let m = player_bar_metrics(width);
            assert!(m.center_width >= 0.0 && m.center_width.is_finite());
            assert!(m.side_width > 0.0 && m.side_width.is_finite());
        }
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

    #[test]
    fn mute_toggle_labels_match_behavior_across_zero_volume() {
        // Zero volume with muted=false reads as muted and clicking restores
        // audible volume instead of flipping muted to true silently.
        assert!(volume_effectively_muted(false, 0.0));
        assert_eq!(mute_icon_name(false, 0.0), "volume-x");
        assert_eq!(mute_action_label(false, 0.0), "取消静音");
        assert_eq!(mute_toggle_state(false, 0.0), (false, DEFAULT_UNMUTE_VOLUME));

        let (muted, volume) = mute_toggle_state(false, 0.0);
        assert!(!volume_effectively_muted(muted, volume));
        assert_eq!(mute_icon_name(muted, volume), "volume");
        assert_eq!(mute_action_label(muted, volume), "静音");

        // Explicit mute with non-zero volume keeps that volume on unmute.
        assert!(volume_effectively_muted(true, 0.8));
        assert_eq!(mute_icon_name(true, 0.8), "volume-x");
        assert_eq!(mute_action_label(true, 0.8), "取消静音");
        assert_eq!(mute_toggle_state(true, 0.8), (false, 0.8));

        // Normal audible state mutes on click.
        assert!(!volume_effectively_muted(false, 0.8));
        assert_eq!(mute_icon_name(false, 0.8), "volume");
        assert_eq!(mute_action_label(false, 0.8), "静音");
        assert_eq!(mute_toggle_state(false, 0.8), (true, 0.8));

        // Muted and silent at once still restores a usable volume.
        assert_eq!(mute_toggle_state(true, 0.0), (false, DEFAULT_UNMUTE_VOLUME));
        // Threshold boundary counts as silent.
        assert!(volume_effectively_muted(false, SILENT_VOLUME_THRESHOLD));
        assert_eq!(mute_action_label(false, 0.002), "静音");
    }

    #[test]
    fn mini_compact_layout_triggers_only_when_space_is_insufficient() {
        // 420x200 with status bar is the reported clipping boundary.
        assert!(mini_uses_compact_layout(MINI_MIN_HEIGHT, true));
        // 480x220 + status bar is also tighter than the regular spacing.
        assert!(mini_uses_compact_layout(MINI_WINDOW_HEIGHT, true));
        // Without a status bar 480x220 keeps the regular spacing, while the
        // minimum 420x200 height switches to compact to avoid clipping.
        assert!(mini_uses_compact_layout(MINI_MIN_HEIGHT, false));
        assert!(!mini_uses_compact_layout(MINI_WINDOW_HEIGHT, false));
        // Enough height keeps regular spacing even with the status bar.
        assert!(!mini_uses_compact_layout(280.0, true));

        // Regression: the compact content fits in 420x200 with the status bar.
        let available = MINI_MIN_HEIGHT - MINI_TITLE_BAR_HEIGHT - MINI_STATUS_BAR_HEIGHT;
        assert!(
            MINI_COMPACT_CONTENT_HEIGHT <= available,
            "compact content {MINI_COMPACT_CONTENT_HEIGHT} must fit in {available}"
        );
        assert!(MINI_REGULAR_CONTENT_HEIGHT > available);
    }

    #[test]
    fn immersive_center_requests_frame_then_centers() {
        // Entering the page while paused starts with last_active = None and
        // pending = true; the first render must schedule another frame.
        let first = decide_immersive_center(None, Some(9), true);
        assert_eq!(
            first,
            ImmersiveCenterDecision {
                pending: true,
                center_now: false,
                request_frame: true,
            }
        );
        // The scheduled frame centers the active line and clears pending.
        let second = decide_immersive_center(Some(9), Some(9), first.pending);
        assert_eq!(
            second,
            ImmersiveCenterDecision {
                pending: false,
                center_now: true,
                request_frame: false,
            }
        );
        // Steady state renders do nothing.
        let steady = decide_immersive_center(Some(9), Some(9), second.pending);
        assert_eq!(
            steady,
            ImmersiveCenterDecision {
                pending: false,
                center_now: false,
                request_frame: false,
            }
        );
        // A click/seek while paused changes the active line and requests a frame.
        let changed = decide_immersive_center(Some(9), Some(19), false);
        assert!(changed.request_frame);
        assert!(changed.pending);
        assert!(!changed.center_now);
        // No lyrics clears pending without scheduling work.
        let none = decide_immersive_center(Some(9), None, true);
        assert!(!none.pending && !none.center_now && !none.request_frame);
    }
}
