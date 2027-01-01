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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

/// What a focused online-search control should do with a key down event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineActivationDecision {
    /// The key does not belong to keyboard activation; let it bubble.
    Pass,
    /// Claim the activation key without running the action (disabled control
    /// or auto-repeat), preventing GPUI's synthesized click and global
    /// shortcuts from firing.
    Suppress,
    /// Run the focused control's click action exactly once.
    Activate,
}

/// Decide how a focused online-search control handles Enter/Space.
///
/// Only an unmodified, non-held Enter/Space activates an enabled control.
/// Modified keys pass through to global shortcuts; disabled controls and key
/// repeats are claimed but do nothing.
pub fn online_activation_decision(
    key: &str,
    ctrl: bool,
    alt: bool,
    shift: bool,
    is_held: bool,
    enabled: bool,
) -> OnlineActivationDecision {
    if !is_activation_key(key) || ctrl || alt || shift {
        return OnlineActivationDecision::Pass;
    }
    if !enabled || is_held {
        OnlineActivationDecision::Suppress
    } else {
        OnlineActivationDecision::Activate
    }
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

/// Horizontal gap between the online result title text and its inline badges.
pub const ONLINE_ROW_TITLE_BADGE_GAP: f32 = 6.0;
/// Horizontal gap between adjacent inline status badges.
pub const ONLINE_ROW_BADGE_GAP: f32 = 4.0;
/// Maximum number of inline status badges shown after a result title.
pub const ONLINE_ROW_MAX_BADGES: usize = 2;

/// Up to two inline status badges in priority order.
pub fn online_row_badges(
    downloading_audio: bool,
    download_state: Option<&OnlineDownloadState>,
    pending_link: bool,
    hidden_reason: Option<HiddenReason>,
) -> Vec<OnlineRowBadge> {
    let mut badges = Vec::new();
    let mut push = |text: &str, tone: OnlineBadgeTone| {
        if badges.len() < ONLINE_ROW_MAX_BADGES {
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

/// Track key addressed by an online row-control focus key
/// (`row-check:`, `row-play:`, `row-download:`), or `None` for static controls.
pub fn online_row_focus_track_key(key: &str) -> Option<&str> {
    ["row-check:", "row-play:", "row-download:"]
        .iter()
        .find_map(|prefix| key.strip_prefix(prefix))
}

/// Next index in the online Tab order for a Tab / Shift+Tab step.
pub fn online_focus_step_index(
    len: usize,
    current: Option<usize>,
    backwards: bool,
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match current {
        Some(index) if backwards => ((index % len) + len - 1) % len,
        Some(index) => (index % len + 1) % len,
        None if backwards => len - 1,
        None => 0,
    })
}

/// Row index addressed by an online row-control focus key in the current
/// visible rows. Returns `None` for static controls and stale row keys.
pub fn online_focus_row_index(key: &str, rows: &[OnlineFocusRow]) -> Option<usize> {
    let track_key = online_row_focus_track_key(key)?;
    rows.iter().position(|row| row.track_key == track_key)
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

// ------------------------------------------------------------------ page scroll model (design §12)

/// Session-only scroll memory key, aligned with `View` plus the Library tab
/// and list/detail identifiers. Never persisted to settings.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ScrollMemoryKey {
    Home,
    Library(LibraryTab),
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

/// Map a view and the active Library tab to its scroll memory key.
pub fn scroll_key_for_view(view: &View, library_tab: LibraryTab) -> ScrollMemoryKey {
    match view {
        View::Home => ScrollMemoryKey::Home,
        View::Library => ScrollMemoryKey::Library(library_tab),
        View::Recent => ScrollMemoryKey::Recent,
        View::Favorites => ScrollMemoryKey::Favorites,
        View::Search => ScrollMemoryKey::Search,
        View::Playlist(id) => ScrollMemoryKey::Playlist(id.clone()),
        View::Album(name) => ScrollMemoryKey::Album(name.clone()),
        View::Artist(name) => ScrollMemoryKey::Artist(name.clone()),
        View::OnlineSearch => ScrollMemoryKey::OnlineSearch,
        View::Plugins => ScrollMemoryKey::Plugins,
        View::PluginPage(id) => ScrollMemoryKey::PluginPage(id.clone()),
        View::Equalizer => ScrollMemoryKey::Equalizer,
        View::Settings => ScrollMemoryKey::Settings,
    }
}

/// Maximum number of remembered scroll positions (LRU).
pub const SCROLL_MEMORY_CAPACITY: usize = 64;
/// Lists with more visible rows than this must use virtualized rendering.
pub const VIRTUALIZE_ROW_THRESHOLD: usize = 100;
/// Overlap kept when paging with PageUp/PageDown (approximately one row).
pub const SCROLL_PAGE_OVERLAP: f32 = 48.0;

// Scrollbar and sticky-header tokens (design §12.6).
pub const SCROLLBAR_WIDTH: f32 = 8.0;
pub const SCROLLBAR_HIT_WIDTH: f32 = 12.0;
pub const SCROLLBAR_INSET: f32 = 4.0;
pub const SCROLLBAR_RADIUS: f32 = 4.0;
pub const SCROLLBAR_MIN_THUMB: f32 = 32.0;
pub const SCROLLBAR_HIDE_DELAY_MS: u64 = 1200;
pub const SCROLLBAR_FADE_MS: f32 = 120.0;
pub const STICKY_SHADOW_HEIGHT: f32 = 6.0;
pub const STICKY_HEADER_HEIGHT: f32 = 32.0;
pub const EMPTY_STATE_TOP_GAP: f32 = 24.0;

/// Logical scroll regions with independent overlay scrollbars.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScrollRegion {
    Main,
    Sidebar,
    Queue,
    Lyrics,
    Immersive,
    PluginOutput,
    Modal,
}

pub const SCROLL_REGIONS: [ScrollRegion; 7] = [
    ScrollRegion::Main,
    ScrollRegion::Sidebar,
    ScrollRegion::Queue,
    ScrollRegion::Lyrics,
    ScrollRegion::Immersive,
    ScrollRegion::PluginOutput,
    ScrollRegion::Modal,
];

/// Target opacity for a scrollbar given hover/drag/idle state.
pub fn scrollbar_target_opacity(hovered: bool, dragging: bool, idle_ms: u64) -> f32 {
    if hovered || dragging || idle_ms < SCROLLBAR_HIDE_DELAY_MS {
        1.0
    } else {
        0.0
    }
}

/// Advance the 120ms fade animation. With reduce-motion enabled the target is
/// applied immediately (no transition).
pub fn advance_scrollbar_opacity(
    current: f32,
    target: f32,
    dt_ms: f32,
    reduce_motion: bool,
) -> f32 {
    if reduce_motion || dt_ms <= 0.0 {
        return target;
    }
    let step = dt_ms / SCROLLBAR_FADE_MS;
    if target > current {
        (current + step).min(target)
    } else {
        (current - step).max(target)
    }
}

/// Session-only LRU of pixel scroll offsets keyed by page context.
#[derive(Clone, Debug, Default)]
pub struct ScrollMemory {
    entries: Vec<(ScrollMemoryKey, f32)>,
    capacity: usize,
}

impl ScrollMemory {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: Vec::new(),
            capacity: capacity.max(1),
        }
    }

    pub fn get(&self, key: &ScrollMemoryKey) -> Option<f32> {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, offset)| *offset)
    }

    /// Record (or refresh) an offset, moving the key to the most-recent
    /// position and evicting the least-recently used entry past capacity.
    pub fn record(&mut self, key: ScrollMemoryKey, offset: f32) {
        let offset = if offset.is_finite() { offset.max(0.0) } else { 0.0 };
        if let Some(pos) = self.entries.iter().position(|(k, _)| k == &key) {
            self.entries.remove(pos);
        }
        self.entries.insert(0, (key, offset));
        if self.entries.len() > self.capacity {
            self.entries.truncate(self.capacity);
        }
    }

    pub fn remove(&mut self, key: &ScrollMemoryKey) {
        self.entries.retain(|(k, _)| k != key);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Clamp a scroll offset to the available scroll range.
pub fn clamp_scroll_offset(offset: f32, max_offset: f32) -> f32 {
    if !offset.is_finite() || max_offset <= 0.0 {
        0.0
    } else {
        offset.clamp(0.0, max_offset)
    }
}

/// Pending main-viewport scroll restore created by navigation or a layout change.
///
/// GPUI only refreshes the tracked `ScrollHandle` bounds and `max_offset` when
/// the target scroll container prepaints. `created_generation` records the
/// probe generation at request time so restoration waits for a prepaint that
/// happened after this request instead of clamping against the outgoing page's
/// stale `max_offset`.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingScrollRestore {
    pub key: ScrollMemoryKey,
    pub target: f32,
    pub created_generation: u64,
    pub wait_ticks: u8,
}

/// Result of advancing the cross-frame main-scroll restore state machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MainScrollRestoreStep {
    Idle,
    Waiting,
    Cancelled,
    Apply(f32),
}

