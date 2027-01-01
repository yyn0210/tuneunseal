//! GPUI root view and application controller for TuneUnseal.

use crate::platform::{self, SystemAction, SystemIntegration};
use crate::state::*;
use crate::theme::{theme, ui_font, ThemeColors};
use crate::views::scroll::{MainScrollBackend, ScrollbarDrag, ScrollbarUiState};
use crate::widgets::{TextArea, TextInput};
use gpui::{
    div, prelude::*, px, size, Context, Entity, ExternalPaths, FocusHandle, Focusable, KeyDownEvent,
    Pixels, Render, ScrollHandle, Size, UniformListScrollHandle, Window,
};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tuneunseal_core::download;
use tuneunseal_core::library::{self, ScanReport};
use tuneunseal_core::m3u;
use tuneunseal_core::model::{sanitize_session, SessionState};
use tuneunseal_core::online::{
    self, OnlineConfig, OnlineSearchEvent, OnlineSearchOptions, OnlineSearchResult,
    OnlineSourceError, OnlineTrack,
};
use tuneunseal_core::playlist::{self, search_tracks};
use tuneunseal_core::plugins::{
    validate_grant_directory, AuditEntry, AuditLog, ConfigFieldKind,
    FileGrant, GrantMode, InstalledPlugin, PathKind, PermissionPrompter, PermissionRequest,
    PluginConfigStore, PluginGrants, PluginManager, PluginManifest, PluginPermissionStore,
    PluginRuntime, UiPlacement, CAPABILITY_ONLINE_SEARCH, CAPABILITY_UI,
};
use serde_json::{json, Value};
use tuneunseal_core::store::Store;
use tuneunseal_core::tags::{self, TrackTagEdit};
use tuneunseal_core::update::{
    self, InstallConfirmation, SystemLauncher, UpdateCheck,
};
use tuneunseal_core::{
    LibraryData, Playlist, Settings, Track, UpdateManifest, APP_VERSION,
};
use crate::legal::{self, LegalDoc};
use gpui::ClipboardItem;
use tuneunseal_player::{Engine, EngineSnapshot};

/// Background task results delivered back to the UI thread.
pub enum AppEvent {
    ScanCancelled,
    ScanFinished { root: PathBuf, report: ScanReport },
    ImportFinished {
        roots: Vec<PathBuf>,
        tracks: Vec<Track>,
        skipped: usize,
        errors: Vec<String>,
    },
    RescanFinished { library: LibraryData, report: ScanReport },
    TagEditFinished { track_id: String, result: Result<TrackTagEdit, String> },
    M3uImportCancelled,
    M3uImportFinished { result: Result<m3u::M3uImportPrepared, String> },
    M3uExportFinished { result: Result<Option<PathBuf>, String> },
    OnlineSourceFinished {
        search_id: u64,
        source_id: String,
        rows: Vec<OnlineTrack>,
        error: Option<String>,
    },
    OnlineSearchDone {
        search_id: u64,
        result: OnlineSearchResult,
    },
    OnlineAudioReady {
        search_id: u64,
        track_key: String,
        track: OnlineTrack,
        result: Result<PathBuf, String>,
    },
    OnlineDownloadFinished {
        search_id: u64,
        batch: bool,
        track_key: String,
        result: Result<download::DownloadOutcome, String>,
    },
    OnlineBatchDownloadFinished {
        success: usize,
        failure: usize,
        cover_warnings: usize,
        first_cover_warning: Option<String>,
        first_error: Option<String>,
    },
    DownloadDirPicked {
        path: Option<PathBuf>,
    },
    UpdateChecked { result: Result<UpdateCheck, String> },
    UpdateDownloaded { manifest: UpdateManifest, result: Result<PathBuf, String> },
    UpdateInstallFinished { version: String, path: PathBuf, result: Result<(), String> },
    PluginInstallCancelled,
    PluginPreviewFinished {
        package_path: PathBuf,
        result: Result<PluginManifest, String>,
    },
    PluginInstallFinished {
        package_path: PathBuf,
        allow_overwrite: bool,
        grants: Option<PluginGrants>,
        grants_customized: bool,
        result: Result<PluginManifest, String>,
    },
    PluginPermissionPrompt {
        request: PermissionRequest,
        reply: mpsc::SyncSender<bool>,
    },
    PluginDirPicked {
        target: PluginDirTarget,
        result: Result<Option<PathBuf>, String>,
    },
    PluginConfigPickFinished {
        plugin_id: String,
        field: String,
        path: Option<PathBuf>,
    },
    PluginActionFinished {
        result: PluginActionResult,
    },
}

fn duplicate_installed_plugin_id(message: &str) -> Option<String> {
    let rest = message.strip_prefix("插件 ")?;
    let (id, _) = rest.split_once(" 已安装；如需覆盖请确认")?;
    if id.is_empty() {
        None
    } else {
        Some(id.to_string())
    }
}

/// Count invalid plugin directories that still declare the `online-search`
/// capability in their raw `plugin.json`; unrelated broken plugins do not
/// count as online-search plugins for the availability state panel.
fn count_invalid_online_plugins(plugins: &[InstalledPlugin]) -> usize {
    plugins
        .iter()
        .filter(|plugin| !plugin.is_valid())
        .filter(|plugin| {
            std::fs::read_to_string(plugin.dir.join("plugin.json"))
                .map(|text| manifest_text_may_be_online_search(&text))
                .unwrap_or(false)
        })
        .count()
}

/// Root application view held by the GPUI window.
pub struct TuneUnsealApp {
    pub(crate) store: Store,
    pub(crate) library: LibraryData,
    pub(crate) playlists: Vec<Playlist>,
    pub(crate) favorites: Vec<String>,
    pub(crate) history: Vec<String>,
    pub(crate) settings: Settings,
    pub(crate) engine: Engine,
    pub(crate) snapshot: EngineSnapshot,
    pub(crate) spectrum: [f32; 32],
    pub(crate) queue_items: Vec<tuneunseal_core::QueueItem>,
    pub(crate) view: View,
    pub(crate) nav_history: Vec<View>,
    pub(crate) nav_pos: usize,
    pub(crate) sidebar_collapsed: bool,
    pub(crate) drawer: Option<DrawerTab>,
    pub(crate) library_tab: LibraryTab,
    pub(crate) search_input: Entity<TextInput>,
    pub(crate) last_search_text: String,
    pub(crate) online_query_input: Entity<TextInput>,
    pub(crate) online_filter_input: Entity<TextInput>,
    pub(crate) online_filter_text: String,
    pub(crate) online_searching: bool,
    pub(crate) online_search_id: u64,
    pub(crate) online_search_query: String,
    pub(crate) online_search_sources: Vec<String>,
    pub(crate) online_done_sources: Vec<String>,
    pub(crate) online_preview: Vec<OnlineTrack>,
    pub(crate) online_results: Vec<OnlineTrack>,
    pub(crate) online_errors: Vec<OnlineSourceError>,
    pub(crate) online_show_hidden: bool,
    pub(crate) online_audio_downloading: Option<String>,
    pub(crate) online_selected_tracks: BTreeSet<String>,
    pub(crate) online_download_states: BTreeMap<String, OnlineDownloadState>,
    pub(crate) online_download_in_flight: BTreeSet<String>,
    pub(crate) online_settings_expanded: bool,
    pub(crate) online_errors_expanded: Option<bool>,
    pub(crate) online_focus_handles: RefCell<BTreeMap<String, FocusHandle>>,
    /// Content-relative bounds of measured static online-search controls,
    /// refreshed every prepaint so keyboard focus can reveal off-screen
    /// controls without a per-frame layout query.
    pub(crate) online_focus_rects:
        std::rc::Rc<RefCell<BTreeMap<String, OnlineFocusRect>>>,
    pub(crate) online_invalid_plugins: usize,
    pub(crate) download_dir_picking: bool,
    pub(crate) playlist_name_input: Entity<TextInput>,
    pub(crate) update_url_input: Entity<TextInput>,
    pub(crate) tag_title_input: Entity<TextInput>,
    pub(crate) tag_artist_input: Entity<TextInput>,
    pub(crate) tag_album_input: Entity<TextInput>,
    pub(crate) tag_lyrics_input: Entity<TextArea>,
    pub(crate) lyric_offsets: BTreeMap<String, i64>,
    pub(crate) lyrics_scroll: ScrollHandle,
    pub(crate) lyrics_last_active: Cell<Option<usize>>,
    pub(crate) modal: Option<Modal>,
    pub(crate) modal_error: Option<String>,
    pub(crate) tag_saving: bool,
    pub(crate) status_message: Option<StatusMessage>,
    pub(crate) scanning: bool,
    pub(crate) m3u_importing: bool,
    pub(crate) m3u_exporting: bool,
    pub(crate) update_state: UpdateUiState,
    pub(crate) update_task_running: bool,
    pub(crate) plugins: Vec<InstalledPlugin>,
    pub(crate) plugin_installing: bool,
    pub(crate) pending_plugin_overwrite: Option<PendingPluginOverwrite>,
    pub(crate) pending_plugin_uninstall: Option<String>,
    pub(crate) plugin_install_wizard: Option<PluginInstallWizard>,
    pub(crate) plugin_config_drafts: BTreeMap<String, PluginConfigDraft>,
    pub(crate) plugin_config_inputs: BTreeMap<(String, String), Entity<TextInput>>,
    pub(crate) plugin_grants: BTreeMap<String, PluginGrants>,
    pub(crate) plugin_secret_keys: BTreeMap<String, Vec<String>>,
    pub(crate) plugin_audit: Vec<AuditEntry>,
    pub(crate) pending_plugin_permission: Option<PendingPluginPermission>,
    pub(crate) pending_plugin_action: Option<(String, String)>,
    pub(crate) plugin_action_result: Option<PluginActionResult>,
    pub(crate) plugin_action_running: bool,
    pub(crate) system: Option<SystemIntegration>,
    pub(crate) root_focus: FocusHandle,
    pub(crate) window_maximized: bool,
    pub(crate) ui_mode: ModeState,
    pub(crate) full_min_size: (f32, f32),
    pub(crate) immersive_scroll: ScrollHandle,
    pub(crate) immersive_last_active: Cell<Option<usize>>,
    pub(crate) immersive_center_pending: Cell<bool>,
    pub(crate) scroll_memory: ScrollMemory,
    pub(crate) scroll_key: ScrollMemoryKey,
    pub(crate) pending_scroll_restore: Option<PendingScrollRestore>,
    /// Incremented by the prepaint probe placed after the active main scroll
    /// container, after GPUI has updated that handle's bounds/max_offset.
    pub(crate) main_scroll_layout_generation: std::rc::Rc<Cell<u64>>,
    pub(crate) main_scroll: ScrollHandle,
    pub(crate) main_uniform_scroll: UniformListScrollHandle,
    pub(crate) sidebar_scroll: ScrollHandle,
    pub(crate) queue_scroll: ScrollHandle,
    pub(crate) plugin_output_scroll: ScrollHandle,
    pub(crate) modal_scroll: ScrollHandle,
    pub(crate) scrollbar_ui: BTreeMap<ScrollRegion, ScrollbarUiState>,
    pub(crate) scrollbar_drag: Option<ScrollbarDrag>,
    /// True while a progress/volume/EQ slider is being dragged (§12.7):
    /// wheel scrolling is suppressed until the button is released.
    pub(crate) slider_dragging: bool,
    pub(crate) main_scroll_backend: Cell<MainScrollBackend>,
    pub(crate) main_sticky_height: Cell<f32>,
    pub(crate) last_pinned_state: Cell<bool>,
    pub(crate) last_scroll_tick: Instant,
    pub(crate) last_modal_state: Option<Modal>,
    pub(crate) rendered_modal: Option<Modal>,
    pub(crate) pending_sidebar_reveal: Cell<bool>,
    pub(crate) online_top_block_height: std::rc::Rc<Cell<f32>>,
    /// Content-relative Y of the online result rows area (measured in prepaint),
    /// or NaN while unknown. Used to pick the visible row range without waiting
    /// for the top block to settle.
    pub(crate) online_rows_top: std::rc::Rc<Cell<f32>>,
    pending_restore_maximize: Option<(f32, f32)>,
    quitting_flag: Arc<AtomicBool>,
    close_to_tray_flag: Arc<AtomicBool>,
    events_tx: mpsc::Sender<AppEvent>,
    events_rx: mpsc::Receiver<AppEvent>,
    last_engine_error: Option<String>,
    auto_check_started: bool,
    session_dirty: bool,
    session_finalized: bool,
    last_session_save: Instant,
    last_saved_position_ms: u64,
}

fn make_input(
    cx: &mut Context<TuneUnsealApp>,
    placeholder: &str,
    initial: &str,
    colors: &ThemeColors,
) -> Entity<TextInput> {
    cx.new(|cx| {
        TextInput::new(
            cx,
            placeholder,
            initial,
            px(14.),
            colors.text,
            colors.muted,
            colors.accent,
            colors.accent_border,
        )
    })
}

fn make_text_area(
    cx: &mut Context<TuneUnsealApp>,
    placeholder: &str,
    colors: &ThemeColors,
) -> Entity<TextArea> {
    cx.new(|cx| {
        TextArea::new(
            cx,
            placeholder,
            "",
            px(14.),
            colors.text,
            colors.muted,
            colors.accent,
            colors.accent_border,
        )
    })
}

fn capture_saved_window(window: &Window) -> SavedFullWindow {
    let bounds = window.window_bounds().get_bounds();
    SavedFullWindow {
        bounds: WindowRect::new(
            f32::from(bounds.origin.x),
            f32::from(bounds.origin.y),
            f32::from(bounds.size.width),
            f32::from(bounds.size.height),
        ),
        maximized: window.is_maximized(),
    }
}

fn json_value_display(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        other => other.to_string(),
    }
}

