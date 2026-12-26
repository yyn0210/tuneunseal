//! Main content pages: home, library, collections, sources, equalizer and settings.

use crate::app::TuneUnsealApp;
use crate::state::*;
use crate::theme::ThemeColors;
use crate::views::chrome::{empty_state, placeholder_cover, small_label};
use crate::widgets::{icon, icon_button};
use gpui::{
    canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px, quad, rgb, size,
    transparent_black, AnyElement, Bounds, Context, Div, FontWeight, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Stateful,
};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use tuneunseal_core::online::{self, OnlineTrack, ONLINE_SOURCES};
use tuneunseal_core::playlist::search_tracks;
use tuneunseal_core::{
    ThemeMode, Track, EQ_FREQUENCIES_HZ, EQ_PRESETS, APP_VERSION,
};

fn eq_gain_from_y(y: Pixels, bounds: Bounds<Pixels>) -> f32 {
    let top = f32::from(bounds.top());
    let height = f32::from(bounds.size.height).max(1.0);
    let ratio = 1.0 - ((f32::from(y) - top) / height).clamp(0.0, 1.0);
    ratio * 24.0 - 12.0
}

impl TuneUnsealApp {
    // ------------------------------------------------------------------ shared helpers

    fn page(&self, id: &'static str, _colors: &ThemeColors) -> Stateful<Div> {
        div()
            .id(id)
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .gap(px(16.))
            .px(px(28.))
            .py(px(22.))
            .overflow_y_scroll()
    }