pub const MAIN_SCROLL_RESTORE_MAX_WAIT_TICKS: u8 = 30;

/// Advance a pending main-viewport restore without ever clamping against the
/// previous page's `max_offset`. Confirmation is only allowed once the target
/// page has prepainted after the restore request (`layout_generation` advanced)
/// and produced a usable viewport.
pub fn step_main_scroll_restore(
    pending: &mut Option<PendingScrollRestore>,
    current_key: &ScrollMemoryKey,
    layout_generation: u64,
    viewport_height: f32,
    max_offset: f32,
) -> MainScrollRestoreStep {
    let Some(restore) = pending.as_mut() else {
        return MainScrollRestoreStep::Idle;
    };
    if restore.key != *current_key {
        *pending = None;
        return MainScrollRestoreStep::Cancelled;
    }
    // Before the target page has prepainted there is no fresh max_offset to
    // clamp against; wait without timing out so a background/minimized switch
    // does not lose the remembered position.
    if layout_generation <= restore.created_generation {
        return MainScrollRestoreStep::Waiting;
    }
    if viewport_height <= 0.5 {
        restore.wait_ticks = restore.wait_ticks.saturating_add(1);
        if restore.wait_ticks > MAIN_SCROLL_RESTORE_MAX_WAIT_TICKS {
            *pending = None;
            return MainScrollRestoreStep::Cancelled;
        }
        return MainScrollRestoreStep::Waiting;
    }
    let offset = clamp_scroll_offset(restore.target.max(0.0), max_offset);
    *pending = None;
    MainScrollRestoreStep::Apply(offset)
}

/// Page stride for keyboard paging: viewport minus sticky header and a
/// one-row overlap so context is not lost between pages.
pub fn scroll_page_step(viewport_height: f32, sticky_header_height: f32) -> f32 {
    let vp = if viewport_height.is_finite() {
        viewport_height.max(0.0)
    } else {
        0.0
    };
    let sticky = if sticky_header_height.is_finite() {
        sticky_header_height.max(0.0)
    } else {
        0.0
    };
    (vp - sticky - SCROLL_PAGE_OVERLAP).max(1.0)
}

/// Keys handled as incremental page scrolling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollKey {
    PageUp,
    PageDown,
    Home,
    End,
}

/// Compute the target offset for a keyboard scroll key, or `None` when the
/// container has no scroll space.
pub fn keyboard_scroll_target(
    current: f32,
    max_offset: f32,
    key: ScrollKey,
    viewport_height: f32,
    sticky_header_height: f32,
) -> Option<f32> {
    let current = clamp_scroll_offset(current, max_offset);
    if max_offset <= 0.5 {
        return None;
    }
    let target = match key {
        ScrollKey::PageUp => {
            current - scroll_page_step(viewport_height, sticky_header_height)
        }
        ScrollKey::PageDown => {
            current + scroll_page_step(viewport_height, sticky_header_height)
        }
        ScrollKey::Home => 0.0,
        ScrollKey::End => max_offset,
    };
    Some(clamp_scroll_offset(target, max_offset))
}

/// Whether a list of `visible_rows` needs virtualized rendering.
pub fn should_virtualize_rows(visible_rows: usize) -> bool {
    visible_rows > VIRTUALIZE_ROW_THRESHOLD
}

/// Height of one online search result row: 56px normally, 72px when the
/// download failed (fixed so rows never change height on hover/selection).
pub fn online_row_height(download_failed: bool) -> f32 {
    if download_failed {
        72.0
    } else {
        56.0
    }
}

/// Column widths shared by the online-search result header and data rows.
/// Both read the same columns so the sticky header cannot drift from rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnlineTableColumns {
    pub check: f32,
    pub play: f32,
    pub song_min: f32,
    pub duration: f32,
    pub quality: Option<f32>,
    pub source: f32,
    pub download: f32,
}

pub const ONLINE_COL_CHECK: f32 = 28.0;
pub const ONLINE_TABLE_COLUMN_GAP: f32 = 8.0;
pub const ONLINE_TABLE_PAD_X: f32 = 10.0;
pub const ONLINE_TABLE_HEADER_HEIGHT: f32 = 32.0;

#[cfg(test)]
impl OnlineTableColumns {
    pub fn column_count(&self) -> usize {
        if self.quality.is_some() { 7 } else { 6 }
    }

    /// Fixed column widths plus inter-column gaps (excluding the flexible song column).
    pub fn fixed_width_with_gaps(&self) -> f32 {
        let widths = self.check
            + self.play
            + self.duration
            + self.quality.unwrap_or(0.0)
            + self.source
            + self.download;
        widths + ONLINE_TABLE_COLUMN_GAP * (self.column_count() as f32 - 1.0)
    }

    /// Minimum total content width inside the row padding.
    pub fn minimum_content_width(&self) -> f32 {
        self.fixed_width_with_gaps() + self.song_min
    }
}

pub fn online_table_columns(compact: bool) -> OnlineTableColumns {
    OnlineTableColumns {
        check: ONLINE_COL_CHECK,
        play: 36.0,
        song_min: if compact { 160.0 } else { 220.0 },
        duration: 52.0,
        quality: (!compact).then_some(104.0),
        source: 76.0,
        download: 40.0,
    }
}

/// Vertical gap between online result rows and overdraw for the virtual list.
pub const ONLINE_ROW_GAP: f32 = 2.0;
pub const ONLINE_VIRTUAL_OVERDRAW: f32 = 240.0;

/// Pixel layout of the variable-height online result rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnlineVirtualLayout {
    /// Top offset of each row relative to the rows area.
    pub tops: Vec<f32>,
    /// Total rows area height including gaps and bottom padding.
    pub total_height: f32,
}

pub fn online_rows_layout(
    row_heights: &[f32],
    gap: f32,
    bottom_padding: f32,
) -> OnlineVirtualLayout {
    let gap = gap.max(0.0);
    let mut tops = Vec::with_capacity(row_heights.len());
    let mut y = 0.0;
    for (index, height) in row_heights.iter().enumerate() {
        tops.push(y);
        y += height.max(0.0);
        if index + 1 < row_heights.len() {
            y += gap;
        }
    }
    let total_height = if row_heights.is_empty() {
        0.0
    } else {
        y + bottom_padding.max(0.0)
    };
    OnlineVirtualLayout { tops, total_height }
}

/// Visible row range for the online result virtual list. `offset` is relative
/// to the top of the rows area; `overdraw` renders extra rows above and below.
pub fn online_visible_row_range(
    row_heights: &[f32],
    layout: &OnlineVirtualLayout,
    offset: f32,
    viewport_height: f32,
    overdraw: f32,
) -> std::ops::Range<usize> {
    let count = row_heights.len();
    if count == 0 || viewport_height <= 0.0 || offset.is_nan() || viewport_height.is_nan() {
        return 0..0;
    }
    let overdraw = overdraw.max(0.0);
    let start_y = (offset - overdraw).max(0.0);
    let end_y = (offset + viewport_height + overdraw).max(0.0);
    let mut start = 0;
    while start < count
        && layout.tops[start] + row_heights[start].max(0.0) < start_y
    {
        start += 1;
    }
    let mut end = start;
    while end < count && layout.tops[end] <= end_y {
        end += 1;
    }
    start..end
}

/// Scroll geometry of the online result viewport used when keeping a
/// keyboard-focused virtual row visible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnlineRowViewport {
    pub scroll_offset: f32,
    pub max_offset: f32,
    pub viewport_height: f32,
    /// Height of the viewport top band covered by a pinned header or the top
    /// scroll shadow; revealed controls must clear this band.
    pub top_inset: f32,
    pub rows_top: f32,
}

/// Content-relative bounds of a measured online-search control, covering its
/// full outer focus ring (not just the padding box the measurement canvas
/// occupies inside a 1px-bordered control).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnlineFocusRect {
    pub top: f32,
    pub height: f32,
}

/// Width of the 1px focus-ring border inside each measured control's outer
/// bounds. The measurement canvas lives in the parent's padding box, which is
/// inset by this width on every side.
pub const ONLINE_FOCUS_BORDER_WIDTH: f32 = 1.0;

/// Extra 1px outer focus ring drawn outside enabled primary accent buttons
/// so `accent_border` remains distinguishable from the accent fill.
pub const ONLINE_PRIMARY_FOCUS_RING_OUTSET: f32 = 1.0;

/// Expand a padding-box measurement into the control's full outer focus
/// bounds: its 1px border box plus any out-of-box accent focus ring.
pub fn online_focus_outer_rect(
    padding_top: f32,
    padding_height: f32,
    outer_ring_outset: f32,
) -> OnlineFocusRect {
    let outer_ring = if outer_ring_outset.is_finite() {
        outer_ring_outset.max(0.0)
    } else {
        0.0
    };
    let outset = ONLINE_FOCUS_BORDER_WIDTH + outer_ring;
    OnlineFocusRect {
        top: padding_top - outset,
        height: padding_height.max(0.0) + outset * 2.0,
    }
}

