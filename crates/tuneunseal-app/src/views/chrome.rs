//! Top bar, sidebar, status bar and modal dialogs.

use crate::app::TuneUnsealApp;
use crate::state::*;
use crate::theme::ThemeColors;
use crate::widgets::{icon, icon_button};
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, rgba, AnyElement, Div, FontWeight,
    Rgba, Stateful,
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

    pub fn render_top_bar(&self, cx: &mut gpui::Context<Self>) -> Div {
        let colors = self.colors();
        let can_back = self.nav_pos > 0;
        let can_forward = self.nav_pos + 1 < self.nav_history.len();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(60.))
            .px(px(16.))
            .bg(colors.sidebar)
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .mr(px(6.))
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
            .child(div().flex_1())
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
            )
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
                        icon_button("new-playlist", "plus", 13., colors.muted, colors.hover, 3.)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_new_playlist_modal(window, cx)
                            })),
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