/// Reveal a file in the operating system file manager.
fn reveal_path_in_file_manager(path: &std::path::Path) {
    #[cfg(windows)]
    {
        let arg = format!("/select,{}", path.display());
        let _ = std::process::Command::new("explorer").arg(arg).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let dir = path.parent().unwrap_or(path);
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}

/// Open a directory in the operating system file manager.
fn open_path_in_file_manager(path: &std::path::Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

impl TuneUnsealApp {
    pub fn new(cx: &mut Context<Self>, window: &mut Window, min_size: Size<Pixels>) -> Self {
        let store = Store::app_defaults().unwrap_or_else(|_| {
            let base = std::env::temp_dir().join("TuneUnseal");
            Store::new(base.join("data"), base.join("cache"))
        });
        let _ = store.ensure_dirs();
        let settings = store.load_settings();
        let library = store.load_library();
        let playlists = store.load_playlists();
        let favorites = store.load_favorites();
        let history = store.load_history();
        let plugins = PluginManager::new(store.data_dir()).scan(&settings);
        let lyric_offsets = store.load_lyric_offsets();
        let restored_session = sanitize_session(store.load_session(), |path| path.is_file());
        let engine = Engine::spawn_with_speed(
            settings.volume,
            settings.muted,
            settings.play_mode,
            settings.dsp(),
            settings.playback_speed,
        );
        if let Some(index) = restored_session.current_index {
            engine.restore_queue(
                restored_session.queue.clone(),
                index,
                Duration::from_millis(restored_session.position_ms),
            );
        }
        let queue_items = restored_session.queue.clone();
        let last_saved_position_ms = restored_session.position_ms;
        let snapshot = engine.snapshot();
        let spectrum = engine.spectrum();
        let colors = theme(settings.theme);
        let search_input = make_input(cx, "搜索歌曲、歌手或专辑", "", &colors);
        let online_query_input = make_input(
            cx,
            "输入歌名 / 歌手，回车或点「搜索」",
            "",
            &colors,
        );
        let online_filter_input = make_input(
            cx,
            "筛选：空格分隔多词，支持 歌名: / 歌手: / 专辑:",
            "",
            &colors,
        );
        let playlist_name_input = make_input(cx, "输入歌单名称", "", &colors);
        let update_url_input = make_input(cx, "更新清单地址（仅支持 HTTPS）", &settings.update_url, &colors);
        let tag_title_input = make_input(cx, "标题", "", &colors);
        let tag_artist_input = make_input(cx, "歌手", "", &colors);
        let tag_album_input = make_input(cx, "专辑", "", &colors);
        let tag_lyrics_input = make_text_area(cx, "歌词（LRC 文本，可留空）", &colors);

        let quitting_flag = Arc::new(AtomicBool::new(false));
        let close_to_tray_flag = Arc::new(AtomicBool::new(settings.close_to_tray));
        let window_maximized = window.is_maximized();
        {
            let quit = quitting_flag.clone();
            let close_to_tray = close_to_tray_flag.clone();
            window.on_window_should_close(cx, move |_window, _cx| {
                match resolve_window_close(
                    cfg!(windows),
                    close_to_tray.load(Ordering::Relaxed),
                    quit.load(Ordering::Relaxed),
                ) {
                    WindowCloseAction::HideToTray => {
                        let _ = platform::hide_main_window();
                        false
                    }
                    WindowCloseAction::CloseWindow => true,
                }
            });
        }
        cx.observe_window_bounds(window, |this, window, cx| {
            let maximized = window.is_maximized();
            let mut changed = false;
            if this.window_maximized != maximized {
                this.window_maximized = maximized;
                changed = true;
            }
            if let Some((target_w, target_h)) = this.pending_restore_maximize {
                if !maximized {
                    let current = window.bounds().size;
                    let width = f32::from(current.width);
                    let height = f32::from(current.height);
                    if (width - target_w).abs() <= 2.0 && (height - target_h).abs() <= 2.0 {
                        this.pending_restore_maximize = None;
                        window.zoom_window();
                        changed = true;
                    }
                }
            }
            if this.enforce_mode_min_size(window) {
                changed = true;
            }
            if changed {
                cx.notify();
            }
        })
        .detach();

        let (events_tx, events_rx) = mpsc::channel::<AppEvent>();
        let system = Some(SystemIntegration::start());
        let root_focus = cx.focus_handle();
        let _ = window.focus(&root_focus, cx);
        let initial_modal = if settings.legal_notice_accepted {
            None
        } else {
            Some(Modal::LegalNotice)
        };

        let app = Self {
            store,
            library,
            playlists,
            favorites,
            history,
            settings,
            engine,
            snapshot,
            spectrum,
            queue_items,
            view: View::Home,
            nav_history: vec![View::Home],
            nav_pos: 0,
            sidebar_collapsed: false,
            drawer: None,
            library_tab: LibraryTab::Songs,
            search_input,
            last_search_text: String::new(),
            online_query_input,
            online_filter_input,
            online_filter_text: String::new(),
            online_searching: false,
            online_search_id: 0,
            online_search_query: String::new(),
            online_search_sources: Vec::new(),
            online_done_sources: Vec::new(),
            online_preview: Vec::new(),
            online_results: Vec::new(),
            online_errors: Vec::new(),
            online_show_hidden: false,
            online_audio_downloading: None,
            online_selected_tracks: BTreeSet::new(),
            online_download_states: BTreeMap::new(),
            online_download_in_flight: BTreeSet::new(),
            online_settings_expanded: false,
            online_errors_expanded: None,
            online_focus_handles: RefCell::new(BTreeMap::new()),
            online_focus_rects: std::rc::Rc::new(RefCell::new(BTreeMap::new())),
            online_invalid_plugins: count_invalid_online_plugins(&plugins),
            download_dir_picking: false,
            playlist_name_input,
            update_url_input,
            tag_title_input,
            tag_artist_input,
            tag_album_input,
            tag_lyrics_input,
            lyric_offsets,
            lyrics_scroll: ScrollHandle::new(),
            lyrics_last_active: Cell::new(None),
            modal: initial_modal.clone(),
            modal_error: None,
            tag_saving: false,
            status_message: None,
            scanning: false,
            m3u_importing: false,
            m3u_exporting: false,
            update_state: UpdateUiState::Idle,
            update_task_running: false,
            plugins,
            plugin_installing: false,
            pending_plugin_overwrite: None,
            pending_plugin_uninstall: None,
            plugin_install_wizard: None,
            plugin_config_drafts: BTreeMap::new(),
            plugin_config_inputs: BTreeMap::new(),
            plugin_grants: BTreeMap::new(),
            plugin_secret_keys: BTreeMap::new(),
            plugin_audit: Vec::new(),
            pending_plugin_permission: None,
            pending_plugin_action: None,
            plugin_action_result: None,
            plugin_action_running: false,
            system,
            root_focus,
            window_maximized,
            ui_mode: ModeState::new(),
            full_min_size: (f32::from(min_size.width), f32::from(min_size.height)),
            immersive_scroll: ScrollHandle::new(),
            immersive_last_active: Cell::new(None),
            immersive_center_pending: Cell::new(false),
            scroll_memory: ScrollMemory::new(SCROLL_MEMORY_CAPACITY),
            scroll_key: ScrollMemoryKey::Home,
            pending_scroll_restore: None,
            main_scroll_layout_generation: std::rc::Rc::new(Cell::new(0)),
            main_scroll: ScrollHandle::new(),
            main_uniform_scroll: UniformListScrollHandle::new(),
            sidebar_scroll: ScrollHandle::new(),
            queue_scroll: ScrollHandle::new(),
            plugin_output_scroll: ScrollHandle::new(),
            modal_scroll: ScrollHandle::new(),
            scrollbar_ui: BTreeMap::new(),
            scrollbar_drag: None,
            slider_dragging: false,
            main_scroll_backend: Cell::new(MainScrollBackend::Div),
            main_sticky_height: Cell::new(0.0),
            last_pinned_state: Cell::new(false),
            last_scroll_tick: Instant::now(),
            last_modal_state: initial_modal.clone(),
            rendered_modal: None,
            pending_sidebar_reveal: Cell::new(true),
            online_top_block_height: std::rc::Rc::new(Cell::new(0.0)),
            online_rows_top: std::rc::Rc::new(Cell::new(f32::NAN)),
            pending_restore_maximize: None,
            quitting_flag,
            close_to_tray_flag,
            events_tx,
            events_rx,
            last_engine_error: None,
            auto_check_started: false,
            session_dirty: false,
            session_finalized: false,
            last_session_save: Instant::now(),
            last_saved_position_ms,
        };
        let mut app = app;
        app.sync_plugin_caches(cx);

        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.end_pointer_interactions(cx);
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                if this.update(cx, |app, cx| app.on_tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        app
    }

    pub fn colors(&self) -> ThemeColors {
        theme(self.settings.theme)
    }

    // ------------------------------------------------------------------ window controls

    pub fn minimize_window(&mut self, window: &mut Window, _cx: &mut Context<Self>) {
        window.minimize_window();
    }

    pub fn toggle_maximize_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.zoom_window();
        let maximized = window.is_maximized();
        if self.window_maximized != maximized {
            self.window_maximized = maximized;
        }
        cx.notify();
    }

    pub fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match resolve_window_close(
            cfg!(windows),
            self.close_to_tray_flag.load(Ordering::Relaxed),
            self.quitting_flag.load(Ordering::Relaxed),
        ) {
            WindowCloseAction::HideToTray => {
                let _ = platform::hide_main_window();
                cx.notify();
            }
            WindowCloseAction::CloseWindow => {
                window.remove_window();
            }
        }
    }

    fn enforce_mode_min_size(&self, window: &mut Window) -> bool {
        if window.is_maximized() || window.is_fullscreen() {
            return false;
        }
        let current = window.bounds().size;
        let width = f32::from(current.width);
        let height = f32::from(current.height);
        let mode = self.ui_mode.mode();
        if window_needs_mode_clamp(mode, width, height, self.full_min_size) {
            let (width, height) = clamp_window_size_to_mode(mode, width, height, self.full_min_size);
            window.resize(size(px(width), px(height)));
            true
        } else {
            false
        }
    }

    fn unmaximize_window_for_mini(window: &mut Window) {
        #[cfg(windows)]
        {
            platform::restore_main_window();
        }
        #[cfg(not(windows))]
        {
            if window.is_maximized() {
                window.zoom_window();
            }
        }
        let _ = window;
    }

    fn apply_mode_change(&mut self, change: ModeChange, window: &mut Window, cx: &mut Context<Self>) {
        if !change.mode_changed {
            return;
        }
        if let Some(saved) = change.saved_for_mini {
            if saved.maximized {
                Self::unmaximize_window_for_mini(window);
            }
            self.pending_restore_maximize = None;
            self.window_maximized = false;
            window.resize(size(px(MINI_WINDOW_WIDTH), px(MINI_WINDOW_HEIGHT)));
        }
        if let Some(saved) = change.restore_window {
            // The window may have been maximized while in the mini player.
            // Restore it to a normal window first so the saved bounds are
            // applied to the normal placement, then re-maximize if needed.
            if window.is_maximized() {
                Self::unmaximize_window_for_mini(window);
            }
            let (min_w, min_h) = mode_min_size(UiMode::Normal, self.full_min_size);
            let width = saved.bounds.width.max(min_w);
            let height = saved.bounds.height.max(min_h);
            self.pending_restore_maximize = if saved.maximized {
                Some((width, height))
            } else {
                None
            };
            self.window_maximized = false;
            #[cfg(windows)]
            {
                let current = capture_saved_window(window).bounds;
                let dx = saved.bounds.x - current.x;
                let dy = saved.bounds.y - current.y;
                if dx.abs() > 0.5 || dy.abs() > 0.5 {
                    platform::offset_main_window(dx, dy);
                }
            }
            window.resize(size(px(width), px(height)));
            // If the current size already matches the saved bounds the bounds
            // observer may not fire, so apply the pending maximize right away.
            let current = window.bounds().size;
            if self.pending_restore_maximize.is_some()
                && !window.is_maximized()
                && (f32::from(current.width) - width).abs() <= 2.0
                && (f32::from(current.height) - height).abs() <= 2.0
            {
                self.pending_restore_maximize = None;
                window.zoom_window();
            }
        }
        if let Some(return_state) = change.restore_view {
            self.view = return_state.view;
            self.drawer = return_state.drawer;
            self.sync_online_page_runtime();
        }
        match change.mode {
            UiMode::ImmersiveLyrics => {
                self.immersive_last_active.set(None);
                self.immersive_center_pending.set(true);
            }
            UiMode::Mini | UiMode::Normal => {
                self.immersive_center_pending.set(false);
            }
        }
        let _ = window.focus(&self.root_focus, cx);
        cx.notify();
    }

    pub fn enter_mini(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = capture_saved_window(window);
        let change = self.ui_mode.enter_mini(current);
        self.apply_mode_change(change, window, cx);
    }

    pub fn exit_mini(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let change = self.ui_mode.exit_mini();
        self.apply_mode_change(change, window, cx);
    }

    pub fn enter_immersive_lyrics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let change = self.ui_mode.enter_immersive(self.view.clone(), self.drawer);
        self.apply_mode_change(change, window, cx);
    }

    pub fn exit_immersive_lyrics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let change = self.ui_mode.exit_immersive();
        self.apply_mode_change(change, window, cx);
    }

    // ------------------------------------------------------------------ status & navigation

    pub fn set_status(&mut self, message: StatusMessage) {
        self.status_message = Some(message);
    }

    pub fn dismiss_status(&mut self, cx: &mut Context<Self>) {
        self.status_message = None;
        cx.notify();
    }

    pub fn on_nav(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.set_view_internal(view);
        let _ = window.focus(&self.root_focus, cx);
        cx.notify();
    }

    pub fn set_view_internal(&mut self, view: View) {
        if self.view == view {
            return;
        }
        if self.nav_pos + 1 < self.nav_history.len() {
            self.nav_history.truncate(self.nav_pos + 1);
        }
        self.nav_history.push(view.clone());
        self.nav_pos = self.nav_history.len() - 1;
        let key = scroll_key_for_view(&view, self.library_tab);
        let leaving_plugin = matches!(&self.view, View::PluginPage(id) if !matches!(&view, View::PluginPage(next) if next == id));
        let prev_view = self.view.clone();
        self.view = view;
        self.sync_online_page_runtime();
        self.pending_sidebar_reveal.set(true);
        if leaving_plugin || matches!(prev_view, View::PluginPage(_)) {
            self.plugin_output_scroll
                .set_offset(gpui::point(px(0.), px(0.)));
        }
        self.begin_main_scroll_context(key, false);
    }

    /// Expanding the online-search settings panel is runtime-only and resets
    /// whenever the user leaves the online search page. Cached page focus
    /// handles are also dropped on leave since the page remounts controls.
    fn sync_online_page_runtime(&mut self) {
        if self.view != View::OnlineSearch {
            self.online_settings_expanded = false;
            self.online_focus_handles.borrow_mut().clear();
            self.online_focus_rects.borrow_mut().clear();
            // The sticky-header threshold is only valid while the online page
            // is mounted; drop it so other pages never reuse a stale height.
            self.online_top_block_height.set(0.0);
            self.online_rows_top.set(f32::NAN);
            self.last_pinned_state.set(false);
        }
    }

    pub fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.nav_pos > 0 {
            self.nav_pos -= 1;
            let view = self.nav_history[self.nav_pos].clone();
            let key = scroll_key_for_view(&view, self.library_tab);
            self.view = view;
            self.sync_online_page_runtime();
            self.pending_sidebar_reveal.set(true);
            self.begin_main_scroll_context(key, false);
            let _ = window.focus(&self.root_focus, cx);
            cx.notify();
        }
    }

    pub fn go_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.nav_pos + 1 < self.nav_history.len() {
            self.nav_pos += 1;
            let view = self.nav_history[self.nav_pos].clone();
            let key = scroll_key_for_view(&view, self.library_tab);
            self.view = view;
            self.sync_online_page_runtime();
            self.pending_sidebar_reveal.set(true);
            self.begin_main_scroll_context(key, false);
            let _ = window.focus(&self.root_focus, cx);
            cx.notify();
        }
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.settings.theme = self.settings.theme.toggled();
        let _ = self.store.save_settings(&self.settings);
        let colors = theme(self.settings.theme);
        for input in [
            &self.search_input,
            &self.online_query_input,
            &self.online_filter_input,
            &self.playlist_name_input,
            &self.update_url_input,
            &self.tag_title_input,
            &self.tag_artist_input,
            &self.tag_album_input,
        ] {
            input.update(cx, |input, cx| {
                input.set_colors(
                    colors.text,
                    colors.muted,
                    colors.accent,
                    colors.accent_border,
                    cx,
                )
            });
        }
        self.tag_lyrics_input.update(cx, |input, cx| {
            input.set_colors(
                colors.text,
                colors.muted,
                colors.accent,
                colors.accent_border,
                cx,
            )
        });
        for input in self.plugin_config_inputs.values() {
            input.update(cx, |input, cx| {
                input.set_colors(
                    colors.text,
                    colors.muted,
                    colors.accent,
                    colors.accent_border,
                    cx,
                )
            });
        }
        cx.notify();
    }

    pub fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
        cx.notify();
    }

    pub fn toggle_drawer(&mut self, tab: DrawerTab, cx: &mut Context<Self>) {
        self.drawer = if self.drawer == Some(tab) {
            None
        } else {
            Some(tab)
        };
        cx.notify();
    }

    pub fn close_drawer(&mut self, cx: &mut Context<Self>) {
        if self.drawer.take().is_some() {
            cx.notify();
        }
    }

    pub(crate) fn text_input_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        [
            &self.search_input,
            &self.online_query_input,
            &self.online_filter_input,
            &self.playlist_name_input,
            &self.update_url_input,
            &self.tag_title_input,
            &self.tag_artist_input,
            &self.tag_album_input,
        ]
        .iter()
        .any(|input| input.read(cx).focus_handle(cx).is_focused(window))
            || self
                .tag_lyrics_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
            || self.plugin_config_inputs.values().any(|input| {
                input.read(cx).focus_handle(cx).is_focused(window)
            })
    }

    // ------------------------------------------------------------------ keyboard

    /// Look up or create the cached focus handle for an online-search control.
    /// Text inputs own their focus handles inside `TextInput`.
    pub(crate) fn online_focus_handle(
        &self,
        key: &str,
        cx: &mut Context<Self>,
    ) -> FocusHandle {
        match key {
            ONLINE_FOCUS_QUERY => {
                return self.online_query_input.read(cx).focus_handle(cx);
            }
            ONLINE_FOCUS_FILTER => {
                return self.online_filter_input.read(cx).focus_handle(cx);
            }
            _ => {}
        }
        if let Some(handle) = self.online_focus_handles.borrow().get(key).cloned() {
            return handle;
        }
        let handle = cx.focus_handle();
        self.online_focus_handles
            .borrow_mut()
            .insert(key.to_string(), handle.clone());
        handle
    }

    /// Drop cached focus handles for sources/rows no longer present after a
    /// new search generation replaces the preview or final results.
    fn prune_online_focus_handles(&mut self) {
        let source_ids = self.online_plugin_ids();
        let mut track_keys: Vec<String> = Vec::new();
        track_keys.extend(self.online_preview.iter().map(OnlineTrack::key));
        track_keys.extend(self.online_results.iter().map(OnlineTrack::key));
        self.online_focus_handles
            .borrow_mut()
            .retain(|key, _| online_focus_handle_retained(key, &source_ids, &track_keys));
    }

    fn online_focus_order_input(&self) -> OnlineFocusOrderInput {
        let plugin_ready = self.online_plugin_availability_state()
            == OnlinePluginAvailability::Ready;
        let filter = self.online_filter_text.trim().to_string();
        let visible_rows = self.online_visible_tracks(&filter);
        let current_playable_keys: Vec<String> = self
            .current_online_tracks()
            .iter()
            .filter(|track| track.playable)
            .map(OnlineTrack::key)
            .collect();
        let selected_count =
            online_selected_count(&self.online_selected_tracks, &current_playable_keys);
        let has_toolbar = online_has_searched(
            &self.online_search_query,
            self.online_results.len() + self.online_preview.len(),
            self.online_errors.len(),
            self.online_searching,
        );
        let (no_link, trial) = online::online_hidden_counts(&self.online_results);
        let hidden_total = no_link + trial;
        let playable_total =
            online_playable_total(self.online_searching, &self.online_preview, &self.online_results);
        let all_failed = online_all_sources_failed(
            playable_total,
            self.online_errors.len(),
            self.online_search_sources.len(),
        );
        let summary_visible = online_summary_visible(
            self.online_searching,
            all_failed,
            playable_total,
            hidden_total,
            self.online_show_hidden,
            self.online_errors.len(),
        );
        let table_visible = !visible_rows.is_empty();
        let result_state = online_result_state(
            self.online_searching,
            all_failed,
            !filter.is_empty(),
            visible_rows.len(),
            playable_total,
            hidden_total,
            self.online_show_hidden,
        );
        let state_action = if !table_visible && has_toolbar {
            match result_state {
                OnlineResultState::FilterNoHit => {
                    Some(ONLINE_FOCUS_STATE_CLEAR_FILTER.to_string())
                }
                OnlineResultState::AllHidden => {
                    Some(ONLINE_FOCUS_STATE_SHOW_HIDDEN.to_string())
                }
                _ => None,
            }
        } else {
            None
        };
        let source_ids = if plugin_ready {
            self.online_plugin_sources()
                .into_iter()
                .map(|source| source.id)
                .collect()
        } else {
            Vec::new()
        };
        let rows = visible_rows
            .iter()
            .map(|track| OnlineFocusRow {
                track_key: track.key(),
                has_download: track.playable,
            })
            .collect();
        OnlineFocusOrderInput {
            plugin_ready,
            has_toolbar,
            settings_expanded: self.online_settings_expanded,
            source_ids,
            has_selection_row: has_toolbar && (table_visible || selected_count > 0),
            show_error_toggle: summary_visible
                && !self.online_searching
                && !all_failed
                && !self.online_errors.is_empty(),
            table_visible,
            rows,
            state_action,
        }
    }

    fn online_focus_order_keys(&self) -> Vec<String> {
        online_focus_order(&self.online_focus_order_input())
    }

    /// Scroll the keyboard-focused online-search control into the visible
    /// band below the sticky table header before focusing it. Static controls
    /// (top block, state panels, table header) use their measured content
    /// rect; result rows use the shared row layout for both the virtualized
    /// (>100 rows) and fully rendered (<=100 rows) lists. Without this, Tab or
    /// Shift+Tab can focus an off-screen or unmounted control, leaving the
    /// focus ring out of view and (for unmounted virtual rows) losing the
    /// dispatch path entirely.
    fn reveal_online_focus_control(&mut self, key: &str, rows: &[OnlineFocusRow]) -> bool {
        if self.view != View::OnlineSearch {
            return false;
        }
        let model = self.scroll_model(ScrollRegion::Main);
        let viewport = OnlineRowViewport {
            scroll_offset: model.offset,
            max_offset: model.max_offset,
            viewport_height: model.viewport_height,
            top_inset: online_focus_reveal_top_inset(
                self.sticky_height_for(ScrollRegion::Main),
                model.offset > 0.5,
            ),
            rows_top: self.online_rows_top.get(),
        };
        let target = match online_focus_reveal_kind(key, rows) {
            OnlineFocusRevealKind::Row(row_index) => {
                let row_heights: Vec<f32> = rows
                    .iter()
                    .map(|row| {
                        let failed = matches!(
                            self.online_download_states.get(&row.track_key),
                            Some(OnlineDownloadState::Failed(_))
                        );
                        online_row_height(failed)
                    })
                    .collect();
                let layout =
                    online_rows_layout(&row_heights, ONLINE_ROW_GAP, crate::theme::PAGE_PADDING_Y);
                let measured_top = self.online_rows_top.get();
                let rows_top = if measured_top.is_finite() {
                    measured_top
                } else {
                    self.online_top_block_height.get() + ONLINE_TABLE_HEADER_HEIGHT + 8.0
                };
                let viewport = OnlineRowViewport { rows_top, ..viewport };
                online_reveal_row_offset(viewport, &layout, &row_heights, row_index)
            }
            OnlineFocusRevealKind::SelectAllHeader => {
                // The pinned header stays visible at the top of the viewport;
                // when it is not pinned the header sits right after the top
                // block, above the rows area.
                if self.online_table_is_pinned() {
                    None
                } else {
                    let top = self.online_top_block_height.get();
                    (top.is_finite() && top >= 0.0)
                        .then(|| online_reveal_rect_offset(viewport, top, ONLINE_TABLE_HEADER_HEIGHT))
                        .flatten()
                }
            }
            OnlineFocusRevealKind::StaticControl => {
                let rect = self
                    .online_focus_rects
                    .borrow()
                    .get(key)
                    .copied();
                rect.and_then(|rect| online_reveal_rect_offset(viewport, rect.top, rect.height))
            }
        };
        let Some(target) = target else {
            return false;
        };
        if (target - model.offset).abs() <= 0.5 {
            return false;
        }
        self.set_scroll_offset(ScrollRegion::Main, target);
        self.mark_scroll_activity(ScrollRegion::Main);
        true
    }

    fn online_focus_next(
        &mut self,
        backwards: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = self.online_focus_order_input();
        let keys = online_focus_order(&input);
        if keys.is_empty() {
            return;
        }
        let handles: Vec<FocusHandle> = keys
            .iter()
            .map(|key| self.online_focus_handle(key, cx))
            .collect();
        let current = window.focused(cx);
        let index = current
            .as_ref()
            .and_then(|focused| handles.iter().position(|handle| handle == focused));
        let Some(next) = online_focus_step_index(handles.len(), index, backwards) else {
            return;
        };
        let next_key = keys[next].clone();
        self.reveal_online_focus_control(&next_key, &input.rows);
        window.focus(&handles[next], cx);
        cx.notify();
    }

    pub(crate) fn online_selected_count(&self) -> usize {
        let playable_keys: Vec<String> = self
            .current_online_tracks()
            .iter()
            .filter(|track| track.playable)
            .map(OnlineTrack::key)
            .collect();
        online_selected_count(&self.online_selected_tracks, &playable_keys)
    }

    /// Whether focus currently sits on an online-search control in the active
    /// Tab order. Each control claims Enter/Space in its capture handler; this
    /// root-level check remains a fallback that keeps global Space/Enter
    /// shortcuts from firing while a control has focus.
    fn online_control_focus_claim(&self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.view != View::OnlineSearch {
            return false;
        }
        let Some(focused) = window.focused(cx) else {
            return false;
        };
        let order = self.online_focus_order_keys();
        order.iter().any(|key| {
            let handle = self.online_focus_handle(key, cx);
            handle == focused
        })
    }

    pub fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = &event.keystroke.modifiers;
        let ctrl = modifiers.control || modifiers.platform;
        let alt = modifiers.alt;
        let shift = modifiers.shift;
        let key = event.keystroke.key.to_ascii_lowercase();
        let text_focused = self.text_input_focused(window, cx);
        let online_page_active = self.view == View::OnlineSearch && self.modal.is_none();
        let (query_focused, query_composing, filter_focused, online_control_focused) =
            if online_page_active {
                let query_focused = self
                    .online_query_input
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(window);
                let query_composing = self.online_query_input.read(cx).is_composing();
                let filter_focused = self
                    .online_filter_input
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(window);
                let online_control_focused = !text_focused
                    && is_activation_key(&key)
                    && !ctrl
                    && !alt
                    && !shift
                    && self.online_control_focus_claim(window, cx);
                (
                    query_focused,
                    query_composing,
                    filter_focused,
                    online_control_focused,
                )
            } else {
                (false, false, false, false)
            };
        let online_action = online_key_action(&OnlineKeyInput {
            on_online_page: online_page_active,
            modal_open: self.modal.is_some(),
            key: key.clone(),
            ctrl,
            alt,
            shift,
            text_focused,
            query_focused,
            filter_focused,
            query_composing,
            online_control_focused,
        });
        match online_action {
            OnlineKeyAction::TabFocus { backwards } => {
                self.online_focus_next(backwards, window, cx);
                return;
            }
            OnlineKeyAction::StartSearch => {
                // Enter during IME composition confirms the candidate only.
                self.start_online_search(window, cx);
                return;
            }
            OnlineKeyAction::Suppress => return,
            OnlineKeyAction::FallThrough => {}
        }
        if !ctrl && !alt && self.handle_scroll_key(&key, window, cx) {
            return;
        }
        let Some(shortcut) = resolve_shortcut(
            &event.keystroke.key,
            ctrl,
            shift,
            alt,
            text_focused,
        ) else {
            return;
        };
        match shortcut {
            Shortcut::TogglePlay => {
                if self.modal.is_none() {
                    self.toggle_playback();
                    cx.notify();
                }
            }
            Shortcut::SeekBackward => {
                if self.modal.is_none() {
                    self.seek_relative(-5_000);
                    cx.notify();
                }
            }
            Shortcut::SeekForward => {
                if self.modal.is_none() {
                    self.seek_relative(5_000);
                    cx.notify();
                }
            }
            Shortcut::VolumeUp => {
                if self.modal.is_none() {
                    self.adjust_volume(0.05);
                    cx.notify();
                }
            }
            Shortcut::VolumeDown => {
                if self.modal.is_none() {
                    self.adjust_volume(-0.05);
                    cx.notify();
                }
            }
            Shortcut::OpenFolder => {
                self.start_scan_folder_pick(cx);
            }
            Shortcut::FocusSearch => {
                if self.ui_mode.mode() == UiMode::Normal {
                    let handle = match focus_search_target(self.view == View::OnlineSearch) {
                        FocusSearchTarget::OnlineQuery => {
                            self.online_query_input.read(cx).focus_handle(cx)
                        }
                        FocusSearchTarget::GlobalSearch => {
                            self.search_input.read(cx).focus_handle(cx)
                        }
                    };
                    window.focus(&handle, cx);
                }
            }
            Shortcut::ToggleLyrics => {
                if self.ui_mode.mode() == UiMode::Normal {
                    self.toggle_drawer(DrawerTab::Lyrics, cx);
                }
            }
            Shortcut::Escape => {
                if self.scrollbar_drag.is_some() || self.slider_dragging {
                    self.end_pointer_interactions(cx);
                }
                if self.modal.is_some() {
                    self.close_modal(window, cx);
                } else if text_focused {
                    let _ = window.focus(&self.root_focus, cx);
                    cx.notify();
                } else {
                    match self.ui_mode.mode() {
                        UiMode::Mini => self.exit_mini(window, cx),
                        UiMode::ImmersiveLyrics => self.exit_immersive_lyrics(window, cx),
                        UiMode::Normal => {
                            if self.drawer.is_some() {
                                self.drawer = None;
                            }
                            cx.notify();
                        }
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ playback controls

    pub fn toggle_playback(&mut self) {
        self.engine.toggle_pause();
    }

    pub fn engine_next(&mut self) {
        self.engine.next();
    }

    pub fn engine_previous(&mut self) {
        self.engine.previous();
    }

    pub fn seek_relative(&mut self, delta_ms: i64) {
        if self.snapshot.current.is_none() {
            return;
        }
        let current = self.snapshot.position.as_millis() as i64;
        let duration = self.snapshot.duration.as_millis() as i64;
        let target = (current + delta_ms).clamp(0, duration.max(0)) as u64;
        self.engine.seek(Duration::from_millis(target));
    }

    pub fn seek_ratio(&mut self, ratio: f32) {
        if self.snapshot.current.is_none() {
            return;
        }
        let ratio = if ratio.is_finite() { ratio.clamp(0.0, 1.0) } else { 0.0 };
        let target = self.snapshot.duration.mul_f32(ratio);
        self.engine.seek(target);
    }

    pub fn adjust_volume(&mut self, delta: f32) {
        self.set_volume((self.settings.volume + delta).clamp(0.0, 1.0));
    }

    pub fn set_volume(&mut self, volume: f32) {
        let volume = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 0.8 };
        self.settings.volume = volume;
        self.engine.set_volume(volume);
        let _ = self.store.save_settings(&self.settings);
    }

    pub fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        let (muted, volume) = mute_toggle_state(self.settings.muted, self.settings.volume);
        self.settings.muted = muted;
        if volume != self.settings.volume {
            self.settings.volume = volume;
            self.engine.set_volume(volume);
        }
        self.engine.set_muted(muted);
        let _ = self.store.save_settings(&self.settings);
        cx.notify();
    }

    pub fn cycle_play_mode(&mut self, cx: &mut Context<Self>) {
        self.settings.play_mode = self.settings.play_mode.next();
        self.engine.set_mode(self.settings.play_mode);
        let _ = self.store.save_settings(&self.settings);
        cx.notify();
    }

    // ------------------------------------------------------------------ speed & sleep timer

    pub fn set_playback_speed(&mut self, speed: f32, cx: &mut Context<Self>) {
        let speed = tuneunseal_core::sanitize_playback_speed(speed);
        self.settings.playback_speed = speed;
        self.engine.set_speed(speed);
        let _ = self.store.save_settings(&self.settings);
        self.modal = None;
        self.modal_error = None;
        self.set_status(StatusMessage::success(format!(
            "播放速度已设为 {}",
            tuneunseal_core::playback_speed_label(speed)
        )));
        cx.notify();
    }

    pub fn open_speed_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = Some(Modal::SpeedPicker);
        self.modal_error = None;
        let _ = window.focus(&self.root_focus, cx);
        cx.notify();
    }

    pub fn open_sleep_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = Some(Modal::SleepTimerPicker);
        self.modal_error = None;
        let _ = window.focus(&self.root_focus, cx);
        cx.notify();
    }

    pub fn set_sleep_countdown_minutes(&mut self, minutes: u64, cx: &mut Context<Self>) {
        if minutes == 0 {
            return;
        }
        self.engine
            .set_sleep_countdown(Duration::from_secs(minutes * 60));
        self.modal = None;
        self.modal_error = None;
        self.set_status(StatusMessage::success(format!(
            "已设置睡眠定时：{minutes} 分钟后暂停播放"
        )));
        cx.notify();
    }

    pub fn set_sleep_after_current(&mut self, cx: &mut Context<Self>) {
        self.engine.set_sleep_after_current(true);
        self.modal = None;
        self.modal_error = None;
        self.set_status(StatusMessage::success("将在当前曲目播放结束后停止"));
        cx.notify();
    }

    pub fn clear_sleep_timer(&mut self, cx: &mut Context<Self>) {
        self.engine.clear_sleep_timer();
        self.modal = None;
        self.modal_error = None;
        self.set_status(StatusMessage::info("已关闭睡眠定时"));
        cx.notify();
    }

    // ------------------------------------------------------------------ queue editing & lyrics helpers

    fn queue_item_for_track(&self, track: &Track) -> Result<tuneunseal_core::QueueItem, String> {
        Ok(track.to_queue_item(track.path.clone()))
    }

    pub fn play_next_track(&mut self, track_id: &str, cx: &mut Context<Self>) {
        let Some(track) = self
            .library
            .tracks
            .iter()
            .find(|t| t.id == track_id)
            .cloned()
        else {
            self.set_status(StatusMessage::error("未找到该曲目"));
            cx.notify();
            return;
        };
        let item = match self.queue_item_for_track(&track) {
            Ok(item) => item,
            Err(err) => {
                self.set_status(StatusMessage::error(format!("无法加入下一首播放：{err}")));
                cx.notify();
                return;
            }
        };
        self.engine.play_next(item.clone());
        if let Some(current) = self.snapshot.queue_index {
            if current + 1 <= self.queue_items.len() {
                self.queue_items.insert(current + 1, item);
            } else {
                self.queue_items.push(item);
            }
        } else {
            self.queue_items.push(item);
        }
        self.session_dirty = true;
        self.set_status(StatusMessage::success(format!(
            "已添加到下一首播放：{}",
            track.title
        )));
        cx.notify();
    }

    pub fn remove_queue_item(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.queue_items.len() {
            return;
        }
        self.engine.remove_from_queue(index);
        self.queue_items.remove(index);
        self.session_dirty = true;
        self.set_status(StatusMessage::info("已从播放队列移除"));
        cx.notify();
    }

    pub fn clear_queue(&mut self, cx: &mut Context<Self>) {
        self.engine.clear_queue();
        self.queue_items.clear();
        self.queue_scroll
            .set_offset(gpui::point(px(0.), px(0.)));
        self.session_dirty = true;
        self.set_status(StatusMessage::info("已清空播放队列"));
        cx.notify();
    }

    pub fn current_lyric_offset(&self) -> i64 {
        self.snapshot
            .current
            .as_ref()
            .and_then(|current| self.lyric_offsets.get(&current.id).copied())
            .unwrap_or(0)
    }

    pub fn adjust_lyric_offset(&mut self, delta_ms: i64, cx: &mut Context<Self>) {
        let Some(current) = self.snapshot.current.clone() else {
            return;
        };
        let next = tuneunseal_core::lyrics::clamp_lyric_offset(
            self.lyric_offsets.get(&current.id).copied().unwrap_or(0) + delta_ms,
        );
        if next == 0 {
            self.lyric_offsets.remove(&current.id);
        } else {
            self.lyric_offsets.insert(current.id.clone(), next);
        }
        let _ = self.store.save_lyric_offsets(&self.lyric_offsets);
        self.lyrics_last_active.set(None);
        self.immersive_last_active.set(None);
        if self.ui_mode.mode() == UiMode::ImmersiveLyrics {
            self.immersive_center_pending.set(true);
        }
        cx.notify();
    }

    pub fn reset_lyric_offset(&mut self, cx: &mut Context<Self>) {
        let Some(current) = self.snapshot.current.clone() else {
            return;
        };
        if self.lyric_offsets.remove(&current.id).is_some() {
            let _ = self.store.save_lyric_offsets(&self.lyric_offsets);
        }
        self.lyrics_last_active.set(None);
        self.immersive_last_active.set(None);
        if self.ui_mode.mode() == UiMode::ImmersiveLyrics {
            self.immersive_center_pending.set(true);
        }
        cx.notify();
    }

    pub fn seek_to_lyric(&mut self, timestamp_ms: u64, cx: &mut Context<Self>) {
        if self.snapshot.current.is_none() {
            return;
        }
        let offset = self.current_lyric_offset();
        let target = lyric_seek_target(timestamp_ms, offset);
        self.engine.seek(Duration::from_millis(target));
        cx.notify();
    }

    // ------------------------------------------------------------------ local playback

    pub fn tracks_for_context(&self, context: &PlayContext) -> Vec<Track> {
        match context {
            PlayContext::Library => self.library.tracks.clone(),
            PlayContext::Favorites => self
                .favorites
                .iter()
                .filter_map(|id| self.library.tracks.iter().find(|t| &t.id == id).cloned())
                .collect(),
            PlayContext::Recent => self
                .history
                .iter()
                .filter_map(|id| self.library.tracks.iter().find(|t| &t.id == id).cloned())
                .collect(),
            PlayContext::Search => search_tracks(&self.library.tracks, &self.last_search_text),
            PlayContext::Playlist(id) => self
                .playlists
                .iter()
                .find(|p| &p.id == id)
                .map(|p| {
                    p.track_ids
                        .iter()
                        .filter_map(|tid| self.library.tracks.iter().find(|t| &t.id == tid).cloned())
                        .collect()
                })
                .unwrap_or_default(),
            PlayContext::Album(album) => self
                .library
                .tracks
                .iter()
                .filter(|t| &t.album == album)
                .cloned()
                .collect(),
            PlayContext::Artist(artist) => self
                .library
                .tracks
                .iter()
                .filter(|t| &t.artist == artist)
                .cloned()
                .collect(),
        }
    }

    pub fn play_from_context(
        &mut self,
        context: PlayContext,
        track_id: &str,
        cx: &mut Context<Self>,
    ) {
        let tracks = self.tracks_for_context(&context);
        let Some(index) = tracks.iter().position(|t| t.id == track_id) else {
            self.set_status(StatusMessage::error("未找到该曲目"));
            cx.notify();
            return;
        };
        self.play_from_list(tracks, index, cx);
    }

    pub fn play_context_start(&mut self, context: PlayContext, cx: &mut Context<Self>) {
        let tracks = self.tracks_for_context(&context);
        if tracks.is_empty() {
            self.set_status(StatusMessage::error("列表为空，没有可播放的歌曲"));
            cx.notify();
            return;
        }
        self.play_from_list(tracks, 0, cx);
    }

    pub fn play_from_list(&mut self, tracks: Vec<Track>, start: usize, cx: &mut Context<Self>) {
        if tracks.is_empty() || start >= tracks.len() {
            self.set_status(StatusMessage::error("没有可播放的歌曲"));
            cx.notify();
            return;
        }
        let items: Vec<tuneunseal_core::QueueItem> = tracks
            .iter()
            .map(|track| track.to_queue_item(track.path.clone()))
            .collect();
        let title = tracks[start].title.clone();
        self.queue_items = items.clone();
        self.engine.play_queue(items, start);
        self.session_dirty = true;
        self.set_status(StatusMessage::info(format!("开始播放：{title}")));
        cx.notify();
    }

    pub fn jump_to_queue_index(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.queue_items.len() {
            self.engine.play_queue(self.queue_items.clone(), index);
            self.session_dirty = true;
        }
        cx.notify();
    }

    pub fn handle_paths_drop(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        if self.scanning || self.m3u_importing || self.tag_saving {
            self.set_status(StatusMessage::info("正在处理曲库，请稍候"));
            cx.notify();
            return;
        }
        self.scanning = true;
        self.set_status(StatusMessage::info("正在导入…"));
        let tx = self.events_tx.clone();
        let cache_dir = self.store.cache_dir().to_path_buf();
        std::thread::spawn(move || {
            let mut roots = Vec::new();
            let mut tracks = Vec::new();
            let mut skipped = 0usize;
            let mut errors = Vec::new();
            for path in paths {
                if path.is_dir() {
                    let canonical = std::fs::canonicalize(&path).unwrap_or(path);
                    if !roots.contains(&canonical) {
                        roots.push(canonical.clone());
                    }
                    let report = library::scan_root(&canonical, &cache_dir);
                    tracks.extend(report.tracks);
                    skipped += report.skipped;
                    errors.extend(report.errors);
                } else if path.is_file() {
                    let mut temp = LibraryData::default();
                    let report = library::add_files_to_library(&mut temp, &[path], &cache_dir);
                    tracks.extend(temp.tracks);
                    skipped += report.skipped;
                    errors.extend(report.errors);
                } else {
                    skipped += 1;
                    errors.push(format!("路径不存在：{}", path.display()));
                }
            }
            let _ = tx.send(AppEvent::ImportFinished {
                roots,
                tracks,
                skipped,
                errors,
            });
        });
        cx.notify();
    }

    pub fn toggle_favorite(&mut self, track_id: &str, cx: &mut Context<Self>) {
        playlist::toggle_favorite(&mut self.favorites, track_id);
        let _ = self.store.save_favorites(&self.favorites);
        self.preserve_main_scroll_for_layout_change(cx);
        cx.notify();
    }

    // ------------------------------------------------------------------ playlists & modals

    pub fn open_new_playlist_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = Some(Modal::NewPlaylist);
        self.modal_error = None;
        let handle = self.playlist_name_input.read(cx).focus_handle(cx);
        self.playlist_name_input.update(cx, |input, cx| input.clear(window, cx));
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn submit_new_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.playlist_name_input.read(cx).text();
        match playlist::create_playlist(&mut self.playlists, &name) {
            Ok(created) => {
                let _ = self.store.save_playlists(&self.playlists);
                self.modal = None;
                self.modal_error = None;
                let _ = window.focus(&self.root_focus, cx);
                self.set_status(StatusMessage::success(format!("已创建歌单：{}", created.name)));
            }
            Err(err) => {
                self.modal_error = Some(err.to_string());
            }
        }
        cx.notify();
    }

    pub fn open_rename_playlist_modal(
        &mut self,
        playlist_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = self
            .playlists
            .iter()
            .find(|playlist| playlist.id == playlist_id)
            .map(|playlist| playlist.name.clone())
        else {
            return;
        };
        self.modal = Some(Modal::RenamePlaylist {
            playlist_id: playlist_id.to_string(),
        });
        self.modal_error = None;
        self.playlist_name_input
            .update(cx, |input, cx| input.set_text(&name, window, cx));
        let handle = self.playlist_name_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn submit_rename_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Modal::RenamePlaylist { playlist_id }) = self.modal.clone() else {
            return;
        };
        let name = self.playlist_name_input.read(cx).text();
        match playlist::rename_playlist(&mut self.playlists, &playlist_id, &name) {
            Ok(updated) => {
                let _ = self.store.save_playlists(&self.playlists);
                self.modal = None;
                self.modal_error = None;
                let _ = window.focus(&self.root_focus, cx);
                self.set_status(StatusMessage::success(format!(
                    "已重命名歌单：{}",
                    updated.name
                )));
            }
            Err(err) => {
                self.modal_error = Some(err.to_string());
            }
        }
        cx.notify();
    }

    pub fn import_m3u_pick(&mut self, cx: &mut Context<Self>) {
        if self.scanning || self.tag_saving {
            self.set_status(StatusMessage::info("正在处理曲库，请稍候"));
            cx.notify();
            return;
        }
        if self.m3u_importing {
            self.set_status(StatusMessage::info("正在导入歌单，请稍候"));
            cx.notify();
            return;
        }
        self.m3u_importing = true;
        self.set_status(StatusMessage::info("正在选择 M3U 歌单文件…"));
        let tx = self.events_tx.clone();
        let known_tracks = self.library.tracks.clone();
        let cache_dir = self.store.cache_dir().to_path_buf();
        std::thread::spawn(move || {
            let Some(file) = rfd::FileDialog::new()
                .set_title("导入 M3U 歌单")
                .add_filter("M3U 歌单", &["m3u", "m3u8"])
                .pick_file()
            else {
                let _ = tx.send(AppEvent::M3uImportCancelled);
                return;
            };
            let result = (|| -> Result<m3u::M3uImportPrepared, String> {
                let bytes =
                    std::fs::read(&file).map_err(|err| format!("读取歌单文件失败：{err}"))?;
                let content = String::from_utf8(bytes)
                    .map_err(|_| "歌单文件不是有效的 UTF-8 文本".to_string())?;
                let stem = file
                    .file_stem()
                    .and_then(|name| name.to_str())
                    .unwrap_or("")
                    .to_string();
                let base_dir = file.parent().unwrap_or_else(|| std::path::Path::new("."));
                m3u::prepare_m3u_import(&content, &stem, base_dir, &known_tracks, &cache_dir)
                    .map_err(|err| err.to_string())
            })();
            let _ = tx.send(AppEvent::M3uImportFinished { result });
        });
        cx.notify();
    }

    pub fn export_playlist_m3u(&mut self, playlist_id: &str, cx: &mut Context<Self>) {
        if self.m3u_exporting {
            return;
        }
        let Some(playlist) = self
            .playlists
            .iter()
            .find(|playlist| playlist.id == playlist_id)
            .cloned()
        else {
            return;
        };
        let tracks = self.tracks_for_context(&PlayContext::Playlist(playlist_id.to_string()));
        let content = m3u::format_m3u(&playlist.name, &tracks);
        self.m3u_exporting = true;
        self.set_status(StatusMessage::info("正在选择导出位置…"));
        let tx = self.events_tx.clone();
        std::thread::spawn(move || {
            let safe_name: String = playlist
                .name
                .chars()
                .map(|ch| {
                    if "\\/:*?\"<>|".contains(ch) || ch.is_control() {
                        '_'
                    } else {
                        ch
                    }
                })
                .collect();
            let safe_name = safe_name.trim();
            let safe_name = if safe_name.is_empty() {
                "歌单".to_string()
            } else {
                safe_name.to_string()
            };
            let Some(target) = rfd::FileDialog::new()
                .set_title("导出 M3U 歌单")
                .add_filter("M3U8 歌单", &["m3u8"])
                .add_filter("M3U 歌单", &["m3u"])
                .set_file_name(format!("{safe_name}.m3u8"))
                .save_file()
            else {
                let _ = tx.send(AppEvent::M3uExportFinished { result: Ok(None) });
                return;
            };
            let result = m3u::write_m3u_file(&target, &content)
                .map(|()| Some(target))
                .map_err(|err| err.to_string());
            let _ = tx.send(AppEvent::M3uExportFinished { result });
        });
        cx.notify();
    }

    pub fn open_edit_tags_modal(
        &mut self,
        track_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(track) = self
            .library
            .tracks
            .iter()
            .find(|track| track.id == track_id)
            .cloned()
        else {
            return;
        };
        self.modal = Some(Modal::EditTags {
            track_id: track.id.clone(),
        });
        self.modal_error = None;
        self.tag_title_input
            .update(cx, |input, cx| input.set_text(&track.title, window, cx));
        self.tag_artist_input
            .update(cx, |input, cx| input.set_text(&track.artist, window, cx));
        self.tag_album_input
            .update(cx, |input, cx| input.set_text(&track.album, window, cx));
        let lyrics = track.lyrics.clone().unwrap_or_default();
        self.tag_lyrics_input
            .update(cx, |input, cx| input.set_text(&lyrics, window, cx));
        let handle = self.tag_title_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn submit_tag_edit(&mut self, cx: &mut Context<Self>) {
        if self.tag_saving {
            return;
        }
        if self.scanning || self.m3u_importing {
            self.modal_error = Some("正在处理曲库，请稍候再保存".to_string());
            cx.notify();
            return;
        }
        let Some(Modal::EditTags { track_id }) = self.modal.clone() else {
            return;
        };
        let Some(track) = self
            .library
            .tracks
            .iter()
            .find(|track| track.id == track_id)
            .cloned()
        else {
            self.modal = None;
            return;
        };
        let edit = TrackTagEdit {
            title: self.tag_title_input.read(cx).text(),
            artist: self.tag_artist_input.read(cx).text(),
            album: self.tag_album_input.read(cx).text(),
            lyrics: self.tag_lyrics_input.read(cx).text(),
        };
        let normalized = match tags::normalize_tag_edit(&edit) {
            Ok(value) => value,
            Err(err) => {
                self.modal_error = Some(err.to_string());
                cx.notify();
                return;
            }
        };
        self.tag_saving = true;
        self.modal_error = None;
        let tx = self.events_tx.clone();
        std::thread::spawn(move || {
            let result =
                tags::edit_track_tags(&track.path, &normalized).map_err(|err| err.to_string());
            let _ = tx.send(AppEvent::TagEditFinished {
                track_id: track.id,
                result,
            });
        });
        cx.notify();
    }

    pub fn open_add_to_playlist(
        &mut self,
        track_id: String,
        track_title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.modal = Some(Modal::AddToPlaylist { track_id, track_title });
        let _ = window.focus(&self.root_focus, cx);
        cx.notify();
    }

    pub fn add_to_playlist(&mut self, playlist_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Modal::AddToPlaylist { track_id, .. }) = self.modal.clone() else {
            return;
        };
        match playlist::add_track_to_playlist(&mut self.playlists, playlist_id, &track_id) {
            Ok(added) => {
                let _ = self.store.save_playlists(&self.playlists);
                let name = self
                    .playlists
                    .iter()
                    .find(|p| p.id == playlist_id)
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                self.set_status(StatusMessage::success(if added {
                    format!("已添加到歌单：{name}")
                } else {
                    format!("歌曲已在歌单中：{name}")
                }));
                self.modal = None;
                let _ = window.focus(&self.root_focus, cx);
                self.preserve_main_scroll_for_layout_change(cx);
            }
            Err(err) => self.set_status(StatusMessage::error(err.to_string())),
        }
        cx.notify();
    }

    pub fn delete_playlist(&mut self, playlist_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll_memory
            .remove(&ScrollMemoryKey::Playlist(playlist_id.to_string()));
        if playlist::delete_playlist(&mut self.playlists, playlist_id) {
            let _ = self.store.save_playlists(&self.playlists);
            if self.view == View::Playlist(playlist_id.to_string()) {
                self.set_view_internal(View::Library);
            }
            self.scroll_memory
                .remove(&ScrollMemoryKey::Playlist(playlist_id.to_string()));
            self.set_status(StatusMessage::success("已删除歌单"));
            let _ = window.focus(&self.root_focus, cx);
        }
        cx.notify();
    }

    pub fn remove_from_playlist(
        &mut self,
        playlist_id: &str,
        track_id: &str,
        cx: &mut Context<Self>,
    ) {
        if let Ok(removed) = playlist::remove_track_from_playlist(&mut self.playlists, playlist_id, track_id) {
            if removed {
                let _ = self.store.save_playlists(&self.playlists);
                self.set_status(StatusMessage::info("已从歌单移除"));
                self.preserve_main_scroll_for_layout_change(cx);
            }
        }
        cx.notify();
    }

    pub fn close_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.modal.take() {
            // The first-run legal notice requires explicit acceptance; it cannot
            // be dismissed with Escape or the close affordance.
            Some(Modal::LegalNotice) if !self.settings.legal_notice_accepted => {
                self.modal = Some(Modal::LegalNotice);
                cx.notify();
                return;
            }
            // Closing a legal document opened from the first-run notice returns
            // to the notice until it is accepted.
            Some(Modal::LegalDoc { .. }) if !self.settings.legal_notice_accepted => {
                self.modal = Some(Modal::LegalNotice);
            }
            _ => {
                self.modal = None;
            }
        }
        self.modal_error = None;
        let _ = window.focus(&self.root_focus, cx);
        cx.notify();
    }

    // ------------------------------------------------------------------ library scanning / export

    pub fn start_scan_folder_pick(&mut self, cx: &mut Context<Self>) {
        if self.scanning {
            self.set_status(StatusMessage::info("正在处理曲库，请稍候"));
            cx.notify();
            return;
        }
        if self.m3u_importing || self.tag_saving {
            self.set_status(StatusMessage::info("正在处理曲库，请稍候"));
            cx.notify();
            return;
        }
        self.scanning = true;
        self.set_status(StatusMessage::info("正在选择文件夹…"));
        let tx = self.events_tx.clone();
        let cache_dir = self.store.cache_dir().to_path_buf();
        std::thread::spawn(move || {
            let Some(folder) = rfd::FileDialog::new().set_title("添加音乐文件夹").pick_folder() else {
                let _ = tx.send(AppEvent::ScanCancelled);
                return;
            };
            let canonical = std::fs::canonicalize(&folder).unwrap_or(folder);
            let report = library::scan_root(&canonical, &cache_dir);
            let _ = tx.send(AppEvent::ScanFinished { root: canonical, report });
        });
        cx.notify();
    }

    pub fn rescan_library(&mut self, cx: &mut Context<Self>) {
        if self.scanning {
            self.set_status(StatusMessage::info("正在处理曲库，请稍候"));
            cx.notify();
            return;
        }
        if self.m3u_importing || self.tag_saving {
            self.set_status(StatusMessage::info("正在处理曲库，请稍候"));
            cx.notify();
            return;
        }
        self.scanning = true;
        let tx = self.events_tx.clone();
        let cache_dir = self.store.cache_dir().to_path_buf();
        let mut snapshot = self.library.clone();
        std::thread::spawn(move || {
            let report = library::rescan_roots(&mut snapshot, &cache_dir);
            let _ = tx.send(AppEvent::RescanFinished {
                library: snapshot,
                report,
            });
        });
        cx.notify();
    }

    // ------------------------------------------------------------------ plugins

    pub(crate) fn online_plugin_sources(&self) -> Vec<online::OnlinePluginSource> {
        let mut sources: Vec<online::OnlinePluginSource> = self
            .plugins
            .iter()
            .filter(|plugin| plugin.is_valid() && plugin.enabled)
            .filter_map(|plugin| plugin.manifest.as_ref())
            .filter(|manifest| manifest.has_capability(CAPABILITY_ONLINE_SEARCH))
            .map(|manifest| online::OnlinePluginSource {
                id: manifest.id.clone(),
                name: manifest.name.clone(),
                version: manifest.version.clone(),
            })
            .collect();
        online::sort_online_sources(&mut sources);
        sources
    }

    /// Distinguish "no online-search plugin installed anywhere" from
    /// "installed but disabled or invalid" for the unified state panel.
    pub(crate) fn online_plugin_availability_state(&self) -> OnlinePluginAvailability {
        let valid_enabled = self.online_plugin_sources().len();
        let installed_online = self
            .plugins
            .iter()
            .filter(|plugin| plugin.is_valid())
            .filter_map(|plugin| plugin.manifest.as_ref())
            .filter(|manifest| manifest.has_capability(CAPABILITY_ONLINE_SEARCH))
            .count();
        online_plugin_availability(
            valid_enabled,
            installed_online,
            self.online_invalid_plugins,
        )
    }

    pub(crate) fn online_plugin_ids(&self) -> Vec<String> {
        self.online_plugin_sources()
            .into_iter()
            .map(|source| source.id)
            .collect()
    }

    /// Display name for an online source: the installed plugin manifest's
    /// `name`, falling back to the source ID for unknown sources.
    pub(crate) fn online_source_display_name(&self, source_id: &str) -> String {
        self.plugins
            .iter()
            .filter_map(|plugin| plugin.manifest.as_ref())
            .find(|manifest| manifest.id == source_id)
            .map(|manifest| manifest.name.clone())
            .unwrap_or_else(|| source_id.to_string())
    }

    fn online_config(&self) -> OnlineConfig {
        OnlineConfig::with_settings(self.store.data_dir(), &self.settings)
    }

    fn invalidate_online_search_state(&mut self) {
        self.online_search_id = self.online_search_id.wrapping_add(1);
        self.online_searching = false;
        self.online_search_query.clear();
        self.online_search_sources.clear();
        self.online_done_sources.clear();
        self.online_preview.clear();
        self.online_results.clear();
        self.online_errors.clear();
        self.online_audio_downloading = None;
        self.online_selected_tracks.clear();
        self.online_download_states.clear();
        self.online_errors_expanded = None;
        self.reset_main_scroll_to_top(Some(ScrollMemoryKey::OnlineSearch));
        self.online_top_block_height.set(0.0);
        self.online_rows_top.set(f32::NAN);
        self.online_focus_rects.borrow_mut().clear();
        self.prune_online_focus_handles();
    }

    fn refresh_plugins(&mut self, cx: &mut Context<Self>) {
        let old_ids = self.online_plugin_ids();
        let manager = PluginManager::new(self.store.data_dir());
        self.plugins = manager.scan(&self.settings);
        self.online_invalid_plugins = count_invalid_online_plugins(&self.plugins);
        let new_ids = self.online_plugin_ids();
        if old_ids != new_ids {
            self.invalidate_online_search_state();
        }
        self.sync_plugin_caches(cx);
        self.preserve_main_scroll_for_layout_change(cx);
    }

    fn refresh_plugin_audit(&mut self) {
        self.plugin_audit = AuditLog::new(self.store.data_dir()).recent(50);
    }

    /// Refresh host-side caches (grants, config drafts, secret presence and
    /// audit entries) and create config text inputs for installed plugins.
    fn sync_plugin_caches(&mut self, cx: &mut Context<Self>) {
        let data_dir = self.store.data_dir().to_path_buf();
        let colors = theme(self.settings.theme);
        let perm_store = PluginPermissionStore::new(&data_dir);
        let config_store = PluginConfigStore::new(&data_dir);
        let manifests: Vec<PluginManifest> = self
            .plugins
            .iter()
            .filter(|plugin| plugin.is_valid())
            .filter_map(|plugin| plugin.manifest.clone())
            .collect();
        let mut valid_ids: Vec<String> = Vec::new();
        for manifest in &manifests {
            let id = manifest.id.clone();
            valid_ids.push(id.clone());
            self.plugin_grants.insert(id.clone(), perm_store.load(manifest));
            self.plugin_secret_keys
                .insert(id.clone(), config_store.secret_keys(&id));
            if !manifest.has_capability(CAPABILITY_UI) {
                continue;
            }
            let Some(schema) = manifest.ui.as_ref().and_then(|ui| ui.config.as_ref()) else {
                continue;
            };
            let saved = config_store.load_values(&id);
            let draft = self
                .plugin_config_drafts
                .entry(id.clone())
                .or_insert_with(|| PluginConfigDraft {
                    plugin_id: id.clone(),
                    values: initial_plugin_config_values(schema, &saved),
                });
            let mut values = BTreeMap::new();
            for (key, field) in &schema.properties {
                if matches!(
                    field.kind,
                    ConfigFieldKind::Boolean | ConfigFieldKind::Enum
                ) {
                    if let Some(value) = draft
                        .values
                        .get(key)
                        .or_else(|| saved.get(key))
                        .or(field.default.as_ref())
                    {
                        values.insert(key.clone(), value.clone());
                    }
                }
            }
            draft.values = values;
            for (key, field) in &schema.properties {
                let initial = match field.kind {
                    ConfigFieldKind::String | ConfigFieldKind::Path => saved
                        .get(key)
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    ConfigFieldKind::Number => saved
                        .get(key)
                        .map(json_value_display)
                        .unwrap_or_default(),
                    ConfigFieldKind::Secret => String::new(),
                    ConfigFieldKind::Boolean | ConfigFieldKind::Enum => continue,
                };
                let placeholder = field
                    .placeholder
                    .clone()
                    .unwrap_or_else(|| field.title.clone());
                let input_key = (id.clone(), key.clone());
                self.plugin_config_inputs
                    .entry(input_key)
                    .or_insert_with(|| make_input(cx, &placeholder, &initial, &colors));
            }
        }
        self.plugin_config_drafts
            .retain(|id, _| valid_ids.contains(id));
        self.plugin_grants.retain(|id, _| valid_ids.contains(id));
        self.plugin_secret_keys.retain(|id, _| valid_ids.contains(id));
        self.plugin_config_inputs.retain(|(id, field), _| {
            manifests
                .iter()
                .find(|manifest| manifest.id == *id)
                .and_then(|manifest| manifest.ui.as_ref())
                .and_then(|ui| ui.config.as_ref())
                .is_some_and(|schema| {
                    schema.properties.get(field).is_some_and(|f| {
                        matches!(
                            f.kind,
                            ConfigFieldKind::String
                                | ConfigFieldKind::Number
                                | ConfigFieldKind::Path
                                | ConfigFieldKind::Secret
                        )
                    })
                })
        });
        if let Some(pending) = &self.pending_plugin_action {
            let exists = manifests
                .iter()
                .find(|manifest| manifest.id == pending.0)
                .and_then(|manifest| manifest.ui.as_ref())
                .and_then(|ui| ui.page.as_ref())
                .is_some_and(|page| page.actions.iter().any(|action| action.id == pending.1));
            if !exists {
                self.pending_plugin_action = None;
            }
        }
        self.refresh_plugin_audit();
    }

    pub(crate) fn plugin_manifest(&self, plugin_id: &str) -> Option<PluginManifest> {
        self.plugins
            .iter()
            .filter(|plugin| plugin.is_valid())
            .filter_map(|plugin| plugin.manifest.clone())
            .find(|manifest| manifest.id == plugin_id)
    }

    pub(crate) fn plugin_enabled(&self, plugin_id: &str) -> bool {
        self.plugins
            .iter()
            .find(|plugin| plugin.id == plugin_id)
            .is_some_and(|plugin| plugin.is_valid() && plugin.enabled)
    }

    /// IDs and titles of enabled plugins that declare the given UI slot.
    pub(crate) fn plugin_ui_slots(&self, placement: UiPlacement) -> Vec<(String, String)> {
        let mut slots: Vec<(String, String)> = self
            .plugins
            .iter()
            .filter(|plugin| plugin.is_valid() && plugin.enabled)
            .filter_map(|plugin| plugin.manifest.as_ref())
            .filter(|manifest| manifest.has_capability(CAPABILITY_UI))
            .filter_map(|manifest| {
                let ui = manifest.ui.as_ref()?;
                if ui.placement != placement {
                    return None;
                }
                Some((
                    manifest.id.clone(),
                    ui.display_title(&manifest.name).to_string(),
                ))
            })
            .collect();
        slots.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        slots
    }

    fn start_plugin_install_task(
        &mut self,
        package_path: PathBuf,
        allow_overwrite: bool,
        grants: Option<PluginGrants>,
        grants_customized: bool,
        cx: &mut Context<Self>,
    ) {
        self.plugin_installing = true;
        self.set_status(StatusMessage::info(if allow_overwrite {
            "正在覆盖安装插件…"
        } else {
            "正在安装插件…"
        }));
        let tx = self.events_tx.clone();
        let data_dir = self.store.data_dir().to_path_buf();
        std::thread::spawn(move || {
            let manager = PluginManager::new(&data_dir);
            let result = match manager.install_from_path(&package_path, allow_overwrite) {
                Ok(manifest) => {
                    let grants_result = grants
                        .as_ref()
                        .map(|grants| {
                            PluginPermissionStore::new(&data_dir).save_audited(
                                &manifest,
                                grants,
                                Some(&AuditLog::new(&data_dir)),
                            )
                        })
                        .transpose();
                    match grants_result {
                        Ok(_) => Ok(manifest),
                        Err(err) => Err(format!("插件已安装，但保存权限失败：{err}")),
                    }
                }
                Err(err) => Err(err.to_string()),
            };
            let _ = tx.send(AppEvent::PluginInstallFinished {
                package_path,
                allow_overwrite,
                grants,
                grants_customized,
                result,
            });
        });
        cx.notify();
    }

    pub fn install_plugin_pick(&mut self, cx: &mut Context<Self>) {
        if self.plugin_installing {
            self.set_status(StatusMessage::info("正在安装插件，请稍候"));
            cx.notify();
            return;
        }
        self.plugin_installing = true;
        self.pending_plugin_overwrite = None;
        self.pending_plugin_uninstall = None;
        self.plugin_install_wizard = None;
        self.set_status(StatusMessage::info("正在选择插件包…"));
        let tx = self.events_tx.clone();
        let data_dir = self.store.data_dir().to_path_buf();
        std::thread::spawn(move || {
            let Some(path) = rfd::FileDialog::new()
                .set_title("选择 TuneUnseal 插件包")
                .add_filter("TuneUnseal 插件包", &["tupkg"])
                .pick_file()
            else {
                let _ = tx.send(AppEvent::PluginInstallCancelled);
                return;
            };
            let manager = PluginManager::new(data_dir);
            let result = manager
                .preview_from_path(&path)
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::PluginPreviewFinished {
                package_path: path,
                result,
            });
        });
        cx.notify();
    }

    pub fn cancel_plugin_install_wizard(&mut self, cx: &mut Context<Self>) {
        if self.plugin_installing {
            return;
        }
        self.plugin_install_wizard = None;
        self.status_message = None;
        cx.notify();
    }

    pub fn confirm_plugin_install_wizard(&mut self, cx: &mut Context<Self>) {
        if self.plugin_installing {
            self.set_status(StatusMessage::info("正在安装插件，请稍候"));
            cx.notify();
            return;
        }
        let Some(wizard) = self.plugin_install_wizard.take() else {
            return;
        };
        self.pending_plugin_overwrite = None;
        self.pending_plugin_uninstall = None;
        let existing = self
            .plugins
            .iter()
            .any(|plugin| plugin.id == wizard.manifest.id && plugin.is_valid());
        let grants = if wizard.grants_customized {
            wizard.grants.clone()
        } else if existing {
            PluginPermissionStore::new(self.store.data_dir()).load(&wizard.manifest)
        } else {
            wizard.grants.clone()
        };
        self.start_plugin_install_task(
            wizard.package_path,
            false,
            Some(grants),
            wizard.grants_customized,
            cx,
        );
    }

    /// Update one network host permission while reviewing a package.
    pub fn set_wizard_network_grant(
        &mut self,
        host: &str,
        mode: GrantMode,
        cx: &mut Context<Self>,
    ) {
        if let Some(wizard) = self.plugin_install_wizard.as_mut() {
            wizard.grants.network.insert(host.to_string(), mode);
            wizard.grants_customized = true;
        }
        cx.notify();
    }

    /// Update one file read/write mode while reviewing a package.
    pub fn set_wizard_file_grant_mode(
        &mut self,
        kind: PluginFileGrantKind,
        mode: GrantMode,
        cx: &mut Context<Self>,
    ) {
        let Some(wizard) = self.plugin_install_wizard.as_mut() else {
            return;
        };
        if !file_grant_declared(&wizard.manifest, kind) {
            return;
        }
        let grant = file_grant_mut(&mut wizard.grants, kind);
        if mode == GrantMode::Allow && grant.directories.is_empty() {
            self.set_status(StatusMessage::error(
                "请先添加授权目录，再将文件权限设为“允许”",
            ));
            cx.notify();
            return;
        }
        grant.mode = mode;
        wizard.grants_customized = true;
        cx.notify();
    }

    pub fn remove_wizard_grant_directory(
        &mut self,
        kind: PluginFileGrantKind,
        dir: &str,
        cx: &mut Context<Self>,
    ) {
        if let Some(wizard) = self.plugin_install_wizard.as_mut() {
            let grant = file_grant_mut(&mut wizard.grants, kind);
            grant.directories.retain(|d| d != dir);
            if grant.mode == GrantMode::Allow && grant.directories.is_empty() {
                grant.mode = GrantMode::Ask;
            }
            wizard.grants_customized = true;
        }
        cx.notify();
    }

    pub fn confirm_plugin_overwrite(&mut self, cx: &mut Context<Self>) {
        if self.plugin_installing {
            self.set_status(StatusMessage::info("正在安装插件，请稍候"));
            cx.notify();
            return;
        }
        let Some(pending) = self.pending_plugin_overwrite.take() else {
            return;
        };
        self.pending_plugin_uninstall = None;
        self.start_plugin_install_task(
            pending.package_path,
            true,
            pending.grants,
            pending.grants_customized,
            cx,
        );
    }

    pub fn cancel_plugin_overwrite(&mut self, cx: &mut Context<Self>) {
        if self.plugin_installing {
            return;
        }
        self.pending_plugin_overwrite = None;
        self.status_message = None;
        cx.notify();
    }

    pub fn toggle_plugin_enabled(&mut self, plugin_id: &str, cx: &mut Context<Self>) {
        let was_enabled = self.settings.is_plugin_enabled(plugin_id);
        self.settings.set_plugin_enabled(plugin_id, !was_enabled);
        match self.store.save_settings(&self.settings) {
            Ok(()) => {
                self.refresh_plugins(cx);
                let name = self
                    .plugins
                    .iter()
                    .find(|p| p.id == plugin_id)
                    .and_then(|p| p.manifest.as_ref())
                    .map(|m| m.name.clone())
                    .unwrap_or_else(|| plugin_id.to_string());
                self.set_status(StatusMessage::success(if was_enabled {
                    format!("已停用插件：{name}")
                } else {
                    format!("已启用插件：{name}")
                }));
            }
            Err(err) => {
                self.settings.set_plugin_enabled(plugin_id, was_enabled);
                self.set_status(StatusMessage::error(format!("保存插件状态失败：{err}")));
            }
        }
        cx.notify();
    }

    pub fn request_plugin_uninstall(&mut self, plugin_id: String, cx: &mut Context<Self>) {
        self.pending_plugin_uninstall = Some(plugin_id);
        cx.notify();
    }

    pub fn cancel_plugin_uninstall(&mut self, cx: &mut Context<Self>) {
        self.pending_plugin_uninstall = None;
        cx.notify();
    }

    pub fn confirm_plugin_uninstall(&mut self, plugin_id: &str, cx: &mut Context<Self>) {
        let manager = PluginManager::new(self.store.data_dir());
        match manager.uninstall(plugin_id) {
            Ok(()) => {
                if !self.settings.is_plugin_enabled(plugin_id) {
                    self.settings.set_plugin_enabled(plugin_id, true);
                    let _ = self.store.save_settings(&self.settings);
                }
                self.pending_plugin_uninstall = None;
                self.refresh_plugins(cx);
                self.set_status(StatusMessage::success(format!("已卸载插件：{plugin_id}")));
            }
            Err(err) => {
                self.pending_plugin_uninstall = None;
                self.refresh_plugins(cx);
                self.set_status(StatusMessage::error(format!("卸载插件失败：{err}")));
            }
        }
        cx.notify();
    }

    /// Persist grants for an installed plugin, updating the cache and audit log.
    fn save_plugin_grants(
        &mut self,
        manifest: &PluginManifest,
        grants: &PluginGrants,
        cx: &mut Context<Self>,
    ) -> bool {
        let store = PluginPermissionStore::new(self.store.data_dir());
        match store.save_audited(
            manifest,
            grants,
            Some(&AuditLog::new(self.store.data_dir())),
        ) {
            Ok(saved) => {
                self.plugin_grants.insert(manifest.id.clone(), saved);
                self.refresh_plugin_audit();
                true
            }
            Err(err) => {
                self.set_status(StatusMessage::error(format!("保存权限失败：{err}")));
                cx.notify();
                false
            }
        }
    }

    pub fn set_plugin_network_grant(
        &mut self,
        plugin_id: &str,
        host: &str,
        mode: GrantMode,
        cx: &mut Context<Self>,
    ) {
        let Some(manifest) = self.plugin_manifest(plugin_id) else {
            return;
        };
        let Some(mut grants) = self.plugin_grants.get(plugin_id).cloned() else {
            return;
        };
        grants.network.insert(host.to_string(), mode);
        if self.save_plugin_grants(&manifest, &grants, cx) {
            self.set_status(StatusMessage::success(format!(
                "已更新 {} 的网络权限：{host} → {}",
                manifest.name,
                grant_mode_label(mode)
            )));
        }
        cx.notify();
    }

    pub fn set_plugin_file_grant_mode(
        &mut self,
        plugin_id: &str,
        kind: PluginFileGrantKind,
        mode: GrantMode,
        cx: &mut Context<Self>,
    ) {
        let Some(manifest) = self.plugin_manifest(plugin_id) else {
            return;
        };
        if !file_grant_declared(&manifest, kind) {
            return;
        }
        let Some(mut grants) = self.plugin_grants.get(plugin_id).cloned() else {
            return;
        };
        let grant = file_grant_mut(&mut grants, kind);
        if mode == GrantMode::Allow && grant.directories.is_empty() {
            self.set_status(StatusMessage::error(
                "请先添加授权目录，再将文件权限设为“允许”",
            ));
            cx.notify();
            return;
        }
        grant.mode = mode;
        if self.save_plugin_grants(&manifest, &grants, cx) {
            self.set_status(StatusMessage::success(format!(
                "已更新 {} 的 {} 权限：{}",
                manifest.name,
                file_field_name(kind),
                grant_mode_label(mode)
            )));
        }
        cx.notify();
    }

    pub fn remove_plugin_grant_directory(
        &mut self,
        plugin_id: &str,
        kind: PluginFileGrantKind,
        dir: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(manifest) = self.plugin_manifest(plugin_id) else {
            return;
        };
        let Some(mut grants) = self.plugin_grants.get(plugin_id).cloned() else {
            return;
        };
        {
            let grant = file_grant_mut(&mut grants, kind);
            grant.directories.retain(|d| d != dir);
            if grant.mode == GrantMode::Allow && grant.directories.is_empty() {
                grant.mode = GrantMode::Ask;
            }
        }
        if self.save_plugin_grants(&manifest, &grants, cx) {
            self.set_status(StatusMessage::success(format!("已移除授权目录：{dir}")));
        }
        cx.notify();
    }

    pub fn revoke_all_plugin_grants(&mut self, plugin_id: &str, cx: &mut Context<Self>) {
        let Some(manifest) = self.plugin_manifest(plugin_id) else {
            return;
        };
        let Some(mut grants) = self.plugin_grants.get(plugin_id).cloned() else {
            return;
        };
        for host in &manifest.permissions.network_hosts {
            grants.network.insert(host.clone(), GrantMode::Deny);
        }
        grants.file_read = FileGrant {
            mode: GrantMode::Deny,
            directories: Vec::new(),
        };
        grants.file_write = FileGrant {
            mode: GrantMode::Deny,
            directories: Vec::new(),
        };
        if self.save_plugin_grants(&manifest, &grants, cx) {
            self.set_status(StatusMessage::success(format!(
                "已撤销 {} 的全部权限",
                manifest.name
            )));
        }
        cx.notify();
    }

    pub fn pick_plugin_directory(&mut self, target: PluginDirTarget, cx: &mut Context<Self>) {
        let tx = self.events_tx.clone();
        std::thread::spawn(move || {
            let picked = rfd::FileDialog::new().set_title("选择授权目录").pick_folder();
            let _ = tx.send(AppEvent::PluginDirPicked {
                target,
                result: Ok(picked),
            });
        });
        cx.notify();
    }

    pub fn toggle_plugin_bool_config(
        &mut self,
        plugin_id: &str,
        key: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(manifest) = self.plugin_manifest(plugin_id) else {
            return;
        };
        let Some(schema) = manifest
            .ui
            .as_ref()
            .and_then(|ui| ui.config.as_ref())
            .cloned()
        else {
            return;
        };
        let Some(field) = schema.properties.get(key) else {
            return;
        };
        let default = field
            .default
            .clone()
            .unwrap_or(Value::Bool(false));
        let draft = self
            .plugin_config_drafts
            .entry(plugin_id.to_string())
            .or_insert_with(|| PluginConfigDraft {
                plugin_id: plugin_id.to_string(),
                values: BTreeMap::new(),
            });
        let current = draft
            .values
            .get(key)
            .unwrap_or(&default)
            .as_bool()
            .unwrap_or(false);
        draft.values.insert(key.to_string(), Value::Bool(!current));
        cx.notify();
    }

    pub fn cycle_plugin_enum_config(
        &mut self,
        plugin_id: &str,
        key: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(manifest) = self.plugin_manifest(plugin_id) else {
            return;
        };
        let Some(schema) = manifest
            .ui
            .as_ref()
            .and_then(|ui| ui.config.as_ref())
            .cloned()
        else {
            return;
        };
        let Some(field) = schema.properties.get(key) else {
            return;
        };
        if field.enum_values.is_empty() {
            return;
        }
        let fallback = field
            .default
            .clone()
            .unwrap_or_else(|| field.enum_values[0].clone());
        let draft = self
            .plugin_config_drafts
            .entry(plugin_id.to_string())
            .or_insert_with(|| PluginConfigDraft {
                plugin_id: plugin_id.to_string(),
                values: BTreeMap::new(),
            });
        let current = draft
            .values
            .get(key)
            .cloned()
            .unwrap_or_else(|| fallback.clone());
        let index = field
            .enum_values
            .iter()
            .position(|value| value == &current)
            .unwrap_or(0);
        let next = field.enum_values[(index + 1) % field.enum_values.len()].clone();
        draft.values.insert(key.to_string(), next);
        cx.notify();
    }

    pub fn save_plugin_config(&mut self, plugin_id: &str, cx: &mut Context<Self>) {
        let Some(manifest) = self.plugin_manifest(plugin_id) else {
            return;
        };
        let Some(schema) = manifest
            .ui
            .as_ref()
            .and_then(|ui| ui.config.as_ref())
            .cloned()
        else {
            return;
        };
        let draft = self.plugin_config_drafts.get(plugin_id).cloned();
        let mut values: BTreeMap<String, Value> = BTreeMap::new();
        for (key, field) in &schema.properties {
            match field.kind {
                ConfigFieldKind::Secret => continue,
                ConfigFieldKind::String | ConfigFieldKind::Path => {
                    let text = self
                        .plugin_config_inputs
                        .get(&(plugin_id.to_string(), key.clone()))
                        .map(|input| input.read(cx).text())
                        .unwrap_or_default();
                    values.insert(key.clone(), Value::String(text));
                }
                ConfigFieldKind::Number => {
                    let text = self
                        .plugin_config_inputs
                        .get(&(plugin_id.to_string(), key.clone()))
                        .map(|input| input.read(cx).text())
                        .unwrap_or_default();
                    let trimmed = text.trim();
                    if trimmed.is_empty() {
                        if schema.required.contains(key) {
                            self.set_status(StatusMessage::error(format!(
                                "配置项 {} 不能为空",
                                field.title
                            )));
                            cx.notify();
                            return;
                        }
                    } else {
                        match trimmed.parse::<f64>() {
                            Ok(number) if number.is_finite() => {
                                if let Some(number) = serde_json::Number::from_f64(number) {
                                    values.insert(key.clone(), Value::Number(number));
                                } else {
                                    self.set_status(StatusMessage::error(format!(
                                        "配置项 {} 必须是有效数字",
                                        field.title
                                    )));
                                    cx.notify();
                                    return;
                                }
                            }
                            _ => {
                                self.set_status(StatusMessage::error(format!(
                                    "配置项 {} 必须是有效数字",
                                    field.title
                                )));
                                cx.notify();
                                return;
                            }
                        }
                    }
                }
                ConfigFieldKind::Boolean => {
                    let value = draft
                        .as_ref()
                        .and_then(|draft| draft.values.get(key))
                        .cloned()
                        .or_else(|| field.default.clone())
                        .unwrap_or(Value::Bool(false));
                    values.insert(key.clone(), value);
                }
                ConfigFieldKind::Enum => {
                    if let Some(value) = draft
                        .as_ref()
                        .and_then(|draft| draft.values.get(key))
                        .cloned()
                        .or_else(|| field.default.clone())
                    {
                        values.insert(key.clone(), value);
                    }
                }
            }
        }
        let store = PluginConfigStore::new(self.store.data_dir());
        match store.save_values(plugin_id, &schema, &values) {
            Ok(saved) => {
                if let Some(draft) = self.plugin_config_drafts.get_mut(plugin_id) {
                    draft.values = initial_plugin_config_values(&schema, &saved);
                }
                self.set_status(StatusMessage::success(format!(
                    "已保存插件配置：{}",
                    manifest.name
                )));
            }
            Err(err) => {
                self.set_status(StatusMessage::error(format!("保存插件配置失败：{err}")))
            }
        }
        cx.notify();
    }

    pub fn save_plugin_secret(&mut self, plugin_id: &str, key: &str, cx: &mut Context<Self>) {
        let Some(manifest) = self.plugin_manifest(plugin_id) else {
            return;
        };
        let input_key = (plugin_id.to_string(), key.to_string());
        let text = self
            .plugin_config_inputs
            .get(&input_key)
            .map(|input| input.read(cx).text())
            .unwrap_or_default();
        let store = PluginConfigStore::new(self.store.data_dir());
        match store.set_secret(&manifest, key, &text) {
            Ok(()) => {
                let cleared = text.is_empty();
                if let Some(input) = self.plugin_config_inputs.get(&input_key) {
                    input.update(cx, |input, cx| input.set_text_without_window("", cx));
                }
                self.plugin_secret_keys
                    .insert(plugin_id.to_string(), store.secret_keys(plugin_id));
                let title = manifest
                    .ui
                    .as_ref()
                    .and_then(|ui| ui.config.as_ref())
                    .and_then(|schema| schema.properties.get(key))
                    .map(|field| field.title.clone())
                    .unwrap_or_else(|| key.to_string());
                self.set_status(StatusMessage::success(if cleared {
                    format!("已移除密钥：{title}")
                } else {
                    format!("已保存密钥：{title}")
                }));
            }
            Err(err) => {
                self.set_status(StatusMessage::error(format!("保存密钥失败：{err}")))
            }
        }
        cx.notify();
    }

    pub fn pick_plugin_config_path(
        &mut self,
        plugin_id: &str,
        field: &str,
        path_kind: PathKind,
        cx: &mut Context<Self>,
    ) {
        let tx = self.events_tx.clone();
        let plugin_id = plugin_id.to_string();
        let field = field.to_string();
        std::thread::spawn(move || {
            let path = match path_kind {
                PathKind::Directory => rfd::FileDialog::new()
                    .set_title("选择插件配置目录")
                    .pick_folder(),
                PathKind::File | PathKind::Any => rfd::FileDialog::new()
                    .set_title("选择插件配置文件")
                    .pick_file(),
            };
            let _ = tx.send(AppEvent::PluginConfigPickFinished {
                plugin_id,
                field,
                path,
            });
        });
        cx.notify();
    }

    pub fn clear_pending_plugin_action(&mut self, cx: &mut Context<Self>) {
        self.pending_plugin_action = None;
        cx.notify();
    }

    pub fn trigger_plugin_action(
        &mut self,
        plugin_id: &str,
        action_id: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(manifest) = self.plugin_manifest(plugin_id) else {
            return;
        };
        let Some(action) = manifest
            .ui
            .as_ref()
            .and_then(|ui| ui.page.as_ref())
            .and_then(|page| page.actions.iter().find(|action| action.id == action_id))
            .cloned()
        else {
            return;
        };
        if action.confirm.is_some()
            && self.pending_plugin_action.as_ref()
                != Some(&(plugin_id.to_string(), action_id.to_string()))
        {
            self.pending_plugin_action = Some((plugin_id.to_string(), action_id.to_string()));
            cx.notify();
            return;
        }
        self.pending_plugin_action = None;
        if self.plugin_action_running {
            self.set_status(StatusMessage::info("有插件操作正在运行，请稍候"));
            cx.notify();
            return;
        }
        if !self.plugin_enabled(plugin_id) {
            self.set_status(StatusMessage::error(
                "插件已停用，请先在「插件管理」中启用",
            ));
            cx.notify();
            return;
        }
        self.plugin_action_running = true;
        self.plugin_action_result = None;
        self.plugin_output_scroll
            .set_offset(gpui::point(px(0.), px(0.)));
        self.set_status(StatusMessage::info(format!(
            "正在运行插件操作：{}",
            action.label
        )));
        let tx = self.events_tx.clone();
        let data_dir = self.store.data_dir().to_path_buf();
        let plugin_id = plugin_id.to_string();
        let action_id = action.id.clone();
        let method = action.method_name().to_string();
        let action_label = action.label.clone();
        std::thread::spawn(move || {
            let outcome = (|| -> Result<(bool, String), String> {
                let manager = PluginManager::new(&data_dir);
                let (manifest, wasm) = manager
                    .load_wasm(&plugin_id)
                    .map_err(|err| err.to_string())?;
                let grants = PluginPermissionStore::new(&data_dir).load(&manifest);
                let config = PluginConfigStore::new(&data_dir).effective_values(&manifest);
                let params = json!({ "action": action_id, "config": config });
                let prompt_tx = tx.clone();
                let prompt: PermissionPrompter =
                    Arc::new(move |request: &PermissionRequest| {
                        let (reply_tx, reply_rx) = mpsc::sync_channel::<bool>(1);
                        if prompt_tx
                            .send(AppEvent::PluginPermissionPrompt {
                                request: request.clone(),
                                reply: reply_tx,
                            })
                            .is_err()
                        {
                            return false;
                        }
                        reply_rx
                            .recv_timeout(Duration::from_secs(60))
                            .unwrap_or(false)
                    });
                let runtime = PluginRuntime::new(manifest, &wasm)
                    .map_err(|err| err.to_string())?
                    .with_data_dir(data_dir.clone())
                    .with_grants(grants)
                    .with_permission_prompt(prompt);
                let response = runtime
                    .call_with_timeout(&method, &params, Duration::from_secs(60))
                    .map_err(|err| err.to_string())?;
                let mut output = if response.ok {
                    match &response.data {
                        Some(value) => serde_json::to_string_pretty(value)
                            .unwrap_or_else(|_| value.to_string()),
                        None => "（无返回数据）".to_string(),
                    }
                } else if let Some(error) = &response.error {
                    format!("错误（{}）：{}", error.code, error.message)
                } else {
                    "插件返回失败".to_string()
                };
                if !response.logs.is_empty() {
                    output.push_str("\n\n日志：\n");
                    output.push_str(&response.logs.join("\n"));
                }
                Ok((response.ok, output))
            })();
            let result = match outcome {
                Ok((ok, output)) => PluginActionResult {
                    plugin_id: plugin_id.clone(),
                    action_label: action_label.clone(),
                    ok,
                    output,
                },
                Err(err) => PluginActionResult {
                    plugin_id: plugin_id.clone(),
                    action_label: action_label.clone(),
                    ok: false,
                    output: err,
                },
            };
            let _ = tx.send(AppEvent::PluginActionFinished { result });
        });
        cx.notify();
    }

    pub fn respond_plugin_permission(&mut self, allow: bool, cx: &mut Context<Self>) {
        if let Some(pending) = self.pending_plugin_permission.take() {
            let _ = pending.reply.send(allow);
        }
        cx.notify();
    }

    // ------------------------------------------------------------------ built-in online search

    pub fn start_online_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.online_searching {
            return;
        }
        let query = self.online_query_input.read(cx).text().trim().to_string();
        if query.is_empty() {
            self.set_status(StatusMessage::error("请输入关键词"));
            let query_handle = self.online_query_input.read(cx).focus_handle(cx);
            if !query_handle.is_focused(window) {
                window.focus(&query_handle, cx);
            }
            cx.notify();
            return;
        }
        let availability = self.online_plugin_availability_state();
        if availability != OnlinePluginAvailability::Ready {
            let message = match availability {
                OnlinePluginAvailability::NotInstalled => {
                    "尚未安装在线搜索插件，请前往「插件管理」安装并启用插件"
                }
                OnlinePluginAvailability::DisabledOrInvalid | OnlinePluginAvailability::Ready => {
                    "在线搜索插件未启用，请前往「插件管理」启用插件后重试"
                }
            };
            self.set_status(StatusMessage::error(message));
            cx.notify();
            return;
        }
        let available = self.online_plugin_ids();
        let sources = self.settings.online_selected_sources_for(&available);
        if sources.is_empty() {
            self.set_status(StatusMessage::error("至少勾选一个音源"));
            self.online_settings_expanded = true;
            cx.notify();
            return;
        }
        self.online_search_id = self.online_search_id.wrapping_add(1);
        let search_id = self.online_search_id;
        self.reset_main_scroll_to_top(Some(ScrollMemoryKey::OnlineSearch));
        self.online_searching = true;
        self.online_search_query = query.clone();
        self.online_search_sources = sources.clone();
        self.online_done_sources.clear();
        self.online_preview.clear();
        self.online_results.clear();
        self.online_errors.clear();
        self.online_audio_downloading = None;
        // New search generation: selection and inline download states reset,
        // while already running download tasks keep writing in the background.
        self.online_selected_tracks.clear();
        self.online_download_states.clear();
        self.online_errors_expanded = None;
        self.online_focus_rects.borrow_mut().clear();
        self.prune_online_focus_handles();
        let options = OnlineSearchOptions {
            sources,
            query: query.clone(),
            limit: self.settings.online_limit,
            config: self.online_config(),
        };
        let tx = self.events_tx.clone();
        std::thread::spawn(move || {
            online::search_online(&options, move |event| {
                let app_event = match event {
                    OnlineSearchEvent::SourceFinished {
                        source_id,
                        rows,
                        error,
                    } => AppEvent::OnlineSourceFinished {
                        search_id,
                        source_id,
                        rows,
                        error,
                    },
                    OnlineSearchEvent::Done(result) => AppEvent::OnlineSearchDone { search_id, result },
                };
                let _ = tx.send(app_event);
            });
        });
        cx.notify();
    }

    pub fn toggle_online_source(&mut self, source_id: &str, selected: bool, cx: &mut Context<Self>) {
        let available = self.online_plugin_ids();
        self.settings.toggle_online_source(source_id, selected, &available);
        let _ = self.store.save_settings(&self.settings);
        cx.notify();
    }

    pub(crate) fn online_source_selected(&self, source_id: &str) -> bool {
        let available = self.online_plugin_ids();
        self.settings.online_source_selected_for(source_id, &available)
    }

    pub fn toggle_online_show_hidden(&mut self, cx: &mut Context<Self>) {
        self.online_show_hidden = !self.online_show_hidden;
        self.preserve_main_scroll_for_layout_change(cx);
        cx.notify();
    }

    pub fn adjust_online_limit(&mut self, delta: i32, cx: &mut Context<Self>) {
        let current = self.settings.online_limit as i32;
        let next = (current + delta)
            .clamp(online::ONLINE_LIMIT_MIN as i32, online::ONLINE_LIMIT_MAX as i32)
            as u32;
        if next != self.settings.online_limit {
            self.settings.set_online_limit(next);
            let _ = self.store.save_settings(&self.settings);
            cx.notify();
        }
    }

    pub fn clear_online_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.online_filter_input
            .update(cx, |input, cx| input.clear(window, cx));
        self.online_filter_text.clear();
        self.preserve_main_scroll_for_layout_change(cx);
        cx.notify();
    }

    pub fn play_online_track(&mut self, track: OnlineTrack, cx: &mut Context<Self>) {
        if !track.playable || self.online_audio_downloading.is_some() {
            return;
        }
        let key = track.key();
        let search_id = self.online_search_id;
        self.online_audio_downloading = Some(key.clone());
        self.set_status(StatusMessage::info(format!("获取音频中…：{}", track.title)));
        let tx = self.events_tx.clone();
        let cache_dir = self.store.cache_dir().to_path_buf();
        let config = self.online_config();
        std::thread::spawn(move || {
            let result = online::acquire_online_audio(&track, &cache_dir, &config)
                .map_err(|err| err.to_string());
            let _ = tx.send(AppEvent::OnlineAudioReady {
                search_id,
                track_key: key,
                track,
                result,
            });
        });
        cx.notify();
    }

    fn current_online_tracks(&self) -> &[OnlineTrack] {
        if self.online_searching {
            &self.online_preview
        } else {
            &self.online_results
        }
    }

    /// Currently visible result rows for the live filter and hidden toggle.
    pub(crate) fn online_visible_tracks(&self, filter: &str) -> Vec<OnlineTrack> {
        self.current_online_tracks()
            .iter()
            .filter(|track| {
                (track.playable || self.online_show_hidden)
                    && online::online_filter_matches(track, filter)
            })
            .cloned()
            .collect()
    }

    pub fn toggle_online_track_selected(&mut self, track_key: String, cx: &mut Context<Self>) {
        toggle_online_track_selected(&mut self.online_selected_tracks, &track_key);
        cx.notify();
    }

    pub fn toggle_online_select_all(
        &mut self,
        visible_playable_keys: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        toggle_online_select_all(
            &mut self.online_selected_tracks,
            &visible_playable_keys,
        );
        cx.notify();
    }

    /// Download one playable online search row into the effective download
    /// directory. Duplicate clicks for the same in-flight track are ignored.
    pub fn download_online_track(&mut self, track: OnlineTrack, cx: &mut Context<Self>) {
        if !track.playable {
            return;
        }
        let track_key = track.key();
        if !begin_online_download_task(
            &mut self.online_download_in_flight,
            &mut self.online_download_states,
            &track_key,
        ) {
            return;
        }
        let search_id = self.online_search_id;
        let download_dir =
            download::effective_download_dir(&self.settings, self.store.data_dir());
        let config = self.online_config();
        let tx = self.events_tx.clone();
        self.set_status(StatusMessage::info(format!("正在下载：{}", track.title)));
        std::thread::spawn(move || {
            let result = download::download_online_track_with_report(&track, &download_dir, &config)
                .map_err(|err| err.to_string());
            let _ = tx.send(AppEvent::OnlineDownloadFinished {
                search_id,
                batch: false,
                track_key,
                result,
            });
        });
        cx.notify();
    }

    /// Download all selected playable tracks with a per-invocation bounded
    /// worker pool (up to 3 concurrent downloads) in background threads.
    /// Separate batch invocations and single-track downloads do not share a
    /// global concurrency limit.
    pub fn download_selected_online_tracks(&mut self, cx: &mut Context<Self>) {
        let tracks: Vec<OnlineTrack> = self
            .current_online_tracks()
            .iter()
            .filter(|track| {
                track.playable && self.online_selected_tracks.contains(&track.key())
            })
            .cloned()
            .collect();
        if tracks.is_empty() {
            self.set_status(StatusMessage::info("没有可下载的已选歌曲"));
            cx.notify();
            return;
        }
        let mut jobs = Vec::new();
        for track in tracks {
            let track_key = track.key();
            if begin_online_download_task(
                &mut self.online_download_in_flight,
                &mut self.online_download_states,
                &track_key,
            ) {
                jobs.push((track_key, track));
            }
        }
        if jobs.is_empty() {
            self.set_status(StatusMessage::info("所选歌曲正在下载中"));
            cx.notify();
            return;
        }
        let job_count = jobs.len();
        let search_id = self.online_search_id;
        let download_dir =
            download::effective_download_dir(&self.settings, self.store.data_dir());
        let config = self.online_config();
        let tx = self.events_tx.clone();
        self.set_status(StatusMessage::info(format!(
            "开始下载 {job_count} 首歌曲…"
        )));
        std::thread::spawn(move || {
            let queue = Arc::new(Mutex::new(VecDeque::from(jobs)));
            let worker_count = 3usize.min(job_count);
            let mut handles = Vec::with_capacity(worker_count);
            for _ in 0..worker_count {
                let queue = Arc::clone(&queue);
                let worker_tx = tx.clone();
                let dir = download_dir.clone();
                let worker_config = config.clone();
                handles.push(std::thread::spawn(move || {
                    let mut success = 0usize;
                    let mut failure = 0usize;
                    let mut cover_warnings = 0usize;
                    let mut first_cover_warning: Option<String> = None;
                    let mut first_error: Option<String> = None;
                    loop {
                        let next = {
                            match queue.lock() {
                                Ok(mut guard) => guard.pop_front(),
                                Err(_) => None,
                            }
                        };
                        let Some((track_key, track)) = next else {
                            break;
                        };
                        let result =
                            download::download_online_track_with_report(&track, &dir, &worker_config)
                                .map_err(|err| err.to_string());
                        match &result {
                            Ok(outcome) => {
                                success += 1;
                                if let Some(warning) = &outcome.cover_warning {
                                    cover_warnings += 1;
                                    if first_cover_warning.is_none() {
                                        first_cover_warning = Some(warning.clone());
                                    }
                                }
                            }
                            Err(err) => {
                                failure += 1;
                                if first_error.is_none() {
                                    first_error = Some(err.clone());
                                }
                            }
                        }
                        let _ = worker_tx.send(AppEvent::OnlineDownloadFinished {
                            search_id,
                            batch: true,
                            track_key,
                            result,
                        });
                    }
                    (success, failure, cover_warnings, first_error, first_cover_warning)
                }));
            }
            let mut success = 0usize;
            let mut failure = 0usize;
            let mut cover_warnings = 0usize;
            let mut first_error: Option<String> = None;
            let mut first_cover_warning: Option<String> = None;
            for handle in handles {
                if let Ok((ok, failed, warned, error, cover_warning)) = handle.join() {
                    success += ok;
                    failure += failed;
                    cover_warnings += warned;
                    if first_error.is_none() {
                        first_error = error;
                    }
                    if first_cover_warning.is_none() {
                        first_cover_warning = cover_warning;
                    }
                }
            }
            let _ = tx.send(AppEvent::OnlineBatchDownloadFinished {
                success,
                failure,
                cover_warnings,
                first_cover_warning,
                first_error,
            });
        });
        cx.notify();
    }

    // ------------------------------------------------------------------ DSP / equalizer

    fn apply_dsp(&mut self, dsp: tuneunseal_core::DspSettings, cx: &mut Context<Self>) {
        self.settings.apply_dsp(&dsp);
        let _ = self.store.save_settings(&self.settings);
        self.engine.set_dsp(self.settings.dsp());
        cx.notify();
    }

    pub fn set_eq_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let mut dsp = self.settings.dsp();
        dsp.eq_enabled = enabled;
        self.apply_dsp(dsp, cx);
    }

    pub fn select_eq_preset(&mut self, preset_id: &str, cx: &mut Context<Self>) {
        let Some(preset) = tuneunseal_core::eq_preset(preset_id) else {
            return;
        };
        let mut dsp = self.settings.dsp();
        dsp.eq_preset = preset.id.to_string();
        dsp.eq_gains_db = preset.gains_db;
        self.apply_dsp(dsp, cx);
    }

    pub fn set_eq_gain(&mut self, band: usize, gain_db: f32, cx: &mut Context<Self>) {
        if band >= tuneunseal_core::EQ_BAND_COUNT {
            return;
        }
        let mut dsp = self.settings.dsp();
        let snapped = ((gain_db * 2.0).round() / 2.0).clamp(
            tuneunseal_core::EQ_GAIN_MIN_DB,
            tuneunseal_core::EQ_GAIN_MAX_DB,
        );
        dsp.eq_gains_db[band] = snapped;
        dsp.eq_preset = "custom".to_string();
        self.apply_dsp(dsp, cx);
    }

    pub fn reset_eq(&mut self, cx: &mut Context<Self>) {
        self.select_eq_preset("flat", cx);
    }

    pub fn set_loudness_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let mut dsp = self.settings.dsp();
        dsp.loudness_enabled = enabled;
        self.apply_dsp(dsp, cx);
    }

    // ------------------------------------------------------------------ settings / update / cache

    pub fn set_close_to_tray(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.settings.close_to_tray = enabled;
        self.close_to_tray_flag.store(enabled, Ordering::Relaxed);
        let _ = self.store.save_settings(&self.settings);
        cx.notify();
    }

    pub fn save_update_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.update_url_input.read(cx).text().trim().to_string();
        if text.is_empty() {
            self.settings.update_url.clear();
            self.settings.auto_check_updates = false;
        } else if tuneunseal_core::is_valid_update_url(&text) {
            self.settings.update_url = text;
        } else {
            self.set_status(StatusMessage::error(
                "更新清单地址必须是有效的 HTTPS URL（不支持明文 HTTP 或已移除的旧默认地址）",
            ));
            cx.notify();
            return;
        }
        let _ = self.store.save_settings(&self.settings);
        let value = self.settings.update_url.clone();
        self.update_url_input
            .update(cx, |input, cx| input.set_text(&value, window, cx));
        if value.is_empty() {
            self.set_status(StatusMessage::success("已清除更新清单地址，自动检查已关闭"));
        } else {
            self.set_status(StatusMessage::success("更新清单地址已保存（仅 HTTPS）"));
        }
        cx.notify();
    }

    pub fn clear_cache(&mut self, cx: &mut Context<Self>) {
        match self.store.clear_cache() {
            Ok(count) => self.set_status(StatusMessage::success(format!("已清空缓存（删除 {count} 个文件）"))),
            Err(err) => self.set_status(StatusMessage::error(format!("清空缓存失败：{err}"))),
        }
        cx.notify();
    }

    fn commit_download_dir(&mut self, next: String, success_text: &str) {
        let previous = std::mem::replace(&mut self.settings.download_dir, next);
        self.settings.sanitize();
        match self.store.save_settings(&self.settings) {
            Ok(()) => self.set_status(StatusMessage::success(success_text)),
            Err(err) => {
                self.settings.download_dir = previous;
                self.set_status(StatusMessage::error(format!(
                    "保存下载目录失败：{err}"
                )));
            }
        }
    }

    pub fn pick_download_dir(&mut self, cx: &mut Context<Self>) {
        if self.download_dir_picking {
            return;
        }
        self.download_dir_picking = true;
        let initial = download::effective_download_dir(&self.settings, self.store.data_dir());
        let fallback = self.store.data_dir().to_path_buf();
        let tx = self.events_tx.clone();
        std::thread::spawn(move || {
            // Open the picker at the effective directory even before the first
            // download has created the default folder.
            let start = if std::fs::create_dir_all(&initial).is_ok() {
                initial
            } else {
                fallback
            };
            let picked = rfd::FileDialog::new()
                .set_title("选择下载目录")
                .set_directory(&start)
                .pick_folder();
            let _ = tx.send(AppEvent::DownloadDirPicked { path: picked });
        });
        cx.notify();
    }

    pub fn reset_download_dir(&mut self, cx: &mut Context<Self>) {
        if self.settings.download_dir.trim().is_empty() {
            return;
        }
        self.commit_download_dir(String::new(), "已恢复默认下载目录");
        cx.notify();
    }

    pub fn start_update_check(&mut self, cx: &mut Context<Self>) {
        if self.update_task_running {
            return;
        }
        let endpoint = update::effective_update_endpoint(&self.settings.update_url);
        if let Err(err) = update::validate_endpoint(&endpoint) {
            self.update_state = UpdateUiState::Failed(format!("检查更新失败：{err}"));
            self.set_status(StatusMessage::error("未配置有效的 HTTPS 更新清单地址"));
            cx.notify();
            return;
        }
        self.update_task_running = true;
        self.update_state = UpdateUiState::Checking;
        let tx = self.events_tx.clone();
        std::thread::spawn(move || {
            let result = update::check_for_update(&endpoint, APP_VERSION).map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::UpdateChecked { result });
        });
        cx.notify();
    }

    pub fn start_update_install(&mut self, cx: &mut Context<Self>) {
        if self.update_task_running {
            return;
        }
        let manifest = match &self.update_state {
            UpdateUiState::Available { manifest, .. } => manifest.clone(),
            _ => return,
        };
        self.update_task_running = true;
        let version = manifest.version.clone();
        self.update_state = UpdateUiState::Downloading { version };
        let tx = self.events_tx.clone();
        let updates_dir = self.store.updates_dir();
        std::thread::spawn(move || {
            let result = update::download_update(&manifest, &updates_dir).map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::UpdateDownloaded { manifest, result });
        });
        cx.notify();
    }

    pub fn accept_legal_notice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.legal_notice_accepted = true;
        let _ = self.store.save_settings(&self.settings);
        self.modal = None;
        self.modal_error = None;
        let _ = window.focus(&self.root_focus, cx);
        self.set_status(StatusMessage::success("已同意用户协议与隐私政策"));
        cx.notify();
    }

    pub fn open_legal_doc(&mut self, doc: LegalDoc, cx: &mut Context<Self>) {
        self.modal = Some(Modal::LegalDoc { doc });
        self.modal_error = None;
        cx.notify();
    }

    pub fn open_update_install_confirm(&mut self, cx: &mut Context<Self>) {
        if matches!(self.update_state, UpdateUiState::Downloaded { .. }) {
            self.modal = Some(Modal::UpdateInstallConfirm);
            self.modal_error = None;
            cx.notify();
        }
    }

    /// Called only after the user explicitly confirms the pre-install dialog.
    /// The core layer still re-checks the transitional policy, package hash,
    /// and OS installer signature before launching anything.
    pub fn confirm_install_update(&mut self, cx: &mut Context<Self>) {
        if self.update_task_running {
            return;
        }
        if let Some(reason) = update::install_policy_block_reason() {
            self.set_status(StatusMessage::error(reason));
            cx.notify();
            return;
        }
        let (version, path, manifest) = match &self.update_state {
            UpdateUiState::Downloaded { version, path, manifest } => {
                (version.clone(), path.clone(), manifest.clone())
            }
            _ => return,
        };
        self.update_task_running = true;
        self.modal = None;
        self.update_state = UpdateUiState::Installing {
            version: version.clone(),
            path: path.clone(),
        };
        let tx = self.events_tx.clone();
        std::thread::spawn(move || {
            let confirmation = InstallConfirmation {
                version: version.clone(),
                source_url: manifest.url.clone(),
                expected_sha256: manifest.sha256.clone(),
                expected_size: manifest.size,
                user_confirmed: true,
            };
            let verifier = update::platform_installer_verifier();
            let result = update::install_update(&path, &confirmation, verifier.as_ref(), &SystemLauncher)
                .map(|_| ())
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::UpdateInstallFinished { version, path, result });
        });
        cx.notify();
    }

    pub fn reveal_downloaded_update(&mut self, cx: &mut Context<Self>) {
        let path = match &self.update_state {
            UpdateUiState::Downloaded { path, .. } | UpdateUiState::Installing { path, .. } => {
                path.clone()
            }
            _ => self.store.updates_dir(),
        };
        reveal_path_in_file_manager(&path);
        self.set_status(StatusMessage::info("已在文件管理器中打开更新包所在位置"));
        cx.notify();
    }

    pub fn open_data_dir(&mut self, cx: &mut Context<Self>) {
        let _ = self.store.ensure_dirs();
        let dir = self.store.data_dir().to_path_buf();
        open_path_in_file_manager(&dir);
        self.set_status(StatusMessage::info(format!("已打开数据目录：{}", dir.display())));
        cx.notify();
    }

    pub fn copy_complaint_template(&mut self, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(legal::COMPLAINT_TEMPLATE.to_string()));
        self.set_status(StatusMessage::success(
            "投诉模板已复制到剪贴板；请填写后通过 GitHub Issues 提交（标题注明“侵权投诉”），或查看《侵权投诉与举报指引》",
        ));
        cx.notify();
    }

    pub fn request_clear_all_data(&mut self, cx: &mut Context<Self>) {
        self.modal = Some(Modal::ClearAllDataConfirm);
        self.modal_error = None;
        cx.notify();
    }

    pub fn clear_all_local_data(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.store.clear_all_data() {
            Ok(count) => {
                self.settings = Settings::default();
                self.library = LibraryData::default();
                self.playlists.clear();
                self.favorites.clear();
                self.history.clear();
                self.scroll_memory.clear();
                self.pending_scroll_restore = None;
                self.main_scroll.set_offset(gpui::point(px(0.), px(0.)));
                self.main_uniform_scroll
                    .0
                    .borrow()
                    .base_handle
                    .set_offset(gpui::point(px(0.), px(0.)));
                self.queue_scroll.set_offset(gpui::point(px(0.), px(0.)));
                self.sidebar_scroll.set_offset(gpui::point(px(0.), px(0.)));
                self.modal_scroll.set_offset(gpui::point(px(0.), px(0.)));
                self.plugin_output_scroll
                    .set_offset(gpui::point(px(0.), px(0.)));
                self.lyric_offsets.clear();
                self.queue_items.clear();
                self.update_state = UpdateUiState::Idle;
                self.update_task_running = false;
                self.engine.clear_queue();
                self.engine.set_volume(self.settings.volume);
                self.engine.set_muted(self.settings.muted);
                self.engine.set_mode(self.settings.play_mode);
                self.engine.set_speed(self.settings.playback_speed);
                self.engine.set_dsp(self.settings.dsp());
                self.close_to_tray_flag
                    .store(self.settings.close_to_tray, Ordering::Relaxed);
                self.last_search_text.clear();
                self.search_input
                    .update(cx, |input, cx| input.set_text_without_window("", cx));
                self.update_url_input
                    .update(cx, |input, cx| input.set_text_without_window("", cx));
                self.pending_plugin_overwrite = None;
                self.pending_plugin_uninstall = None;
                self.pending_plugin_action = None;
                self.plugin_action_result = None;
                self.refresh_plugins(cx);
                self.modal = Some(Modal::LegalNotice);
                self.modal_error = None;
                let _ = window.focus(&self.root_focus, cx);
                self.set_status(StatusMessage::success(format!(
                    "已清空本地数据并重置（删除 {count} 个文件）；磁盘上的音乐文件未受影响"
                )));
            }
            Err(err) => {
                self.modal = None;
                self.set_status(StatusMessage::error(format!("清空本地数据失败：{err}")));
            }
        }
        cx.notify();
    }

    // ------------------------------------------------------------------ background events and tick

    fn on_tick(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        loop {
            match self.events_rx.try_recv() {
                Ok(event) => {
                    self.handle_event(event, cx);
                    changed = true;
                }
                Err(_) => break,
            }
        }

        let snapshot = self.engine.snapshot();
        let old = self.snapshot.clone();
        let current_changed = snapshot.current.as_ref().map(|c| c.id.clone())
            != old.current.as_ref().map(|c| c.id.clone());
        if current_changed {
            self.lyrics_last_active.set(None);
            self.immersive_last_active.set(None);
            if self.ui_mode.mode() == UiMode::ImmersiveLyrics {
                self.immersive_center_pending.set(true);
            }
        }
        let position_jump = old.current == snapshot.current
            && snapshot.is_playing
            && snapshot.position.abs_diff(old.position) > Duration::from_millis(200);
        let state_changed = current_changed
            || snapshot.queue_index != old.queue_index
            || snapshot.queue_len != old.queue_len
            || snapshot.is_playing != old.is_playing;
        let sleep_countdown_ended = old.sleep_remaining_ms.is_some()
            && snapshot.sleep_remaining_ms.is_none()
            && old.is_playing
            && !snapshot.is_playing
            && old.current == snapshot.current
            && old.queue_len == snapshot.queue_len;
        let sleep_after_ended = old.sleep_after_current
            && !snapshot.sleep_after_current
            && old.is_playing
            && !snapshot.is_playing
            && old.current == snapshot.current
            && old.queue_len == snapshot.queue_len;
        if snapshot != self.snapshot {
            self.snapshot = snapshot;
            changed = true;
        }
        if sleep_countdown_ended {
            self.set_status(StatusMessage::info("睡眠定时已到，已暂停播放"));
            changed = true;
        }
        if sleep_after_ended {
            self.set_status(StatusMessage::info("当前曲目已播放完毕，已停止播放"));
            changed = true;
        }
        let position_ms = self.snapshot.position.as_millis() as u64;
        let queue_ready = self.snapshot.queue_len == self.queue_items.len()
            && (self.queue_items.is_empty() || self.snapshot.queue_index.is_some());
        let mut persist_session =
            state_changed || position_jump || (self.session_dirty && queue_ready);
        if !persist_session
            && self.snapshot.is_playing
            && self.last_session_save.elapsed() >= Duration::from_secs(2)
            && position_ms != self.last_saved_position_ms
        {
            persist_session = true;
        }
        if !persist_session
            && !self.snapshot.is_playing
            && self.snapshot.current.is_some()
            && position_ms != self.last_saved_position_ms
        {
            persist_session = true;
        }
        if persist_session {
            self.save_session_now();
            changed = true;
        }
        let spectrum = self.engine.spectrum();
        if spectrum != self.spectrum {
            self.spectrum = spectrum;
            changed = true;
        }
        if let Some(err) = self.snapshot.last_error.clone() {
            if self.last_engine_error.as_deref() != Some(err.as_str()) {
                self.last_engine_error = Some(err.clone());
                self.set_status(StatusMessage::error(err));
                changed = true;
            }
        } else {
            self.last_engine_error = None;
        }
        if self.snapshot.is_playing {
            if let Some(current) = self.snapshot.current.clone() {
                if current.source_label.is_none() && self.history.first() != Some(&current.id) {
                    playlist::record_history(&mut self.history, &current.id);
                    let _ = self.store.save_history(&self.history);
                    changed = true;
                }
            }
        }

        if let Some(system) = &self.system {
            for action in system.drain_actions() {
                self.handle_system_action(action, cx);
                changed = true;
            }
        }

        let query = self.search_input.read(cx).text();
        if query != self.last_search_text {
            self.last_search_text = query;
            if !self.last_search_text.trim().is_empty() && self.view != View::Search {
                self.set_view_internal(View::Search);
            }
            // A new keyword / cleared keyword always starts the Search page at
            // the top and discards the previous query's saved offset.
            self.reset_main_scroll_to_top(Some(ScrollMemoryKey::Search));
            changed = true;
        }
        let online_filter = self.online_filter_input.read(cx).text();
        if online_filter != self.online_filter_text {
            self.online_filter_text = online_filter;
            self.preserve_main_scroll_for_layout_change(cx);
            changed = true;
        }

        if !self.auto_check_started {
            self.auto_check_started = true;
            let endpoint = update::effective_update_endpoint(&self.settings.update_url);
            if self.settings.auto_check_updates && update::validate_endpoint(&endpoint).is_ok() {
                self.start_update_check(cx);
            }
        }

        if self.modal != self.last_modal_state {
            if self.modal.is_some() {
                self.modal_scroll.set_offset(gpui::point(px(0.), px(0.)));
            }
            self.last_modal_state = self.modal.clone();
            changed = true;
        }
        if self.apply_pending_scroll_restore(cx) {
            changed = true;
        }
        if self.tick_scrollbars(cx) {
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    fn handle_system_action(&mut self, action: SystemAction, cx: &mut Context<Self>) {
        match action {
            SystemAction::ShowWindow => {
                let _ = platform::show_main_window();
            }
            SystemAction::TogglePlayPause => self.toggle_playback(),
            SystemAction::Previous => self.engine.previous(),
            SystemAction::Next => self.engine.next(),
            SystemAction::Stop => self.engine.stop(),
            SystemAction::Quit => self.quit_now(cx),
        }
    }

    fn save_session_now(&mut self) {
        let session = SessionState {
            queue: self.queue_items.clone(),
            current_index: self.snapshot.queue_index,
            position_ms: self.snapshot.position.as_millis() as u64,
        };
        let _ = self.store.save_session(&session);
        self.last_saved_position_ms = session.position_ms;
        self.last_session_save = Instant::now();
        self.session_dirty = false;
    }

    pub fn quit_now(&mut self, cx: &mut Context<Self>) {
        self.quitting_flag.store(true, Ordering::Relaxed);
        self.snapshot = self.engine.snapshot();
        self.save_session_now();
        self.session_finalized = true;
        if let Some(system) = self.system.take() {
            drop(system);
        }
        self.engine.shutdown();
        cx.quit();
    }

    fn render_plugin_permission_prompt(&self, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        let pending = self.pending_plugin_permission.as_ref()?;
        let colors = self.colors();
        let plugin_id = pending.request.plugin_id().to_string();
        let summary = pending.request.summary();
        let plugin_name = self
            .plugin_manifest(&plugin_id)
            .map(|manifest| manifest.name)
            .unwrap_or(plugin_id);
        let button = |id: &'static str, label: &'static str, primary: bool| {
            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .h(px(36.))
                .px(px(16.))
                .rounded(px(10.))
                .cursor_pointer()
                .text_size(px(13.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(if primary { colors.on_accent } else { colors.text })
                .bg(if primary { colors.accent } else { colors.elevated })
                .border_1()
                .border_color(if primary { colors.accent } else { colors.border_subtle })
                .hover(move |s| {
                    if primary {
                        s.bg(colors.accent_hover)
                    } else {
                        s.bg(colors.hover)
                    }
                })
                .child(label)
        };
        let card = div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .w(px(440.))
            .p(px(24.))
            .rounded(px(16.))
            .bg(colors.surface)
            .border_1()
            .border_color(colors.border_strong)
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child("插件权限请求"),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(colors.text)
                    .child(format!("插件「{plugin_name}」请求：{summary}")),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child("此授权仅对本次请求生效；可在「插件管理」中调整长期权限。"),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        button("plugin-permission-deny", "拒绝", false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.respond_plugin_permission(false, cx)
                            }),
                        ),
                    )
                    .child(
                        button("plugin-permission-allow", "允许", true).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.respond_plugin_permission(true, cx)
                            }),
                        ),
                    ),
            );
        Some(
            div()
                .id("plugin-permission-prompt")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(colors.overlay)
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(card),
        )
    }

    fn handle_event(&mut self, event: AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::ScanCancelled => {
                self.scanning = false;
                self.status_message = None;
            }
            AppEvent::ScanFinished { root, report } => {
                self.scanning = false;
                if !self.library.roots.contains(&root) {
                    self.library.roots.push(root);
                }
                for track in &report.tracks {
                    if let Some(pos) = self.library.tracks.iter().position(|t| t.id == track.id) {
                        self.library.tracks[pos] = track.clone();
                    } else {
                        self.library.tracks.push(track.clone());
                    }
                }
                let _ = self.store.save_library(&self.library);
                if report.tracks.is_empty() && !report.errors.is_empty() {
                    self.set_status(StatusMessage::error(format!(
                        "扫描完成，但没有可播放歌曲：{}",
                        report.errors[0]
                    )));
                } else if report.errors.is_empty() {
                    self.set_status(StatusMessage::success(format!(
                        "已添加 {} 首歌曲",
                        report.tracks.len()
                    )));
                } else {
                    self.set_status(StatusMessage::error(format!(
                        "已添加 {} 首歌曲，{} 个文件失败：{}",
                        report.tracks.len(),
                        report.errors.len(),
                        report.errors[0]
                    )));
                }
                if !report.tracks.is_empty() {
                    let already_on_library = self.view == View::Library;
                    self.set_view_internal(View::Library);
                    if already_on_library {
                        self.preserve_main_scroll_for_layout_change(cx);
                    }
                } else {
                    self.preserve_main_scroll_for_layout_change(cx);
                }
            }
            AppEvent::RescanFinished { library: updated, report } => {
                self.scanning = false;
                self.library = updated;
                let _ = self.store.save_library(&self.library);
                self.preserve_main_scroll_for_layout_change(cx);
                if report.errors.is_empty() {
                    self.set_status(StatusMessage::success(format!(
                        "曲库已刷新，共 {} 首歌曲",
                        report.tracks.len()
                    )));
                } else {
                    self.set_status(StatusMessage::error(format!(
                        "曲库已刷新（{} 首），{} 个文件失败：{}",
                        report.tracks.len(),
                        report.errors.len(),
                        report.errors[0]
                    )));
                }
            }
            AppEvent::ImportFinished {
                roots,
                tracks,
                skipped,
                errors,
            } => {
                self.scanning = false;
                for root in roots {
                    if !self.library.roots.contains(&root) {
                        self.library.roots.push(root);
                    }
                }
                library::merge_tracks(&mut self.library.tracks, &tracks);
                let _ = self.store.save_library(&self.library);
                self.preserve_main_scroll_for_layout_change(cx);
                let imported = tracks.len();
                if imported == 0 {
                    self.set_status(StatusMessage::info(format!(
                        "未找到可导入的音频文件（跳过 {skipped} 项）"
                    )));
                } else if errors.is_empty() {
                    self.set_status(StatusMessage::success(format!(
                        "已导入 {imported} 首歌曲，跳过 {skipped} 项"
                    )));
                } else {
                    self.set_status(StatusMessage::error(format!(
                        "已导入 {imported} 首歌曲，跳过 {skipped} 项（{} 个错误：{}）",
                        errors.len(),
                        errors[0]
                    )));
                }
            }
            AppEvent::TagEditFinished { track_id, result } => {
                self.tag_saving = false;
                match result {
                    Ok(saved) => {
                        let lyrics = if saved.lyrics.trim().is_empty() {
                            None
                        } else {
                            Some(saved.lyrics.clone())
                        };
                        if let Some(track) =
                            self.library.tracks.iter_mut().find(|track| track.id == track_id)
                        {
                            track.title = saved.title.clone();
                            track.artist = saved.artist.clone();
                            track.album = saved.album.clone();
                            track.lyrics = lyrics;
                        }
                        let _ = self.store.save_library(&self.library);
                        for item in &mut self.queue_items {
                            if item.id == track_id {
                                item.title = saved.title.clone();
                                item.artist = saved.artist.clone();
                                item.album = saved.album.clone();
                            }
                        }
                        self.engine.update_track_metadata(
                            &track_id,
                            &saved.title,
                            &saved.artist,
                            &saved.album,
                        );
                        self.session_dirty = true;
                        self.modal = None;
                        self.modal_error = None;
                        self.set_status(StatusMessage::success(format!(
                            "已保存歌曲信息：{}",
                            saved.title
                        )));
                    }
                    Err(err) => {
                        self.modal_error = Some(err);
                    }
                }
            }
            AppEvent::M3uImportCancelled => {
                self.m3u_importing = false;
                self.status_message = None;
            }
            AppEvent::M3uImportFinished { result } => {
                self.m3u_importing = false;
                match result {
                    Ok(prepared) => {
                        library::merge_tracks(
                            &mut self.library.tracks,
                            &prepared.new_tracks,
                        );
                        if !prepared.new_tracks.is_empty() {
                            let _ = self.store.save_library(&self.library);
                        }
                        let name = playlist::unique_playlist_name(
                            &self.playlists,
                            &prepared.playlist_name,
                        );
                        match playlist::create_playlist(&mut self.playlists, &name) {
                            Ok(mut created) => {
                                created.track_ids = prepared.track_ids.clone();
                                if let Some(slot) =
                                    self.playlists.iter_mut().find(|p| p.id == created.id)
                                {
                                    slot.track_ids = prepared.track_ids.clone();
                                }
                                let _ = self.store.save_playlists(&self.playlists);
                                let count = prepared.track_ids.len();
                                self.set_view_internal(View::Playlist(created.id.clone()));
                                self.set_status(StatusMessage::success(format!(
                                    "已导入歌单「{}」：{count} 首歌曲，跳过 {} 项",
                                    created.name, prepared.skipped
                                )));
                            }
                            Err(err) => {
                                self.set_status(StatusMessage::error(format!("导入 M3U 失败：{err}")))
                            }
                        }
                    }
                    Err(err) => {
                        self.set_status(StatusMessage::error(format!("导入 M3U 失败：{err}")))
                    }
                }
            }
            AppEvent::M3uExportFinished { result } => {
                self.m3u_exporting = false;
                match result {
                    Ok(Some(path)) => self.set_status(StatusMessage::success(format!(
                        "已导出歌单：{}",
                        path.display()
                    ))),
                    Ok(None) => self.status_message = None,
                    Err(err) => {
                        self.set_status(StatusMessage::error(format!("导出 M3U 失败：{err}")))
                    }
                }
            }
            AppEvent::OnlineSourceFinished {
                search_id,
                source_id,
                rows,
                error,
            } => {
                if search_id != self.online_search_id || !self.online_searching {
                    return;
                }
                if !self.online_done_sources.contains(&source_id) {
                    self.online_done_sources.push(source_id.clone());
                }
                match error {
                    Some(message) => {
                        if !self.online_errors.iter().any(|e| e.source_id == source_id) {
                            self.online_errors.push(OnlineSourceError { source_id, message });
                        }
                    }
                    None => self.online_preview.extend(rows),
                }
                self.preserve_main_scroll_for_layout_change(cx);
            }
            AppEvent::OnlineSearchDone { search_id, result } => {
                if search_id != self.online_search_id {
                    return;
                }
                self.online_searching = false;
                self.online_preview.clear();
                self.online_results = result.tracks;
                self.online_errors = result.errors;
                self.prune_online_focus_handles();
                self.preserve_main_scroll_for_layout_change(cx);
            }
            AppEvent::OnlineAudioReady {
                search_id,
                track_key,
                track,
                result,
            } => {
                // Ignore completions from a superseded search or download request
                // instead of letting them overwrite the current state / playback.
                if search_id != self.online_search_id
                    || self.online_audio_downloading.as_deref() != Some(track_key.as_str())
                {
                    return;
                }
                self.online_audio_downloading = None;
                match result {
                    Ok(path) => {
                        let name = self.online_source_display_name(&track.source_id);
                        let item = online_queue_item(&track, &name, path);
                        self.queue_items = vec![item.clone()];
                        self.engine.play_queue(vec![item], 0);
                        self.session_dirty = true;
                        self.set_status(StatusMessage::info(format!(
                            "正在播放：{}",
                            track.title
                        )));
                    }
                    Err(err) => {
                        self.set_status(StatusMessage::error(err));
                    }
                }
            }
            AppEvent::OnlineDownloadFinished {
                search_id,
                batch,
                track_key,
                result,
            } => {
                let state_result = result
                    .as_ref()
                    .map(|outcome| outcome.path.clone())
                    .map_err(|err| err.clone());
                let state = finish_online_download_task(
                    &mut self.online_download_in_flight,
                    &mut self.online_download_states,
                    self.online_search_id,
                    search_id,
                    &track_key,
                    &state_result,
                );
                let cover_warning = result
                    .as_ref()
                    .ok()
                    .and_then(|outcome| outcome.cover_warning.clone());
                if !batch {
                    match state {
                        OnlineDownloadState::Downloaded(file_name) => {
                            let mut text = format!("已下载：{file_name}");
                            if let Some(warning) = cover_warning {
                                text.push_str(&format!("（封面未嵌入：{warning}）"));
                            }
                            self.set_status(StatusMessage::success(text));
                        }
                        OnlineDownloadState::Failed(message) => {
                            self.set_status(StatusMessage::error(message));
                        }
                        OnlineDownloadState::Downloading => {}
                    }
                }
            }
            AppEvent::OnlineBatchDownloadFinished {
                success,
                failure,
                cover_warnings,
                first_cover_warning,
                first_error,
            } => {
                let mut text = format!("批量下载完成：成功 {success} 首，失败 {failure} 首");
                if cover_warnings > 0 {
                    text.push_str(&format!("，封面未嵌入 {cover_warnings} 首"));
                    if let Some(warning) = first_cover_warning {
                        text.push_str(&format!("（{warning}）"));
                    }
                }
                if failure == 0 {
                    self.set_status(StatusMessage::success(text));
                } else {
                    if let Some(error) = first_error {
                        text.push_str(&format!("（{error}）"));
                    }
                    self.set_status(StatusMessage::error(text));
                }
            }
            AppEvent::DownloadDirPicked { path } => {
                self.download_dir_picking = false;
                let Some(path) = path else {
                    return;
                };
                let value = path.to_string_lossy().to_string();
                if !download::is_absolute_download_dir(&value) {
                    self.set_status(StatusMessage::error(
                        "选择的下载目录无效：必须是绝对路径",
                    ));
                    return;
                }
                self.commit_download_dir(value, "下载目录已更新");
            }
            AppEvent::PluginInstallCancelled => {
                self.plugin_installing = false;
                self.status_message = None;
            }
            AppEvent::PluginPreviewFinished {
                package_path,
                result,
            } => {
                self.plugin_installing = false;
                match result {
                    Ok(manifest) => {
                        let grants = PluginGrants::defaults_for(&manifest);
                        self.plugin_install_wizard = Some(PluginInstallWizard {
                            package_path,
                            manifest,
                            grants,
                            grants_customized: false,
                        });
                        self.set_status(StatusMessage::info(
                            "请确认插件信息与权限，然后点击「确认安装」",
                        ));
                    }
                    Err(err) => {
                        self.plugin_install_wizard = None;
                        self.set_status(StatusMessage::error(format!("读取插件包失败：{err}")));
                    }
                }
                cx.notify();
            }
            AppEvent::PluginInstallFinished {
                package_path,
                allow_overwrite,
                grants,
                grants_customized,
                result,
            } => {
                self.plugin_installing = false;
                match result {
                    Ok(manifest) => {
                        self.pending_plugin_overwrite = None;
                        self.plugin_install_wizard = None;
                        self.refresh_plugins(cx);
                        self.set_status(StatusMessage::success(format!(
                            "已安装插件：{}（{} v{}）",
                            manifest.name, manifest.id, manifest.version
                        )));
                    }
                    Err(err) => {
                        if !allow_overwrite {
                            if let Some(plugin_id) = duplicate_installed_plugin_id(&err) {
                                self.pending_plugin_overwrite = Some(PendingPluginOverwrite {
                                    package_path,
                                    plugin_id: plugin_id.clone(),
                                    grants,
                                    grants_customized,
                                });
                                self.refresh_plugins(cx);
                                self.set_status(StatusMessage::info(format!(
                                    "插件 {plugin_id} 已安装；请确认是否覆盖安装"
                                )));
                                cx.notify();
                                return;
                            }
                        }
                        self.pending_plugin_overwrite = None;
                        self.refresh_plugins(cx);
                        self.set_status(StatusMessage::error(format!("安装插件失败：{err}")));
                    }
                }
            }
            AppEvent::PluginPermissionPrompt { request, reply } => {
                if let Some(previous) = self.pending_plugin_permission.take() {
                    let _ = previous.reply.send(false);
                }
                self.pending_plugin_permission =
                    Some(PendingPluginPermission { request, reply });
                cx.notify();
            }
            AppEvent::PluginDirPicked { target, result } => {
                match result {
                    Ok(Some(path)) => {
                        let raw = std::fs::canonicalize(&path)
                            .unwrap_or(path)
                            .to_string_lossy()
                            .to_string();
                        match validate_grant_directory(&raw) {
                            Ok(canonical) => {
                                let text = canonical.to_string_lossy().to_string();
                                match target {
                                    PluginDirTarget::Wizard(kind) => {
                                        let mut added = false;
                                        if let Some(wizard) =
                                            self.plugin_install_wizard.as_mut()
                                        {
                                            if file_grant_declared(&wizard.manifest, kind) {
                                                let grant =
                                                    file_grant_mut(&mut wizard.grants, kind);
                                                if !grant.directories.iter().any(|d| d == &text)
                                                {
                                                    grant.directories.push(text.clone());
                                                }
                                                grant.mode = GrantMode::Allow;
                                                wizard.grants_customized = true;
                                                added = true;
                                            }
                                        }
                                        if added {
                                            self.set_status(StatusMessage::success(format!(
                                                "已添加授权目录：{text}"
                                            )));
                                        }
                                    }
                                    PluginDirTarget::Installed { plugin_id, kind } => {
                                        if let Some(manifest) = self.plugin_manifest(&plugin_id) {
                                            if let Some(mut grants) =
                                                self.plugin_grants.get(&plugin_id).cloned()
                                            {
                                                {
                                                    let grant =
                                                        file_grant_mut(&mut grants, kind);
                                                    if !grant
                                                        .directories
                                                        .iter()
                                                        .any(|d| d == &text)
                                                    {
                                                        grant.directories.push(text.clone());
                                                    }
                                                    grant.mode = GrantMode::Allow;
                                                }
                                                if self.save_plugin_grants(
                                                    &manifest, &grants, cx,
                                                ) {
                                                    self.set_status(
                                                        StatusMessage::success(format!(
                                                            "已添加授权目录：{text}"
                                                        )),
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            Err(err) => {
                                self.set_status(StatusMessage::error(format!(
                                    "授权目录无效：{err}"
                                )))
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(err) => {
                        self.set_status(StatusMessage::error(format!("选择目录失败：{err}")))
                    }
                }
                cx.notify();
            }
            AppEvent::PluginConfigPickFinished {
                plugin_id,
                field,
                path,
            } => {
                if let Some(path) = path {
                    if let Some(input) = self
                        .plugin_config_inputs
                        .get(&(plugin_id, field))
                    {
                        let text = path.to_string_lossy().to_string();
                        input.update(cx, |input, cx| {
                            input.set_text_without_window(&text, cx)
                        });
                    }
                    cx.notify();
                }
            }
            AppEvent::PluginActionFinished { result } => {
                self.plugin_action_running = false;
                if let Some(pending) = self.pending_plugin_permission.take() {
                    let _ = pending.reply.send(false);
                }
                self.plugin_action_result = Some(result.clone());
                self.refresh_plugin_audit();
                if result.ok {
                    self.set_status(StatusMessage::success(format!(
                        "{}：操作完成",
                        result.action_label
                    )));
                } else {
                    self.set_status(StatusMessage::error(format!(
                        "{}：{}",
                        result.action_label, result.output
                    )));
                }
                cx.notify();
            }
            AppEvent::UpdateChecked { result } => {
                self.update_task_running = false;
                self.update_state = match result {
                    Ok(UpdateCheck::UpToDate { current }) => UpdateUiState::UpToDate(current),
                    Ok(UpdateCheck::Available { version, notes, manifest }) => {
                        UpdateUiState::Available { version, notes, manifest }
                    }
                    Err(err) => UpdateUiState::Failed(format!("检查更新失败：{err}")),
                };
            }
            AppEvent::UpdateDownloaded { manifest, result } => match result {
                Ok(path) => {
                    let version = manifest.version.clone();
                    self.update_task_running = false;
                    self.update_state = UpdateUiState::Downloaded {
                        version: version.clone(),
                        path: path.clone(),
                        manifest,
                    };
                    // Never install without an explicit user confirmation:
                    // open the pre-install dialog showing source, signature
                    // status and SHA-256.
                    self.modal = Some(Modal::UpdateInstallConfirm);
                    self.modal_error = None;
                    self.set_status(StatusMessage::success(format!(
                        "已下载并校验更新包 v{version}，请确认后再安装"
                    )));
                }
                Err(err) => {
                    self.update_task_running = false;
                    self.update_state = UpdateUiState::Failed(format!("下载更新失败：{err}"));
                }
            },
            AppEvent::UpdateInstallFinished { version, path, result } => {
                self.update_task_running = false;
                match result {
                    Ok(()) => {
                        self.set_status(StatusMessage::success(format!(
                            "正在启动 v{version} 安装程序，应用即将退出"
                        )));
                        self.quit_now(cx);
                    }
                    Err(err) => {
                        self.update_state = UpdateUiState::Failed(format!(
                            "启动安装程序失败：{err}（更新包保存在 {}）",
                            path.display()
                        ));
                        self.set_status(StatusMessage::error(format!("安装更新失败：{err}")));
                    }
                }
            }
        }
    }
}

impl Drop for TuneUnsealApp {
    fn drop(&mut self) {
        // Persist the latest playback session on any exit path (including
        // closing the window with close_to_tray disabled). When quit_now has
        // already saved the final session before stopping the worker, keep it:
        // the worker's shutdown snapshot resets the position to zero.
        if self.session_finalized {
            return;
        }
        let snapshot = self.engine.snapshot();
        let session = SessionState {
            queue: self.queue_items.clone(),
            current_index: snapshot.queue_index,
            position_ms: snapshot.position.as_millis() as u64,
        };
        let _ = self.store.save_session(&session);
    }
}

impl Render for TuneUnsealApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.colors();
        let client_decorations = matches!(
            window.window_decorations(),
            gpui::Decorations::Client { .. }
        );
        let mode = self.ui_mode.mode();
        let mut root = div()
            .id("tuneunseal-root")
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(colors.bg)
            .text_color(colors.text)
            .font_family(ui_font())
            .text_size(px(14.))
            .track_focus(&self.root_focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_drop::<ExternalPaths>(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                let paths = paths.paths().to_vec();
                this.handle_paths_drop(paths, cx);
            }));
        // Register window-level capture listeners before any content paints.
        root = root.child(self.scroll_event_bridge(cx));
        match mode {
            UiMode::Mini => {
                root = root.child(self.render_mini_player(window, cx));
            }
            UiMode::ImmersiveLyrics => {
                root = root.child(self.render_immersive_lyrics(window, cx));
            }
            UiMode::Normal => {
                // Content column (top bar + page/drawer) with a soft ambient
                // wash derived from the current track behind the page.
                let mut content = div()
                    .relative()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h(px(0.))
                    .min_w(px(0.))
                    .overflow_hidden()
                    .child(self.render_ambient_backdrop(&colors))
                    .child(self.render_main(window, cx));
                if let Some(tab) = self.drawer {
                    content = content.child(self.render_drawer(tab, cx));
                }
                let right_column = div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .child(self.render_top_bar(window, cx))
                    .child(content);
                // Sidebar and content share the area above the integrated
                // full-width player bar.
                let body = div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h(px(0.))
                    .child(self.render_sidebar(cx))
                    .child(right_column);
                root = root
                    .child(body)
                    .child(self.render_player_bar(window, cx));
            }
        }
        if mode != UiMode::Normal {
            if let Some(status) = self.render_status_bar(mode == UiMode::Mini, cx) {
                root = root.child(status);
            }
        }
        if let Some(handles) = self.render_resize_handles(client_decorations) {
            root = root.child(handles);
        }
        if self.rendered_modal != self.modal {
            if self.modal.is_some() {
                self.modal_scroll
                    .set_offset(gpui::point(px(0.), px(0.)));
            }
            self.rendered_modal = self.modal.clone();
        }
        if let Some(modal) = self.modal.clone() {
            root = root.child(self.render_modal(modal, cx));
        }
        if let Some(prompt) = self.render_plugin_permission_prompt(cx) {
            root = root.child(prompt);
        }
        root
    }
}