/// Top band of the main scroll viewport that overlays content when the page
/// is scrolled: a pinned header keeps its full sticky height, while a flow
/// viewport without a sticky header is covered by the 6px top scroll shadow.
pub fn online_focus_reveal_top_inset(sticky_height: f32, scrolled: bool) -> f32 {
    if sticky_height.is_finite() && sticky_height > 0.0 {
        sticky_height
    } else if scrolled {
        STICKY_SHADOW_HEIGHT
    } else {
        0.0
    }
}

/// Which scroll strategy reveals a focused online-search control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnlineFocusRevealKind {
    /// A result row identified by its index in the current visible rows.
    Row(usize),
    /// The select-all checkbox inside the result table header.
    SelectAllHeader,
    /// A static control in the page top block or a state panel; its geometry
    /// comes from the measured anchor rect.
    StaticControl,
}

/// Resolve how a focus key in the online Tab order is revealed.
pub fn online_focus_reveal_kind(
    key: &str,
    rows: &[OnlineFocusRow],
) -> OnlineFocusRevealKind {
    if let Some(row_index) = online_focus_row_index(key, rows) {
        OnlineFocusRevealKind::Row(row_index)
    } else if key == ONLINE_FOCUS_SELECT_ALL {
        OnlineFocusRevealKind::SelectAllHeader
    } else {
        OnlineFocusRevealKind::StaticControl
    }
}

/// Compute the minimal clamped scroll offset that brings an arbitrary content
/// rect `(absolute_top, height)` into the viewport's visible band below the
/// top inset (pinned header or top scroll shadow). Returns `None` when the
/// rect is already fully visible or the geometry is unusable.
pub fn online_reveal_rect_offset(
    viewport: OnlineRowViewport,
    absolute_top: f32,
    height: f32,
) -> Option<f32> {
    if !absolute_top.is_finite()
        || !height.is_finite()
        || !viewport.scroll_offset.is_finite()
        || !viewport.max_offset.is_finite()
        || !viewport.viewport_height.is_finite()
        || viewport.viewport_height <= 0.5
    {
        return None;
    }
    let top_inset = if viewport.top_inset.is_finite() {
        viewport.top_inset.max(0.0)
    } else {
        0.0
    };
    let absolute_bottom = absolute_top + height.max(0.0);
    let visible_top = viewport.scroll_offset + top_inset;
    let visible_bottom = viewport.scroll_offset + viewport.viewport_height;
    if absolute_top >= visible_top && absolute_bottom <= visible_bottom {
        return None;
    }
    let target = if absolute_top < visible_top {
        absolute_top - top_inset
    } else {
        absolute_bottom - viewport.viewport_height
    };
    let max_offset = viewport.max_offset.max(0.0);
    Some(target.clamp(0.0, max_offset))
}

/// Compute the minimal clamped scroll offset that reveals `row_index` inside
/// the viewport's visible band (below the pinned result header or top shadow).
/// Returns `None` when the row is already fully visible or the geometry is
/// unusable.
pub fn online_reveal_row_offset(
    viewport: OnlineRowViewport,
    layout: &OnlineVirtualLayout,
    row_heights: &[f32],
    row_index: usize,
) -> Option<f32> {
    let height = *row_heights.get(row_index)?;
    let relative_top = *layout.tops.get(row_index)?;
    if !viewport.rows_top.is_finite() {
        return None;
    }
    online_reveal_rect_offset(viewport, viewport.rows_top + relative_top, height)
}

/// Indices of the online result rows that must be mounted for a virtualized
/// list: the visible range plus the focused row. Pinning the focused row keeps
/// its focus handle inside GPUI's dispatch tree while paging or scrolling, so
/// Tab/PageUp/PageDown/Home/End remain live and the focus ring returns with the
/// same row.
pub fn online_mounted_row_indices(
    row_count: usize,
    visible: std::ops::Range<usize>,
    pinned_row: Option<usize>,
) -> Vec<usize> {
    let start = visible.start.min(row_count);
    let end = visible.end.min(row_count).max(start);
    let mut indices: Vec<usize> = (start..end).collect();
    if let Some(row) = pinned_row.filter(|&row| row < row_count) {
        if let Err(position) = indices.binary_search(&row) {
            indices.insert(position, row);
        }
    }
    indices
}

/// Extract a finite, non-negative scroll offset from a raw scroll handle
/// offset (GPUI offsets are negative when scrolled down).
#[cfg(test)]
pub fn offset_from_scroll_y(scroll_y: f32) -> f32 {
    if !scroll_y.is_finite() {
        0.0
    } else {
        (-scroll_y).max(0.0)
    }
}

/// Whether an in-flow sticky header has reached the viewport top given the
/// header's unscrolled top relative to the scroll viewport and the current
/// scroll offset (positive pixels scrolled).
pub fn sticky_header_is_pinned(content_top: f32, scrolled: f32) -> bool {
    content_top.is_finite()
        && scrolled.is_finite()
        && scrolled > 0.5
        && scrolled + 0.5 >= content_top.max(0.0)
}

