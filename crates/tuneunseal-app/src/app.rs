//! GPUI root view and application controller for TuneUnseal.

use crate::platform::{self, SystemAction, SystemIntegration};
use crate::state::*;
use crate::theme::{theme, ui_font, ThemeColors};
use crate::widgets::{TextArea, TextInput};
use gpui::{
    div, prelude::*, px, size, Context, Entity, ExternalPaths, FocusHandle, Focusable, KeyDownEvent,
    Pixels, Render, ScrollHandle, Size, Window,
};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tuneunseal_core::crypto;
use tuneunseal_core::download;
use tuneunseal_core::library::{self, ScanReport};
use tuneunseal_core::m3u;
use tuneunseal_core::model::{sanitize_session, SessionState};
use tuneunseal_core::online::{
    self, OnlineConfig, OnlineSearchEvent, OnlineSearchOptions, OnlineSearchResult,
    OnlineSourceError, OnlineTrack,
};
use tuneunseal_core::playlist::{self, search_tracks};
use tuneunseal_core::sources;
use tuneunseal_core::store::Store;
use tuneunseal_core::tags::{self, TrackTagEdit};
use tuneunseal_core::update::{self, SystemLauncher, UpdateCheck};
use tuneunseal_core::{
    LibraryData, Playlist, Settings, SourceManifest, SourceTrack, StoredSource, Track,
    UpdateManifest, APP_VERSION, DEFAULT_UPDATE_URL,
};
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
    ExportFinished { track_id: String, result: Result<PathBuf, String> },
    TagEditFinished { track_id: String, result: Result<TrackTagEdit, String> },
    M3uImportCancelled,
    M3uImportFinished { result: Result<m3u::M3uImportPrepared, String> },
    M3uExportFinished { result: Result<Option<PathBuf>, String> },
    SourceFetched { url: String, result: Result<SourceManifest, String> },
    SourceSearchFinished { source_id: String, result: Result<Vec<SourceTrack>, String> },
    SourceAudioReady { source_id: String, track: SourceTrack, result: Result<PathBuf, String> },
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
        result: Result<PathBuf, String>,
    },
    OnlineBatchDownloadFinished {
        success: usize,
        failure: usize,
        first_error: Option<String>,
    },
    DownloadDirPicked {
        path: Option<PathBuf>,
    },
    UpdateChecked { result: Result<UpdateCheck, String> },
    UpdateDownloaded { manifest: UpdateManifest, result: Result<PathBuf, String> },
    UpdateInstallFinished { version: String, path: PathBuf, result: Result<(), String> },
}

/// Root application view held by the GPUI window.
pub struct TuneUnsealApp {
    pub(crate) store: Store,
    pub(crate) library: LibraryData,
    pub(crate) playlists: Vec<Playlist>,
    pub(crate) favorites: Vec<String>,
    pub(crate) history: Vec<String>,
    pub(crate) sources: Vec<StoredSource>,
    pub(crate) settings: Settings,
    pub(crate) engine: Engine,
    pub(crate) snapshot: EngineSnapshot,
    pub(crate) spectrum: [f32; 32],
    pub(crate) queue_items: Vec<tuneunseal_core::QueueItem>,
    pub(crate) view: View,
    pub(crate) nav_history: Vec<View>,
    pub(crate) nav_pos: usize,
    pub(crate) drawer: Option<DrawerTab>,
    pub(crate) library_tab: LibraryTab,
    pub(crate) selected_source_id: Option<String>,
    pub(crate) search_input: Entity<TextInput>,
    pub(crate) last_search_text: String,
    pub(crate) source_url_input: Entity<TextInput>,
    pub(crate) source_query_input: Entity<TextInput>,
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
    pub(crate) exporting_id: Option<String>,
    pub(crate) adding_source: bool,
    pub(crate) source_searching: bool,
    pub(crate) source_downloading: Option<String>,
    pub(crate) source_results: Vec<SourceTrack>,
    pub(crate) update_state: UpdateUiState,
    pub(crate) update_task_running: bool,
    pub(crate) system: Option<SystemIntegration>,
    pub(crate) root_focus: FocusHandle,
    pub(crate) window_maximized: bool,
    pub(crate) ui_mode: ModeState,
    pub(crate) full_min_size: (f32, f32),
    pub(crate) immersive_scroll: ScrollHandle,
    pub(crate) immersive_last_active: Cell<Option<usize>>,
    pub(crate) immersive_center_pending: Cell<bool>,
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
        let sources = store.load_sources();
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
        let search_input = make_input(cx, "搜索本地音乐", "", &colors);
        let source_url_input = make_input(cx, "输入音源清单 URL（http/https）", "", &colors);
        let source_query_input = make_input(cx, "搜索该音源的歌曲", "", &colors);
        let online_query_input = make_input(
            cx,
            "输入歌名 / 歌手，回车或点「搜索」",
            "",
            &colors,
        );
        let online_filter_input = make_input(
            cx,
            "筛选：空格分隔多个关键词，支持 歌名: / 歌手: / 专辑:",
            "",
            &colors,
        );
        let playlist_name_input = make_input(cx, "输入歌单名称", "", &colors);
        let update_url_input = make_input(cx, "更新清单地址（http/https）", &settings.update_url, &colors);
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