    fn card(&self, colors: &ThemeColors) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(18.))
            .rounded(px(12.))
            .bg(colors.surface)
            .border_1()
            .border_color(colors.border)
    }

    fn button(
        &self,
        id: &'static str,
        label: impl Into<String>,
        primary: bool,
        colors: &ThemeColors,
    ) -> Stateful<Div> {
        let label = label.into();
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .h(px(34.))
            .px(px(14.))
            .rounded(px(8.))
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if primary { colors.on_accent } else { colors.text })
            .bg(if primary { colors.accent } else { colors.elevated })
            .hover(move |s| s.bg(if primary { colors.accent_hover } else { colors.hover }))
            .child(label)
    }

    fn button_with_enabled(
        &self,
        id: &'static str,
        label: impl Into<String>,
        primary: bool,
        enabled: bool,
        colors: &ThemeColors,
    ) -> Stateful<Div> {
        let label = label.into();
        let mut button = div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .h(px(34.))
            .px(px(14.))
            .rounded(px(8.))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM);
        if enabled {
            button = button
                .cursor_pointer()
                .text_color(if primary { colors.on_accent } else { colors.text })
                .bg(if primary { colors.accent } else { colors.elevated })
                .hover(move |s| {
                    s.bg(if primary {
                        colors.accent_hover
                    } else {
                        colors.hover
                    })
                });
        } else {
            button = button
                .text_color(colors.muted)
                .bg(colors.elevated)
                .border_1()
                .border_color(colors.border);
        }
        button.child(label)
    }

    fn checkbox(
        &self,
        id: impl Into<gpui::SharedString>,
        checked: bool,
        enabled: bool,
        colors: &ThemeColors,
    ) -> Stateful<Div> {
        div()
            .id(id.into())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(16.))
            .rounded(px(4.))
            .bg(if checked {
                colors.accent
            } else if enabled {
                colors.surface
            } else {
                colors.elevated
            })
            .border_1()
            .border_color(if checked { colors.accent } else { colors.border })
            .when(enabled, |el| {
                el.cursor_pointer()
                    .hover(move |s| s.border_color(colors.accent))
            })
            .when(checked, |el| el.child(icon("check", 11., colors.on_accent)))
    }

    fn switch(&self, id: &'static str, enabled: bool, colors: &ThemeColors) -> Stateful<Div> {
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .w(px(40.))
            .h(px(22.))
            .px(px(2.))
            .rounded(px(11.))
            .cursor_pointer()
            .bg(if enabled { colors.accent } else { colors.border })
            .when(enabled, |s| s.justify_end())
            .when(!enabled, |s| s.justify_start())
            .child(div().size(px(18.)).rounded(px(9.)).bg(rgb(0xFFFFFF)))
    }

    fn input_box(&self, colors: &ThemeColors, child: impl IntoElement) -> Div {
        div()
            .flex()
            .flex_1()
            .min_w(px(0.))
            .items_center()
            .h(px(40.))
            .px(px(12.))
            .rounded(px(8.))
            .bg(colors.elevated)
            .border_1()
            .border_color(colors.border)
            .child(child)
    }

    fn page_header(&self, title: &str, subtitle: &str, colors: &ThemeColors) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_size(px(24.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(colors.text)
                    .child(title.to_string()),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(colors.muted)
                    .child(subtitle.to_string()),
            )
    }

    // ------------------------------------------------------------------ track table

    fn track_row(
        &self,
        cx: &mut Context<Self>,
        index: usize,
        track: &Track,
        context: PlayContext,
        remove_from_playlist: Option<String>,
    ) -> Stateful<Div> {
        let colors = self.colors();
        let is_current = self
            .snapshot
            .current
            .as_ref()
            .is_some_and(|c| c.id == track.id);
        let is_fav = self.favorites.contains(&track.id);
        let exporting = self.exporting_id.as_deref() == Some(track.id.as_str());
        let track_id = track.id.clone();
        let track_id_fav = track.id.clone();
        let track_id_add = track.id.clone();
        let track_title_add = track.title.clone();
        let track_id_export = track.id.clone();
        let track_id_next = track.id.clone();
        let track_id_edit = track.id.clone();
        let context_play = context.clone();
        let artist = if track.artist.is_empty() {
            "未知歌手".to_string()
        } else {
            track.artist.clone()
        };
        let album = if track.album.is_empty() {
            "未知专辑".to_string()
        } else {
            track.album.clone()
        };

        let title_block = div()
            .id(format!("row-play-{}-{}", index, track.id))
            .flex()
            .items_center()
            .gap(px(10.))
            .flex_1()
            .min_w(px(0.))
            .cursor_pointer()
            .child(self.track_cover(track, 40.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .truncate()
                            .text_size(px(13.5))
                            .text_color(if is_current { colors.accent } else { colors.text })
                            .child(track.title.clone()),
                    )
                    .when(track.encrypted, |s| {
                        s.child(
                            div()
                                .flex_none()
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(colors.accent_soft)
                                .text_size(px(10.))
                                .text_color(colors.accent)
                                .child("加密"),
                        )
                    }),
            )
            .on_click(cx.listener(move |this, _, _window, cx| {
                this.play_from_context(context_play.clone(), &track_id, cx)
            }));

        let mut row = div()
            .id(format!("track-row-{}-{}", index, track.id))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(58.))
            .px(px(10.))
            .rounded(px(8.))
            .hover(move |s| s.bg(colors.hover))
            .child(
                div()
                    .w(px(28.))
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(if is_current { colors.accent } else { colors.muted })
                    .child(if is_current {
                        "▶".to_string()
                    } else {
                        format!("{}", index + 1)
                    }),
            )
            .child(title_block)
            .child(
                div()
                    .w(px(130.))
                    .flex_none()
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(colors.muted)
                    .child(artist),
            )
            .child(
                div()
                    .w(px(150.))
                    .flex_none()
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(colors.muted)
                    .child(album),
            )
            .child(
                div()
                    .w(px(52.))
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child(format_ms(track.duration_ms)),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(2.))
                    .child(
                        icon_button(
                            format!("row-next-{}-{}", index, track.id),
                            "play-next",
                            16.,
                            colors.muted,
                            colors.hover,
                            5.,
                        )
                        .on_click(cx.listener(move |this, _, _window, cx| {
                            this.play_next_track(&track_id_next, cx)
                        })),
                    )
                    .child(
                        icon_button(
                            format!("row-fav-{}-{}", index, track.id),
                            if is_fav { "heart-filled" } else { "heart" },
                            16.,
                            if is_fav { colors.accent } else { colors.muted },
                            colors.hover,
                            5.,
                        )
                        .on_click(cx.listener(move |this, _, _window, cx| {
                            this.toggle_favorite(&track_id_fav, cx)
                        })),
                    )
                    .child(
                        icon_button(
                            format!("row-add-{}-{}", index, track.id),
                            "playlist",
                            16.,
                            colors.muted,
                            colors.hover,
                            5.,
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_add_to_playlist(
                                track_id_add.clone(),
                                track_title_add.clone(),
                                window,
                                cx,
                            )
                        })),
                    )
                    .child(
                        icon_button(
                            format!("row-edit-{}-{}", index, track.id),
                            "edit",
                            16.,
                            colors.muted,
                            colors.hover,
                            5.,
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_edit_tags_modal(&track_id_edit, window, cx)
                        })),
                    )
                    .when(track.encrypted, |s| {
                        s.child(
                            icon_button(
                                format!("row-export-{}-{}", index, track.id),
                                if exporting { "refresh" } else { "download" },
                                16.,
                                if exporting { colors.accent } else { colors.muted },
                                colors.hover,
                                5.,
                            )
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.export_track(&track_id_export, cx)
                            })),
                        )
                    })
                    .when_some(remove_from_playlist, |s, playlist_id| {
                        let playlist_id = playlist_id.clone();
                        let track_id = track.id.clone();
                        s.child(
                            icon_button(
                                format!("row-remove-{}-{}", index, track.id),
                                "trash",
                                16.,
                                colors.muted,
                                colors.hover,
                                5.,
                            )
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.remove_from_playlist(&playlist_id, &track_id, cx)
                            })),
                        )
                    }),
            );

        if is_current {
            row = row.bg(colors.accent_soft);
        }
        row
    }

    fn table_header(&self, colors: &ThemeColors) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .px(px(10.))
            .pb(px(4.))
            .text_size(px(12.))
            .text_color(colors.muted)
            .border_b_1()
            .border_color(colors.border)
            .child(div().w(px(28.)).child("#"))
            .child(div().flex_1().min_w(px(0.)).child("标题"))
            .child(div().w(px(130.)).child("歌手"))
            .child(div().w(px(150.)).child("专辑"))
            .child(div().w(px(52.)).child("时长"))
            .child(div().w(px(160.)).child("操作"))
    }

    fn track_list(
        &self,
        cx: &mut Context<Self>,
        tracks: &[Track],
        context: PlayContext,
        remove_playlist: Option<String>,
    ) -> Div {
        let mut list = div().flex().flex_col().gap(px(2.));
        for (index, track) in tracks.iter().enumerate() {
            list = list.child(self.track_row(
                cx,
                index,
                track,
                context.clone(),
                remove_playlist.clone(),
            ));
        }
        list
    }

    // ------------------------------------------------------------------ main dispatcher

    pub fn render_main(&self, cx: &mut Context<Self>) -> Div {
        let colors = self.colors();
        let page: AnyElement = match self.view.clone() {
            View::Home => self.page_home(cx),
            View::Library => self.page_library(cx),
            View::Recent => {
                let tracks = self.tracks_for_context(&PlayContext::Recent);
                self.page_collection(
                    "最近播放",
                    "最近播放过的歌曲，最新在前",
                    "clock",
                    "还没有播放记录",
                    "播放任意歌曲后这里会出现记录",
                    PlayContext::Recent,
                    tracks,
                    cx,
                )
            }
            View::Favorites => {
                let tracks = self.tracks_for_context(&PlayContext::Favorites);
                self.page_collection(
                    "我喜欢",
                    "收藏的歌曲都在这里",
                    "heart",
                    "还没有收藏歌曲",
                    "点击歌曲旁的 ♥ 即可收藏",
                    PlayContext::Favorites,
                    tracks,
                    cx,
                )
            }
            View::Search => self.page_search(cx),
            View::Playlist(id) => self.page_playlist(&id, cx),
            View::Album(name) => {
                let tracks = self.tracks_for_context(&PlayContext::Album(name.clone()));
                self.page_collection(
                    &format!("专辑 · {name}"),
                    "该专辑下的全部歌曲",
                    "disc",
                    "没有可显示的歌曲",
                    "请刷新曲库",
                    PlayContext::Album(name),
                    tracks,
                    cx,
                )
            }
            View::Artist(name) => {
                let tracks = self.tracks_for_context(&PlayContext::Artist(name.clone()));
                self.page_collection(
                    &format!("歌手 · {name}"),
                    "该歌手名下的全部歌曲",
                    "music",
                    "没有可显示的歌曲",
                    "请刷新曲库",
                    PlayContext::Artist(name),
                    tracks,
                    cx,
                )
            }
            View::Sources => self.page_sources(cx),
            View::OnlineSearch => self.page_online_search(cx),
            View::Equalizer => self.page_equalizer(cx),
            View::Settings => self.page_settings(cx),
        };
        let mut main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .bg(colors.bg);
        if let Some(status) = self.render_status_bar(cx) {
            main = main.child(status);
        }
        main.child(page)
    }

    // ------------------------------------------------------------------ home

    fn page_home(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let favorite_count = self
            .favorites
            .iter()
            .filter(|id| self.library.tracks.iter().any(|t| &t.id == *id))
            .count();

        let hero = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .p(px(24.))
            .rounded(px(16.))
            .border_1()
            .border_color(colors.border)
            .bg(linear_gradient(
                120.,
                linear_color_stop(colors.accent_soft, 0.),
                linear_color_stop(colors.elevated, 1.),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(26.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(colors.text)
                            .child("发现音乐"),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(colors.muted)
                            .child("你的本地音乐库，随时随地自由播放"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .pt(px(4.))
                            .child(
                                self.button("home-add-folder", "添加音乐文件夹", true, &colors)
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.start_scan_folder_pick(cx)
                                    })),
                            )
                            .child(
                                self.button("home-play-all", "播放全部", false, &colors)
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.play_context_start(PlayContext::Library, cx)
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(92.))
                    .rounded(px(46.))
                    .bg(colors.accent_soft)
                    .child(icon("music", 42., colors.accent)),
            );

        let stat_card = |label: &str, value: usize, colors: &ThemeColors| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .flex_1()
                .p(px(16.))
                .rounded(px(12.))
                .bg(colors.surface)
                .border_1()
                .border_color(colors.border)
                .child(small_label(label.to_string(), colors.muted))
                .child(
                    div()
                        .text_size(px(22.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(colors.text)
                        .child(value.to_string()),
                )
        };
        let stats = div()
            .flex()
            .flex_none()
            .gap(px(14.))
            .child(stat_card("曲库歌曲", self.library.tracks.len(), &colors))
            .child(stat_card("我的歌单", self.playlists.len(), &colors))
            .child(stat_card("我喜欢", favorite_count, &colors));

        let section_header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child("最近添加"),
            )
            .child(
                self.button("home-view-all", "查看全部", false, &colors)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.on_nav(View::Library, window, cx)
                    })),
            );

        let mut recent_section = div().flex().flex_col().gap(px(12.)).flex_none();
        if self.library.tracks.is_empty() {
            recent_section = recent_section.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(220.))
                    .rounded(px(12.))
                    .bg(colors.surface)
                    .border_1()
                    .border_color(colors.border)
                    .child(empty_state(
                        "music",
                        "本地曲库为空",
                        "点击「添加音乐文件夹」开始整理你的音乐",
                        &colors,
                    )),
            );
        } else {
            let mut tracks = self.library.tracks.clone();
            tracks.sort_by(|a, b| b.added_at_ms.cmp(&a.added_at_ms));
            let mut grid = div().flex().flex_row().flex_wrap().gap(px(16.));
            for track in tracks.into_iter().take(8) {
                let track_id = track.id.clone();
                let artist = if track.artist.is_empty() {
                    "未知歌手".to_string()
                } else {
                    track.artist.clone()
                };
                let is_current = self
                    .snapshot
                    .current
                    .as_ref()
                    .is_some_and(|c| c.id == track.id);
                let mut card = div()
                    .id(format!("home-card-{}", track.id))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .w(px(146.))
                    .cursor_pointer()
                    .child(self.track_cover(&track, 146.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .text_color(if is_current { colors.accent } else { colors.text })
                            .child(track.title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(colors.muted)
                            .child(artist),
                    );
                card = card.on_click(cx.listener(move |this, _, _window, cx| {
                    this.play_from_context(PlayContext::Library, &track_id, cx)
                }));
                grid = grid.child(card);
            }
            recent_section = recent_section.child(grid);
        }

        self.page("page-home", &colors)
            .child(hero)
            .child(stats)
            .child(section_header)
            .child(recent_section)
            .into_any_element()
    }

    // ------------------------------------------------------------------ library

    fn page_library(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let header = div()
            .flex()
            .flex_none()
            .items_end()
            .justify_between()
            .child(self.page_header(
                "本地音乐",
                &format!("共 {} 首歌曲 · 支持 MP3/FLAC/WAV/OGG/M4A 及多种加密音乐", self.library.tracks.len()),
                &colors,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        self.button(
                            "library-refresh",
                            if self.scanning { "正在扫描…" } else { "刷新曲库" },
                            false,
                            &colors,
                        )
                        .on_click(cx.listener(|this, _, _window, cx| this.rescan_library(cx))),
                    )
                    .child(
                        self.button("library-add", "添加文件夹", false, &colors)
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.start_scan_folder_pick(cx)
                            })),
                    )
                    .child(
                        self.button("library-play-all", "播放全部", true, &colors)
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.play_context_start(PlayContext::Library, cx)
                            })),
                    ),
            );

        let mut tabs = div().flex().flex_none().items_center().gap(px(6.));
        for (tab, label) in [
            (LibraryTab::Songs, "歌曲"),
            (LibraryTab::Albums, "专辑"),
            (LibraryTab::Artists, "歌手"),
        ] {
            let active = self.library_tab == tab;
            tabs = tabs.child(
                div()
                    .id(format!("library-tab-{label}"))
                    .px(px(14.))
                    .py(px(7.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .text_color(if active { colors.accent } else { colors.muted })
                    .bg(if active { colors.accent_soft } else { colors.elevated })
                    .hover(move |s| s.bg(colors.hover))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.library_tab = tab;
                        cx.notify();
                    })),
            );
        }

        let mut container = self.page("page-library", &colors).child(header).child(tabs);

        if self.library.tracks.is_empty() {
            return container.child(
                div()
                    .flex()
                    .flex_none()
                    .flex_col()
                    .h(px(320.))
                    .rounded(px(12.))
                    .bg(colors.surface)
                    .border_1()
                    .border_color(colors.border)
                    .child(empty_state(
                        "disc",
                        "本地曲库为空",
                        "添加音乐文件夹以扫描本地歌曲与加密音乐",
                        &colors,
                    )),
            )
            .into_any_element();
        }

        match self.library_tab {
            LibraryTab::Songs => {
                container = container
                    .child(self.table_header(&colors))
                    .child(self.track_list(cx, &self.library.tracks, PlayContext::Library, None));
            }
            LibraryTab::Albums => {
                let mut albums: BTreeMap<String, (String, Vec<Track>)> = BTreeMap::new();
                for track in &self.library.tracks {
                    if track.album.trim().is_empty() {
                        continue;
                    }
                    let entry = albums
                        .entry(track.album.clone())
                        .or_insert_with(|| (track.artist.clone(), Vec::new()));
                    entry.1.push(track.clone());
                }
                if albums.is_empty() {
                    container = container.child(empty_state(
                        "disc",
                        "还没有专辑信息",
                        "刷新曲库或补充音频标签后显示",
                        &colors,
                    ));
                } else {
                    let mut grid = div().flex().flex_row().flex_wrap().gap(px(16.)).flex_none();
                    for (name, (artist, tracks)) in albums {
                        let first = tracks.first().cloned();
                        let album_name = name.clone();
                        let count = tracks.len();
                        let mut card = div()
                            .id(format!("album-card-{name}"))
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .w(px(164.))
                            .cursor_pointer()
                            .child(match &first {
                                Some(t) => self.track_cover(t, 164.),
                                None => placeholder_cover(&name, 164., &colors),
                            })
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.5))
                                    .text_color(colors.text)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(colors.muted)
                                    .child(format!("{} · {count} 首", if artist.is_empty() { "未知歌手" } else { &artist })),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.on_nav(View::Album(album_name.clone()), window, cx)
                            }));
                        card = card.hover(move |s| s.bg(colors.hover));
                        grid = grid.child(card);
                    }
                    container = container.child(grid);
                }
            }
            LibraryTab::Artists => {
                let mut artists: BTreeMap<String, usize> = BTreeMap::new();
                for track in &self.library.tracks {
                    if track.artist.trim().is_empty() {
                        continue;
                    }
                    *artists.entry(track.artist.clone()).or_insert(0) += 1;
                }
                if artists.is_empty() {
                    container = container.child(empty_state(
                        "music",
                        "还没有歌手信息",
                        "刷新曲库或补充音频标签后显示",
                        &colors,
                    ));
                } else {
                    let mut list = div().flex().flex_col().gap(px(4.)).flex_none();
                    for (artist, count) in artists {
                        let initial = artist.chars().next().unwrap_or('?').to_string();
                        let artist_name = artist.clone();
                        list = list.child(
                            div()
                                .id(format!("artist-row-{artist}"))
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .h(px(54.))
                                .px(px(10.))
                                .rounded(px(8.))
                                .cursor_pointer()
                                .hover(move |s| s.bg(colors.hover))
                                .child(
                                    div()
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .justify_center()
                                        .size(px(38.))
                                        .rounded(px(19.))
                                        .bg(colors.accent_soft)
                                        .text_color(colors.accent)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(initial),
                                )
                                .child(
                                    div()
                                        .text_size(px(14.))
                                        .text_color(colors.text)
                                        .child(artist),
                                )
                                .child(div().flex_1())
                                .child(small_label(format!("{count} 首歌曲"), colors.muted))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.on_nav(View::Artist(artist_name.clone()), window, cx)
                                })),
                        );
                    }
                    container = container.child(list);
                }
            }
        }
        container.into_any_element()
    }

    // ------------------------------------------------------------------ collections

    #[allow(clippy::too_many_arguments)]
    fn page_collection(
        &self,
        title: &str,
        subtitle: &str,
        empty_icon: &str,
        empty_title: &str,
        empty_hint: &str,
        context: PlayContext,
        tracks: Vec<Track>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = self.colors();
        let mut container = self
            .page("page-collection", &colors)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_end()
                    .justify_between()
                    .child(self.page_header(
                        title,
                        &format!("{subtitle} · 共 {} 首", tracks.len()),
                        &colors,
                    ))
                    .child(
                        self.button("collection-play-all", "播放全部", true, &colors)
                            .on_click(cx.listener({
                                let context = context.clone();
                                move |this, _, _window, cx| {
                                    this.play_context_start(context.clone(), cx)
                                }
                            })),
                    ),
            );
        if tracks.is_empty() {
            container = container.child(empty_state(empty_icon, empty_title, empty_hint, &colors));
        } else {
            container = container
                .child(self.table_header(&colors))
                .child(self.track_list(cx, &tracks, context, None));
        }
        container.into_any_element()
    }

    // ------------------------------------------------------------------ search

    fn page_search(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let query = self.last_search_text.trim().to_string();
        if query.is_empty() {
            return self
                .page("page-search", &colors)
                .child(self.page_header("搜索", "在顶部搜索框输入歌曲、歌手或专辑名", &colors))
                .child(empty_state(
                    "search",
                    "输入关键词开始搜索",
                    "支持按标题、歌手、专辑大小写不敏感匹配",
                    &colors,
                ))
                .into_any_element();
        }
        let results = search_tracks(&self.library.tracks, &query);
        let mut container = self.page("page-search", &colors).child(
            div()
                .flex()
                .flex_none()
                .items_end()
                .justify_between()
                .child(self.page_header(
                    "搜索结果",
                    &format!("“{query}” · 共 {} 首", results.len()),
                    &colors,
                ))
                .child(
                    self.button("search-play-all", "播放全部", true, &colors)
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.play_context_start(PlayContext::Search, cx)
                        })),
                ),
        );
        if results.is_empty() {
            container = container.child(empty_state(
                "search",
                "没有找到歌曲",
                "换个关键词试试，或检查本地曲库是否包含相关歌曲",
                &colors,
            ));
        } else {
            container = container
                .child(self.table_header(&colors))
                .child(self.track_list(cx, &results, PlayContext::Search, None));
        }
        container.into_any_element()
    }

    // ------------------------------------------------------------------ playlist / album detail helpers

    fn page_playlist(&self, playlist_id: &str, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let Some(playlist) = self.playlists.iter().find(|p| p.id == playlist_id).cloned() else {
            return self
                .page("page-playlist", &colors)
                .child(self.page_header("歌单", "歌单不存在或已被删除", &colors))
                .child(empty_state(
                    "playlist",
                    "歌单不存在",
                    "它可能已被删除，请返回本地音乐",
                    &colors,
                ))
                .into_any_element();
        };
        let context = PlayContext::Playlist(playlist.id.clone());
        let tracks = self.tracks_for_context(&context);
        let mut container = self
            .page("page-playlist", &colors)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_end()
                    .justify_between()
                    .child(self.page_header(
                        &playlist.name,
                        &format!("歌单 · 共 {} 首歌曲", tracks.len()),
                        &colors,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                self.button("playlist-play-all", "播放全部", true, &colors)
                                    .on_click(cx.listener({
                                        let context = context.clone();
                                        move |this, _, _window, cx| {
                                            this.play_context_start(context.clone(), cx)
                                        }
                                    })),
                            )
                            .child(
                                self.button("playlist-rename", "重命名", false, &colors)
                                    .on_click(cx.listener({
                                        let playlist_id = playlist.id.clone();
                                        move |this, _, window, cx| {
                                            this.open_rename_playlist_modal(
                                                &playlist_id,
                                                window,
                                                cx,
                                            )
                                        }
                                    })),
                            )
                            .child(
                                self.button("playlist-export", "导出 M3U", false, &colors)
                                    .on_click(cx.listener({
                                        let playlist_id = playlist.id.clone();
                                        move |this, _, _window, cx| {
                                            this.export_playlist_m3u(&playlist_id, cx)
                                        }
                                    })),
                            )
                            .child(
                                self.button("playlist-delete", "删除歌单", false, &colors)
                                    .on_click(cx.listener({
                                        let playlist_id = playlist.id.clone();
                                        move |this, _, window, cx| {
                                            this.delete_playlist(&playlist_id, window, cx)
                                        }
                                    })),
                            ),
                    ),
            );
        if tracks.is_empty() {
            container = container.child(empty_state(
                "playlist",
                "歌单还是空的",
                "在歌曲列表中点击「添加到歌单」把喜欢的歌加进来",
                &colors,
            ));
        } else {
            container = container
                .child(self.table_header(&colors))
                .child(self.track_list(cx, &tracks, context, Some(playlist.id.clone())));
        }
        container.into_any_element()
    }

    // ------------------------------------------------------------------ custom sources

    fn page_sources(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let mut page = self
            .page("page-sources", &colors)
            .child(self.page_header(
                "自定义音源",
                "通过 JSON 清单（tuneunseal.source.v1）添加音源，在其内搜索并播放",
                &colors,
            ));

        let mut add_card = self.card(&colors).child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text)
                .child("添加音源地址"),
        );
        add_card = add_card.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(self.input_box(&colors, self.source_url_input.clone()))
                .child(
                    self.button(
                        "source-add",
                        if self.adding_source { "添加中…" } else { "添加" },
                        true,
                        &colors,
                    )
                    .on_click(cx.listener(|this, _, _window, cx| this.add_source(cx))),
                ),
        );
        add_card = add_card.child(div().text_size(px(12.)).text_color(colors.muted).child(
            "仅支持 http/https 地址；清单需包含 id、name、search.url（含 {query}）与 stream.url（含 {id}）等字段。",
        ));
        page = page.child(add_card);

        let mut saved = div().flex().flex_col().gap(px(8.)).flex_none();
        saved = saved.child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text)
                .child("已添加的音源"),
        );
        if self.sources.is_empty() {
            saved = saved.child(
                div()
                    .text_size(px(13.))
                    .text_color(colors.muted)
                    .child("还没有自定义音源，在上方输入音源清单地址添加。"),
            );
        } else {
            for source in &self.sources {
                let selected = self.selected_source_id.as_deref() == Some(source.manifest.id.as_str());
                let sid_select = source.manifest.id.clone();
                let sid_remove = source.manifest.id.clone();
                let card = div()
                    .id(format!("source-card-{}", source.manifest.id))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(14.))
                    .py(px(10.))
                    .rounded(px(10.))
                    .bg(colors.surface)
                    .border_1()
                    .border_color(if selected { colors.accent } else { colors.border })
                    .child(icon("cloud", 20., colors.accent))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .text_color(colors.text)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(source.manifest.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(colors.muted)
                                    .truncate()
                                    .child(format!("{} · {}", source.manifest.id, source.origin_url)),
                            ),
                    )
                    .child(
                        self.button("source-search-select", "搜索", false, &colors)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.select_source(&sid_select, window, cx)
                            })),
                    )
                    .child(
                        self.button("source-remove", "移除", false, &colors)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.remove_source(&sid_remove, window, cx)
                            })),
                    );
                saved = saved.child(card);
            }
        }
        page = page.child(saved);

        if let Some(source) = self
            .selected_source_id
            .as_ref()
            .and_then(|id| self.sources.iter().find(|s| &s.manifest.id == id))
        {
            let name = source.manifest.name.clone();
            let mut search_section = self.card(&colors).child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child(format!("在「{name}」中搜索")),
            );
            search_section = search_section.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(self.input_box(&colors, self.source_query_input.clone()))
                    .child(
                        self.button(
                            "source-search",
                            if self.source_searching { "搜索中…" } else { "搜索" },
                            true,
                            &colors,
                        )
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.search_selected_source(cx)
                        })),
                    ),
            );
            if self.source_searching {
                search_section = search_section.child(
                    div().text_size(px(12.5)).text_color(colors.accent).child("搜索中…"),
                );
            }
            if self.source_results.is_empty() {
                if !self.source_searching {
                    search_section = search_section.child(
                        div()
                            .text_size(px(12.5))
                            .text_color(colors.muted)
                            .child("输入关键词搜索，点击歌曲即可获取音频并播放。"),
                    );
                }
            } else {
                let mut list = div().flex().flex_col().gap(px(4.));
                for (index, track) in self.source_results.iter().enumerate() {
                    let track_for_play = track.clone();
                    let downloading = self
                        .source_downloading
                        .as_deref()
                        .is_some_and(|title| title == track.title);
                    let artist = if track.artist.is_empty() {
                        "未知歌手".to_string()
                    } else {
                        track.artist.clone()
                    };
                    list = list.child(
                        div()
                            .id(format!("source-track-{index}"))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .px(px(10.))
                            .py(px(8.))
                            .rounded(px(8.))
                            .bg(colors.elevated)
                            .child(
                                icon_button(
                                    format!("source-track-play-{index}"),
                                    "play",
                                    16.,
                                    colors.accent,
                                    colors.hover,
                                    6.,
                                )
                                .on_click(cx.listener(move |this, _, _window, cx| {
                                    this.play_source_track(track_for_play.clone(), cx)
                                })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(13.5))
                                            .text_color(colors.text)
                                            .child(track.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(12.))
                                            .text_color(colors.muted)
                                            .child(format!(
                                                "{} · {}",
                                                artist,
                                                format_ms(track.duration_ms)
                                            )),
                                    ),
                            )
                            .when(downloading, |s| {
                                s.child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(colors.accent)
                                        .child("获取音频中…"),
                                )
                            }),
                    );
                }
                search_section = search_section.child(list);
            }
            page = page.child(search_section);
        }
        page.into_any_element()
    }

    // ------------------------------------------------------------------ built-in online search

    fn page_online_search(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let selected_sources = self.settings.online_selected_sources();
        let searching = self.online_searching;
        let query_empty = self.online_search_query.trim().is_empty();
        let filter = self.online_filter_text.trim().to_string();

        // Precompute visible rows and status values.
        let display_rows: Vec<tuneunseal_core::online::OnlineTrack> = if searching {
            self.online_preview
                .iter()
                .filter(|track| {
                    (track.playable || self.online_show_hidden)
                        && online::online_filter_matches(track, &filter)
                })
                .cloned()
                .collect()
        } else {
            self.online_results
                .iter()
                .filter(|track| {
                    (track.playable || self.online_show_hidden)
                        && online::online_filter_matches(track, &filter)
                })
                .cloned()
                .collect()
        };
        let (hidden_no_link, hidden_trial) = online::online_hidden_counts(&self.online_results);
        let hidden_total = hidden_no_link + hidden_trial;
        let playable_total = self
            .online_results
            .iter()
            .filter(|track| track.playable)
            .count();
        let selected_total = self.online_search_sources.len().max(1);
        let visible_playable = self
            .online_results
            .iter()
            .filter(|track| {
                track.playable && online::online_filter_matches(track, &filter)
            })
            .count();
        let current_playable_keys: Vec<String> = if searching {
            self.online_preview
                .iter()
                .filter(|track| track.playable)
                .map(OnlineTrack::key)
                .collect()
        } else {
            self.online_results
                .iter()
                .filter(|track| track.playable)
                .map(OnlineTrack::key)
                .collect()
        };
        let visible_playable_keys: Vec<String> = display_rows
            .iter()
            .filter(|track| track.playable)
            .map(OnlineTrack::key)
            .collect();
        let selected_count =
            online_selected_count(&self.online_selected_tracks, &current_playable_keys);

        let mut page = self.page("page-online-search", &colors).child(self.page_header(
            "在线搜索",
            "聚合 5 个内置音源搜索歌曲，可在线播放或下载到设置的下载目录（不提供下载管理、下载历史、歌词与账号同步）",
            &colors,
        ));

        // ---- search card: keyword + sources + limit ----
        let search_label = if searching { "搜索中…" } else { "搜索" };
        let mut search_card = self
            .card(&colors)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(self.input_box(&colors, self.online_query_input.clone()))
                    .child(
                        self.button("online-search-btn", search_label, true, &colors)
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.start_online_search(cx)
                            })),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(colors.muted)
                    .child("按回车或点击「搜索」；空关键词与未勾选任何音源不会发起请求。搜索进行中会忽略重复点击。"),
            );

        let mut source_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(colors.muted)
                    .child("音源"),
            );
        for source in ONLINE_SOURCES {
            let checked = selected_sources.iter().any(|id| id == source.id);
            let sid = source.id.to_string();
            let chip = div()
                .id(format!("online-source-{}", source.id))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .px(px(9.))
                .py(px(5.))
                .rounded(px(8.))
                .cursor_pointer()
                .bg(if checked { colors.accent_soft } else { colors.elevated })
                .border_1()
                .border_color(if checked { colors.accent_border } else { colors.border })
                .hover(move |style| style.bg(colors.hover))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(16.))
                        .rounded(px(4.))
                        .bg(if checked { colors.accent } else { colors.surface })
                        .border_1()
                        .border_color(if checked { colors.accent } else { colors.border })
                        .when(checked, |el| el.child(icon("check", 11., colors.on_accent))),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(if checked { colors.accent } else { colors.text })
                        .child(source.name),
                )
                .on_click(cx.listener(move |this, _, _window, cx| {
                    let next = !this.settings.online_source_selected(&sid);
                    this.toggle_online_source(&sid, next, cx);
                }));
            source_row = source_row.child(chip);
        }
        search_card = search_card.child(source_row);

        let limit = self.settings.online_limit;
        search_card = search_card.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(colors.muted)
                        .child("每源条数"),
                )
                .child(
                    self.button("online-limit-dec", "−", false, &colors)
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.adjust_online_limit(-5, cx)
                        })),
                )
                .child(
                    div()
                        .w(px(36.))
                        .flex()
                        .justify_center()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child(format!("{limit}")),
                )
                .child(
                    self.button("online-limit-inc", "+", false, &colors)
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.adjust_online_limit(5, cx)
                        })),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(colors.muted)
                        .child("范围 5–50，默认 20；勾选与条数修改后自动保存到设置"),
                ),
        );
        page = page.child(search_card);

        // ---- filter row (shown once a search has been launched) ----
        if !query_empty || searching {
            let mut filter_row = div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(self.input_box(&colors, self.online_filter_input.clone()))
                .child(
                    self.button("online-filter-clear", "清除筛选", false, &colors)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.clear_online_filter(window, cx)
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(colors.muted)
                                .child("显示不可播放"),
                        )
                        .child(
                            self.switch("online-show-hidden", self.online_show_hidden, &colors)
                                .on_click(cx.listener(|this, _, _window, cx| {
                                    this.toggle_online_show_hidden(cx)
                                })),
                        ),
                );
            if !searching && hidden_total > 0 {
                filter_row = filter_row.child(
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(colors.muted)
                        .child(format!(
                            "已隐藏 {hidden_total} 首（未找到直链 {hidden_no_link} / 仅试听 {hidden_trial}）"
                        )),
                );
            }
            page = page.child(self.card(&colors).child(filter_row));
        }

        // ---- inline status text ----
        let (status_text, status_error): (Option<String>, bool) = if searching {
            let done = self.online_done_sources.len();
            if done < selected_total {
                (
                    Some(format!(
                        "正在搜索「{}」… 已完成 {done} / {selected_total} 个音源",
                        self.online_search_query
                    )),
                    false,
                )
            } else {
                (
                    Some(format!(
                        "已收到 {} 条结果（{selected_total} 个音源已完成），正在逐首获取可用音频直链…",
                        self.online_preview.len()
                    )),
                    false,
                )
            }
        } else if query_empty {
            (None, false)
        } else if playable_total == 0 && self.online_errors.len() >= selected_total {
            (Some("全部音源搜索失败".to_string()), true)
        } else if playable_total == 0 && hidden_total > 0 {
            (
                Some(format!(
                    "搜到 {hidden_total} 首，但均未找到完整直链（已隐藏）"
                )),
                false,
            )
        } else if playable_total == 0 && self.online_errors.is_empty() {
            (
                Some("没有找到相关歌曲，请尝试其他关键词".to_string()),
                false,
            )
        } else {
            let mut text = format!("搜索完成：共 {playable_total} 首可播放");
            if hidden_total > 0 {
                text.push_str(&format!(
                    " · 已隐藏 {hidden_total} 首（未找到直链 {hidden_no_link} / 仅试听 {hidden_trial}）"
                ));
            }
            if !self.online_errors.is_empty() {
                text.push_str(&format!(" · {} 个音源失败", self.online_errors.len()));
            }
            if !filter.is_empty() {
                text.push_str(&format!(
                    " · 筛选后显示 {visible_playable} / {playable_total} 首"
                ));
            }
            (Some(text), false)
        };

        if !self.online_errors.is_empty() {
            let mut error_block = div().flex().flex_col().gap(px(4.)).flex_none();
            for error in &self.online_errors {
                error_block = error_block.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(icon("shield", 12., colors.error))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(colors.error)
                                .child(format!(
                                    "{}：{}",
                                    online::online_source_name(&error.source_id),
                                    error.message
                                )),
                        ),
                );
            }
            page = page.child(error_block);
        }
        if let Some(text) = status_text {
            page = page.child(
                div()
                    .text_size(px(12.5))
                    .text_color(if status_error { colors.error } else { colors.muted })
                    .child(text),
            );
        }

        // ---- selection toolbar (available while previewing or after search) ----
        if (!query_empty && !current_playable_keys.is_empty()) || selected_count > 0 {
            let download_dir =
                tuneunseal_core::download::effective_download_dir(&self.settings, self.store.data_dir());
            let download_selected = self.button_with_enabled(
                "online-download-selected",
                "下载勾选",
                false,
                selected_count > 0,
                &colors,
            );
            let download_selected = if selected_count > 0 {
                download_selected.on_click(cx.listener(|this, _, _window, cx| {
                    this.download_selected_online_tracks(cx)
                }))
            } else {
                download_selected
            };
            let toolbar = div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(12.5))
                        .text_color(if selected_count > 0 {
                            colors.accent
                        } else {
                            colors.muted
                        })
                        .child(format!("已选 {selected_count} 首")),
                )
                .child(download_selected)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(11.5))
                        .text_color(colors.muted)
                        .child(format!("下载目录：{}", download_dir.display())),
                );
            page = page.child(self.card(&colors).child(toolbar));
        }

        // ---- results table / empty states ----
        if display_rows.is_empty() {
            let empty = if searching {
                let hidden_preview = self
                    .online_preview
                    .iter()
                    .filter(|track| !track.playable)
                    .count();
                if !self.online_preview.is_empty() && hidden_preview > 0 && !self.online_show_hidden {
                    empty_state(
                        "online-search",
                        "正在搜索…",
                        &format!(
                            "已收到 {} 条结果，其中 {} 条暂不可播放已默认隐藏；打开「显示不可播放」可查看",
                            self.online_preview.len(),
                            hidden_preview
                        ),
                        &colors,
                    )
                } else {
                    empty_state(
                        "online-search",
                        "正在搜索…",
                        "各音源返回后结果会逐步显示在这里",
                        &colors,
                    )
                }
            } else if query_empty {
                empty_state(
                    "online-search",
                    "输入关键词开始在线搜索",
                    "聚合酷我 / 网易云 / 酷狗 / QQ 音乐 / 音乐库；双击结果或点击播放按钮获取音频后播放",
                    &colors,
                )
            } else if !self.online_results.is_empty() && !filter.is_empty() {
                empty_state(
                    "search",
                    "没有符合筛选条件的歌曲",
                    "调整筛选关键词，或点击「清除筛选」恢复全部",
                    &colors,
                )
            } else if playable_total == 0 && hidden_total > 0 && !self.online_show_hidden {
                return page
                    .child(empty_state(
                        "music",
                        &format!("已隐藏 {hidden_total} 首不可播放曲目"),
                        "未找到完整直链或仅有试听片段；打开「显示不可播放」可查看条目与原因",
                        &colors,
                    ))
                    .into_any_element();
            } else if playable_total == 0 && self.online_errors.len() >= selected_total {
                empty_state(
                    "shield",
                    "全部音源搜索失败",
                    "请检查网络连接或稍后重试；各音源错误见上方列表",
                    &colors,
                )
            } else {
                empty_state(
                    "search",
                    "没有找到相关歌曲",
                    "换个关键词试试，或勾选更多音源",
                    &colors,
                )
            };
            return page.child(empty).into_any_element();
        }

        let all_visible_selected = !visible_playable_keys.is_empty()
            && visible_playable_keys
                .iter()
                .all(|key| self.online_selected_tracks.contains(key));
        let mut select_all_checkbox = self
            .checkbox(
                "online-select-all",
                all_visible_selected,
                !visible_playable_keys.is_empty(),
                &colors,
            )
            .aria_label(if all_visible_selected {
                "取消全选当前筛选后的可播放歌曲"
            } else {
                "全选当前筛选后的可播放歌曲"
            });
        if !visible_playable_keys.is_empty() {
            let keys_for_all = visible_playable_keys.clone();
            select_all_checkbox = select_all_checkbox.on_click(cx.listener(
                move |this, _, _window, cx| {
                    this.toggle_online_select_all(keys_for_all.clone(), cx)
                },
            ));
        }

        let table_header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .pb(px(4.))
            .text_size(px(12.))
            .text_color(colors.muted)
            .border_b_1()
            .border_color(colors.border)
            .child(
                div()
                    .w(px(24.))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .child(select_all_checkbox),
            )
            .child(div().w(px(28.)).flex_none().child(""))
            .child(div().flex_1().min_w(px(0.)).child("歌曲"))
            .child(div().w(px(100.)).flex_none().child("歌手"))
            .child(div().w(px(110.)).flex_none().child("专辑"))
            .child(div().w(px(48.)).flex_none().child("时长"))
            .child(div().w(px(42.)).flex_none().child("格式"))
            .child(div().w(px(68.)).flex_none().child("大小"))
            .child(div().w(px(60.)).flex_none().child("来源"))
            .child(
                div()
                    .w(px(34.))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .child("下载"),
            );

        let mut list = div().flex().flex_col().gap(px(2.)).flex_none();
        for (index, track) in display_rows.iter().enumerate() {
            let track_key = track.key();
            let downloading = self.online_audio_downloading.as_deref() == Some(track_key.as_str());
            let download_state = self.online_download_states.get(&track_key);
            let selected = self.online_selected_tracks.contains(&track_key);
            let playable = track.playable;
            let pending = searching && !playable;
            let reason = track.hidden_reason.map(|reason| reason.label()).unwrap_or("");

            let mut play_cell = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .w(px(28.))
                .h(px(28.));
            if playable && !downloading {
                let track_for_play = track.clone();
                play_cell = play_cell.child(
                    icon_button(
                        format!("online-play-{index}-{}", track.id),
                        "play",
                        16.,
                        colors.accent,
                        colors.hover,
                        6.,
                    )
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.play_online_track(track_for_play.clone(), cx)
                    })),
                );
            } else if playable && downloading {
                play_cell = play_cell.child(icon("refresh", 16., colors.accent));
            } else {
                play_cell = play_cell.child(icon("play", 16., colors.border));
            }

            let artist = if track.artist.trim().is_empty() {
                "未知歌手".to_string()
            } else {
                track.artist.clone()
            };
            let album = if track.album.trim().is_empty() {
                "未知专辑".to_string()
            } else {
                track.album.clone()
            };
            let duration = if track.duration_ms == 0 {
                "—".to_string()
            } else {
                format_ms(track.duration_ms)
            };
            let format_text = if track.format.trim().is_empty() {
                "—".to_string()
            } else {
                track.format.to_ascii_uppercase()
            };
            let size_text = {
                let text = online::format_size_text(track.size_bytes);
                if text.is_empty() {
                    "—".to_string()
                } else {
                    text
                }
            };
            let source_name = online::online_source_name(&track.source_id);

            let title_line = div()
                .flex()
                .items_center()
                .gap(px(6.))
                .min_w(px(0.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(13.5))
                        .text_color(if downloading {
                            colors.accent
                        } else if playable || pending {
                            colors.text
                        } else {
                            colors.muted
                        })
                        .child(track.title.clone()),
                )
                .when(downloading, |el| {
                    el.child(
                        div()
                            .flex_none()
                            .px(px(5.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(colors.accent_soft)
                            .text_size(px(10.5))
                            .text_color(colors.accent)
                            .child("获取音频中…"),
                    )
                })
                .when(!downloading && pending, |el| {
                    el.child(
                        div()
                            .flex_none()
                            .px(px(5.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(colors.elevated)
                            .text_size(px(10.5))
                            .text_color(colors.muted)
                            .child("获取直链中…"),
                    )
                })
                .when(!downloading && !searching && !playable, |el| {
                    el.child(
                        div()
                            .flex_none()
                            .px(px(5.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(colors.elevated)
                            .text_size(px(10.5))
                            .text_color(colors.muted)
                            .child(reason),
                    )
                })
                .when(
                    matches!(download_state, Some(OnlineDownloadState::Downloading)),
                    |el| {
                        el.child(
                            div()
                                .flex_none()
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(colors.accent_soft)
                                .text_size(px(10.5))
                                .text_color(colors.accent)
                                .child("下载中…"),
                        )
                    },
                )
                .when(
                    matches!(download_state, Some(OnlineDownloadState::Downloaded(_))),
                    |el| {
                        el.child(
                            div()
                                .flex_none()
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(colors.elevated)
                                .text_size(px(10.5))
                                .text_color(colors.success)
                                .child("已下载"),
                        )
                    },
                )
                .when(
                    matches!(download_state, Some(OnlineDownloadState::Failed(_))),
                    |el| {
                        el.child(
                            div()
                                .flex_none()
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(4.))
                                .bg(colors.elevated)
                                .text_size(px(10.5))
                                .text_color(colors.error)
                                .child("下载失败"),
                        )
                    },
                );
            let mut title_cell = div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .flex_1()
                .min_w(px(0.))
                .child(title_line);
            if let Some(OnlineDownloadState::Failed(message)) = download_state {
                title_cell = title_cell.child(
                    div()
                        .w_full()
                        .min_w(px(0.))
                        .truncate()
                        .text_size(px(11.))
                        .text_color(colors.error)
                        .child(message.clone()),
                );
            }

            let mut check_cell = div().w(px(24.)).flex_none().flex().justify_center();
            if playable {
                let key_for_toggle = track_key.clone();
                let checkbox = self
                    .checkbox(
                        format!("online-select-{index}-{}", track.id),
                        selected,
                        true,
                        &colors,
                    )
                    .aria_label(format!("选择歌曲：{}", track.title))
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.toggle_online_track_selected(key_for_toggle.clone(), cx);
                    }));
                check_cell = check_cell.child(checkbox);
            } else {
                check_cell = check_cell.child(
                    self.checkbox(
                        format!("online-select-{index}-{}", track.id),
                        false,
                        false,
                        &colors,
                    )
                    .aria_label("不可播放歌曲无法下载"),
                );
            }

            let mut download_cell = div()
                .w(px(34.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center();
            if playable {
                match download_state {
                    Some(OnlineDownloadState::Downloading) => {
                        download_cell = download_cell.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(28.))
                                .rounded(px(8.))
                                .child(icon("refresh", 16., colors.muted)),
                        );
                    }
                    _ => {
                        let downloaded =
                            matches!(download_state, Some(OnlineDownloadState::Downloaded(_)));
                        let track_for_download = track.clone();
                        download_cell = download_cell.child(
                            icon_button(
                                format!("online-download-{index}-{}", track.id),
                                "download",
                                16.,
                                if downloaded {
                                    colors.success
                                } else {
                                    colors.accent
                                },
                                colors.hover,
                                6.,
                            )
                            .aria_label("下载")
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.download_online_track(track_for_download.clone(), cx);
                            })),
                        );
                    }
                }
            }

            let mut row = div()
                .id(format!("online-row-{index}-{}", track.id))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .h(px(52.))
                .px(px(10.))
                .rounded(px(8.))
                .hover(move |style| style.bg(colors.hover))
                .child(check_cell)
                .child(div().w(px(28.)).flex_none().flex().justify_center().child(play_cell))
                .child(title_cell)
                .child(
                    div()
                        .w(px(100.))
                        .flex_none()
                        .truncate()
                        .text_size(px(12.5))
                        .text_color(colors.muted)
                        .child(artist),
                )
                .child(
                    div()
                        .w(px(110.))
                        .flex_none()
                        .truncate()
                        .text_size(px(12.5))
                        .text_color(colors.muted)
                        .child(album),
                )
                .child(
                    div()
                        .w(px(48.))
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(colors.muted)
                        .child(duration),
                )
                .child(
                    div()
                        .w(px(42.))
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(colors.muted)
                        .child(format_text),
                )
                .child(
                    div()
                        .w(px(68.))
                        .flex_none()
                        .text_size(px(12.))
                        .text_color(colors.muted)
                        .child(size_text),
                )
                .child(
                    div()
                        .w(px(60.))
                        .flex_none()
                        .child(
                            div()
                                .flex()
                                .px(px(6.))
                                .py(px(2.))
                                .rounded(px(4.))
                                .bg(colors.elevated)
                                .text_size(px(11.5))
                                .text_color(colors.muted)
                                .child(source_name),
                        ),
                )
                .child(download_cell);
            if playable {
                let track_for_dbl = track.clone();
                row = row.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                        if event.click_count >= 2 {
                            this.play_online_track(track_for_dbl.clone(), cx);
                        }
                    }),
                );
            }
            list = list.child(row);
        }
        page.child(table_header).child(list).into_any_element()
    }

    // ------------------------------------------------------------------ equalizer & DSP

    fn page_equalizer(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let settings = &self.settings;
        let eq_enabled = settings.eq_enabled;
        let loudness = settings.loudness_enabled;

        let eq_header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text)
                            .child("10 段均衡器"),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(colors.muted)
                            .child("拖动滑块调整各频段（0.5 dB 步进），参数实时生效并自动保存"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(small_label(if eq_enabled { "已开启" } else { "已关闭" }, colors.muted))
                    .child(
                        self.switch("eq-switch", eq_enabled, &colors)
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.set_eq_enabled(!this.settings.eq_enabled, cx)
                            })),
                    ),
            );

        let mut presets = div().flex().flex_wrap().items_center().gap(px(8.));
        for preset in EQ_PRESETS {
            let active = settings.eq_preset == preset.id;
            presets = presets.child(
                div()
                    .id(format!("eq-preset-{}", preset.id))
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .text_color(if active { colors.on_accent } else { colors.text })
                    .bg(if active { colors.accent } else { colors.elevated })
                    .hover(move |s| s.bg(if active { colors.accent_hover } else { colors.hover }))
                    .child(preset.label)
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.select_eq_preset(preset.id, cx)
                    })),
            );
        }
        if settings.eq_preset == "custom" {
            presets = presets.child(
                div()
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .bg(colors.accent)
                    .text_size(px(12.5))
                    .text_color(colors.on_accent)
                    .child("自定义"),
            );
        }

        let mut bands = div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(4.))
            .pt(px(6.));
        for band in 0..EQ_FREQUENCIES_HZ.len() {
            let gain = settings.eq_gains_db[band];
            let freq = EQ_FREQUENCIES_HZ[band];
            let bounds_cell: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::new(Cell::new(None));
            let cell_canvas = bounds_cell.clone();
            let cell_down = bounds_cell.clone();
            let cell_move = bounds_cell.clone();
            let ratio = ((gain + 12.0) / 24.0).clamp(0.0, 1.0);
            let accent = colors.accent;
            let border = colors.border;
            let slider = div()
                .size_full()
                .cursor_pointer()
                .child(
                    canvas(
                        move |bounds, _, _| {
                            cell_canvas.set(Some(bounds));
                        },
                move |bounds, _, window, _| {
                    let left = f32::from(bounds.left());
                    let top = f32::from(bounds.top());
                    let width = f32::from(bounds.size.width);
                    let height = f32::from(bounds.size.height);
                    let center_x = left + width / 2.0;
                    let rail = Bounds::new(
                        point(px(center_x - 2.0), px(top)),
                        size(px(4.), px(height)),
                    );
                    window.paint_quad(quad(rail, px(2.), border, px(0.), transparent_black(), Default::default()));
                    let fill_height = height * ratio;
                    if fill_height > 0.0 {
                        let fill = Bounds::new(
                            point(px(center_x - 2.0), px(top + height - fill_height)),
                            size(px(4.), px(fill_height)),
                        );
                        window.paint_quad(quad(fill, px(2.), accent, px(0.), transparent_black(), Default::default()));
                    }
                    let knob_y = top + height - fill_height;
                    let knob = Bounds::new(
                        point(px(center_x - 7.0), px(knob_y - 7.0)),
                        size(px(14.), px(14.)),
                    );
                    window.paint_quad(quad(knob, px(7.), accent, px(0.), transparent_black(), Default::default()));
                },
            )
                    .size_full(),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                        if let Some(b) = cell_down.get() {
                            this.set_eq_gain(band, eq_gain_from_y(event.position.y, b), cx);
                        }
                    }),
                )
                .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _window, cx| {
                    if event.dragging() {
                        if let Some(b) = cell_move.get() {
                            this.set_eq_gain(band, eq_gain_from_y(event.position.y, b), cx);
                        }
                    }
                }));

            let freq_label = if freq >= 1000.0 {
                format!("{}k", (freq / 1000.0).round() as i32)
            } else {
                format!("{}", freq as i32)
            };
            bands = bands.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.))
                    .w(px(48.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(colors.muted)
                            .child(format!("{gain:+.1}")),
                    )
                    .child(
                        div()
                            .w(px(30.))
                            .h(px(170.))
                            .cursor_pointer()
                            .child(slider),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(colors.muted)
                            .child(freq_label),
                    ),
            );
        }

        let eq_footer = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child("关闭均衡器或全部增益为 0 时音频直通"),
            )
            .child(
                self.button("eq-reset", "重置为默认", false, &colors)
                    .on_click(cx.listener(|this, _, _window, cx| this.reset_eq(cx))),
            );
        let eq_card = self
            .card(&colors)
            .child(eq_header)
            .child(presets)
            .child(bands)
            .child(eq_footer);

        let dsp_card = self
            .card(&colors)
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child("DSP 音效"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(16.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .text_color(colors.text)
                                    .child("响度均衡"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(colors.muted)
                                    .child("动态范围压缩（阈值 -12 dBFS，4:1）并限幅至 -1 dBFS"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(small_label(if loudness { "已开启" } else { "已关闭" }, colors.muted))
                            .child(
                                self.switch("loudness-switch", loudness, &colors)
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.set_loudness_enabled(!this.settings.loudness_enabled, cx)
                                    })),
                            ),
                    ),
            );

        self.page("page-equalizer", &colors)
            .child(self.page_header(
                "均衡与音效",
                "10 段均衡器与 DSP 音效实时作用于播放管线，并随设置自动保存",
                &colors,
            ))
            .child(eq_card)
            .child(dsp_card)
            .into_any_element()
    }

    // ------------------------------------------------------------------ settings

    fn page_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let mut page = self
            .page("page-settings", &colors)
            .child(self.page_header("设置", "外观、系统集成、自动更新、下载与缓存管理", &colors));

        // Appearance
        let mut theme_row = div().flex().items_center().gap(px(10.));
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let active = self.settings.theme == mode;
            let label = match mode {
                ThemeMode::Dark => "深色主题",
                ThemeMode::Light => "浅色主题",
            };
            let hint = match mode {
                ThemeMode::Dark => "黑色背景 · 红色强调",
                ThemeMode::Light => "浅色背景 · 绿色强调",
            };
            theme_row = theme_row.child(
                div()
                    .id(format!("theme-{label}"))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .px(px(16.))
                    .py(px(10.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .bg(if active { colors.accent_soft } else { colors.elevated })
                    .border_1()
                    .border_color(if active { colors.accent } else { colors.border })
                    .child(
                        div()
                            .text_size(px(13.5))
                            .text_color(if active { colors.accent } else { colors.text })
                            .child(label),
                    )
                    .child(div().text_size(px(11.5)).text_color(colors.muted).child(hint))
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        if this.settings.theme != mode {
                            this.toggle_theme(cx);
                        }
                    })),
            );
        }
        page = page.child(
            self.card(&colors)
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child("外观"),
                )
                .child(theme_row),
        );

        // System integration
        let status = self
            .system
            .as_ref()
            .map(|s| s.status())
            .unwrap_or_default();
        let mut system_card = self
            .card(&colors)
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child("系统集成"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .text_color(colors.text)
                                    .child("关闭窗口时最小化到系统托盘"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(colors.muted)
                                    .child(if cfg!(windows) {
                                        "隐藏主窗口并继续播放；请从托盘菜单选择「退出」完全退出应用"
                                    } else {
                                        "仅在 Windows 上生效（当前平台未启用托盘）"
                                    }),
                            ),
                    )
                    .child(
                        self.switch("close-to-tray", self.settings.close_to_tray, &colors)
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.set_close_to_tray(!this.settings.close_to_tray, cx)
                            })),
                    ),
            );
        let system_status_text = if !status.supported {
            "托盘与媒体键：当前平台未启用（仅 Windows 支持）".to_string()
        } else {
            format!(
                "托盘：{} · 媒体键：{}/4 · 关闭到托盘：{}",
                if status.tray_ready { "已启用" } else { "不可用" },
                status.registered_hotkeys.len(),
                if self.settings.close_to_tray && cfg!(windows) {
                    "开启"
                } else {
                    "关闭"
                }
            )
        };
        system_card = system_card.child(
            div()
                .text_size(px(12.))
                .text_color(if status.supported && status.tray_ready {
                    colors.muted
                } else {
                    colors.error
                })
                .child(system_status_text),
        );
        if !status.errors.is_empty() {
            system_card = system_card.child(
                div()
                    .text_size(px(11.5))
                    .text_color(colors.error)
                    .child(status.errors.join("；")),
            );
        }
        page = page.child(system_card);

        // Update
        let mut update_card = self
            .card(&colors)
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child("自动更新"),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(colors.muted)
                    .child(format!("当前版本：v{APP_VERSION}")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(self.input_box(&colors, self.update_url_input.clone()))
                    .child(
                        self.button("settings-save-update-url", "保存地址", false, &colors)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save_update_url(window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(colors.muted)
                    .child("环境变量 TUNEUNSEAL_UPDATE_URL 优先于此处设置；留空使用默认地址。"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.5))
                            .text_color(colors.text)
                            .child("启动时自动检查更新"),
                    )
                    .child(
                        self.switch("auto-check-updates", self.settings.auto_check_updates, &colors)
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.settings.auto_check_updates = !this.settings.auto_check_updates;
                                let _ = this.store.save_settings(&this.settings);
                                cx.notify();
                            })),
                    ),
            );
        let mut update_actions = div().flex().items_center().gap(px(10.));
        update_actions = update_actions.child(
            self.button(
                "settings-check-update",
                if self.update_state == UpdateUiState::Checking {
                    "检查中…"
                } else {
                    "检查更新"
                },
                false,
                &colors,
            )
            .on_click(cx.listener(|this, _, _window, cx| this.start_update_check(cx))),
        );
        update_card = update_card.child(update_actions);
        update_card = match &self.update_state {
            UpdateUiState::Idle => update_card.child(
                div().text_size(px(12.5)).text_color(colors.muted).child("尚未检查更新"),
            ),
            UpdateUiState::Checking => update_card.child(
                div().text_size(px(12.5)).text_color(colors.accent).child("检查中…"),
            ),
            UpdateUiState::UpToDate(version) => update_card.child(
                div()
                    .text_size(px(12.5))
                    .text_color(colors.success)
                    .child(format!("已是最新版本（v{version}）")),
            ),
            UpdateUiState::Available { version, notes, .. } => {
                let mut block = div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .text_color(colors.accent)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("发现新版本 v{version}")),
                    );
                if !notes.trim().is_empty() {
                    block = block.child(
                        div().text_size(px(12.)).text_color(colors.muted).child(notes.clone()),
                    );
                }
                block = block.child(
                    self.button("settings-install-update", "下载并安装", true, &colors)
                        .on_click(cx.listener(|this, _, _window, cx| this.start_update_install(cx))),
                );
                update_card.child(block)
            }
            UpdateUiState::Downloading { version } => update_card.child(
                div()
                    .text_size(px(12.5))
                    .text_color(colors.accent)
                    .child(format!("正在下载更新包 v{version}…")),
            ),
            UpdateUiState::Installing { version, .. } => update_card.child(
                div()
                    .text_size(px(12.5))
                    .text_color(colors.accent)
                    .child(format!("已下载更新包，正在启动安装程序 v{version}…")),
            ),
            UpdateUiState::Failed(message) => update_card.child(
                div().text_size(px(12.5)).text_color(colors.error).child(message.clone()),
            ),
        };
        page = page.child(update_card);

        // Download directory
        let effective_download_dir =
            tuneunseal_core::download::effective_download_dir(&self.settings, self.store.data_dir());
        let download_dir_custom = !self.settings.download_dir.trim().is_empty();
        let pick_download_button = self.button_with_enabled(
            "settings-download-pick",
            if self.download_dir_picking {
                "选择中…"
            } else {
                "选择目录…"
            },
            false,
            !self.download_dir_picking,
            &colors,
        );
        let pick_download_button = if self.download_dir_picking {
            pick_download_button
        } else {
            pick_download_button
                .on_click(cx.listener(|this, _, _window, cx| this.pick_download_dir(cx)))
        };
        let reset_download_button = self.button_with_enabled(
            "settings-download-reset",
            "恢复默认",
            false,
            download_dir_custom,
            &colors,
        );
        let reset_download_button = if download_dir_custom {
            reset_download_button
                .on_click(cx.listener(|this, _, _window, cx| this.reset_download_dir(cx)))
        } else {
            reset_download_button
        };
        page = page.child(
            self.card(&colors)
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child("下载"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(16.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .flex_1()
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(13.5))
                                                .text_color(colors.text)
                                                .child("下载目录"),
                                        )
                                        .child(
                                            div()
                                                .px(px(6.))
                                                .py(px(2.))
                                                .rounded(px(4.))
                                                .bg(colors.elevated)
                                                .text_size(px(11.))
                                                .text_color(if download_dir_custom {
                                                    colors.accent
                                                } else {
                                                    colors.muted
                                                })
                                                .child(if download_dir_custom {
                                                    "自定义"
                                                } else {
                                                    "使用默认下载目录"
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(colors.muted)
                                        .child(effective_download_dir.display().to_string()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .gap(px(8.))
                                .child(pick_download_button)
                                .child(reset_download_button),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(colors.muted)
                        .child("在线搜索下载的歌曲会保存到此目录；清空缓存不会删除已下载的文件。"),
                ),
        );

        // Cache
        page = page.child(
            self.card(&colors)
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child("缓存"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(colors.muted)
                        .child(format!("缓存目录：{}", self.store.cache_dir().display())),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(colors.muted)
                        .child("清理解密音频、远程音频与更新包缓存，不影响曲库、歌单与设置。"),
                )
                .child(
                    self.button("settings-clear-cache", "清空缓存", false, &colors)
                        .on_click(cx.listener(|this, _, _window, cx| this.clear_cache(cx))),
                ),
        );

        // About
        let mut about = self.card(&colors).child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text)
                .child("关于 TuneUnseal"),
        );
        about = about.child(
            div()
                .text_size(px(12.5))
                .text_color(colors.muted)
                .child(format!("TuneUnseal v{APP_VERSION} · Rust + GPUI + Rodio")),
        );
        about = about.child(
            div()
                .text_size(px(11.5))
                .text_color(colors.muted)
                .child(format!("数据目录：{}", self.store.data_dir().display())),
        );
        about = about.child(
            div()
                .text_size(px(11.5))
                .text_color(colors.muted)
                .child("本地解密支持 NCM、QMC、KGM/KGMA/VPR、KWM、MG3D；音乐文件仅在本机处理。"),
        );
        page.child(about).into_any_element()
    }
}