/// Thumb geometry for the overlay scrollbar: `(thumb_top, thumb_height)`
/// relative to the track viewport.
pub fn scrollbar_thumb_geometry(
    viewport_height: f32,
    content_height: f32,
    offset: f32,
    inset: f32,
) -> Option<(f32, f32)> {
    if viewport_height <= 0.0 || content_height <= viewport_height + 0.5 {
        return None;
    }
    let track_height = (viewport_height - inset * 2.0).max(0.0);
    if track_height <= 0.0 {
        return None;
    }
    let thumb_height = (viewport_height * viewport_height / content_height)
        .max(SCROLLBAR_MIN_THUMB)
        .min(track_height);
    let max_offset = content_height - viewport_height;
    let scrollable_track = (track_height - thumb_height).max(0.0);
    let ratio = if max_offset > 0.0 {
        (offset / max_offset).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some((inset + scrollable_track * ratio, thumb_height))
}

/// Map a pointer Y position within the scrollbar track to a scroll offset for
/// dragging a thumb grabbed at `grab_offset` (pointer offset inside the thumb).
pub fn scrollbar_drag_offset(
    pointer_y: f32,
    viewport_top: f32,
    viewport_height: f32,
    content_height: f32,
    grab_offset: f32,
    inset: f32,
) -> Option<f32> {
    if viewport_height <= 0.0 || content_height <= viewport_height + 0.5 {
        return None;
    }
    let track_height = (viewport_height - inset * 2.0).max(0.0);
    let thumb_height = (viewport_height * viewport_height / content_height)
        .max(SCROLLBAR_MIN_THUMB)
        .min(track_height);
    let scrollable_track = (track_height - thumb_height).max(0.0);
    if scrollable_track <= 0.0 {
        return None;
    }
    let thumb_top = ((pointer_y - viewport_top) - grab_offset - inset)
        .clamp(0.0, scrollable_track);
    let max_offset = content_height - viewport_height;
    Some((thumb_top / scrollable_track) * max_offset)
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
    fn online_activation_decision_claims_enter_and_space_once() {
        use OnlineActivationDecision::{Activate, Pass, Suppress};
        for key in ["enter", "Enter", "space", "Space"] {
            assert_eq!(
                online_activation_decision(key, false, false, false, false, true),
                Activate,
                "{key} should activate an enabled focused control"
            );
            // Key repeat is claimed without running the action again.
            assert_eq!(
                online_activation_decision(key, false, false, false, true, true),
                Suppress
            );
            // Disabled controls stay focusable but ignore activation.
            assert_eq!(
                online_activation_decision(key, false, false, false, false, false),
                Suppress
            );
            // Modified keys are not activation keys.
            assert_eq!(
                online_activation_decision(key, true, false, false, false, true),
                Pass
            );
            assert_eq!(
                online_activation_decision(key, false, true, false, false, true),
                Pass
            );
            assert_eq!(
                online_activation_decision(key, false, false, true, false, true),
                Pass
            );
        }
        // Paging, Tab, Escape, typing keys, and empty keys are never claimed.
        for key in ["tab", "pageup", "pagedown", "home", "end", "escape", "a", ""] {
            assert_eq!(
                online_activation_decision(key, false, false, false, false, true),
                Pass,
                "{key} must fall through"
            );
        }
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

    #[test]
    fn scroll_memory_is_lru_and_clamps_offsets() {
        let mut memory = ScrollMemory::new(3);
        memory.record(ScrollMemoryKey::Home, 120.0);
        memory.record(ScrollMemoryKey::Recent, 40.0);
        memory.record(ScrollMemoryKey::Favorites, 80.0);
        assert_eq!(memory.len(), 3);

        // Touch Home so Recent becomes least-recently used.
        assert_eq!(memory.get(&ScrollMemoryKey::Home), Some(120.0));
        memory.record(ScrollMemoryKey::Home, 160.0);
        memory.record(ScrollMemoryKey::Library(LibraryTab::Songs), 300.0);
        assert_eq!(memory.len(), 3);
        assert_eq!(memory.get(&ScrollMemoryKey::Recent), None);
        assert_eq!(memory.get(&ScrollMemoryKey::Home), Some(160.0));
        assert_eq!(memory.get(&ScrollMemoryKey::Library(LibraryTab::Songs)), Some(300.0));

        // Independent keys per library tab, playlist and details.
        let songs = ScrollMemoryKey::Library(LibraryTab::Songs);
        let albums = ScrollMemoryKey::Library(LibraryTab::Albums);
        assert_ne!(songs, albums);
        memory.record(ScrollMemoryKey::Playlist("a".into()), 20.0);
        memory.record(ScrollMemoryKey::Playlist("b".into()), 55.0);
        assert_eq!(memory.get(&ScrollMemoryKey::Playlist("a".into())), Some(20.0));
        assert_eq!(memory.get(&ScrollMemoryKey::Playlist("b".into())), Some(55.0));
        memory.remove(&ScrollMemoryKey::Playlist("a".into()));
        assert_eq!(memory.get(&ScrollMemoryKey::Playlist("a".into())), None);

        // Negative / non-finite offsets are normalized to the top.
        memory.record(ScrollMemoryKey::Search, -12.0);
        assert_eq!(memory.get(&ScrollMemoryKey::Search), Some(0.0));
        memory.record(ScrollMemoryKey::Search, f32::NAN);
        assert_eq!(memory.get(&ScrollMemoryKey::Search), Some(0.0));

        // Capacity is capped (default 64) and oversized entries get evicted.
        let mut big = ScrollMemory::new(SCROLL_MEMORY_CAPACITY);
        for i in 0..100 {
            big.record(ScrollMemoryKey::Playlist(format!("p{i}")), i as f32);
        }
        assert_eq!(big.len(), SCROLL_MEMORY_CAPACITY);
        assert_eq!(big.get(&ScrollMemoryKey::Playlist("p0".into())), None);
        assert_eq!(
            big.get(&ScrollMemoryKey::Playlist("p99".into())),
            Some(99.0)
        );
        big.clear();
        assert!(big.is_empty());
    }

    #[test]
    fn scroll_keys_map_views_and_tabs_to_distinct_keys() {
        assert_eq!(
            scroll_key_for_view(&View::Library, LibraryTab::Songs),
            ScrollMemoryKey::Library(LibraryTab::Songs)
        );
        assert_ne!(
            scroll_key_for_view(&View::Library, LibraryTab::Songs),
            scroll_key_for_view(&View::Library, LibraryTab::Artists)
        );
        assert_eq!(
            scroll_key_for_view(&View::Playlist("x".into()), LibraryTab::Songs),
            ScrollMemoryKey::Playlist("x".into())
        );
        assert_eq!(
            scroll_key_for_view(&View::Album("y".into()), LibraryTab::Songs),
            ScrollMemoryKey::Album("y".into())
        );
        assert_eq!(
            scroll_key_for_view(&View::Artist("z".into()), LibraryTab::Songs),
            ScrollMemoryKey::Artist("z".into())
        );
        assert_eq!(
            scroll_key_for_view(&View::PluginPage("p".into()), LibraryTab::Songs),
            ScrollMemoryKey::PluginPage("p".into())
        );
        assert_eq!(
            scroll_key_for_view(&View::OnlineSearch, LibraryTab::Songs),
            ScrollMemoryKey::OnlineSearch
        );
    }

    #[test]
    fn keyboard_scroll_targets_page_and_clamps() {
        // Page step = viewport - sticky header - 48 overlap.
        assert_eq!(scroll_page_step(600.0, 0.0), 552.0);
        assert_eq!(scroll_page_step(600.0, 32.0), 520.0);
        assert_eq!(scroll_page_step(30.0, 0.0), 1.0);

        // No scroll space is a no-op.
        assert_eq!(
            keyboard_scroll_target(0.0, 0.0, ScrollKey::PageDown, 600.0, 0.0),
            None
        );
        assert_eq!(
            keyboard_scroll_target(10.0, 0.2, ScrollKey::End, 600.0, 0.0),
            None
        );

        // PageDown/PageUp move by the stride and clamp at both ends.
        assert_eq!(
            keyboard_scroll_target(0.0, 1000.0, ScrollKey::PageDown, 600.0, 0.0),
            Some(552.0)
        );
        assert_eq!(
            keyboard_scroll_target(900.0, 1000.0, ScrollKey::PageDown, 600.0, 0.0),
            Some(1000.0)
        );
        assert_eq!(
            keyboard_scroll_target(60.0, 1000.0, ScrollKey::PageUp, 600.0, 0.0),
            Some(0.0)
        );
        assert_eq!(
            keyboard_scroll_target(700.0, 1000.0, ScrollKey::PageDown, 600.0, 32.0),
            Some(1000.0)
        );
        // Home/End jump to bounds.
        assert_eq!(
            keyboard_scroll_target(300.0, 1000.0, ScrollKey::Home, 600.0, 0.0),
            Some(0.0)
        );
        assert_eq!(
            keyboard_scroll_target(300.0, 1000.0, ScrollKey::End, 600.0, 0.0),
            Some(1000.0)
        );
        // Out-of-range current offsets are clamped before computing.
        assert_eq!(
            keyboard_scroll_target(-50.0, 800.0, ScrollKey::PageDown, 600.0, 0.0),
            Some(552.0)
        );
        assert_eq!(clamp_scroll_offset(900.0, 800.0), 800.0);
        assert_eq!(clamp_scroll_offset(400.0, 0.0), 0.0);
    }

    #[test]
    fn virtualization_threshold_and_row_heights() {
        assert!(!should_virtualize_rows(0));
        assert!(!should_virtualize_rows(100));
        assert!(should_virtualize_rows(101));
        assert!(should_virtualize_rows(1000));
        assert_eq!(online_row_height(false), 56.0);
        assert_eq!(online_row_height(true), 72.0);

        let standard = online_table_columns(false);
        assert_eq!(standard.quality, Some(104.0));
        assert_eq!(standard.song_min, 220.0);
        assert_eq!(standard.fixed_width_with_gaps(), 384.0);
        assert_eq!(standard.minimum_content_width(), 604.0);
        assert_eq!(standard.column_count(), 7);

        let compact_columns = online_table_columns(true);
        assert_eq!(compact_columns.quality, None);
        assert_eq!(compact_columns.song_min, 160.0);
        assert_eq!(compact_columns.fixed_width_with_gaps(), 272.0);
        assert_eq!(compact_columns.minimum_content_width(), 432.0);
        assert_eq!(compact_columns.column_count(), 6);
    }

    #[test]
    fn online_virtual_rows_layout_and_visible_range() {
        let heights = vec![56.0, 72.0, 56.0];
        let layout = online_rows_layout(&heights, ONLINE_ROW_GAP, 24.0);
        assert_eq!(layout.tops, vec![0.0, 58.0, 132.0]);
        assert_eq!(layout.total_height, 212.0);

        let range = |offset: f32, viewport: f32, overdraw: f32| {
            online_visible_row_range(&heights, &layout, offset, viewport, overdraw)
        };
        assert_eq!(range(0.0, 100.0, 0.0), 0..2);
        assert_eq!(range(70.0, 100.0, 0.0), 1..3);
        assert_eq!(range(-100.0, 100.0, 0.0), 0..1);
        assert_eq!(range(500.0, 100.0, 0.0), 3..3);
        // Overdraw keeps rows above/below the viewport mounted.
        assert_eq!(range(0.0, 100.0, 240.0), 0..3);
        assert_eq!(range(70.0, 100.0, 240.0), 0..3);
        assert_eq!(range(0.0, 0.0, 0.0), 0..0);
        let empty = online_rows_layout(&[], ONLINE_ROW_GAP, 24.0);
        assert_eq!(empty.total_height, 0.0);
        assert_eq!(
            online_visible_row_range(&[], &empty, 0.0, 100.0, 240.0),
            0..0
        );
    }

    #[test]
    fn online_virtual_range_covers_viewport_for_long_lists() {
        let heights: Vec<f32> = (0..1000)
            .map(|index| if index % 7 == 0 { 72.0 } else { 56.0 })
            .collect();
        let layout = online_rows_layout(&heights, ONLINE_ROW_GAP, 24.0);
        assert_eq!(layout.tops.len(), 1000);
        assert!(layout.total_height > 56_000.0);
        let viewport = 600.0;
        let offsets = [
            0.0,
            1.0,
            55.0,
            58.0,
            500.0,
            12_345.0,
            layout.total_height - viewport,
        ];
        for offset in offsets {
            let range = online_visible_row_range(
                &heights,
                &layout,
                offset,
                viewport,
                ONLINE_VIRTUAL_OVERDRAW,
            );
            assert!(!range.is_empty());
            assert!(range.len() <= 30, "range too large: {range:?}");
            let visible_start = offset;
            let visible_end = offset + viewport;
            for (index, height) in heights.iter().enumerate() {
                let top = layout.tops[index];
                let bottom = top + height;
                if bottom > visible_start && top < visible_end {
                    assert!(
                        range.contains(&index),
                        "offset {offset} missing row {index} in {range:?}"
                    );
                }
            }
        }
        assert_eq!(
            online_visible_row_range(
                &heights,
                &layout,
                layout.total_height + 1000.0,
                viewport,
                ONLINE_VIRTUAL_OVERDRAW
            ),
            1000..1000
        );
    }

    fn online_focus_test_rows(count: usize, has_download: bool) -> Vec<OnlineFocusRow> {
        (0..count)
            .map(|index| OnlineFocusRow {
                track_key: format!("demo:{index}"),
                has_download,
            })
            .collect()
    }

    fn online_virtual_focus_test_order(rows: &[OnlineFocusRow]) -> Vec<String> {
        online_focus_order(&OnlineFocusOrderInput {
            plugin_ready: true,
            has_toolbar: true,
            table_visible: true,
            has_selection_row: true,
            rows: rows.to_vec(),
            ..Default::default()
        })
    }

    #[test]
    fn online_tab_focus_from_mounted_to_unmounted_row_reveals_and_mounts() {
        let rows = online_focus_test_rows(150, true);
        let heights = vec![56.0; 150];
        let layout = online_rows_layout(&heights, ONLINE_ROW_GAP, 24.0);
        let order = online_virtual_focus_test_order(&rows);

        // Row 1 is the last row mounted with a 100px viewport and no overdraw;
        // the next Tab step targets row 2's checkbox, which is not mounted yet.
        let current_key = online_focus_row_download_key(&rows[1].track_key);
        let current_index = order.iter().position(|key| key == &current_key).unwrap();
        let next = online_focus_step_index(order.len(), Some(current_index), false).unwrap();
        assert_eq!(order[next], online_focus_row_check_key(&rows[2].track_key));
        let target_row = online_focus_row_index(&order[next], &rows).unwrap();
        assert_eq!(target_row, 2);

        let rows_top = 400.0;
        let viewport_height = 100.0;
        let max_offset = rows_top + layout.total_height - viewport_height;
        let viewport = OnlineRowViewport {
            scroll_offset: 0.0,
            max_offset,
            viewport_height,
            top_inset: 0.0,
            rows_top,
        };
        let initial_range = online_visible_row_range(&heights, &layout, 0.0, viewport_height, 0.0);
        assert_eq!(initial_range, 0..2);
        assert!(
            !online_mounted_row_indices(150, initial_range, None).contains(&target_row),
            "row 2 should be unmounted before the Tab step"
        );

        // The Tab step reveals the target row by scrolling it into the
        // visible band; the mount set then pins and mounts its focus handle.
        let reveal = online_reveal_row_offset(viewport, &layout, &heights, target_row)
            .expect("unmounted target row must produce a reveal offset");
        assert!(reveal > 0.0 && reveal <= max_offset);
        let viewport = OnlineRowViewport {
            scroll_offset: reveal,
            ..viewport
        };
        assert_eq!(
            online_reveal_row_offset(viewport, &layout, &heights, target_row),
            None
        );
        let top = rows_top + layout.tops[target_row];
        let bottom = top + heights[target_row];
        assert!(top >= viewport.scroll_offset + viewport.top_inset);
        assert!(bottom <= viewport.scroll_offset + viewport.viewport_height + 0.001);

        let revealed_range = online_visible_row_range(
            &heights,
            &layout,
            (viewport.scroll_offset - rows_top).max(0.0),
            viewport.viewport_height,
            ONLINE_VIRTUAL_OVERDRAW,
        );
        let mounted = online_mounted_row_indices(150, revealed_range, Some(target_row));
        assert!(mounted.contains(&target_row));
        assert!(mounted.windows(2).all(|pair| pair[0] < pair[1]));

        // Focus keys for all controls in the row resolve to the same row index.
        assert_eq!(
            online_focus_row_index(&online_focus_row_play_key(&rows[2].track_key), &rows),
            Some(2)
        );
        assert_eq!(
            online_focus_row_index(&online_focus_row_download_key(&rows[2].track_key), &rows),
            Some(2)
        );
        assert_eq!(online_focus_row_index(ONLINE_FOCUS_SELECT_ALL, &rows), None);
    }

    #[test]
    fn online_tab_walk_through_long_virtual_list_scrolls_and_keeps_focus_visible() {
        let rows = online_focus_test_rows(150, true);
        let heights: Vec<f32> = (0..150)
            .map(|index| if index % 5 == 0 { 72.0 } else { 56.0 })
            .collect();
        let layout = online_rows_layout(&heights, ONLINE_ROW_GAP, 24.0);
        let order = online_virtual_focus_test_order(&rows);
        let rows_top = 400.0;
        let viewport_height = 600.0;
        let sticky = 32.0;
        let max_offset = rows_top + layout.total_height - viewport_height;
        let mut scroll_offset = 0.0f32;
        let mut current_index = order
            .iter()
            .position(|key| key == ONLINE_FOCUS_QUERY)
            .unwrap();
        let last_index = order
            .iter()
            .position(|key| key == &online_focus_row_download_key(&rows[149].track_key))
            .unwrap();
        let mut scrolled_while_tabbing = false;

        while current_index != last_index {
            let next = online_focus_step_index(order.len(), Some(current_index), false).unwrap();
            let key = &order[next];
            if let Some(row_index) = online_focus_row_index(key, &rows) {
                let viewport = OnlineRowViewport {
                    scroll_offset,
                    max_offset,
                    viewport_height,
                    top_inset: sticky,
                    rows_top,
                };
                if let Some(target) =
                    online_reveal_row_offset(viewport, &layout, &heights, row_index)
                {
                    assert!((target - scroll_offset).abs() > 0.5);
                    scroll_offset = target;
                    scrolled_while_tabbing = true;
                }
                let viewport = OnlineRowViewport {
                    scroll_offset,
                    ..viewport
                };
                // Every focused control ends up visible below the sticky header.
                assert_eq!(
                    online_reveal_row_offset(viewport, &layout, &heights, row_index),
                    None
                );
                let top = rows_top + layout.tops[row_index];
                let bottom = top + heights[row_index];
                assert!(top >= scroll_offset + sticky - 0.001);
                assert!(bottom <= scroll_offset + viewport_height + 0.001);
                let rows_offset = (scroll_offset - rows_top).max(0.0);
                let range = online_visible_row_range(
                    &heights,
                    &layout,
                    rows_offset,
                    viewport_height,
                    ONLINE_VIRTUAL_OVERDRAW,
                );
                let mounted = online_mounted_row_indices(150, range, Some(row_index));
                assert!(mounted.contains(&row_index));
                assert!(mounted.windows(2).all(|pair| pair[0] < pair[1]));
            }
            current_index = next;
        }
        assert_eq!(order[current_index], online_focus_row_download_key(&rows[149].track_key));
        assert!(scrolled_while_tabbing);
        assert!(scroll_offset > 0.0);
    }

    #[test]
    fn online_shift_tab_reverse_step_reveals_row_above_viewport() {
        let rows = online_focus_test_rows(150, true);
        let heights = vec![56.0; 150];
        let layout = online_rows_layout(&heights, ONLINE_ROW_GAP, 24.0);
        let order = online_virtual_focus_test_order(&rows);

        let current_key = online_focus_row_check_key(&rows[30].track_key);
        let current_index = order.iter().position(|key| key == &current_key).unwrap();
        let previous = online_focus_step_index(order.len(), Some(current_index), true).unwrap();
        assert_eq!(
            order[previous],
            online_focus_row_download_key(&rows[29].track_key)
        );
        let target_row = online_focus_row_index(&order[previous], &rows).unwrap();
        assert_eq!(target_row, 29);

        let rows_top = 400.0;
        let viewport_height = 600.0;
        let sticky = 32.0;
        let max_offset = rows_top + layout.total_height - viewport_height;
        // Row 30 starts at the visible band top; row 29 is hidden under it.
        let offset = (rows_top + layout.tops[30] - sticky).max(0.0);
        let viewport = OnlineRowViewport {
            scroll_offset: offset,
            max_offset,
            viewport_height,
            top_inset: sticky,
            rows_top,
        };
        let row29_top = rows_top + layout.tops[29];
        let row29_bottom = row29_top + heights[29];
        assert!(
            row29_bottom <= offset + sticky,
            "row 29 should be above the visible band before Shift+Tab"
        );

        let target = online_reveal_row_offset(viewport, &layout, &heights, target_row)
            .expect("reverse step must scroll the row above back into view");
        assert!(target < offset);
        let viewport = OnlineRowViewport {
            scroll_offset: target,
            ..viewport
        };
        assert_eq!(
            online_reveal_row_offset(viewport, &layout, &heights, target_row),
            None
        );
        assert!(row29_top >= target + sticky);
        assert!(row29_bottom <= target + viewport_height);
        let range = online_visible_row_range(
            &heights,
            &layout,
            (target - rows_top).max(0.0),
            viewport_height,
            ONLINE_VIRTUAL_OVERDRAW,
        );
        assert!(
            online_mounted_row_indices(150, range, Some(target_row)).contains(&target_row)
        );

        // Shift+Tab from the first row checkbox targets a static toolbar control
        // in the top block, not a virtual row.
        let first_check = online_focus_row_check_key(&rows[0].track_key);
        let first_check_index = order.iter().position(|key| key == &first_check).unwrap();
        let previous = online_focus_step_index(order.len(), Some(first_check_index), true).unwrap();
        assert_eq!(order[previous], ONLINE_FOCUS_SELECT_ALL);
        assert_eq!(online_focus_row_index(&order[previous], &rows), None);

        // Wrapping and empty-order guards.
        assert_eq!(online_focus_step_index(order.len(), None, false), Some(0));
        assert_eq!(
            online_focus_step_index(order.len(), None, true),
            Some(order.len() - 1)
        );
        assert_eq!(online_focus_step_index(0, None, false), None);
        assert_eq!(online_focus_step_index(0, None, true), None);
    }

    #[test]
    fn online_paging_keeps_focused_virtual_row_mounted_with_visible_range() {
        let rows = online_focus_test_rows(150, true);
        let heights: Vec<f32> = (0..150)
            .map(|index| if index % 7 == 0 { 72.0 } else { 56.0 })
            .collect();
        let layout = online_rows_layout(&heights, ONLINE_ROW_GAP, 24.0);
        let focus_key = online_focus_row_check_key(&rows[30].track_key);
        assert_eq!(online_focus_row_index(&focus_key, &rows), Some(30));

        let rows_top = 400.0;
        let viewport_height = 600.0;
        let sticky = 32.0;
        let max_offset = rows_top + layout.total_height - viewport_height;
        let row30_offset = (rows_top + layout.tops[30] - sticky - 10.0).max(0.0);
        let viewport = OnlineRowViewport {
            scroll_offset: row30_offset,
            max_offset,
            viewport_height,
            top_inset: sticky,
            rows_top,
        };
        assert_eq!(
            online_reveal_row_offset(viewport, &layout, &heights, 30),
            None
        );

        // PageDown scrolls the page while focus remains pinned to row 30; the
        // focused handle stays mounted even after row 30 leaves the viewport.
        let page_down = keyboard_scroll_target(
            row30_offset,
            max_offset,
            ScrollKey::PageDown,
            viewport_height,
            sticky,
        )
        .unwrap();
        assert!(page_down > row30_offset);
        let down_range = online_visible_row_range(
            &heights,
            &layout,
            (page_down - rows_top).max(0.0),
            viewport_height,
            ONLINE_VIRTUAL_OVERDRAW,
        );
        assert!(!down_range.contains(&30));
        let down_mounted = online_mounted_row_indices(150, down_range.clone(), Some(30));
        assert!(down_mounted.contains(&30));
        for index in down_range {
            assert!(down_mounted.binary_search(&index).is_ok());
        }
        assert!(down_mounted.windows(2).all(|pair| pair[0] < pair[1]));

        // PageUp moves back; End/Home keep the same focus row mounted and all
        // visible rows covered.
        let page_up = keyboard_scroll_target(
            page_down,
            max_offset,
            ScrollKey::PageUp,
            viewport_height,
            sticky,
        )
        .unwrap();
        assert!(page_up < page_down);
        let end = keyboard_scroll_target(
            page_up,
            max_offset,
            ScrollKey::End,
            viewport_height,
            sticky,
        )
        .unwrap();
        assert_eq!(end, max_offset);
        let end_range = online_visible_row_range(
            &heights,
            &layout,
            (end - rows_top).max(0.0),
            viewport_height,
            ONLINE_VIRTUAL_OVERDRAW,
        );
        assert!(!end_range.contains(&30));
        let end_mounted = online_mounted_row_indices(150, end_range.clone(), Some(30));
        assert!(end_mounted.contains(&30));
        for index in end_range {
            assert!(end_mounted.binary_search(&index).is_ok());
        }
        let home = keyboard_scroll_target(
            end,
            max_offset,
            ScrollKey::Home,
            viewport_height,
            sticky,
        )
        .unwrap();
        assert_eq!(home, 0.0);
        assert_eq!(online_focus_row_index(&focus_key, &rows), Some(30));
    }

    #[test]
    fn online_scrolled_out_row_returns_to_viewport_with_focus_retained() {
        let rows = online_focus_test_rows(150, true);
        let heights = vec![56.0; 150];
        let layout = online_rows_layout(&heights, ONLINE_ROW_GAP, 24.0);
        let focus_key = online_focus_row_check_key(&rows[30].track_key);
        let focus_row = online_focus_row_index(&focus_key, &rows).unwrap();
        assert_eq!(focus_row, 30);

        let rows_top = 400.0;
        let viewport_height = 600.0;
        let sticky = 32.0;
        let max_offset = rows_top + layout.total_height - viewport_height;

        // Scroll to the bottom: row 30 is recycled from the visible range.
        let bottom_range = online_visible_row_range(
            &heights,
            &layout,
            (max_offset - rows_top).max(0.0),
            viewport_height,
            ONLINE_VIRTUAL_OVERDRAW,
        );
        assert!(!bottom_range.contains(&focus_row));
        assert!(
            !online_mounted_row_indices(150, bottom_range.clone(), None).contains(&focus_row)
        );
        // Pinning keeps the focused row mounted and its focus key resolvable
        // while offscreen, so GPUI still dispatches Tab/PageDown/Home/End.
        let bottom_mounted =
            online_mounted_row_indices(150, bottom_range, Some(focus_row));
        assert_eq!(
            bottom_mounted.iter().filter(|&&index| index == focus_row).count(),
            1
        );
        assert_eq!(online_focus_row_index(&focus_key, &rows), Some(focus_row));

        // Scroll back to row 30: it returns inside the visible range, is
        // mounted exactly once at its layout position, and keeps the same
        // focus key (so its 1px accent ring renders again).
        let back_offset = (rows_top + layout.tops[focus_row] - sticky - 10.0).max(0.0);
        let viewport = OnlineRowViewport {
            scroll_offset: back_offset,
            max_offset,
            viewport_height,
            top_inset: sticky,
            rows_top,
        };
        let reveal = online_reveal_row_offset(viewport, &layout, &heights, focus_row);
        let settled_offset = reveal.unwrap_or(back_offset);
        let back_range = online_visible_row_range(
            &heights,
            &layout,
            (settled_offset - rows_top).max(0.0),
            viewport_height,
            ONLINE_VIRTUAL_OVERDRAW,
        );
        assert!(back_range.contains(&focus_row));
        let back_mounted =
            online_mounted_row_indices(150, back_range, Some(focus_row));
        assert_eq!(
            back_mounted.iter().filter(|&&index| index == focus_row).count(),
            1
        );
        assert_eq!(online_focus_row_index(&focus_key, &rows), Some(focus_row));
        assert_eq!(
            layout.tops[focus_row + 1] - layout.tops[focus_row],
            heights[focus_row] + ONLINE_ROW_GAP
        );
    }

    #[test]
    fn online_reveal_row_offset_clamps_and_validates_geometry() {
        let heights = vec![56.0, 72.0, 56.0];
        let layout = online_rows_layout(&heights, ONLINE_ROW_GAP, 24.0);
        let rows_top = 40.0;
        let viewport_height = 150.0;
        let sticky = 32.0;
        let max_offset = rows_top + layout.total_height - viewport_height;

        // Row 0 is fully inside the visible band.
        let viewport = OnlineRowViewport {
            scroll_offset: 0.0,
            max_offset,
            viewport_height,
            top_inset: sticky,
            rows_top,
        };
        assert_eq!(online_reveal_row_offset(viewport, &layout, &heights, 0), None);

        // Row 1 (72px failed row) extends below the viewport -> align its bottom.
        let reveal = online_reveal_row_offset(viewport, &layout, &heights, 1).unwrap();
        assert_eq!(reveal, rows_top + layout.tops[1] + heights[1] - viewport_height);
        let revealed = OnlineRowViewport {
            scroll_offset: reveal,
            ..viewport
        };
        assert_eq!(
            online_reveal_row_offset(revealed, &layout, &heights, 1),
            None
        );

        // Row above the visible band -> align its top below the sticky header.
        let lower = OnlineRowViewport {
            scroll_offset: 120.0,
            ..viewport
        };
        let reveal = online_reveal_row_offset(lower, &layout, &heights, 0).unwrap();
        assert_eq!(reveal, (rows_top - sticky).max(0.0));

        // Clamp to the scrollable range.
        let short = OnlineRowViewport {
            scroll_offset: 0.0,
            max_offset: 10.0,
            ..viewport
        };
        assert_eq!(
            online_reveal_row_offset(short, &layout, &heights, 2),
            Some(10.0)
        );

        // Out-of-range rows and unusable geometry are ignored.
        assert_eq!(online_reveal_row_offset(viewport, &layout, &heights, 3), None);
        let zero = OnlineRowViewport {
            viewport_height: 0.0,
            ..viewport
        };
        assert_eq!(online_reveal_row_offset(zero, &layout, &heights, 1), None);
        let nan_top = OnlineRowViewport {
            rows_top: f32::NAN,
            ..viewport
        };
        assert_eq!(online_reveal_row_offset(nan_top, &layout, &heights, 1), None);
    }

    #[test]
    fn online_reveal_rect_offset_reveals_static_controls_below_sticky_header() {
        let viewport = OnlineRowViewport {
            scroll_offset: 500.0,
            max_offset: 1200.0,
            viewport_height: 400.0,
            top_inset: 32.0,
            rows_top: 400.0,
        };
        // Off-screen control above the viewport aligns just below the sticky
        // table header (context top 532).
        assert_eq!(
            online_reveal_rect_offset(viewport, 120.0, 40.0),
            Some(88.0)
        );
        // A control partially covered by the sticky header is revealed too.
        assert_eq!(
            online_reveal_rect_offset(viewport, 510.0, 40.0),
            Some(478.0)
        );
        // Off-screen control below the viewport aligns its bottom edge.
        assert_eq!(
            online_reveal_rect_offset(viewport, 1100.0, 40.0),
            Some(740.0)
        );
        // Already fully visible controls do not scroll.
        assert_eq!(online_reveal_rect_offset(viewport, 532.0, 40.0), None);
        assert_eq!(online_reveal_rect_offset(viewport, 860.0, 40.0), None);
        // Clamp to the scrollable range.
        let short = OnlineRowViewport {
            max_offset: 100.0,
            ..viewport
        };
        assert_eq!(
            online_reveal_rect_offset(short, 1100.0, 40.0),
            Some(100.0)
        );
        assert_eq!(
            online_reveal_rect_offset(short, 12.0, 40.0),
            Some(0.0)
        );
        // Unusable geometry is ignored.
        assert_eq!(
            online_reveal_rect_offset(viewport, f32::NAN, 40.0),
            None
        );
        assert_eq!(
            online_reveal_rect_offset(viewport, 600.0, f32::NAN),
            None
        );
        let zero = OnlineRowViewport {
            viewport_height: 0.0,
            ..viewport
        };
        assert_eq!(online_reveal_rect_offset(zero, 120.0, 40.0), None);
    }

    #[test]
    fn online_focus_outer_rect_includes_border_box_and_accent_ring() {
        // The measurement canvas lives in the padding box, inset 1px from the
        // control's 1px border. Expand back to the border box so both border
        // rows remain inside the revealed band.
        let border_box = online_focus_outer_rect(1101.0, 32.0, 0.0);
        assert_eq!(border_box, OnlineFocusRect { top: 1100.0, height: 34.0 });
        let query = online_focus_outer_rect(42.0, 38.0, 0.0);
        assert_eq!(query, OnlineFocusRect { top: 41.0, height: 40.0 });

        // Primary accent buttons draw their outer 1px focus ring outside the
        // border box, so their measurement reserves one more pixel per side.
        let primary = online_focus_outer_rect(42.0, 38.0, ONLINE_PRIMARY_FOCUS_RING_OUTSET);
        assert_eq!(primary, OnlineFocusRect { top: 40.0, height: 42.0 });
        assert_eq!(
            online_focus_outer_rect(42.0, 38.0, f32::NAN),
            OnlineFocusRect { top: 41.0, height: 40.0 }
        );
    }

    #[test]
    fn online_focus_reveal_top_inset_tracks_sticky_header_and_flow_shadow() {
        // Sticky table header behavior is unchanged whether scrolled or not.
        assert_eq!(online_focus_reveal_top_inset(32.0, false), 32.0);
        assert_eq!(online_focus_reveal_top_inset(32.0, true), 32.0);
        // Flow viewports have no sticky header, but scroll_shadow_top paints
        // over the first 6px of the viewport once the page is scrolled.
        assert_eq!(
            online_focus_reveal_top_inset(0.0, true),
            STICKY_SHADOW_HEIGHT
        );
        assert_eq!(online_focus_reveal_top_inset(0.0, false), 0.0);
        // Unusable sticky values fall back to the scroll-shadow band.
        assert_eq!(
            online_focus_reveal_top_inset(f32::NAN, true),
            STICKY_SHADOW_HEIGHT
        );
        assert_eq!(online_focus_reveal_top_inset(-4.0, false), 0.0);
    }

    #[test]
    fn online_reveal_rect_offset_clears_flow_shadow_and_keeps_rings_inside_viewport() {
        let flow = OnlineRowViewport {
            scroll_offset: 500.0,
            max_offset: 1200.0,
            viewport_height: 400.0,
            top_inset: online_focus_reveal_top_inset(0.0, true),
            rows_top: 400.0,
        };
        assert_eq!(flow.top_inset, STICKY_SHADOW_HEIGHT);

        // Control above the viewport aligns below the 6px flow top shadow and
        // is fully visible afterwards (no repeated reveal).
        assert_eq!(online_reveal_rect_offset(flow, 120.0, 40.0), Some(114.0));
        let revealed = OnlineRowViewport {
            scroll_offset: 114.0,
            ..flow
        };
        assert_eq!(online_reveal_rect_offset(revealed, 120.0, 40.0), None);
        assert!(120.0 >= revealed.scroll_offset + revealed.top_inset);
        assert!(160.0 <= revealed.scroll_offset + revealed.viewport_height);

        // A control partially covered by the top shadow is revealed even though
        // it is already inside the viewport.
        assert_eq!(online_reveal_rect_offset(flow, 503.0, 40.0), Some(497.0));

        // OBS-1: revealing downward must align the full border box, not the
        // padding box inside the 1px focus-ring border. The naive padding-box
        // target leaves the bottom border row one pixel outside the viewport.
        let outer = online_focus_outer_rect(1101.0, 32.0, 0.0);
        let naive = online_reveal_rect_offset(flow, 1101.0, 32.0).unwrap();
        let target = online_reveal_rect_offset(flow, outer.top, outer.height).unwrap();
        assert_eq!(naive, 733.0);
        assert_eq!(target, 734.0);
        assert!(outer.top + outer.height > naive + flow.viewport_height);
        assert_eq!(
            outer.top + outer.height,
            target + flow.viewport_height
        );

        // A primary accent button reserves its 1px outer focus ring too.
        let primary = online_focus_outer_rect(
            1101.0,
            32.0,
            ONLINE_PRIMARY_FOCUS_RING_OUTSET,
        );
        assert_eq!(primary.top, 1099.0);
        assert_eq!(primary.height, 36.0);
        let primary_target =
            online_reveal_rect_offset(flow, primary.top, primary.height).unwrap();
        assert_eq!(primary_target, 735.0);
        assert_eq!(
            primary.top + primary.height,
            primary_target + flow.viewport_height
        );

        // Max-scroll clamping keeps edge controls fully inside the viewport.
        let short = OnlineRowViewport {
            max_offset: 100.0,
            ..flow
        };
        assert_eq!(
            online_reveal_rect_offset(short, 466.0, 34.0),
            Some(100.0)
        );
        assert_eq!(
            online_reveal_rect_offset(short, 3.0, 40.0),
            Some(0.0)
        );
        let top = OnlineRowViewport {
            scroll_offset: 0.0,
            max_offset: 100.0,
            viewport_height: 400.0,
            top_inset: online_focus_reveal_top_inset(0.0, false),
            rows_top: 400.0,
        };
        assert_eq!(online_reveal_rect_offset(top, 3.0, 40.0), None);

        // Sticky-header reveal keeps its existing 32px visible-band top.
        let sticky = OnlineRowViewport {
            top_inset: online_focus_reveal_top_inset(32.0, true),
            ..flow
        };
        assert_eq!(online_reveal_rect_offset(sticky, 120.0, 40.0), Some(88.0));
    }

    #[test]
    fn online_20_row_focus_walk_reveals_rows_and_wraps() {
        let rows = online_focus_test_rows(20, true);
        assert!(!should_virtualize_rows(rows.len()));
        assert!(should_virtualize_rows(150));
        let heights = vec![56.0; 20];
        let layout = online_rows_layout(&heights, ONLINE_ROW_GAP, 24.0);
        let order = online_virtual_focus_test_order(&rows);
        assert_eq!(
            online_focus_reveal_kind(ONLINE_FOCUS_QUERY, &rows),
            OnlineFocusRevealKind::StaticControl
        );
        assert_eq!(
            online_focus_reveal_kind(ONLINE_FOCUS_SELECT_ALL, &rows),
            OnlineFocusRevealKind::SelectAllHeader
        );
        assert_eq!(
            online_focus_reveal_kind(&online_focus_row_download_key(&rows[19].track_key), &rows),
            OnlineFocusRevealKind::Row(19)
        );

        let rows_top = 400.0;
        let viewport_height = 300.0;
        let sticky = 32.0;
        let max_offset = rows_top + layout.total_height - viewport_height;
        let mut scroll_offset = 0.0f32;
        let last_index = order
            .iter()
            .position(|key| key == &online_focus_row_download_key(&rows[19].track_key))
            .unwrap();
        let mut current_index = order
            .iter()
            .position(|key| key == ONLINE_FOCUS_QUERY)
            .unwrap();
        let mut scrolled_while_tabbing = false;
        while current_index != last_index {
            let next = online_focus_step_index(order.len(), Some(current_index), false).unwrap();
            let key = &order[next];
            if let OnlineFocusRevealKind::Row(row_index) =
                online_focus_reveal_kind(key, &rows)
            {
                let viewport = OnlineRowViewport {
                    scroll_offset,
                    max_offset,
                    viewport_height,
                    top_inset: sticky,
                    rows_top,
                };
                if let Some(target) =
                    online_reveal_row_offset(viewport, &layout, &heights, row_index)
                {
                    assert!((target - scroll_offset).abs() > 0.5);
                    scroll_offset = target;
                    scrolled_while_tabbing = true;
                }
                let viewport = OnlineRowViewport {
                    scroll_offset,
                    ..viewport
                };
                assert_eq!(
                    online_reveal_row_offset(viewport, &layout, &heights, row_index),
                    None
                );
                let top = rows_top + layout.tops[row_index];
                let bottom = top + heights[row_index];
                assert!(top >= scroll_offset + sticky - 0.001);
                assert!(bottom <= scroll_offset + viewport_height + 0.001);
            }
            current_index = next;
        }
        assert!(scrolled_while_tabbing);
        assert!(scroll_offset > 0.0);

        // Wrapping from the last row back to the first control is preserved.
        let wrapped = online_focus_step_index(order.len(), Some(current_index), false).unwrap();
        assert_eq!(order[wrapped], ONLINE_FOCUS_QUERY);
        let first_row_check = online_focus_row_check_key(&rows[0].track_key);
        let first_row_index = order.iter().position(|key| key == &first_row_check).unwrap();
        let previous = online_focus_step_index(order.len(), Some(first_row_index), true).unwrap();
        assert_eq!(order[previous], ONLINE_FOCUS_SELECT_ALL);
        assert_eq!(
            online_focus_reveal_kind(&order[previous], &rows),
            OnlineFocusRevealKind::SelectAllHeader
        );
    }

    #[test]
    fn pending_scroll_restore_waits_for_target_page_layout_before_clamping() {
        let songs_key = ScrollMemoryKey::Library(LibraryTab::Songs);
        let mut pending = Some(PendingScrollRestore {
            key: songs_key.clone(),
            target: 2000.0,
            created_generation: 7,
            wait_ticks: 0,
        });

        // Same-tick restore after leaving a short page: the outgoing page's
        // max_offset (0) must not overwrite the seeded target or clear pending.
        assert_eq!(
            step_main_scroll_restore(&mut pending, &songs_key, 7, 600.0, 0.0),
            MainScrollRestoreStep::Waiting
        );
        assert_eq!(pending.as_ref().map(|restore| restore.target), Some(2000.0));

        // The target page's first prepaint advances the generation and exposes
        // the new content height; only now is the target clamped.
        assert_eq!(
            step_main_scroll_restore(&mut pending, &songs_key, 8, 600.0, 4000.0),
            MainScrollRestoreStep::Apply(2000.0)
        );
        assert!(pending.is_none());

        // A restored target beyond the new content clamps to the new max, not
        // to the previous page.
        let mut clamped = Some(PendingScrollRestore {
            key: songs_key.clone(),
            target: 2000.0,
            created_generation: 10,
            wait_ticks: 0,
        });
        assert_eq!(
            step_main_scroll_restore(&mut clamped, &songs_key, 10, 600.0, 0.0),
            MainScrollRestoreStep::Waiting
        );
        assert_eq!(
            step_main_scroll_restore(&mut clamped, &songs_key, 11, 600.0, 800.0),
            MainScrollRestoreStep::Apply(800.0)
        );
        assert!(clamped.is_none());
    }

    #[test]
    fn pending_scroll_restore_covers_layout_change_and_cancellation() {
        // preserve_main_scroll_for_layout_change: same key, wait for the
        // post-change prepaint before clamping against the resized content.
        let key = ScrollMemoryKey::Home;
        let mut pending = Some(PendingScrollRestore {
            key: key.clone(),
            target: 900.0,
            created_generation: 4,
            wait_ticks: 0,
        });
        assert_eq!(
            step_main_scroll_restore(&mut pending, &key, 4, 600.0, 900.0),
            MainScrollRestoreStep::Waiting
        );
        assert_eq!(
            step_main_scroll_restore(&mut pending, &key, 5, 600.0, 500.0),
            MainScrollRestoreStep::Apply(500.0)
        );
        assert!(pending.is_none());
        assert_eq!(
            step_main_scroll_restore(
                &mut pending,
                &key,
                6,
                600.0,
                500.0
            ),
            MainScrollRestoreStep::Idle
        );

        // Switching the memory key cancels an obsolete restore.
        let mut stale = Some(PendingScrollRestore {
            key: key.clone(),
            target: 900.0,
            created_generation: 4,
            wait_ticks: 0,
        });
        assert_eq!(
            step_main_scroll_restore(&mut stale, &ScrollMemoryKey::Search, 5, 600.0, 900.0),
            MainScrollRestoreStep::Cancelled
        );
        assert!(stale.is_none());

        // A background/minimized switch can tick many times before the target
        // page prepaints; waiting must not time out and drop the restore.
        let mut hidden = Some(PendingScrollRestore {
            key: key.clone(),
            target: 900.0,
            created_generation: 4,
            wait_ticks: MAIN_SCROLL_RESTORE_MAX_WAIT_TICKS,
        });
        assert_eq!(
            step_main_scroll_restore(&mut hidden, &key, 4, 600.0, 0.0),
            MainScrollRestoreStep::Waiting
        );
        assert!(hidden.is_some());
        assert_eq!(
            step_main_scroll_restore(&mut hidden, &key, 5, 600.0, 900.0),
            MainScrollRestoreStep::Apply(900.0)
        );

        // If the target page prepaints but never produces a usable viewport,
        // give up after the bounded post-layout wait.
        let mut stalled = Some(PendingScrollRestore {
            key: key.clone(),
            target: 900.0,
            created_generation: 4,
            wait_ticks: MAIN_SCROLL_RESTORE_MAX_WAIT_TICKS,
        });
        assert_eq!(
            step_main_scroll_restore(&mut stalled, &key, 5, 0.0, 900.0),
            MainScrollRestoreStep::Cancelled
        );
        assert!(stalled.is_none());
    }

    #[test]
    fn scrollbar_thumb_and_drag_geometry() {
        // Content shorter than the viewport draws no thumb.
        assert_eq!(scrollbar_thumb_geometry(400.0, 400.0, 0.0, 4.0), None);
        assert_eq!(scrollbar_thumb_geometry(400.0, 200.0, 0.0, 4.0), None);
        // Thumb height = vp^2 / content, min 32, at top.
        let (top, h) = scrollbar_thumb_geometry(400.0, 800.0, 0.0, 4.0).unwrap();
        assert_eq!(top, 4.0);
        assert_eq!(h, 200.0);
        // At max offset the thumb sits at the bottom of the track.
        let (top, _) = scrollbar_thumb_geometry(400.0, 800.0, 400.0, 4.0).unwrap();
        assert!((top + h - (400.0 - 4.0)).abs() < 0.01);
        // Very long content clamps thumb to the 32px minimum.
        let (_, h) = scrollbar_thumb_geometry(400.0, 100_000.0, 0.0, 4.0).unwrap();
        assert_eq!(h, 32.0);
        // Drag mapping round-trips the grab offset.
        let dragged = scrollbar_drag_offset(204.0, 100.0, 400.0, 800.0, 50.0, 4.0).unwrap();
        assert!(dragged > 0.0 && dragged < 400.0);
        assert_eq!(
            scrollbar_drag_offset(204.0, 100.0, 400.0, 400.0, 50.0, 4.0),
            None
        );
    }

    #[test]
    fn sticky_header_pins_once_scrolled_past_its_content_top() {
        assert!(!sticky_header_is_pinned(120.0, 0.0));
        assert!(!sticky_header_is_pinned(120.0, 60.0));
        assert!(sticky_header_is_pinned(120.0, 120.0));
        assert!(sticky_header_is_pinned(120.0, 300.0));
        assert!(!sticky_header_is_pinned(0.0, 0.0));
        assert_eq!(offset_from_scroll_y(-80.0), 80.0);
        assert_eq!(offset_from_scroll_y(20.0), 0.0);
        assert_eq!(offset_from_scroll_y(f32::NAN), 0.0);
    }
}
