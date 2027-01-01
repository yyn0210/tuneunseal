//! Shell chrome: top bar, collapsible sidebar, status bar and modal dialogs.

use crate::app::TuneUnsealApp;
use crate::state::*;
use crate::theme::*;
use crate::widgets::{icon, icon_button};
use tuneunseal_core::plugins::UiPlacement;
use tuneunseal_core::update;
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, AnyElement, BoxShadow, Context,
    CursorStyle, Decorations, Div, Focusable, FontWeight, MouseButton, ResizeEdge, Rgba,
    ScrollEvent, Stateful, WindowControlArea,
};

/// Gradient placeholder cover with a music glyph and an explicit corner radius.
pub fn placeholder_cover_rounded(
    title: &str,
    size: f32,
    radius: f32,
    colors: &ThemeColors,
) -> Div {
    let hash = title_hash(title);
    let angle = 112.0 + (hash % 5) as f32 * 16.0;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(radius))
        .overflow_hidden()
        .bg(linear_gradient(
            angle,
            linear_color_stop(colors.accent_soft, 0.),
            linear_color_stop(colors.elevated, 1.),
        ))
        .border_1()
        .border_color(colors.border_subtle)
        .child(icon("music", (size * 0.4).max(14.0), colors.accent))
}

/// Gradient placeholder cover with a music glyph.
pub fn placeholder_cover(title: &str, size: f32, colors: &ThemeColors) -> Div {
    let radius = (size * 0.14).clamp(RADIUS_XS, RADIUS_LG);
    placeholder_cover_rounded(title, size, radius, colors)
}

pub fn small_label(text: impl Into<String>, color: Rgba) -> Div {
    div()
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(text.into())
}

impl TuneUnsealApp {
    pub fn track_cover(&self, track: &tuneunseal_core::Track, size: f32) -> Div {
        let colors = self.colors();
        let radius = (size * 0.14).clamp(RADIUS_XS, RADIUS_LG);
        match track.cover_path.as_ref().filter(|p| p.exists()) {
            Some(path) => div()
                .flex_none()
                .size(px(size))
                .rounded(px(radius))
                .overflow_hidden()
                .bg(colors.elevated)
                .child(gpui::img(path.clone()).size(px(size))),
            None => placeholder_cover(&track.title, size, &colors),
        }
    }