        let app = Self {
            store,
            library,
            playlists,
            favorites,
            history,
            sources,
            settings,
            engine,
            snapshot,
            spectrum,
            queue_items,
            view: View::Home,
            nav_history: vec![View::Home],
            nav_pos: 0,
            drawer: None,
            library_tab: LibraryTab::Songs,
            selected_source_id: None,
            search_input,
            last_search_text: String::new(),
            source_url_input,
            source_query_input,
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
            modal: None,
            modal_error: None,
            tag_saving: false,
            status_message: None,
            scanning: false,
            m3u_importing: false,
            m3u_exporting: false,
            exporting_id: None,
            adding_source: false,
            source_searching: false,
            source_downloading: None,
            source_results: Vec::new(),
            update_state: UpdateUiState::Idle,
            update_task_running: false,
            system,
            root_focus,
            window_maximized,
            ui_mode: ModeState::new(),
            full_min_size: (f32::from(min_size.width), f32::from(min_size.height)),
            immersive_scroll: ScrollHandle::new(),
            immersive_last_active: Cell::new(None),
            immersive_center_pending: Cell::new(false),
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
        self.view = view;
    }

    pub fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.nav_pos > 0 {
            self.nav_pos -= 1;
            self.view = self.nav_history[self.nav_pos].clone();
            let _ = window.focus(&self.root_focus, cx);
            cx.notify();
        }
    }

    pub fn go_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.nav_pos + 1 < self.nav_history.len() {
            self.nav_pos += 1;
            self.view = self.nav_history[self.nav_pos].clone();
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
            &self.source_url_input,
            &self.source_query_input,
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

    fn text_input_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        [
            &self.search_input,
            &self.source_url_input,
            &self.source_query_input,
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
    }

    // ------------------------------------------------------------------ keyboard

    pub fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = &event.keystroke.modifiers;
        let ctrl = modifiers.control || modifiers.platform;
        let text_focused = self.text_input_focused(window, cx);
        if self.view == View::OnlineSearch
            && !ctrl
            && !modifiers.alt
            && event.keystroke.key.eq_ignore_ascii_case("enter")
            && self
                .online_query_input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        {
            self.start_online_search(cx);
            return;
        }
        let Some(shortcut) = resolve_shortcut(
            &event.keystroke.key,
            ctrl,
            modifiers.shift,
            modifiers.alt,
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
                    let handle = self.search_input.read(cx).focus_handle(cx);
                    window.focus(&handle, cx);
                }
            }
            Shortcut::ToggleLyrics => {
                if self.ui_mode.mode() == UiMode::Normal {
                    self.toggle_drawer(DrawerTab::Lyrics, cx);
                }
            }
            Shortcut::Escape => {
                if self.modal.is_some() {
                    self.modal = None;
                    self.modal_error = None;
                    let _ = window.focus(&self.root_focus, cx);
                    cx.notify();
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
        self.settings.muted = !self.settings.muted;
        self.engine.set_muted(self.settings.muted);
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
        if track.encrypted {
            crypto::decrypt_cached(&track.path, &self.store.decrypted_dir())
                .map(|(path, _outcome)| track.to_queue_item(path))
                .map_err(|err| err.to_string())
        } else {
            Ok(track.to_queue_item(track.path.clone()))
        }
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
        let decrypted_dir = self.store.decrypted_dir();
        let mut items = Vec::new();
        let mut target_index = None;
        for (i, track) in tracks.iter().enumerate() {
            let playable = if track.encrypted {
                crypto::decrypt_cached(&track.path, &decrypted_dir)
                    .map(|(path, _outcome)| path)
                    .map_err(|e| e.to_string())
            } else {
                Ok(track.path.clone())
            };
            match playable {
                Ok(path) => {
                    if i == start {
                        target_index = Some(items.len());
                    }
                    items.push(track.to_queue_item(path));
                }
                Err(err) => {
                    if i == start {
                        self.set_status(StatusMessage::error(format!(
                            "无法播放「{}」：{err}",
                            track.title
                        )));
                        cx.notify();
                        return;
                    }
                }
            }
        }
        if let Some(index) = target_index {
            let title = tracks[start].title.clone();
            self.queue_items = items.clone();
            self.engine.play_queue(items, index);
            self.session_dirty = true;
            self.set_status(StatusMessage::info(format!("开始播放：{title}")));
        } else {
            self.set_status(StatusMessage::error("无法播放所选歌曲"));
        }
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
        if track.encrypted {
            self.set_status(StatusMessage::error("加密音频不支持编辑标签"));
            cx.notify();
            return;
        }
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
            }
            Err(err) => self.set_status(StatusMessage::error(err.to_string())),
        }
        cx.notify();
    }

    pub fn delete_playlist(&mut self, playlist_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if playlist::delete_playlist(&mut self.playlists, playlist_id) {
            let _ = self.store.save_playlists(&self.playlists);
            if self.view == View::Playlist(playlist_id.to_string()) {
                self.set_view_internal(View::Library);
            }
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
            }
        }
        cx.notify();
    }

    pub fn close_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = None;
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

    pub fn export_track(&mut self, track_id: &str, cx: &mut Context<Self>) {
        let Some(track) = self.library.tracks.iter().find(|t| t.id == track_id).cloned() else {
            return;
        };
        if !track.encrypted {
            self.set_status(StatusMessage::error("该曲目不是加密文件"));
            cx.notify();
            return;
        }
        self.exporting_id = Some(track.id.clone());
        let tx = self.events_tx.clone();
        std::thread::spawn(move || {
            let result = crypto::export_decrypted(&track.path, None)
                .map(|outcome| outcome.output_path)
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::ExportFinished { track_id: track.id, result });
        });
        cx.notify();
    }

    // ------------------------------------------------------------------ custom sources

    pub fn add_source(&mut self, cx: &mut Context<Self>) {
        if self.adding_source {
            return;
        }
        let url = self.source_url_input.read(cx).text().trim().to_string();
        if url.is_empty() {
            self.set_status(StatusMessage::error("请输入音源清单 URL"));
            cx.notify();
            return;
        }
        self.adding_source = true;
        let tx = self.events_tx.clone();
        let url_for_thread = url.clone();
        std::thread::spawn(move || {
            let result = sources::fetch_manifest(&url_for_thread).map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::SourceFetched { url: url_for_thread, result });
        });
        cx.notify();
    }

    pub fn select_source(&mut self, source_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_source_id = Some(source_id.to_string());
        self.source_results.clear();
        self.set_view_internal(View::Sources);
        let _ = window.focus(&self.root_focus, cx);
        cx.notify();
    }

    pub fn remove_source(&mut self, source_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.sources.len();
        self.sources.retain(|s| s.manifest.id != source_id);
        if self.sources.len() != before {
            let _ = self.store.save_sources(&self.sources);
            if self.selected_source_id.as_deref() == Some(source_id) {
                self.selected_source_id = None;
                self.source_results.clear();
            }
            self.set_status(StatusMessage::success("已移除音源"));
            let _ = window.focus(&self.root_focus, cx);
        }
        cx.notify();
    }

    pub fn search_selected_source(&mut self, cx: &mut Context<Self>) {
        if self.source_searching {
            return;
        }
        let Some(source_id) = self.selected_source_id.clone() else {
            self.set_status(StatusMessage::error("请先选择或添加一个音源"));
            cx.notify();
            return;
        };
        let Some(manifest) = self
            .sources
            .iter()
            .find(|s| s.manifest.id == source_id)
            .map(|s| s.manifest.clone())
        else {
            self.set_status(StatusMessage::error("所选音源不存在"));
            cx.notify();
            return;
        };
        let query = self.source_query_input.read(cx).text().trim().to_string();
        if query.is_empty() {
            self.set_status(StatusMessage::error("请输入要搜索的关键词"));
            cx.notify();
            return;
        }
        self.source_searching = true;
        self.source_results.clear();
        let tx = self.events_tx.clone();
        std::thread::spawn(move || {
            let result = sources::search_source(&manifest, &query, 1, 20).map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::SourceSearchFinished { source_id, result });
        });
        cx.notify();
    }

    pub fn play_source_track(&mut self, track: SourceTrack, cx: &mut Context<Self>) {
        if self.source_downloading.is_some() {
            return;
        }
        let Some(source_id) = self.selected_source_id.clone() else {
            self.set_status(StatusMessage::error("请先选择音源"));
            cx.notify();
            return;
        };
        let Some(manifest) = self
            .sources
            .iter()
            .find(|s| s.manifest.id == source_id)
            .map(|s| s.manifest.clone())
        else {
            self.set_status(StatusMessage::error("所选音源不存在"));
            cx.notify();
            return;
        };
        self.source_downloading = Some(track.title.clone());
        let tx = self.events_tx.clone();
        let cache_dir = self.store.cache_dir().to_path_buf();
        std::thread::spawn(move || {
            let result = sources::acquire_track_audio(&manifest, &track, &cache_dir).map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::SourceAudioReady { source_id, track, result });
        });
        cx.notify();
    }

    // ------------------------------------------------------------------ built-in online search

    pub fn start_online_search(&mut self, cx: &mut Context<Self>) {
        if self.online_searching {
            return;
        }
        let query = self.online_query_input.read(cx).text().trim().to_string();
        if query.is_empty() {
            self.set_status(StatusMessage::error("请输入关键词"));
            cx.notify();
            return;
        }
        let sources = self.settings.online_selected_sources();
        if sources.is_empty() {
            self.set_status(StatusMessage::error("至少勾选一个音源"));
            cx.notify();
            return;
        }
        self.online_search_id = self.online_search_id.wrapping_add(1);
        let search_id = self.online_search_id;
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
        let options = OnlineSearchOptions {
            sources,
            query: query.clone(),
            limit: self.settings.online_limit,
            config: OnlineConfig::default(),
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
        self.set_status(StatusMessage::info(format!("正在搜索「{query}」…")));
        cx.notify();
    }

    pub fn toggle_online_source(&mut self, source_id: &str, selected: bool, cx: &mut Context<Self>) {
        self.settings.toggle_online_source(source_id, selected);
        let _ = self.store.save_settings(&self.settings);
        cx.notify();
    }

    pub fn toggle_online_show_hidden(&mut self, cx: &mut Context<Self>) {
        self.online_show_hidden = !self.online_show_hidden;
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
        let config = OnlineConfig::default();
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
        let config = OnlineConfig::default();
        let tx = self.events_tx.clone();
        self.set_status(StatusMessage::info(format!("正在下载：{}", track.title)));
        std::thread::spawn(move || {
            let result = download::download_online_track(&track, &download_dir, &config)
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
        let config = OnlineConfig::default();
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
                            download::download_online_track(&track, &dir, &worker_config)
                                .map_err(|err| err.to_string());
                        match &result {
                            Ok(_) => success += 1,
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
                    (success, failure, first_error)
                }));
            }
            let mut success = 0usize;
            let mut failure = 0usize;
            let mut first_error: Option<String> = None;
            for handle in handles {
                if let Ok((ok, failed, error)) = handle.join() {
                    success += ok;
                    failure += failed;
                    if first_error.is_none() {
                        first_error = error;
                    }
                }
            }
            let _ = tx.send(AppEvent::OnlineBatchDownloadFinished {
                success,
                failure,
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
            self.settings.update_url = DEFAULT_UPDATE_URL.to_string();
        } else if tuneunseal_core::is_valid_http_url(&text) {
            self.settings.update_url = text;
        } else {
            self.set_status(StatusMessage::error("更新清单地址必须是有效的 http/https URL"));
            cx.notify();
            return;
        }
        let _ = self.store.save_settings(&self.settings);
        let value = self.settings.update_url.clone();
        self.update_url_input
            .update(cx, |input, cx| input.set_text(&value, window, cx));
        self.set_status(StatusMessage::success("更新清单地址已保存"));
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
        self.update_task_running = true;
        self.update_state = UpdateUiState::Checking;
        let endpoint = update::effective_update_endpoint(&self.settings.update_url);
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
            changed = true;
        }
        let online_filter = self.online_filter_input.read(cx).text();
        if online_filter != self.online_filter_text {
            self.online_filter_text = online_filter;
            changed = true;
        }

        if !self.auto_check_started {
            self.auto_check_started = true;
            if self.settings.auto_check_updates {
                self.start_update_check(cx);
            }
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
                    self.set_view_internal(View::Library);
                }
            }
            AppEvent::RescanFinished { library: updated, report } => {
                self.scanning = false;
                self.library = updated;
                let _ = self.store.save_library(&self.library);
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
            AppEvent::ExportFinished { track_id, result } => {
                if self.exporting_id.as_deref() == Some(track_id.as_str()) {
                    self.exporting_id = None;
                }
                match result {
                    Ok(path) => self.set_status(StatusMessage::success(format!(
                        "已导出解密副本：{}",
                        path.display()
                    ))),
                    Err(err) => self.set_status(StatusMessage::error(format!("导出失败：{err}"))),
                }
            }
            AppEvent::SourceFetched { url, result } => {
                self.adding_source = false;
                match result {
                    Ok(manifest) => {
                        if self.sources.iter().any(|s| s.manifest.id == manifest.id) {
                            self.set_status(StatusMessage::error(format!(
                                "已存在同 ID 音源：{}",
                                manifest.id
                            )));
                        } else {
                            let id = manifest.id.clone();
                            let name = manifest.name.clone();
                            self.sources.push(StoredSource {
                                origin_url: url,
                                manifest,
                            });
                            if let Err(err) = self.store.save_sources(&self.sources) {
                                self.set_status(StatusMessage::error(format!("保存音源失败：{err}")));
                            } else {
                                self.selected_source_id = Some(id);
                                self.source_results.clear();
                                self.set_view_internal(View::Sources);
                                self.set_status(StatusMessage::success(format!("已添加音源：{name}")));
                            }
                        }
                    }
                    Err(err) => {
                        self.set_status(StatusMessage::error(format!("添加音源失败：{err}")))
                    }
                }
            }
            AppEvent::SourceSearchFinished { source_id, result } => {
                self.source_searching = false;
                if self.selected_source_id.as_deref() == Some(source_id.as_str()) {
                    match result {
                        Ok(tracks) => self.source_results = tracks,
                        Err(err) => {
                            self.source_results.clear();
                            self.set_status(StatusMessage::error(format!("音源搜索失败：{err}")));
                        }
                    }
                }
            }
            AppEvent::SourceAudioReady { source_id, track, result } => {
                self.source_downloading = None;
                match result {
                    Ok(path) => {
                        let name = self
                            .sources
                            .iter()
                            .find(|s| s.manifest.id == source_id)
                            .map(|s| s.manifest.name.clone())
                            .unwrap_or_else(|| "自定义音源".to_string());
                        let item = remote_queue_item(&source_id, &name, &track, path);
                        self.queue_items = vec![item.clone()];
                        self.engine.play_queue(vec![item], 0);
                        self.session_dirty = true;
                        self.set_status(StatusMessage::info(format!("正在播放：{}", track.title)));
                    }
                    Err(err) => self.set_status(StatusMessage::error(format!("获取音频失败：{err}"))),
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
            }
            AppEvent::OnlineSearchDone { search_id, result } => {
                if search_id != self.online_search_id {
                    return;
                }
                self.online_searching = false;
                self.online_preview.clear();
                self.online_results = result.tracks;
                self.online_errors = result.errors;
                let (no_link, trial) = online::online_hidden_counts(&self.online_results);
                let hidden = no_link + trial;
                let playable = self
                    .online_results
                    .iter()
                    .filter(|track| track.playable)
                    .count();
                let selected_total = self.online_search_sources.len().max(1);
                if playable == 0 && self.online_errors.len() >= selected_total {
                    let detail = self
                        .online_errors
                        .first()
                        .map(|error| {
                            format!(
                                "{}：{}",
                                online::online_source_name(&error.source_id),
                                error.message
                            )
                        })
                        .unwrap_or_default();
                    self.set_status(StatusMessage::error(format!(
                        "全部音源搜索失败：{detail}"
                    )));
                } else if playable == 0 && hidden > 0 {
                    self.set_status(StatusMessage::info(format!(
                        "搜到 {hidden} 首，但均未找到完整直链（已隐藏）"
                    )));
                } else if playable == 0 && self.online_errors.is_empty() {
                    self.set_status(StatusMessage::info("没有找到相关歌曲"));
                } else {
                    let mut text = format!("在线搜索完成：{playable} 首可播放");
                    if hidden > 0 {
                        text.push_str(&format!(
                            " · 已隐藏 {hidden} 首（未找到直链 {no_link} / 仅试听 {trial}）"
                        ));
                    }
                    if !self.online_errors.is_empty() {
                        text.push_str(&format!(" · {} 个音源失败", self.online_errors.len()));
                    }
                    self.set_status(StatusMessage::success(text));
                }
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
                        let name = online::online_source_name(&track.source_id);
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
                        self.set_status(StatusMessage::error(format!("获取音频失败：{err}")));
                    }
                }
            }
            AppEvent::OnlineDownloadFinished {
                search_id,
                batch,
                track_key,
                result,
            } => {
                let state = finish_online_download_task(
                    &mut self.online_download_in_flight,
                    &mut self.online_download_states,
                    self.online_search_id,
                    search_id,
                    &track_key,
                    &result,
                );
                if !batch {
                    match state {
                        OnlineDownloadState::Downloaded(file_name) => {
                            self.set_status(StatusMessage::success(format!(
                                "已下载：{file_name}"
                            )));
                        }
                        OnlineDownloadState::Failed(message) => {
                            self.set_status(StatusMessage::error(format!(
                                "下载失败：{message}"
                            )));
                        }
                        OnlineDownloadState::Downloading => {}
                    }
                }
            }
            AppEvent::OnlineBatchDownloadFinished {
                success,
                failure,
                first_error,
            } => {
                if failure == 0 {
                    self.set_status(StatusMessage::success(format!(
                        "批量下载完成：成功 {success} 首，失败 0 首"
                    )));
                } else {
                    let detail = first_error
                        .map(|error| format!("（{error}）"))
                        .unwrap_or_default();
                    self.set_status(StatusMessage::error(format!(
                        "批量下载完成：成功 {success} 首，失败 {failure} 首{detail}"
                    )));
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
                    self.update_state = UpdateUiState::Installing {
                        version: version.clone(),
                        path: path.clone(),
                    };
                    let tx = self.events_tx.clone();
                    std::thread::spawn(move || {
                        let result = update::install_update(&path, &SystemLauncher).map_err(|e| e.to_string());
                        let _ = tx.send(AppEvent::UpdateInstallFinished { version, path, result });
                    });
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
        match mode {
            UiMode::Mini => {
                root = root.child(self.render_mini_player(window, cx));
            }
            UiMode::ImmersiveLyrics => {
                root = root.child(self.render_immersive_lyrics(window, cx));
            }
            UiMode::Normal => {
                let mut middle = div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h(px(0.))
                    .child(self.render_sidebar(cx))
                    .child(self.render_main(cx));
                if let Some(tab) = self.drawer {
                    middle = middle.child(self.render_drawer(tab, cx));
                }
                root = root
                    .child(self.render_top_bar(window, cx))
                    .child(middle)
                    .child(self.render_player_bar(cx));
            }
        }
        if mode != UiMode::Normal {
            if let Some(status) = self.render_status_bar(cx) {
                root = root.child(status);
            }
        }
        if let Some(handles) = self.render_resize_handles(client_decorations) {
            root = root.child(handles);
        }
        if let Some(modal) = self.modal.clone() {
            root = root.child(self.render_modal(modal, cx));
        }
        root
    }
}
