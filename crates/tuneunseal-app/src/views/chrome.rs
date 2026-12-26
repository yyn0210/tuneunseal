//! Top bar, sidebar, status bar and modal dialogs.

use crate::app::TuneUnsealApp;
use crate::state::*;
use crate::theme::ThemeColors;
use crate::widgets::{icon, icon_button};
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, rgba, AnyElement, CursorStyle, Decorations,
    Div, FontWeight, MouseButton, ResizeEdge, Rgba, Stateful, WindowControlArea,
};

/// Gradient placeholder cover with a music glyph.
pub fn placeholder_cover(title: &str, size: f32, colors: &ThemeColors) -> Div {
    let hash = title_hash(title);
    let angle = 110.0 + (hash % 5) as f32 * 14.0;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px((size * 0.14).clamp(4.0, 12.0)))
        .bg(linear_gradient(
            angle,
            linear_color_stop(colors.accent_soft, 0.),
            linear_color_stop(colors.elevated, 1.),
        ))
        .child(icon("music", (size * 0.42).max(14.0), colors.accent))
}

pub fn small_label(text: impl Into<String>, color: Rgba) -> Div {
    div()
        .text_size(px(12.))
        .text_color(color)
        .child(text.into())
}

impl TuneUnsealApp {
    pub fn track_cover(&self, track: &tuneunseal_core::Track, size: f32) -> Div {
        let colors = self.colors();
        match track.cover_path.as_ref().filter(|p| p.exists()) {
            Some(path) => div()
                .flex_none()
                .size(px(size))
                .rounded(px(8.))
                .overflow_hidden()
                .bg(colors.elevated)
                .child(gpui::img(path.clone()).size(px(size))),
            None => placeholder_cover(&track.title, size, &colors),
        }
    }

    fn nav_row(
        &self,
        id: &'static str,
        view: View,
        icon_name: &str,
        label: String,
        colors: &ThemeColors,
        cx: &mut gpui::Context<Self>,
    ) -> Stateful<Div> {
        let active = self.view == view;
        let fg = if active { colors.accent } else { colors.text };
        let icon_color = if active { colors.accent } else { colors.muted };
        let mut row = div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(px(36.))
            .px(px(10.))
            .rounded(px(8.))
            .cursor_pointer()
            .child(icon(icon_name, 17., icon_color))
            .child(
                div()
                    .text_size(px(13.5))
                    .text_color(fg)
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .truncate()
                    .child(label),
            );
        row = if active {
            row.bg(colors.accent_soft)
        } else {
            row.text_color(colors.text).hover(move |s| s.bg(colors.hover))
        };
        row.on_click(cx.listener(move |this, _, window, cx| {
            this.on_nav(view.clone(), window, cx)
        }))
    }

    fn titlebar_drag_region(&self, id: &'static str, client_decorations: bool) -> Stateful<Div> {
        let mut region = div()
            .id(id)
            .flex()
            .items_center()
            .window_control_area(WindowControlArea::Drag);
        if !cfg!(windows) {
            region = region.on_mouse_down(MouseButton::Left, |event, window, _cx| {
                if event.click_count >= 2 {
                    if cfg!(target_os = "macos") {
                        window.titlebar_double_click();
                    } else {
                        window.zoom_window();
                    }
                } else {
                    window.start_window_move();
                }
            });
        }
        if client_decorations {
            region = region.on_mouse_down(MouseButton::Right, |event, window, cx| {
                window.show_window_menu(event.position);
                cx.stop_propagation();
            });
        }
        region
    }

