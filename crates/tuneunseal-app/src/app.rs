//! GPUI root view and application controller for TuneUnseal.

use crate::platform::{self, SystemAction, SystemIntegration};
use crate::state::*;
use crate::theme::{theme, ui_font, ThemeColors};
use crate::widgets::TextInput;
use gpui::{div, prelude::*, px, Context, Entity, FocusHandle, Focusable, KeyDownEvent, Render, Window};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;
use tuneunseal_core::crypto;
use tuneunseal_core::library::{self, ScanReport};
use tuneunseal_core::playlist::{self, search_tracks};
use tuneunseal_core::sources;
use tuneunseal_core::store::Store;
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
    RescanFinished { report: ScanReport },
    ExportFinished { track_id: String, result: Result<PathBuf, String> },
    SourceFetched { url: String, result: Result<SourceManifest, String> },
    SourceSearchFinished { source_id: String, result: Result<Vec<SourceTrack>, String> },
    SourceAudioReady { source_id: String, track: SourceTrack, result: Result<PathBuf, String> },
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
    pub(crate) playlist_name_input: Entity<TextInput>,
    pub(crate) update_url_input: Entity<TextInput>,
    pub(crate) modal: Option<Modal>,
    pub(crate) status_message: Option<StatusMessage>,
    pub(crate) scanning: bool,
    pub(crate) exporting_id: Option<String>,
    pub(crate) adding_source: bool,
    pub(crate) source_searching: bool,
    pub(crate) source_downloading: Option<String>,
    pub(crate) source_results: Vec<SourceTrack>,
    pub(crate) update_state: UpdateUiState,
    pub(crate) update_task_running: bool,
    pub(crate) system: Option<SystemIntegration>,
    pub(crate) root_focus: FocusHandle,
    quitting_flag: Arc<AtomicBool>,
    close_to_tray_flag: Arc<AtomicBool>,
    events_tx: mpsc::Sender<AppEvent>,
    events_rx: mpsc::Receiver<AppEvent>,
    last_engine_error: Option<String>,
    auto_check_started: bool,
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

impl TuneUnsealApp {
    pub fn new(cx: &mut Context<Self>, window: &mut Window) -> Self {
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
        let engine = Engine::spawn(
            settings.volume,
            settings.muted,
            settings.play_mode,
            settings.dsp(),
        );
        let snapshot = engine.snapshot();
        let spectrum = engine.spectrum();
        let colors = theme(settings.theme);
        let search_input = make_input(cx, "搜索本地音乐", "", &colors);
        let source_url_input = make_input(cx, "输入音源清单 URL（http/https）", "", &colors);
        let source_query_input = make_input(cx, "搜索该音源的歌曲", "", &colors);
        let playlist_name_input = make_input(cx, "输入歌单名称", "", &colors);
        let update_url_input = make_input(cx, "更新清单地址（http/https）", &settings.update_url, &colors);

        let quitting_flag = Arc::new(AtomicBool::new(false));
        let close_to_tray_flag = Arc::new(AtomicBool::new(settings.close_to_tray));
        {
            let quit = quitting_flag.clone();
            let close_to_tray = close_to_tray_flag.clone();
            window.on_window_should_close(cx, move |_window, _cx| {
                if cfg!(windows)
                    && close_to_tray.load(Ordering::Relaxed)
                    && !quit.load(Ordering::Relaxed)
                {
                    let _ = platform::hide_main_window();
                    false
                } else {
                    true
                }
            });
        }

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
            queue_items: Vec::new(),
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
            playlist_name_input,
            update_url_input,
            modal: None,
            status_message: None,
            scanning: false,
            exporting_id: None,
            adding_source: false,
            source_searching: false,
            source_downloading: None,
            source_results: Vec::new(),
            update_state: UpdateUiState::Idle,
            update_task_running: false,
            system,
            root_focus,
            quitting_flag,
            close_to_tray_flag,
            events_tx,
            events_rx,
            last_engine_error: None,
            auto_check_started: false,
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
            &self.playlist_name_input,
            &self.update_url_input,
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
            &self.playlist_name_input,
            &self.update_url_input,
        ]
        .iter()
        .any(|input| input.read(cx).focus_handle(cx).is_focused(window))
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
                let handle = self.search_input.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
            }
            Shortcut::ToggleLyrics => {
                self.toggle_drawer(DrawerTab::Lyrics, cx);
            }
            Shortcut::Escape => {
                if self.modal.is_some() {
                    self.modal = None;
                    let _ = window.focus(&self.root_focus, cx);
                    cx.notify();
                } else if text_focused {
                    let _ = window.focus(&self.root_focus, cx);
                } else if self.drawer.is_some() {
                    self.drawer = None;
                }
                cx.notify();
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
            self.set_status(StatusMessage::info(format!("开始播放：{title}")));
        } else {
            self.set_status(StatusMessage::error("无法播放所选歌曲"));
        }
        cx.notify();
    }

    pub fn jump_to_queue_index(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.queue_items.len() {
            self.engine.play_queue(self.queue_items.clone(), index);
        }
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
                let _ = window.focus(&self.root_focus, cx);
                self.set_status(StatusMessage::success(format!("已创建歌单：{}", created.name)));
            }
            Err(err) => self.set_status(StatusMessage::error(err.to_string())),
        }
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
        let _ = window.focus(&self.root_focus, cx);
        cx.notify();
    }

    // ------------------------------------------------------------------ library scanning / export

    pub fn start_scan_folder_pick(&mut self, cx: &mut Context<Self>) {
        if self.scanning {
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
            return;
        }
        self.scanning = true;
        let tx = self.events_tx.clone();
        let cache_dir = self.store.cache_dir().to_path_buf();
        let roots = self.library.roots.clone();
        std::thread::spawn(move || {
            let mut tmp = LibraryData { roots, tracks: Vec::new() };
            let report = library::rescan_roots(&mut tmp, &cache_dir);
            let _ = tx.send(AppEvent::RescanFinished { report });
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
        if snapshot != self.snapshot {
            self.snapshot = snapshot;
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

    pub fn quit_now(&mut self, cx: &mut Context<Self>) {
        self.quitting_flag.store(true, Ordering::Relaxed);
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
            AppEvent::RescanFinished { report } => {
                self.scanning = false;
                self.library.tracks = report.tracks.clone();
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
                        self.set_status(StatusMessage::info(format!("正在播放：{}", track.title)));
                    }
                    Err(err) => self.set_status(StatusMessage::error(format!("获取音频失败：{err}"))),
                }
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

impl Render for TuneUnsealApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = self.colors();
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
            .child(self.render_top_bar(cx))
            .child(middle)
            .child(self.render_player_bar(cx));
        if let Some(modal) = self.modal.clone() {
            root = root.child(self.render_modal(modal, cx));
        }
        root
    }
}