    fn nav_row(
        &self,
        id: impl Into<gpui::ElementId>,
        view: View,
        icon_name: &str,
        label: String,
        colors: &ThemeColors,
        cx: &mut gpui::Context<Self>,
    ) -> Stateful<Div> {
        let active = self.view == view;
        let fg = if active { colors.accent } else { colors.text_secondary };
        let icon_color = if active { colors.accent } else { colors.muted };
        let label_for_aria = label.clone();
        let mut row = div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(36.))
            .px(px(10.))
            .rounded(px(RADIUS_MD))
            .cursor_pointer()
            .aria_label(label_for_aria)
            .child(icon(icon_name, 17., icon_color))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_size(px(13.))
                    .text_color(fg)
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .truncate()
                    .child(label),
            );
        row = if active {
            row.bg(colors.accent_soft)
        } else {
            row.hover(move |s| s.bg(colors.hover))
        };
        row.on_click(cx.listener(move |this, _, window, cx| {
            this.on_nav(view.clone(), window, cx)
        }))
    }

    fn rail_nav(
        &self,
        id: impl Into<gpui::ElementId>,
        view: View,
        icon_name: &'static str,
        label: String,
        colors: &ThemeColors,
        cx: &mut gpui::Context<Self>,
    ) -> Stateful<Div> {
        let active = self.view == view;
        let aria = label.clone();
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(40.))
            .rounded(px(RADIUS_MD))
            .cursor_pointer()
            .aria_label(aria)
            .when(active, |s| s.bg(colors.accent_soft))
            .when(!active, |s| s.hover(move |s| s.bg(colors.hover)))
            .child(icon(
                icon_name,
                18.,
                if active { colors.accent } else { colors.muted },
            ))
            .on_click(cx.listener(move |this, _, window, cx| {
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
            WindowControlButton::Maximize => "window-maximize",
            WindowControlButton::Restore => "window-restore",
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
            .rounded(px(RADIUS_SM))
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
        let icon_el = icon(control.icon(), 14., colors.text_secondary);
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
            .h(px(40.))
            .pl(px(if cfg!(target_os = "macos") { 80. } else { 14. }))
            .pr(px(8.))
            .border_b_1()
            .border_color(colors.border_subtle)
            .child(
                self.titlebar_drag_region(drag_id, client_decorations)
                    .flex_1()
                    .h(px(40.))
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(22.))
                            .rounded(px(RADIUS_XS))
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
            .rounded(px(RADIUS_SM))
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

    /// Soft accent wash behind the content area, tinted by the current track.
    pub fn render_ambient_backdrop(&self, colors: &ThemeColors) -> Div {
        let angle = self
            .snapshot
            .current
            .as_ref()
            .map(|c| 112.0 + (title_hash(&c.id) % 7) as f32 * 22.0)
            .unwrap_or(118.0);
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(ambient_wash(colors, angle))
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
        let sidebar_label = if self.sidebar_collapsed {
            "展开侧边栏"
        } else {
            "折叠侧边栏"
        };
        let mut toolbar_slots = div().flex().flex_none().items_center().gap(px(4.));
        for (plugin_id, title) in self.plugin_ui_slots(UiPlacement::Toolbar) {
            let active = self.view == View::PluginPage(plugin_id.clone());
            let nav_id = plugin_id.clone();
            let button = div()
                .id(format!("top-plugin-{plugin_id}"))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .gap(px(5.))
                .h(px(30.))
                .px(px(10.))
                .rounded(px(RADIUS_MD))
                .cursor_pointer()
                .border_1()
                .border_color(if active {
                    colors.accent_border
                } else {
                    colors.border_subtle
                })
                .bg(if active {
                    colors.accent_soft
                } else {
                    colors.elevated
                })
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active {
                    colors.accent
                } else {
                    colors.text_secondary
                })
                .hover(move |s| s.border_color(colors.border_strong))
                .aria_label(title.clone())
                .child(icon(
                    "plugin",
                    14.,
                    if active { colors.accent } else { colors.muted },
                ))
                .child(
                    div()
                        .max_w(px(120.))
                        .truncate()
                        .child(title),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.on_nav(View::PluginPage(nav_id.clone()), window, cx)
                }));
            toolbar_slots = toolbar_slots.child(button);
        }
        let mut bar = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(TOP_BAR_HEIGHT))
            .pl(px(if cfg!(target_os = "macos") { 80. } else { 16. }))
            .pr(px(12.))
            .bg(colors.bg)
            .border_b_1()
            .border_color(colors.border_subtle)
            .child(
                icon_button(
                    "top-sidebar",
                    "sidebar",
                    18.,
                    colors.muted,
                    colors.hover,
                    6.,
                )
                .aria_label(sidebar_label)
                .on_click(cx.listener(|this, _, _window, cx| this.toggle_sidebar(cx))),
            )
            .child(
                icon_button(
                    "top-back",
                    "chevron-left",
                    16.,
                    if can_back { colors.text_secondary } else { colors.border_strong },
                    colors.hover,
                    6.,
                )
                .aria_label("后退")
                .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx))),
            )
            .child(
                icon_button(
                    "top-forward",
                    "chevron-right",
                    16.,
                    if can_forward { colors.text_secondary } else { colors.border_strong },
                    colors.hover,
                    6.,
                )
                .aria_label("前进")
                .on_click(cx.listener(|this, _, window, cx| this.go_forward(window, cx))),
            )
            .child(
                div()
                    .id("top-search-box")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .w(px(340.))
                    .h(px(36.))
                    .ml(px(6.))
                    .px(px(12.))
                    .rounded(px(RADIUS_MD))
                    .bg(colors.elevated)
                    .border_1()
                    .border_color(colors.border_subtle)
                    .hover(move |s| s.border_color(colors.border_strong))
                    .child(icon("search", 15., colors.muted))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .child(self.search_input.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px(px(5.))
                            .py(px(1.))
                            .rounded(px(5.))
                            .border_1()
                            .border_color(colors.border)
                            .text_size(px(10.))
                            .text_color(colors.muted)
                            .child("Ctrl F"),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        let handle = this.search_input.read(cx).focus_handle(cx);
                        window.focus(&handle, cx);
                        cx.notify();
                    })),
            )
            .child(
                self.titlebar_drag_region("titlebar-drag", client_decorations)
                    .flex_1()
                    .h(px(TOP_BAR_HEIGHT)),
            )
            .child(toolbar_slots)
            .child(
                icon_button(
                    "top-theme",
                    if self.settings.theme == tuneunseal_core::ThemeMode::Dark {
                        "sun"
                    } else {
                        "moon"
                    },
                    17.,
                    colors.text_secondary,
                    colors.hover,
                    7.,
                )
                .aria_label(if self.settings.theme == tuneunseal_core::ThemeMode::Dark {
                    "切换到浅色主题"
                } else {
                    "切换到深色主题"
                })
                .on_click(cx.listener(|this, _, _window, cx| this.toggle_theme(cx))),
            )
            .child(
                icon_button(
                    "top-settings",
                    "settings",
                    17.,
                    colors.text_secondary,
                    colors.hover,
                    7.,
                )
                .aria_label("设置")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.on_nav(View::Settings, window, cx)
                })),
            );
        if !control_buttons.is_empty() {
            let mut controls = div().flex().items_center().gap(px(2.)).ml(px(6.));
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

    fn sidebar_section_label(&self, text: &'static str, colors: &ThemeColors) -> Div {
        div()
            .px(px(10.))
            .pt(px(10.))
            .pb(px(4.))
            .text_size(px(TEXT_CAPTION))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.muted)
            .child(text)
    }

    pub fn render_sidebar(&self, cx: &mut gpui::Context<Self>) -> AnyElement {
        let colors = self.colors();
        let collapsed = self.sidebar_collapsed;
        let width = if collapsed {
            SIDEBAR_COLLAPSED_WIDTH
        } else {
            SIDEBAR_WIDTH
        };
        let panel = div()
            .id("sidebar")
            .flex()
            .flex_col()
            .flex_none()
            .w(px(width))
            .h_full()
            .overflow_hidden()
            .bg(colors.sidebar)
            .border_r_1()
            .border_color(colors.border_subtle);

        if collapsed {
            let mut rail_header = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .h(px(TOP_BAR_HEIGHT))
                .border_b_1()
                .border_color(colors.border_subtle);
            if cfg!(target_os = "macos") {
                rail_header = rail_header.pt(px(0.));
            }
            let rail_header = rail_header.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(32.))
                    .rounded(px(RADIUS_MD))
                    .bg(colors.accent)
                    .child(icon("music", 17., colors.on_accent)),
            );

            let divider = |colors: &ThemeColors| {
                div()
                    .flex_none()
                    .w(px(24.))
                    .h(px(1.))
                    .my(px(4.))
                    .bg(colors.border_subtle)
            };

            let mut rail_primary = div()
                .flex()
                .flex_col()
                .flex_none()
                .items_center()
                .gap(px(4.))
                .px(px(8.))
                .pt(px(10.))
                .child(self.rail_nav(
                    "nav-home",
                    View::Home,
                    "home",
                    "发现音乐".into(),
                    &colors,
                    cx,
                ))
                .child(self.rail_nav(
                    "nav-online-search",
                    View::OnlineSearch,
                    "online-search",
                    "在线搜索".into(),
                    &colors,
                    cx,
                ))
                .child(divider(&colors))
                .child(self.rail_nav(
                    "nav-library",
                    View::Library,
                    "disc",
                    "本地音乐".into(),
                    &colors,
                    cx,
                ))
                .child(self.rail_nav(
                    "nav-recent",
                    View::Recent,
                    "clock",
                    "最近播放".into(),
                    &colors,
                    cx,
                ))
                .child(self.rail_nav(
                    "nav-favorites",
                    View::Favorites,
                    "heart",
                    "我喜欢".into(),
                    &colors,
                    cx,
                ));
            for (plugin_id, title) in self.plugin_ui_slots(UiPlacement::Sidebar) {
                let view_id = plugin_id.clone();
                rail_primary = rail_primary.child(self.rail_nav(
                    format!("nav-plugin-{plugin_id}"),
                    View::PluginPage(view_id),
                    "plugin",
                    title,
                    &colors,
                    cx,
                ));
            }

            let tool_slots = self.plugin_ui_slots(UiPlacement::ToolsPage);
            let has_tools = !tool_slots.is_empty();
            let has_playlists = !self.playlists.is_empty();
            let mut rail_middle = div()
                .id("sidebar-rail-scroll")
                .flex()
                .flex_col()
                .items_center()
                .flex_1()
                .min_h(px(0.))
                .gap(px(4.))
                .pl(px(8.))
                .pr(px(12.))
                .pb(px(10.))
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .scrollbar_width(px(0.))
                .track_scroll(&self.sidebar_scroll)
                .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                    this.on_local_scroll(ScrollRegion::Sidebar, event, window, cx);
                }));
            let mut rail_ix = 0usize;
            let mut active_rail_ix: Option<usize> = None;
            if has_tools || has_playlists {
                rail_middle = rail_middle.child(divider(&colors));
                rail_ix += 1;
            }
            if has_tools {
                for (plugin_id, title) in tool_slots {
                    let view_id = plugin_id.clone();
                    if matches!(&self.view, View::PluginPage(id) if id == &plugin_id) {
                        active_rail_ix = Some(rail_ix);
                    }
                    rail_middle = rail_middle.child(self.rail_nav(
                        format!("nav-tool-{plugin_id}"),
                        View::PluginPage(view_id),
                        "plugin",
                        title,
                        &colors,
                        cx,
                    ));
                    rail_ix += 1;
                }
            }
            if has_playlists {
                for playlist in &self.playlists {
                    let active = self.view == View::Playlist(playlist.id.clone());
                    if active {
                        active_rail_ix = Some(rail_ix);
                    }
                    let pid = playlist.id.clone();
                    let aria = playlist.name.clone();
                    rail_middle = rail_middle.child(
                        div()
                            .id(format!("playlist-rail-{}", playlist.id))
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(40.))
                            .rounded(px(RADIUS_MD))
                            .cursor_pointer()
                            .aria_label(aria)
                            .when(active, |s| s.bg(colors.accent_soft))
                            .when(!active, |s| s.hover(move |s| s.bg(colors.hover)))
                            .child(icon(
                                "playlist",
                                17.,
                                if active { colors.accent } else { colors.muted },
                            ))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.on_nav(View::Playlist(pid.clone()), window, cx)
                            })),
                    );
                    rail_ix += 1;
                }
            }
            if self.pending_sidebar_reveal.get() {
                if let Some(ix) = active_rail_ix {
                    self.sidebar_scroll.scroll_to_item(ix);
                }
                self.pending_sidebar_reveal.set(false);
            }
            let mut rail_wrap = div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .min_w(px(0.))
                .child(rail_middle);
            if let Some(bar) = self.scrollbar_overlay_for(
                ScrollRegion::Sidebar,
                "sidebar-rail-scrollbar",
                &colors,
                cx,
            ) {
                rail_wrap = rail_wrap.child(bar);
            }

            let footer = div()
                .flex()
                .flex_col()
                .flex_none()
                .items_center()
                .gap(px(4.))
                .w_full()
                .px(px(8.))
                .pt(px(8.))
                .pb(px(12.))
                .border_t_1()
                .border_color(colors.border_subtle)
                .child(self.rail_nav(
                    "nav-plugins",
                    View::Plugins,
                    "plugin",
                    "插件管理".into(),
                    &colors,
                    cx,
                ))
                .child(self.rail_nav(
                    "nav-equalizer",
                    View::Equalizer,
                    "sliders",
                    "均衡与音效".into(),
                    &colors,
                    cx,
                ))
                .child(self.rail_nav(
                    "nav-settings",
                    View::Settings,
                    "settings",
                    "设置".into(),
                    &colors,
                    cx,
                ));

            return panel
                .child(rail_header)
                .child(rail_primary)
                .child(rail_wrap)
                .child(footer)
                .into_any_element();
        }

        // ---- expanded sidebar ----
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(TOP_BAR_HEIGHT))
            .pl(px(if cfg!(target_os = "macos") { 78. } else { 16. }))
            .pr(px(16.))
            .border_b_1()
            .border_color(colors.border_subtle)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(30.))
                    .rounded(px(RADIUS_MD))
                    .bg(colors.accent)
                    .child(icon("music", 17., colors.on_accent)),
            )
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(colors.text)
                    .child("TuneUnseal"),
            );

        let mut primary = div()
            .flex()
            .flex_col()
            .flex_none()
            .px(px(10.))
            .pt(px(12.))
            .gap(px(2.))
            .child(self.sidebar_section_label("发现", &colors))
            .child(self.nav_row(
                "nav-home",
                View::Home,
                "home",
                "发现音乐".into(),
                &colors,
                cx,
            ))
            .child(self.nav_row(
                "nav-online-search",
                View::OnlineSearch,
                "online-search",
                "在线搜索".into(),
                &colors,
                cx,
            ))
            .child(self.sidebar_section_label("音乐库", &colors))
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
        for (plugin_id, title) in self.plugin_ui_slots(UiPlacement::Sidebar) {
            let view_id = plugin_id.clone();
            primary = primary.child(self.nav_row(
                format!("nav-plugin-{plugin_id}"),
                View::PluginPage(view_id),
                "plugin",
                title,
                &colors,
                cx,
            ));
        }

        // Scrollable middle: plugin tools and playlists.
        let mut middle = div()
            .id("sidebar-scroll")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .gap(px(2.))
            .pl(px(10.))
            .pr(px(12.))
            .pt(px(2.))
            .pb(px(8.))
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .scrollbar_width(px(0.))
            .track_scroll(&self.sidebar_scroll)
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                this.on_local_scroll(ScrollRegion::Sidebar, event, window, cx);
            }));
        let mut middle_ix = 0usize;
        let mut active_middle_ix: Option<usize> = None;
        let tool_slots = self.plugin_ui_slots(UiPlacement::ToolsPage);
        if !tool_slots.is_empty() {
            middle = middle.child(self.sidebar_section_label("工具", &colors));
            middle_ix += 1;
            for (plugin_id, title) in tool_slots {
                let view_id = plugin_id.clone();
                if matches!(&self.view, View::PluginPage(id) if id == &plugin_id) {
                    active_middle_ix = Some(middle_ix);
                }
                middle = middle.child(self.nav_row(
                    format!("nav-tool-{plugin_id}"),
                    View::PluginPage(view_id),
                    "plugin",
                    title,
                    &colors,
                    cx,
                ));
                middle_ix += 1;
            }
        }
        middle = middle.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(26.))
                .px(px(10.))
                .child(
                    div()
                        .text_size(px(TEXT_CAPTION))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.muted)
                        .child("我的歌单"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .child(
                            div()
                                .id("import-m3u")
                                .px(px(6.))
                                .py(px(3.))
                                .rounded(px(RADIUS_XS))
                                .cursor_pointer()
                                .text_size(px(10.5))
                                .text_color(colors.muted)
                                .hover(move |s| s.bg(colors.hover).text_color(colors.text))
                                .child("导入 M3U")
                                .on_click(cx.listener(|this, _, _window, cx| {
                                    this.import_m3u_pick(cx)
                                })),
                        )
                        .child(
                            icon_button("new-playlist", "plus", 13., colors.muted, colors.hover, 4.)
                                .aria_label("新建歌单")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_new_playlist_modal(window, cx)
                                })),
                        ),
                ),
        );

        middle_ix += 1;
        if self.playlists.is_empty() {
            middle = middle.child(
                div()
                    .px(px(10.))
                    .py(px(4.))
                    .text_size(px(TEXT_SMALL))
                    .text_color(colors.muted)
                    .child("还没有歌单，点击 + 新建"),
            );
        } else {
            for playlist in &self.playlists {
                let active = self.view == View::Playlist(playlist.id.clone());
                if active {
                    active_middle_ix = Some(middle_ix);
                }
                let mut row = div()
                    .id(format!("playlist-nav-{}", playlist.id))
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .h(px(34.))
                    .px(px(10.))
                    .rounded(px(RADIUS_SM))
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
                            .text_color(if active { colors.accent } else { colors.text_secondary })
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
                middle_ix += 1;
            }
        }

        if self.pending_sidebar_reveal.get() {
            if let Some(ix) = active_middle_ix {
                self.sidebar_scroll.scroll_to_item(ix);
            }
            self.pending_sidebar_reveal.set(false);
        }
        let mut middle_wrap = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(middle);
        if let Some(bar) = self.scrollbar_overlay_for(
            ScrollRegion::Sidebar,
            "sidebar-scrollbar",
            &colors,
            cx,
        ) {
            middle_wrap = middle_wrap.child(bar);
        }

        let footer = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(2.))
            .px(px(10.))
            .pt(px(8.))
            .pb(px(12.))
            .border_t_1()
            .border_color(colors.border_subtle)
            .child(self.nav_row(
                "nav-plugins",
                View::Plugins,
                "plugin",
                "插件管理".into(),
                &colors,
                cx,
            ))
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
            ));

        panel
            .child(header)
            .child(primary)
            .child(middle_wrap)
            .child(footer)
            .into_any_element()
    }

    pub fn render_status_bar(
        &self,
        compact: bool,
        cx: &mut gpui::Context<Self>,
    ) -> Option<Div> {
        let msg = self.status_message.as_ref()?;
        let colors = self.colors();
        let (fg, icon_name) = match msg.kind {
            StatusKind::Error => (colors.error, "shield"),
            StatusKind::Success => (colors.success, "check"),
            StatusKind::Info => (colors.accent, "music"),
        };
        // Compact single-line variant used in the mini player so the status
        // bar never crowds out the bottom control row at the minimum height.
        let horizontal_pad = if compact { 14. } else { 24. };
        let vertical_pad = if compact { 4. } else { 9. };
        Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(if compact { 6. } else { 8. }))
                .px(px(horizontal_pad))
                .py(px(vertical_pad))
                .bg(colors.surface)
                .when(compact, |s| s.border_t_1())
                .when(!compact, |s| s.border_b_1())
                .border_color(colors.border_subtle)
                .child(icon(icon_name, if compact { 13. } else { 15. }, fg))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(px(if compact { 12. } else { 12.5 }))
                        .when(compact, |s| s.truncate())
                        .text_color(if msg.kind == StatusKind::Error {
                            colors.error
                        } else {
                            colors.text_secondary
                        })
                        .child(msg.text.clone()),
                )
                .child(
                    icon_button(
                        "status-close",
                        "close",
                        if compact { 12. } else { 13. },
                        colors.muted,
                        colors.hover,
                        if compact { 3. } else { 4. },
                    )
                    .aria_label("关闭提示")
                    .on_click(cx.listener(|this, _, _window, cx| this.dismiss_status(cx))),
                ),
        )
    }

    fn modal_card(&self, width: f32, colors: &ThemeColors) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .w(px(width))
            .p(px(24.))
            .rounded(px(RADIUS_XL))
            .bg(colors.surface)
            .border_1()
            .border_color(colors.border_strong)
            .shadow(vec![BoxShadow::new(px(0.), px(18.), colors.player_shadow.into())
                .blur_radius(px(48.))
                .spread_radius(px(0.))])
    }

    fn modal_heading(
        &self,
        title: &'static str,
        subtitle: Option<&str>,
        colors: &ThemeColors,
        cx: &mut gpui::Context<Self>,
    ) -> Div {
        let mut text = div().flex().flex_col().gap(px(4.)).child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text)
                .child(title),
        );
        if let Some(subtitle) = subtitle {
            text = text.child(
                div()
                    .text_size(px(12.5))
                    .text_color(colors.muted)
                    .child(subtitle.to_string()),
            );
        }
        div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(12.))
            .child(text)
            .child(
                icon_button(
                    "modal-close-x",
                    "close",
                    15.,
                    colors.muted,
                    colors.hover,
                    5.,
                )
                .aria_label("关闭")
                .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
            )
    }

    fn modal_button(
        &self,
        id: &'static str,
        label: &str,
        primary: bool,
        colors: &ThemeColors,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(36.))
            .px(px(16.))
            .rounded(px(RADIUS_MD))
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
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
            .child(label.to_string())
    }

    fn modal_input_box(&self, colors: &ThemeColors, child: impl IntoElement + 'static) -> Div {
        div()
            .flex()
            .flex_1()
            .min_w(px(0.))
            .items_center()
            .h(px(42.))
            .px(px(12.))
            .rounded(px(RADIUS_MD))
            .bg(colors.elevated)
            .border_1()
            .border_color(colors.border_subtle)
            .child(child)
    }

    /// Scrollable panel inside a modal card with its own overlay scrollbar.
    /// `height = Some(h)` fixes the height; `None` caps it at 240px and lets
    /// shorter content shrink to fit.
    fn modal_scroll_panel(
        &self,
        id: &'static str,
        content: impl IntoElement,
        height: Option<f32>,
        colors: &ThemeColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut scroll = div()
            .id(id)
            .flex()
            .flex_col()
            .flex_none()
            .min_h(px(0.))
            .min_w(px(0.))
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .pr(px(12.))
            .scrollbar_width(px(0.))
            .track_scroll(&self.modal_scroll)
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                this.on_local_scroll(ScrollRegion::Modal, event, window, cx);
            }));
        scroll = match height {
            Some(h) => scroll.h(px(h)),
            None => scroll.max_h(px(240.)),
        };
        scroll = scroll.child(content);
        let mut wrap = div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(scroll);
        wrap = match height {
            Some(h) => wrap.h(px(h)),
            None => wrap.max_h(px(240.)),
        };
        if let Some(bar) = self.scrollbar_overlay_for(
            ScrollRegion::Modal,
            "modal-scrollbar",
            colors,
            cx,
        ) {
            wrap = wrap.child(bar);
        }
        wrap
    }

    /// Render embedded Markdown legal text as lightweight styled rows.
    fn legal_doc_body(&self, content: &str, colors: &ThemeColors) -> Div {
        let mut body = div().flex().flex_col().gap(px(3.)).w_full();
        let mut in_code = false;
        for raw in content.lines() {
            let line = raw.trim_end();
            let stripped = line.trim_start();
            if stripped.starts_with("```") {
                in_code = !in_code;
                continue;
            }
            if in_code {
                body = body.child(
                    div()
                        .px(px(8.))
                        .py(px(1.))
                        .text_size(px(11.5))
                        .text_color(colors.text)
                        .child(line.to_string()),
                );
                continue;
            }
            if line.trim().is_empty() {
                body = body.child(div().h(px(4.)));
            } else if let Some(rest) = line.strip_prefix("# ") {
                body = body.child(
                    div()
                        .pt(px(6.))
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child(rest.to_string()),
                );
            } else if let Some(rest) = line.strip_prefix("## ") {
                body = body.child(
                    div()
                        .pt(px(6.))
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.accent)
                        .child(rest.to_string()),
                );
            } else if let Some(rest) = line.strip_prefix("### ") {
                body = body.child(
                    div()
                        .pt(px(4.))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child(rest.to_string()),
                );
            } else if let Some(rest) = line.strip_prefix("> ") {
                body = body.child(
                    div()
                        .pl(px(8.))
                        .text_size(px(12.))
                        .text_color(colors.muted)
                        .child(rest.to_string()),
                );
            } else if let Some(rest) = line.strip_prefix("- ") {
                body = body.child(
                    div()
                        .pl(px(8.))
                        .text_size(px(12.))
                        .text_color(colors.text)
                        .child(format!("• {rest}")),
                );
            } else if line.starts_with("| ") {
                body = body.child(
                    div()
                        .px(px(4.))
                        .text_size(px(11.5))
                        .text_color(colors.muted)
                        .child(line.to_string()),
                );
            } else {
                body = body.child(
                    div()
                        .text_size(px(12.))
                        .text_color(colors.text)
                        .child(line.to_string()),
                );
            }
        }
        body
    }

    pub fn render_modal(&self, modal: Modal, cx: &mut gpui::Context<Self>) -> Div {
        let colors = self.colors();
        let card = match modal {
            Modal::NewPlaylist => self
                .modal_card(420., &colors)
                .child(self.modal_heading("新建歌单", Some("为歌单起一个名字"), &colors, cx))
                .child(self.modal_input_box(&colors, self.playlist_name_input.clone()))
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
                            self.modal_button("modal-cancel", "取消", false, &colors)
                                .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                        )
                        .child(
                            self.modal_button("modal-create-playlist", "创建", true, &colors)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_new_playlist(window, cx)
                                })),
                        ),
                ),
            Modal::AddToPlaylist { track_id, track_title } => {
                let mut list = div().flex().flex_col().gap(px(4.)).w_full();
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
                                .py(px(10.))
                                .rounded(px(RADIUS_MD))
                                .bg(colors.elevated)
                                .border_1()
                                .border_color(colors.border_subtle)
                                .cursor_pointer()
                                .hover(move |s| s.bg(colors.hover).border_color(colors.border_strong))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(icon("playlist", 15., colors.muted))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .text_color(colors.text)
                                                .child(playlist.name.clone()),
                                        ),
                                )
                                .child(small_label(format!("{count} 首"), colors.muted))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.add_to_playlist(&pid, window, cx)
                                })),
                        );
                    }
                }
                let _ = track_id;
                let list = self.modal_scroll_panel(
                    "modal-playlist-scroll",
                    list,
                    None,
                    &colors,
                    cx,
                );
                self.modal_card(420., &colors)
                    .child(self.modal_heading("添加到歌单", Some(track_title.as_str()), &colors, cx))
                    .child(list)
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(
                                self.modal_button("modal-new-playlist", "＋ 新建歌单", false, &colors)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_new_playlist_modal(window, cx)
                                    })),
                            )
                            .child(
                                self.modal_button("modal-close", "取消", true, &colors)
                                    .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                            ),
                    )
            }
            Modal::RenamePlaylist { playlist_id: _ } => self
                .modal_card(420., &colors)
                .child(self.modal_heading("重命名歌单", None, &colors, cx))
                .child(self.modal_input_box(&colors, self.playlist_name_input.clone()))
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
                            self.modal_button("modal-rename-cancel", "取消", false, &colors)
                                .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                        )
                        .child(
                            self.modal_button("modal-rename-save", "保存", true, &colors)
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
                        .child(self.modal_input_box(&colors, input))
                };
                self.modal_card(540., &colors)
                    .child(self.modal_heading(
                        "编辑歌曲信息",
                        Some("修改将写回音频文件标签；同名 .lrc 歌词文件会同步更新"),
                        &colors,
                        cx,
                    ))
                    .child(field("标题（必填）", self.tag_title_input.clone()))
                    .child(
                        div()
                            .flex()
                            .gap(px(12.))
                            .child(div().flex_1().min_w(px(0.)).child(field("歌手", self.tag_artist_input.clone())))
                            .child(div().flex_1().min_w(px(0.)).child(field("专辑", self.tag_album_input.clone()))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(small_label("歌词", colors.muted))
                            .child({
                                let box_scroll = div()
                                    .id("tag-lyrics-box")
                                    .h(px(180.))
                                    .p(px(10.))
                                    .pr(px(12.))
                                    .rounded(px(RADIUS_MD))
                                    .bg(colors.elevated)
                                    .border_1()
                                    .border_color(colors.border_subtle)
                                    .overflow_y_scroll()
                                    .restrict_scroll_to_axis()
                                    .scrollbar_width(px(0.))
                                    .track_scroll(&self.modal_scroll)
                                    .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                                        this.on_local_scroll(ScrollRegion::Modal, event, window, cx);
                                    }))
                                    .child(self.tag_lyrics_input.clone());
                                let mut wrap = div()
                                    .relative()
                                    .flex()
                                    .flex_col()
                                    .flex_none()
                                    .h(px(180.))
                                    .child(box_scroll);
                                if let Some(bar) = self.scrollbar_overlay_for(
                                    ScrollRegion::Modal,
                                    "modal-scrollbar",
                                    &colors,
                                    cx,
                                ) {
                                    wrap = wrap.child(bar);
                                }
                                wrap
                            }),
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
                                self.modal_button("modal-tags-cancel", "取消", false, &colors)
                                    .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                            )
                            .child(
                                self.modal_button(
                                    "modal-tags-save",
                                    if self.tag_saving { "保存中…" } else { "保存" },
                                    true,
                                    &colors,
                                )
                                .when(self.tag_saving, |s| {
                                    s.bg(colors.border).border_color(colors.border)
                                })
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
                            .px(px(14.))
                            .py(px(10.))
                            .rounded(px(RADIUS_MD))
                            .border_1()
                            .border_color(if active {
                                colors.accent_border
                            } else {
                                colors.border_subtle
                            })
                            .cursor_pointer()
                            .when(active, |s| s.bg(colors.accent_soft))
                            .when(!active, |s| s.bg(colors.elevated).hover(move |s| s.bg(colors.hover)))
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.set_playback_speed(speed, cx)
                            }))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(if active {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::NORMAL
                                    })
                                    .text_color(if active { colors.accent } else { colors.text })
                                    .child(tuneunseal_core::playback_speed_label(speed)),
                            )
                            .when(active, |s| {
                                s.child(div().text_size(px(11.5)).text_color(colors.accent).child("当前"))
                            }),
                    );
                }
                self.modal_card(360., &colors)
                    .child(self.modal_heading("播放速度", None, &colors, cx))
                    .child(list)
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .child(
                                self.modal_button("modal-speed-cancel", "取消", false, &colors)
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
                        .px(px(14.))
                        .py(px(10.))
                        .rounded(px(RADIUS_MD))
                        .border_1()
                        .border_color(if active {
                            colors.accent_border
                        } else {
                            colors.border_subtle
                        })
                        .cursor_pointer()
                        .when(active, |s| s.bg(colors.accent_soft))
                        .when(!active, |s| s.bg(colors.elevated).hover(move |s| s.bg(colors.hover)))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(if active {
                                    FontWeight::MEDIUM
                                } else {
                                    FontWeight::NORMAL
                                })
                                .text_color(if active { colors.accent } else { colors.text })
                                .child(label),
                        )
                        .when(active, |s| {
                            s.child(div().text_size(px(11.5)).text_color(colors.accent).child("当前"))
                        })
                };
                self.modal_card(380., &colors)
                    .child(self.modal_heading("睡眠定时", Some(status_text.as_str()), &colors, cx))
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
                                self.modal_button("modal-sleep-cancel", "取消", false, &colors)
                                    .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                            ),
                    )
            }
            Modal::LegalNotice => {
                let first_run = !self.settings.legal_notice_accepted;
                let mut links = div().flex().flex_row().flex_wrap().gap(px(8.));
                for doc in crate::legal::LegalDoc::ALL {
                    let id = format!("legal-notice-open-{}", doc.file_name());
                    links = links.child(
                        div()
                            .id(id)
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .h(px(32.))
                            .px(px(12.))
                            .rounded(px(RADIUS_MD))
                            .cursor_pointer()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(colors.text)
                            .bg(colors.elevated)
                            .border_1()
                            .border_color(colors.border_subtle)
                            .hover(move |s| s.bg(colors.hover))
                            .child(doc.title())
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.open_legal_doc(doc, cx)
                            })),
                    );
                }
                self.modal_card(580., &colors)
                    .child(self.modal_heading(
                        if first_run { "重要提示：使用前请阅读并同意" } else { "法律与合规提示" },
                        Some(crate::legal::legal_version_label().as_str()),
                        &colors,
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .p(px(14.))
                            .rounded(px(RADIUS_MD))
                            .bg(colors.accent_soft)
                            .border_1()
                            .border_color(colors.accent_border)
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors.accent)
                                    .child(crate::legal::DISCLAIMER),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(colors.text)
                                    .child("TuneUnseal 是本地音乐播放器与工具，不提供任何音乐内容，不内置任何音乐平台账号、接口或曲库，也不代表任何音乐平台。"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .text_size(px(12.5))
                            .text_color(colors.muted)
                            .child("• 默认不联网、不内置更新地址，不自动检查更新；只有您显式配置 HTTPS 更新地址并启用后才会请求更新清单。")
                            .child("• 不收集账号、遥测或本地曲库信息；设置、曲库索引、歌单与插件配置仅保存在本机，可在「设置 → 本地数据」一键清空。")
                            .child("• 更新清单使用 Ed25519 签名校验，下载后校验大小与 SHA-256；安装前须经您显式确认并校验安装包签名。")
                            .child("• 您通过本应用播放、整理或导出的内容，其版权归原权利人所有；请确保您拥有合法授权。"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(small_label("查看完整法律文件", colors.muted))
                            .child(links),
                    )
                    .when_some(self.modal_error.clone(), |s, err| {
                        s.child(div().text_size(px(12.)).text_color(colors.error).child(err))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                self.modal_button("legal-decline", "不同意并退出", false, &colors)
                                    .on_click(cx.listener(|this, _, _window, cx| this.quit_now(cx))),
                            )
                            .child(
                                self.modal_button(
                                    "legal-accept",
                                    if first_run { "我已阅读并同意" } else { "关闭" },
                                    true,
                                    &colors,
                                )
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.accept_legal_notice(window, cx)
                                })),
                            ),
                    )
            }
            Modal::LegalDoc { doc } => {
                let accepted = self.settings.legal_notice_accepted;
                let version = crate::legal::legal_version_label();
                self.modal_card(680., &colors)
                    .child(self.modal_heading(
                        doc.title(),
                        Some(&format!("{} · {}", doc.file_name(), version)),
                        &colors,
                        cx,
                    ))
                    .child({
                        let doc_scroll = div()
                            .id("legal-doc-scroll")
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .h(px(400.))
                            .p(px(14.))
                            .rounded(px(RADIUS_MD))
                            .bg(colors.elevated)
                            .border_1()
                            .border_color(colors.border_subtle)
                            .overflow_y_scroll()
                            .restrict_scroll_to_axis()
                            .scrollbar_width(px(0.))
                            .track_scroll(&self.modal_scroll)
                            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                                this.on_local_scroll(ScrollRegion::Modal, event, window, cx);
                            }))
                            .child(self.legal_doc_body(doc.content(), &colors));
                        let mut wrap = div()
                            .relative()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .h(px(400.))
                            .child(doc_scroll);
                        if let Some(bar) = self.scrollbar_overlay_for(
                            ScrollRegion::Modal,
                            "modal-scrollbar",
                            &colors,
                            cx,
                        ) {
                            wrap = wrap.child(bar);
                        }
                        wrap
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                self.modal_button(
                                    "legal-doc-close",
                                    if accepted { "关闭" } else { "返回重要提示" },
                                    true,
                                    &colors,
                                )
                                .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                            ),
                    )
            }
            Modal::UpdateInstallConfirm => {
                let colors = self.colors();
                let mut card = self
                    .modal_card(600., &colors)
                    .child(self.modal_heading(
                        "确认安装更新",
                        Some("请核对以下来源、校验值与签名状态后再决定是否安装"),
                        &colors,
                        cx,
                    ));
                if let UpdateUiState::Downloaded { version, path, manifest } = &self.update_state {
                    let row = |label: &'static str, value: String| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(small_label(label, colors.muted))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(colors.text)
                                    .child(value),
                            )
                    };
                    card = card
                        .child(row("目标版本", format!("v{version}")))
                        .child(row("更新包位置", path.display().to_string()))
                        .child(row("来源地址", manifest.url.clone()))
                        .child(row("SHA-256（清单签名覆盖）", manifest.sha256.clone()))
                        .child(row("文件大小", format!("{} 字节", manifest.size)))
                        .child(row(
                            "清单签名状态",
                            format!("已通过（Ed25519 内置公钥，key_id={}）", manifest.key_id),
                        ))
                        .child(row("更新包校验", "已通过大小与 SHA-256 校验，文件已保存到本地".into()));
                    match update::install_policy_block_reason() {
                        Some(reason) => {
                            card = card
                                .child(row("安装包签名状态", "未执行：自动安装已禁用，应用不会启动下载的安装包".into()))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.))
                                        .p(px(12.))
                                        .rounded(px(RADIUS_MD))
                                        .bg(colors.elevated)
                                        .border_1()
                                        .border_color(colors.border_subtle)
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(colors.text)
                                                .child("过渡策略：自动安装已禁用"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(colors.muted)
                                                .child(reason.to_string()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(colors.muted)
                                                .child("请从可信渠道核对发布页公布的 SHA-256 与签名信息后，手动运行上述更新包。"),
                                        ),
                                );
                        }
                        None => {
                            let platform = if cfg!(windows) {
                                "Windows Authenticode（Get-AuthenticodeSignature 必须为 Valid）"
                            } else if cfg!(target_os = "macos") {
                                "macOS Developer ID 代码签名与公证（codesign + spctl）"
                            } else {
                                "当前平台没有受支持的安装包签名机制，安装将失败关闭"
                            };
                            card = card
                                .child(row("安装包签名状态", format!("安装前将校验：{platform}")))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(colors.muted)
                                        .child("点击「确认并安装」后，应用会再次校验大小、SHA-256 与安装包签名；校验失败将中止并删除临时文件。"),
                                );
                        }
                    }
                } else {
                    card = card.child(
                        div()
                            .text_size(px(12.5))
                            .text_color(colors.muted)
                            .child("当前没有等待确认的更新包。"),
                    );
                }
                let policy_blocked = update::install_policy_block_reason().is_some();
                let mut right = div().flex().items_center().gap(px(8.)).child(
                    self.modal_button("update-confirm-cancel", "取消", false, &colors)
                        .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                );
                if !policy_blocked && matches!(self.update_state, UpdateUiState::Downloaded { .. }) {
                    right = right.child(
                        self.modal_button("update-confirm-install", "确认并安装", true, &colors)
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.confirm_install_update(cx)
                            })),
                    );
                }
                card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            self.modal_button("update-reveal", "打开下载目录", false, &colors)
                                .on_click(cx.listener(|this, _, _window, cx| {
                                    this.reveal_downloaded_update(cx)
                                })),
                        )
                        .child(right),
                )
            }
            Modal::ClearAllDataConfirm => self
                .modal_card(520., &colors)
                .child(self.modal_heading(
                    "清空本地数据并重置",
                    Some("此操作不可撤销"),
                    &colors,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .p(px(14.))
                        .rounded(px(RADIUS_MD))
                        .bg(colors.elevated)
                        .border_1()
                        .border_color(colors.border_subtle)
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(colors.error)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("将永久删除本应用管理的全部本地数据："),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(colors.text)
                                .child("设置、曲库索引、歌单、收藏、播放历史、播放会话、歌词偏移、插件配置与授权、审计日志以及封面和更新包缓存。"),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(colors.success)
                                .child("不会删除您磁盘上的任何音乐、歌词或封面源文件；插件程序文件所在的目录会重新创建为空目录。"),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(colors.muted)
                                .child(format!("数据目录：{}", self.store.data_dir().display())),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            self.modal_button("clear-data-cancel", "取消", false, &colors)
                                .on_click(cx.listener(|this, _, window, cx| this.close_modal(window, cx))),
                        )
                        .child(
                            self.modal_button("clear-data-confirm", "确认清空并重置", true, &colors)
                                .bg(colors.error)
                                .border_color(colors.error)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_all_local_data(window, cx)
                                })),
                        ),
                ),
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
            .bg(colors.overlay)
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(card)
    }
}

/// Empty / loading / error panel inside a main scroll container: horizontally
/// centered, at least 240px tall, and placed 24px below the viewport top by its
/// caller (design §12.3).
pub fn scroll_empty_state(
    icon_name: &str,
    title: &str,
    hint: &str,
    colors: &ThemeColors,
) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w_full()
        .min_w(px(0.))
        .min_h(px(240.))
        .items_center()
        .justify_center()
        .gap(px(8.))
        .p(px(24.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(56.))
                .rounded(px(28.))
                .bg(colors.elevated)
                .border_1()
                .border_color(colors.border_subtle)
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
                .max_w(px(380.))
                .text_size(px(12.5))
                .text_color(colors.muted)
                .child(hint.to_string()),
        )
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
                .size(px(56.))
                .rounded(px(28.))
                .bg(colors.elevated)
                .border_1()
                .border_color(colors.border_subtle)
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
                .max_w(px(380.))
                .text_size(px(12.5))
                .text_color(colors.muted)
                .child(hint.to_string()),
        )
}