    fn titlebar_control_button(
        &self,
        control: WindowControlButton,
        colors: &ThemeColors,
        cx: &mut gpui::Context<Self>,
    ) -> Stateful<Div> {
        let is_close = control == WindowControlButton::Close;
        let id = match control {
            WindowControlButton::Minimize => "window-minimize",
            WindowControlButton::Maximize | WindowControlButton::Restore => "window-maximize",
            WindowControlButton::Close => "window-close",
        };
        let area = match control {
            WindowControlButton::Minimize => WindowControlArea::Min,
            WindowControlButton::Maximize | WindowControlButton::Restore => WindowControlArea::Max,
            WindowControlButton::Close => WindowControlArea::Close,
        };
        let mut button = div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .size(px(34.))
            .rounded(px(8.))
            .cursor_pointer()
            .window_control_area(area)
            .aria_label(control.label());
        if is_close {
            button = button
                .group("window-close-btn")
                .hover(move |s| s.bg(colors.error));
        } else {
            button = button.hover(move |s| s.bg(colors.hover));
        }
        let icon_el = icon(control.icon(), 14., colors.text);
        let icon_el = if is_close {
            icon_el.group_hover("window-close-btn", move |s| s.text_color(colors.on_accent))
        } else {
            icon_el
        };
        let button = button.child(icon_el);
        if cfg!(windows) {
            button
        } else {
            match control {
                WindowControlButton::Minimize => {
                    button.on_click(cx.listener(|this, _, window, cx| this.minimize_window(window, cx)))
                }
                WindowControlButton::Maximize | WindowControlButton::Restore => {
                    button.on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_maximize_window(window, cx)
                    }))
                }
                WindowControlButton::Close => {
                    button.on_click(cx.listener(|this, _, window, cx| this.close_window(window, cx)))
                }
            }
        }
    }

    fn compact_title_bar(
        &self,
        id: &'static str,
        drag_id: &'static str,
        title: &'static str,
        icon_name: &'static str,
        window: &gpui::Window,
        action: Option<Stateful<Div>>,
        cx: &mut gpui::Context<Self>,
    ) -> Stateful<Div> {
        let colors = self.colors();
        let client_decorations = matches!(window.window_decorations(), Decorations::Client { .. });
        let capabilities = window.window_controls();
        let show_custom_controls =
            uses_custom_window_controls(cfg!(windows), cfg!(target_os = "macos"), client_decorations);
        let control_buttons = window_control_buttons(
            show_custom_controls,
            self.window_maximized,
            capabilities.minimize,
            capabilities.maximize,
        );
        let mut bar = div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(38.))
            .pl(px(if cfg!(target_os = "macos") { 80. } else { 12. }))
            .pr(px(8.))
            .bg(colors.sidebar)
            .border_b_1()
            .border_color(colors.border)
            .child(
                self.titlebar_drag_region(drag_id, client_decorations)
                    .flex_1()
                    .h(px(38.))
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(22.))
                            .rounded(px(6.))
                            .bg(colors.accent)
                            .child(icon(icon_name, 13., colors.on_accent)),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text)
                            .child(title),
                    ),
            );
        if let Some(action) = action {
            bar = bar.child(action);
        }
        if !control_buttons.is_empty() {
            let mut controls = div().flex().items_center().gap(px(2.));
            for control in control_buttons {
                controls = controls.child(self.titlebar_control_button(control, &colors, cx));
            }
            bar = bar.child(controls);
        }
        bar
    }

    pub fn render_mini_title_bar(&self, window: &gpui::Window, cx: &mut gpui::Context<Self>) -> Stateful<Div> {
        let colors = self.colors();
        let exit = div()
            .id("mini-exit")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .h(px(26.))
            .px(px(8.))
            .rounded(px(7.))
            .cursor_pointer()
            .text_size(px(12.))
            .text_color(colors.muted)
            .hover(move |s| s.bg(colors.hover))
            .aria_label("退出迷你播放器")
            .child(icon("chevron-down", 13., colors.muted))
            .child("退出迷你")
            .on_click(cx.listener(|this, _, window, cx| this.exit_mini(window, cx)));
        self.compact_title_bar(
            "mini-titlebar",
            "mini-titlebar-drag",
            "TuneUnseal",
            "music",
            window,
            Some(exit),
            cx,
        )
    }

    pub fn render_immersive_title_bar(&self, window: &gpui::Window, cx: &mut gpui::Context<Self>) -> Stateful<Div> {
        self.compact_title_bar(
            "immersive-titlebar",
            "immersive-titlebar-drag",
            "沉浸歌词",
            "lyrics",
            window,
            None,
            cx,
        )
    }

    pub fn render_top_bar(&self, window: &gpui::Window, cx: &mut gpui::Context<Self>) -> Div {
        let colors = self.colors();
        let can_back = self.nav_pos > 0;
        let can_forward = self.nav_pos + 1 < self.nav_history.len();
        let client_decorations = matches!(window.window_decorations(), Decorations::Client { .. });
        let capabilities = window.window_controls();
        let show_custom_controls = uses_custom_window_controls(
            cfg!(windows),
            cfg!(target_os = "macos"),
            client_decorations,
        );
        let control_buttons = window_control_buttons(
            show_custom_controls,
            self.window_maximized,
            capabilities.minimize,
            capabilities.maximize,
        );
        let mut bar = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(60.))
            .pl(px(if cfg!(target_os = "macos") { 80. } else { 16. }))
            .pr(px(16.))
            .bg(colors.sidebar)
            .border_b_1()
            .border_color(colors.border)
            .child(
                self.titlebar_drag_region("titlebar-brand", client_decorations)
                    .gap(px(8.))
                    .mr(px(6.))
                    .h(px(60.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(28.))
                            .rounded(px(8.))
                            .bg(colors.accent)
                            .child(icon("music", 17., colors.on_accent)),
                    )
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(colors.text)
                            .child("TuneUnseal"),
                    ),
            )
            .child(
                icon_button(
                    "top-back",
                    "chevron-left",
                    16.,
                    if can_back { colors.text } else { colors.border },
                    colors.hover,
                    6.,
                )
                .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx))),
            )
            .child(
                icon_button(
                    "top-forward",
                    "chevron-right",
                    16.,
                    if can_forward { colors.text } else { colors.border },
                    colors.hover,
                    6.,
                )
                .on_click(cx.listener(|this, _, window, cx| this.go_forward(window, cx))),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .w(px(340.))
                    .h(px(36.))
                    .px(px(12.))
                    .rounded(px(10.))
                    .bg(colors.elevated)
                    .border_1()
                    .border_color(colors.border)
                    .child(icon("search", 15., colors.muted))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(self.search_input.clone()),
                    ),
            )
            .child(
                self.titlebar_drag_region("titlebar-drag", client_decorations)
                    .flex_1()
                    .h(px(60.)),
            )
            .child(
                icon_button(
                    "top-theme",
                    if self.settings.theme == tuneunseal_core::ThemeMode::Dark {
                        "sun"
                    } else {
                        "moon"
                    },
                    17.,
                    colors.text,
                    colors.hover,
                    7.,
                )
                .on_click(cx.listener(|this, _, _window, cx| this.toggle_theme(cx))),
            )
            .child(
                icon_button("top-settings", "settings", 17., colors.text, colors.hover, 7.)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.on_nav(View::Settings, window, cx)
                    })),
            );
        if !control_buttons.is_empty() {
            let mut controls = div().flex().items_center().gap(px(4.)).ml(px(2.));
            for control in control_buttons {
                controls = controls.child(self.titlebar_control_button(control, &colors, cx));
            }
            bar = bar.child(controls);
        }
        bar
    }

    pub fn render_resize_handles(&self, client_decorations: bool) -> Option<Div> {
        if !client_decorations {
            return None;
        }
        let handle = |id: &'static str, edge: ResizeEdge, cursor: CursorStyle| {
            div()
                .id(id)
                .absolute()
                .cursor(cursor)
                .on_mouse_down(MouseButton::Left, move |_event, window, _cx| {
                    window.start_window_resize(edge);
                })
        };
        let handles = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(
                handle("resize-top", ResizeEdge::Top, CursorStyle::ResizeUp)
                    .top_0()
                    .left(px(8.))
                    .right(px(8.))
                    .h(px(4.)),
            )
            .child(
                handle("resize-bottom", ResizeEdge::Bottom, CursorStyle::ResizeDown)
                    .bottom_0()
                    .left(px(8.))
                    .right(px(8.))
                    .h(px(4.)),
            )
            .child(
                handle("resize-left", ResizeEdge::Left, CursorStyle::ResizeLeft)
                    .left_0()
                    .top(px(8.))
                    .bottom(px(8.))
                    .w(px(4.)),
            )
            .child(
                handle("resize-right", ResizeEdge::Right, CursorStyle::ResizeRight)
                    .right_0()
                    .top(px(8.))
                    .bottom(px(8.))
                    .w(px(4.)),
            )
            .child(
                handle(
                    "resize-top-left",
                    ResizeEdge::TopLeft,
                    CursorStyle::ResizeUpLeftDownRight,
                )
                .top_0()
                .left_0()
                .size(px(8.)),
            )
            .child(
                handle(
                    "resize-top-right",
                    ResizeEdge::TopRight,
                    CursorStyle::ResizeUpRightDownLeft,
                )
                .top_0()
                .right_0()
                .size(px(8.)),
            )
            .child(
                handle(
                    "resize-bottom-left",
                    ResizeEdge::BottomLeft,
                    CursorStyle::ResizeUpRightDownLeft,
                )
                .bottom_0()
                .left_0()
                .size(px(8.)),
            )
            .child(
                handle(
                    "resize-bottom-right",
                    ResizeEdge::BottomRight,
                    CursorStyle::ResizeUpLeftDownRight,
                )
                .bottom_0()
                .right_0()
                .size(px(8.)),
            );
        Some(handles)
    }

    pub fn render_sidebar(&self, cx: &mut gpui::Context<Self>) -> AnyElement {
        let colors = self.colors();
        let mut panel = div()
            .id("sidebar")
            .flex()
            .flex_col()
            .flex_none()
            .w(px(220.))
            .h_full()
            .px(px(10.))
            .py(px(14.))
            .gap(px(4.))
            .bg(colors.sidebar)
            .border_r_1()
            .border_color(colors.border);

        panel = panel
            .child(self.nav_row(
                "nav-home",
                View::Home,
                "home",
                "发现音乐".into(),
                &colors,
                cx,
            ))
            .child(self.nav_row(
                "nav-library",
                View::Library,
                "disc",
                "本地音乐".into(),
                &colors,
                cx,
            ))
            .child(self.nav_row(
                "nav-recent",
                View::Recent,
                "clock",
                "最近播放".into(),
                &colors,
                cx,
            ))
            .child(self.nav_row(
                "nav-favorites",
                View::Favorites,
                "heart",
                "我喜欢".into(),
                &colors,
                cx,
            ));

        // Middle scroll area: playlists + custom sources.
        let mut middle = div()
            .id("sidebar-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .gap(px(4.))
            .overflow_y_scroll()
            .pt(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(24.))
                    .px(px(10.))
                    .child(small_label("我的歌单", colors.muted))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child(
                                div()
                                    .id("import-m3u")
                                    .px(px(5.))
                                    .py(px(3.))
                                    .rounded(px(5.))
                                    .cursor_pointer()
                                    .text_size(px(11.))
                                    .text_color(colors.muted)
                                    .hover(move |s| s.bg(colors.hover))
                                    .child("导入 M3U")
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.import_m3u_pick(cx)
                                    })),
                            )
                            .child(
                                icon_button("new-playlist", "plus", 13., colors.muted, colors.hover, 3.)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_new_playlist_modal(window, cx)
                                    })),
                            ),
                    ),
            );

        if self.playlists.is_empty() {
            middle = middle.child(
                div()
                    .px(px(10.))
                    .py(px(4.))
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child("还没有歌单，点击 + 新建"),
            );
        } else {
            for playlist in &self.playlists {
                let active = self.view == View::Playlist(playlist.id.clone());
                let mut row = div()
                    .id(format!("playlist-nav-{}", playlist.id))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .h(px(32.))
                    .px(px(10.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .child(icon(
                        "playlist",
                        15.,
                        if active { colors.accent } else { colors.muted },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(13.))
                            .text_color(if active { colors.accent } else { colors.text })
                            .child(playlist.name.clone()),
                    );
                row = if active {
                    row.bg(colors.accent_soft)
                } else {
                    row.hover(move |s| s.bg(colors.hover))
                };
                let id = playlist.id.clone();
                middle = middle.child(row.on_click(cx.listener(move |this, _, window, cx| {
                    this.on_nav(View::Playlist(id.clone()), window, cx)
                })));
            }
        }

        middle = middle
            .child(self.nav_row(
                "nav-online-search",
                View::OnlineSearch,
                "online-search",
                "在线搜索".into(),
                &colors,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(24.))
                    .px(px(10.))
                    .mt(px(10.))
                    .child(small_label("自定义音源", colors.muted))
                    .child(
                        icon_button("sidebar-add-source", "plus", 13., colors.muted, colors.hover, 3.)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.selected_source_id = None;
                                this.source_results.clear();
                                this.on_nav(View::Sources, window, cx);
                            })),
                    ),
            )
            .child(self.nav_row(
                "nav-sources",
                View::Sources,
                "cloud",
                "管理音源".into(),
                &colors,
                cx,
            ));
        for source in &self.sources {
            let active = self.view == View::Sources
                && self.selected_source_id.as_deref() == Some(source.manifest.id.as_str());
            let mut row = div()
                .id(format!("source-nav-{}", source.manifest.id))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .h(px(32.))
                .px(px(10.))
                .rounded(px(8.))
                .cursor_pointer()
                .child(icon(
                    "music",
                    14.,
                    if active { colors.accent } else { colors.muted },
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(13.))
                        .text_color(if active { colors.accent } else { colors.text })
                        .child(source.manifest.name.clone()),
                );
            row = if active {
                row.bg(colors.accent_soft)
            } else {
                row.hover(move |s| s.bg(colors.hover))
            };
            let sid = source.manifest.id.clone();
            middle = middle.child(row.on_click(cx.listener(move |this, _, window, cx| {
                this.select_source(&sid, window, cx)
            })));
        }

        panel
            .child(middle)
            .child(div().flex_none().h(px(1.)).my(px(6.)).bg(colors.border))
            .child(self.nav_row(
                "nav-equalizer",
                View::Equalizer,
                "sliders",
                "均衡与音效".into(),
                &colors,
                cx,
            ))
            .child(self.nav_row(
                "nav-settings",
                View::Settings,
                "settings",
                "设置".into(),
                &colors,
                cx,
            ))
            .into_any_element()
    }

    pub fn render_status_bar(&self, cx: &mut gpui::Context<Self>) -> Option<Div> {
        let msg = self.status_message.as_ref()?;
        let colors = self.colors();
        let (fg, icon_name) = match msg.kind {
            StatusKind::Error => (colors.error, "shield"),
            StatusKind::Success => (colors.success, "check"),
            StatusKind::Info => (colors.accent, "music"),
        };
        Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .px(px(20.))
                .py(px(8.))
                .bg(colors.surface)
                .border_b_1()
                .border_color(colors.border)
                .child(icon(icon_name, 15., fg))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(px(13.))
                        .text_color(if msg.kind == StatusKind::Error { colors.error } else { colors.text })
                        .child(msg.text.clone()),
                )
                .child(
                    icon_button("status-close", "close", 13., colors.muted, colors.hover, 4.)
                        .on_click(cx.listener(|this, _, _window, cx| this.dismiss_status(cx))),
                ),
        )
    }

    pub fn render_modal(&self, modal: Modal, cx: &mut gpui::Context<Self>) -> Div {
        let colors = self.colors();
        let card = match modal {
            Modal::NewPlaylist => div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .w(px(400.))
                .p(px(24.))
                .rounded(px(12.))
                .bg(colors.surface)
                .border_1()
                .border_color(colors.border)
                .child(
                    div()
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child("新建歌单"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(40.))
                        .px(px(12.))
                        .rounded(px(8.))
                        .bg(colors.elevated)
                        .border_1()
                        .border_color(colors.border)
                        .child(self.playlist_name_input.clone()),
                )
                .when_some(self.modal_error.clone(), |s, err| {
                    s.child(
                        div()
                            .text_size(px(12.))
                            .text_color(colors.error)
                            .child(err),
                    )
                })
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            div()
                                .id("modal-cancel")
                                .px(px(16.))
                                .py(px(8.))
                                .rounded(px(8.))
                                .bg(colors.elevated)
                                .text_color(colors.text)
                                .cursor_pointer()
                                .hover(move |s| s.bg(colors.hover))
                                .child("取消")
                                .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                        )
                        .child(
                            div()
                                .id("modal-create-playlist")
                                .px(px(16.))
                                .py(px(8.))
                                .rounded(px(8.))
                                .bg(colors.accent)
                                .text_color(colors.on_accent)
                                .cursor_pointer()
                                .hover(move |s| s.bg(colors.accent_hover))
                                .child("创建")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_new_playlist(window, cx)
                                })),
                        ),
                ),
            Modal::AddToPlaylist { track_id, track_title } => {
                let mut list = div()
                    .id("modal-playlist-scroll")
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .max_h(px(240.))
                    .overflow_y_scroll();
                if self.playlists.is_empty() {
                    list = list.child(
                        div()
                            .py(px(12.))
                            .text_size(px(13.))
                            .text_color(colors.muted)
                            .child("还没有歌单，请先新建歌单"),
                    );
                } else {
                    for playlist in &self.playlists {
                        let pid = playlist.id.clone();
                        let count = playlist.track_ids.len();
                        list = list.child(
                            div()
                                .id(format!("modal-add-{}", playlist.id))
                                .flex()
                                .items_center()
                                .justify_between()
                                .px(px(12.))
                                .py(px(9.))
                                .rounded(px(8.))
                                .bg(colors.elevated)
                                .cursor_pointer()
                                .hover(move |s| s.bg(colors.hover))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(colors.text)
                                        .child(playlist.name.clone()),
                                )
                                .child(small_label(format!("{count} 首"), colors.muted))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.add_to_playlist(&pid, window, cx)
                                })),
                        );
                    }
                }
                let _ = track_id;
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .w(px(400.))
                    .p(px(24.))
                    .rounded(px(12.))
                    .bg(colors.surface)
                    .border_1()
                    .border_color(colors.border)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors.text)
                                    .child("添加到歌单"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(colors.muted)
                                    .truncate()
                                    .child(track_title),
                            ),
                    )
                    .child(list)
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .id("modal-new-playlist")
                                    .px(px(12.))
                                    .py(px(7.))
                                    .rounded(px(8.))
                                    .bg(colors.elevated)
                                    .text_size(px(13.))
                                    .text_color(colors.text)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(colors.hover))
                                    .child("＋ 新建歌单")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_new_playlist_modal(window, cx)
                                    })),
                            )
                            .child(
                                div()
                                    .id("modal-close")
                                    .px(px(16.))
                                    .py(px(7.))
                                    .rounded(px(8.))
                                    .bg(colors.accent)
                                    .text_color(colors.on_accent)
                                    .cursor_pointer()
                                    .child("取消")
                                    .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                            ),
                    )
            }
            Modal::RenamePlaylist { playlist_id: _ } => div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .w(px(400.))
                .p(px(24.))
                .rounded(px(12.))
                .bg(colors.surface)
                .border_1()
                .border_color(colors.border)
                .child(
                    div()
                        .text_size(px(17.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child("重命名歌单"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .h(px(40.))
                        .px(px(12.))
                        .rounded(px(8.))
                        .bg(colors.elevated)
                        .border_1()
                        .border_color(colors.border)
                        .child(self.playlist_name_input.clone()),
                )
                .when_some(self.modal_error.clone(), |s, err| {
                    s.child(
                        div()
                            .text_size(px(12.))
                            .text_color(colors.error)
                            .child(err),
                    )
                })
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            div()
                                .id("modal-rename-cancel")
                                .px(px(16.))
                                .py(px(8.))
                                .rounded(px(8.))
                                .bg(colors.elevated)
                                .text_color(colors.text)
                                .cursor_pointer()
                                .hover(move |s| s.bg(colors.hover))
                                .child("取消")
                                .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                        )
                        .child(
                            div()
                                .id("modal-rename-save")
                                .px(px(16.))
                                .py(px(8.))
                                .rounded(px(8.))
                                .bg(colors.accent)
                                .text_color(colors.on_accent)
                                .cursor_pointer()
                                .hover(move |s| s.bg(colors.accent_hover))
                                .child("保存")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_rename_playlist(window, cx)
                                })),
                        ),
                ),
            Modal::EditTags { track_id: _ } => {
                let field = |label: &'static str, input: gpui::Entity<crate::widgets::TextInput>| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(small_label(label, colors.muted))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .h(px(38.))
                                .px(px(10.))
                                .rounded(px(8.))
                                .bg(colors.elevated)
                                .border_1()
                                .border_color(colors.border)
                                .child(input),
                        )
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .w(px(520.))
                    .p(px(24.))
                    .rounded(px(12.))
                    .bg(colors.surface)
                    .border_1()
                    .border_color(colors.border)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors.text)
                                    .child("编辑歌曲信息"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(colors.muted)
                                    .child("修改将写回音频文件标签；同名 .lrc 歌词文件会同步更新"),
                            ),
                    )
                    .child(field("标题（必填）", self.tag_title_input.clone()))
                    .child(
                        div()
                            .flex()
                            .gap(px(10.))
                            .child(div().flex_1().min_w(px(0.)).child(field("歌手", self.tag_artist_input.clone())))
                            .child(div().flex_1().min_w(px(0.)).child(field("专辑", self.tag_album_input.clone()))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(small_label("歌词", colors.muted))
                            .child(
                                div()
                                    .id("tag-lyrics-box")
                                    .h(px(180.))
                                    .p(px(10.))
                                    .rounded(px(8.))
                                    .bg(colors.elevated)
                                    .border_1()
                                    .border_color(colors.border)
                                    .overflow_y_scroll()
                                    .child(self.tag_lyrics_input.clone()),
                            ),
                    )
                    .when_some(self.modal_error.clone(), |s, err| {
                        s.child(
                            div()
                                .text_size(px(12.))
                                .text_color(colors.error)
                                .child(err),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id("modal-tags-cancel")
                                    .px(px(16.))
                                    .py(px(8.))
                                    .rounded(px(8.))
                                    .bg(colors.elevated)
                                    .text_color(colors.text)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(colors.hover))
                                    .child("取消")
                                    .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                            )
                            .child(
                                div()
                                    .id("modal-tags-save")
                                    .px(px(16.))
                                    .py(px(8.))
                                    .rounded(px(8.))
                                    .bg(if self.tag_saving { colors.border } else { colors.accent })
                                    .text_color(colors.on_accent)
                                    .cursor_pointer()
                                    .child(if self.tag_saving { "保存中…" } else { "保存" })
                                    .on_click(cx.listener(|this, _, _window, cx| this.submit_tag_edit(cx))),
                            ),
                    )
            }
            Modal::SpeedPicker => {
                let current = self.settings.playback_speed;
                let mut list = div().flex().flex_col().gap(px(4.));
                for speed in tuneunseal_core::model::PLAYBACK_SPEEDS {
                    let active = (speed - current).abs() < 0.001;
                    list = list.child(
                        div()
                            .id(format!("modal-speed-{}", tuneunseal_core::playback_speed_label(speed)))
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(px(8.))
                            .cursor_pointer()
                            .when(active, |s| s.bg(colors.accent_soft))
                            .when(!active, |s| s.bg(colors.elevated).hover(move |s| s.bg(colors.hover)))
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.set_playback_speed(speed, cx)
                            }))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(if active { colors.accent } else { colors.text })
                                    .child(tuneunseal_core::playback_speed_label(speed)),
                            )
                            .when(active, |s| {
                                s.child(div().text_size(px(12.)).text_color(colors.accent).child("当前"))
                            }),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .w(px(340.))
                    .p(px(24.))
                    .rounded(px(12.))
                    .bg(colors.surface)
                    .border_1()
                    .border_color(colors.border)
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text)
                            .child("播放速度"),
                    )
                    .child(list)
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .child(
                                div()
                                    .id("modal-speed-cancel")
                                    .px(px(16.))
                                    .py(px(7.))
                                    .rounded(px(8.))
                                    .bg(colors.elevated)
                                    .text_color(colors.text)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(colors.hover))
                                    .child("取消")
                                    .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                            ),
                    )
            }
            Modal::SleepTimerPicker => {
                let remaining = self.snapshot.sleep_remaining_ms;
                let after_current = self.snapshot.sleep_after_current;
                let status_text = if after_current {
                    "当前状态：播完当前曲目后停止".to_string()
                } else if let Some(remaining) = remaining {
                    format!("当前状态：{} 后暂停", format_ms(remaining))
                } else {
                    "当前未启用睡眠定时".to_string()
                };
                let option_row = |id: &'static str, label: &'static str, active: bool| {
                    div()
                        .id(id)
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(12.))
                        .py(px(9.))
                        .rounded(px(8.))
                        .cursor_pointer()
                        .when(active, |s| s.bg(colors.accent_soft))
                        .when(!active, |s| s.bg(colors.elevated).hover(move |s| s.bg(colors.hover)))
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(if active { colors.accent } else { colors.text })
                                .child(label),
                        )
                        .when(active, |s| {
                            s.child(div().text_size(px(12.)).text_color(colors.accent).child("当前"))
                        })
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .w(px(360.))
                    .p(px(24.))
                    .rounded(px(12.))
                    .bg(colors.surface)
                    .border_1()
                    .border_color(colors.border)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors.text)
                                    .child("睡眠定时"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(colors.muted)
                                    .child(status_text),
                            ),
                    )
                    .child(
                        option_row("sleep-15", "15 分钟后暂停播放", false)
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.set_sleep_countdown_minutes(15, cx)
                            })),
                    )
                    .child(
                        option_row("sleep-30", "30 分钟后暂停播放", false)
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.set_sleep_countdown_minutes(30, cx)
                            })),
                    )
                    .child(
                        option_row("sleep-60", "60 分钟后暂停播放", false)
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.set_sleep_countdown_minutes(60, cx)
                            })),
                    )
                    .child(
                        option_row(
                            "sleep-after-current",
                            "播完当前曲目后停止",
                            after_current,
                        )
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.set_sleep_after_current(cx)
                        })),
                    )
                    .child(
                        option_row("sleep-clear", "关闭定时", remaining.is_none() && !after_current)
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.clear_sleep_timer(cx)
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .child(
                                div()
                                    .id("modal-sleep-cancel")
                                    .px(px(16.))
                                    .py(px(7.))
                                    .rounded(px(8.))
                                    .bg(colors.elevated)
                                    .text_color(colors.text)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(colors.hover))
                                    .child("取消")
                                    .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                            ),
                    )
            }
        };

        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x000000A0))
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(card)
    }
}

/// Generic centered empty-state block.
pub fn empty_state(icon_name: &str, title: &str, hint: &str, colors: &ThemeColors) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .h_full()
        .min_h(px(180.))
        .items_center()
        .justify_center()
        .gap(px(8.))
        .p(px(24.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(52.))
                .rounded(px(26.))
                .bg(colors.elevated)
                .child(icon(icon_name, 24., colors.muted)),
        )
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(colors.muted)
                .child(hint.to_string()),
        )
}
