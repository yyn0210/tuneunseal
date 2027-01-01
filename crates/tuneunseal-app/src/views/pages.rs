//! Main content pages: home, library, collections, sources, equalizer and settings.

use crate::app::TuneUnsealApp;
use crate::legal::{self, LegalDoc};
use crate::state::*;
use crate::theme::*;
use crate::views::chrome::{empty_state, placeholder_cover, scroll_empty_state, small_label};
use crate::views::scroll::MainScrollBackend;
use crate::widgets::scrollbar::scroll_shadow_top;
use crate::widgets::{icon, icon_button};
use gpui::{
    canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px, quad, size,
    transparent_black, uniform_list, AnyElement, Bounds, Context, Div, FontWeight, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, ScrollEvent, Stateful, Window,
};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use tuneunseal_core::playlist::search_tracks;
use tuneunseal_core::plugins::{
    ConfigFieldKind, GrantMode, PathKind, PluginGrants, PluginManifest, UiPlacement,
    CAPABILITY_UI,
};
use tuneunseal_core::update;
use tuneunseal_core::{
    ThemeMode, Track, EQ_FREQUENCIES_HZ, EQ_PRESETS, APP_VERSION,
};
use serde_json::Value;

fn eq_gain_from_y(y: Pixels, bounds: Bounds<Pixels>) -> f32 {
    let top = f32::from(bounds.top());
    let height = f32::from(bounds.size.height).max(1.0);
    let ratio = 1.0 - ((f32::from(y) - top) / height).clamp(0.0, 1.0);
    ratio * 24.0 - 12.0
}

impl TuneUnsealApp {
    // ------------------------------------------------------------------ shared helpers

    /// Outer fixed page column (no scrolling): page header + single scroll
    /// viewport. Used by all D/L/S page models (design §12.3).
    pub(crate) fn page_shell(&self, id: &'static str) -> Stateful<Div> {
        div()
            .id(id)
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
    }

    /// Fixed page-header band with 1px divider and optional scrolling shadow.
    /// Wheel events over the fixed header forward to the main scroll viewport.
    pub(crate) fn page_band(
        &self,
        id: &'static str,
        content: impl IntoElement,
        colors: &ThemeColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        div()
            .id(id)
            .relative()
            .flex_none()
            .px(px(PAGE_PADDING_X))
            .pt(px(PAGE_PADDING_Y))
            .pb(px(SPACE_LG))
            .border_b_1()
            .border_color(colors.border_subtle)
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                this.forward_scroll(ScrollRegion::Main, event, window, cx);
            }))
            .child(content)
    }

    /// Fixed table-header band (L model), separated from rows by the header's
    /// own 1px divider and showing a 6px shadow once rows scroll beneath.
    fn table_header_band(
        &self,
        id: &'static str,
        colors: &ThemeColors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        div()
            .id(id)
            .relative()
            .flex_none()
            .px(px(PAGE_PADDING_X))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                this.forward_scroll(ScrollRegion::Main, event, window, cx);
            }))
            .child(self.table_header(colors))
    }

    /// Single main scroll viewport for document pages (D model).
    fn main_scroll_area(
        &self,
        id: &'static str,
        cx: &mut Context<Self>,
        content: impl IntoElement,
    ) -> Div {
        let colors = self.colors();
        let handle = self.main_scroll.clone();
        let scroll = div()
            .id(id)
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .scrollbar_width(px(0.))
            .track_scroll(&handle)
            .on_scroll(cx.listener(|this, _event: &ScrollEvent, _window, cx| {
                this.on_region_scroll(ScrollRegion::Main, cx);
            }))
            .child(content);
        let mut viewport = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(scroll)
            .child(self.main_scroll_layout_probe());
        if self.scroll_model(ScrollRegion::Main).offset > 0.5 {
            viewport = viewport.child(scroll_shadow_top(&colors));
        }
        if let Some(bar) = self.scrollbar_overlay_for(
            ScrollRegion::Main,
            "main-scrollbar",
            &colors,
            cx,
        ) {
            viewport = viewport.child(bar);
        }
        viewport
    }

    /// Plugin action output viewport: capped at 320px, locally scrollable with
    /// its own overlay scrollbar; wheel events never chain to the page (§12.3).
    fn plugin_output_view(
        &self,
        colors: &ThemeColors,
        cx: &mut Context<Self>,
        output: String,
    ) -> Div {
        let scroll = div()
            .id("plugin-action-output")
            .max_h(px(320.))
            .min_h(px(0.))
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .pr(px(12.))
            .scrollbar_width(px(0.))
            .track_scroll(&self.plugin_output_scroll)
            .text_size(px(12.))
            .text_color(colors.text_secondary)
            .child(output)
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                this.on_local_scroll(ScrollRegion::PluginOutput, event, window, cx);
            }));
        let mut wrapper = div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .max_h(px(320.))
            .min_h(px(0.))
            .child(scroll);
        if let Some(bar) = self.scrollbar_overlay_for(
            ScrollRegion::PluginOutput,
            "plugin-output-scrollbar",
            colors,
            cx,
        ) {
            wrapper = wrapper.child(bar);
        }
        wrapper
    }

    fn document_body(&self) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .min_w(px(0.))
            .gap(px(SPACE_LG + SPACE_XS))
            .px(px(PAGE_PADDING_X))
            .pt(px(SPACE_LG))
            .pb(px(PAGE_PADDING_Y))
    }

    /// Document page (D model): fixed header band + single scrollable body.
    fn document_page(
        &self,
        page_id: &'static str,
        scroll_id: &'static str,
        header: Div,
        body: Div,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = self.colors();
        self.switch_main_backend(MainScrollBackend::Div);
        self.main_sticky_height.set(0.0);
        let band = self.page_band(page_id, header, &colors, cx);
        self.page_shell(page_id)
            .child(band)
            .child(self.main_scroll_area(scroll_id, cx, body))
            .into_any_element()
    }

    /// Document page whose scroll body is only an empty/loading/error panel
    /// placed 24px below the viewport top (design §12.3).
    #[allow(clippy::too_many_arguments)]
    fn document_empty_page(
        &self,
        page_id: &'static str,
        scroll_id: &'static str,
        header: Div,
        icon_name: &str,
        title: &str,
        hint: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = self.colors();
        let body = div()
            .px(px(PAGE_PADDING_X))
            .pt(px(EMPTY_STATE_TOP_GAP))
            .pb(px(PAGE_PADDING_Y))
            .child(scroll_empty_state(icon_name, title, hint, &colors));
        self.document_page(page_id, scroll_id, header, body, cx)
    }

    /// Scrollable rows viewport for L-model list pages. Uses `uniform_list`
    /// once visible rows exceed the virtualization threshold (design §12.5).
    fn list_rows_viewport(
        &self,
        tracks: &[Track],
        context: PlayContext,
        remove_playlist: Option<String>,
        empty: (&str, &str, &str),
        colors: &ThemeColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let use_virtual = !tracks.is_empty() && should_virtualize_rows(tracks.len());
        self.switch_main_backend(if use_virtual {
            MainScrollBackend::Uniform
        } else {
            MainScrollBackend::Div
        });
        let mut viewport = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.));
        if tracks.is_empty() {
            let body = div()
                .px(px(PAGE_PADDING_X))
                .pt(px(EMPTY_STATE_TOP_GAP))
                .pb(px(PAGE_PADDING_Y))
                .child(scroll_empty_state(empty.0, empty.1, empty.2, colors));
            let scroll = div()
                .id("main-list-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .min_w(px(0.))
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .scrollbar_width(px(0.))
                .track_scroll(&self.main_scroll)
                .on_scroll(cx.listener(|this, _event: &ScrollEvent, _window, cx| {
                    this.on_region_scroll(ScrollRegion::Main, cx);
                }))
                .child(body);
            viewport = viewport.child(scroll);
        } else if use_virtual {
            let entity = cx.entity();
            let tracks_owned = tracks.to_vec();
            let mut list = uniform_list(
                "virtual-track-list",
                tracks_owned.len(),
                move |range, _window, cx| {
                    entity.update(cx, |this, cx| {
                        range
                            .map(|index| {
                                let track = tracks_owned[index].clone();
                                let row = this.track_row(
                                    cx,
                                    index,
                                    &track,
                                    context.clone(),
                                    remove_playlist.clone(),
                                );
                                div()
                                    .flex()
                                    .flex_col()
                                    .justify_center()
                                    .h(px(58.))
                                    .px(px(PAGE_PADDING_X))
                                    .pb(px(2.))
                                    .child(row)
                            })
                            .collect::<Vec<_>>()
                    })
                },
            )
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .w_full()
            .track_scroll(&self.main_uniform_scroll)
            .on_scroll(cx.listener(|this, _event: &ScrollEvent, _window, cx| {
                this.on_region_scroll(ScrollRegion::Main, cx);
            }));
            list.style().restrict_scroll_to_axis = Some(true);
            viewport = viewport.child(list);
        } else {
            let rows = self.track_list(cx, tracks, context, remove_playlist);
            let body = div()
                .flex()
                .flex_col()
                .flex_none()
                .w_full()
                .min_w(px(0.))
                .px(px(PAGE_PADDING_X))
                .pt(px(6.))
                .pb(px(PAGE_PADDING_Y))
                .child(rows);
            let scroll = div()
                .id("main-list-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .min_w(px(0.))
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .scrollbar_width(px(0.))
                .track_scroll(&self.main_scroll)
                .on_scroll(cx.listener(|this, _event: &ScrollEvent, _window, cx| {
                    this.on_region_scroll(ScrollRegion::Main, cx);
                }))
                .child(body);
            viewport = viewport.child(scroll);
        }
        viewport = viewport.child(self.main_scroll_layout_probe());
        if self.scroll_model(ScrollRegion::Main).offset > 0.5 {
            viewport = viewport.child(scroll_shadow_top(colors));
        }
        if let Some(bar) =
            self.scrollbar_overlay_for(ScrollRegion::Main, "main-scrollbar", colors, cx)
        {
            viewport = viewport.child(bar);
        }
        viewport
    }

    /// Complete L-model page: fixed header band + fixed table header + row
    /// scroll viewport (empty/loading state lives inside the scroll viewport).
    #[allow(clippy::too_many_arguments)]
    fn list_page(
        &self,
        page_id: &'static str,
        header_content: Div,
        tracks: &[Track],
        context: PlayContext,
        remove_playlist: Option<String>,
        empty: (&str, &str, &str),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = self.colors();
        let use_virtual = !tracks.is_empty() && should_virtualize_rows(tracks.len());
        self.switch_main_backend(if use_virtual {
            MainScrollBackend::Uniform
        } else {
            MainScrollBackend::Div
        });
        self.main_sticky_height.set(0.0);
        let band = self.page_band(page_id, header_content, &colors, cx);
        let table_band = self.table_header_band("main-list-table-header", &colors, cx);
        let rows = self.list_rows_viewport(tracks, context, remove_playlist, empty, &colors, cx);
        self.page_shell(page_id)
            .child(band)
            .child(table_band)
            .child(rows)
            .into_any_element()
    }

    fn card(&self, colors: &ThemeColors) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(SPACE_MD))
            .p(px(SPACE_XL - SPACE_XS))
            .rounded(px(RADIUS_LG))
            .bg(colors.surface)
            .border_1()
            .border_color(colors.border_subtle)
    }

    fn button(
        &self,
        id: impl Into<gpui::ElementId>,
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
            .h(px(CONTROL_HEIGHT))
            .px(px(15.))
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
                    s.bg(colors.accent_hover).border_color(colors.accent_hover)
                } else {
                    s.bg(colors.hover).border_color(colors.border_strong)
                }
            })
            .child(label)
    }

    fn button_with_enabled(
        &self,
        id: impl Into<gpui::ElementId>,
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
            .h(px(CONTROL_HEIGHT))
            .px(px(15.))
            .rounded(px(RADIUS_MD))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM);
        if enabled {
            button = button
                .cursor_pointer()
                .text_color(if primary { colors.on_accent } else { colors.text })
                .bg(if primary { colors.accent } else { colors.elevated })
                .border_1()
                .border_color(if primary { colors.accent } else { colors.border_subtle })
                .hover(move |s| {
                    if primary {
                        s.bg(colors.accent_hover).border_color(colors.accent_hover)
                    } else {
                        s.bg(colors.hover).border_color(colors.border_strong)
                    }
                });
        } else {
            button = button
                .text_color(colors.muted)
                .bg(colors.elevated)
                .border_1()
                .border_color(colors.border_subtle)
                .opacity(0.7);
        }
        button.child(label)
    }

    fn switch(
        &self,
        id: impl Into<gpui::ElementId>,
        enabled: bool,
        colors: &ThemeColors,
    ) -> Stateful<Div> {
        div()
            .id(id.into())
            .flex()
            .flex_none()
            .items_center()
            .w(px(40.))
            .h(px(22.))
            .px(px(2.))
            .rounded(px(11.))
            .cursor_pointer()
            .bg(if enabled { colors.accent } else { colors.border_strong })
            .when(enabled, |s| s.justify_end())
            .when(!enabled, |s| s.justify_start())
            .child(
                div()
                    .size(px(18.))
                    .rounded(px(9.))
                    .bg(colors.knob)
                    .border_1()
                    .border_color(colors.border_subtle),
            )
    }

    fn input_box(&self, colors: &ThemeColors, child: impl IntoElement) -> Div {
        div()
            .flex()
            .flex_1()
            .min_w(px(0.))
            .items_center()
            .h(px(INPUT_HEIGHT))
            .px(px(12.))
            .rounded(px(RADIUS_MD))
            .bg(colors.elevated)
            .border_1()
            .border_color(colors.border_subtle)
            .hover(move |s| s.border_color(colors.border_strong))
            .child(child)
    }

    pub(crate) fn page_header(&self, title: &str, subtitle: &str, colors: &ThemeColors) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(SPACE_XS))
            .child(
                div()
                    .text_size(px(TEXT_TITLE))
                    .font_weight(FontWeight::BOLD)
                    .text_color(colors.text)
                    .child(title.to_string()),
            )
            .child(
                div()
                    .text_size(px(TEXT_BODY))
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
        let track_id = track.id.clone();
        let track_id_fav = track.id.clone();
        let track_id_add = track.id.clone();
        let track_title_add = track.title.clone();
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
                    ),
            )
            .on_click(cx.listener(move |this, _, _window, cx| {
                this.play_from_context(context_play.clone(), &track_id, cx)
            }));

        let mut row = div()
            .id(format!("track-row-{}-{}", index, track.id))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(56.))
            .px(px(10.))
            .rounded(px(RADIUS_MD))
            .when(!is_current, |s| s.hover(move |s| s.bg(colors.hover)))
            .child(
                div()
                    .w(px(28.))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .text_size(px(12.))
                    .font_weight(if is_current {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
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
            .gap(px(12.))
            .px(px(10.))
            .pb(px(8.))
            .text_size(px(11.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.muted)
            .border_b_1()
            .border_color(colors.border_subtle)
            .child(div().w(px(28.)).flex().justify_center().child("#"))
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

    pub fn render_main(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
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
            View::OnlineSearch => self.page_online_search(window, cx),
            View::Plugins => self.page_plugins(cx),
            View::PluginPage(id) => self.page_plugin(&id, cx),
            View::Equalizer => self.page_equalizer(cx),
            View::Settings => self.page_settings(cx),
        };
        let mut main = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.));
        if let Some(status) = self.render_status_bar(false, cx) {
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
            .p(px(28.))
            .rounded(px(RADIUS_XL))
            .border_1()
            .border_color(colors.border_subtle)
            .bg(linear_gradient(
                120.,
                linear_color_stop(colors.accent_soft, 0.),
                linear_color_stop(colors.surface, 1.),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(TEXT_CAPTION))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.accent)
                            .child("TUNEUNSEAL · 本地音乐播放器"),
                    )
                    .child(
                        div()
                            .text_size(px(TEXT_DISPLAY))
                            .font_weight(FontWeight::BOLD)
                            .text_color(colors.text)
                            .child("发现音乐"),
                    )
                    .child(
                        div()
                            .text_size(px(13.5))
                            .text_color(colors.text_secondary)
                            .child("你的本地音乐库，随时随地自由播放"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_SM))
                            .pt(px(6.))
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
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(96.))
                    .rounded(px(48.))
                    .bg(colors.accent_soft)
                    .border_1()
                    .border_color(colors.accent_border)
                    .child(icon("music", 42., colors.accent)),
            );

        let stat_card = |label: &str, value: usize, colors: &ThemeColors| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .flex_1()
                .p(px(18.))
                .rounded(px(RADIUS_LG))
                .bg(colors.surface)
                .border_1()
                .border_color(colors.border_subtle)
                .hover(move |s| s.border_color(colors.border_strong))
                .child(small_label(label.to_string(), colors.muted))
                .child(
                    div()
                        .text_size(px(24.))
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
            .flex_none()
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
                    .rounded(px(RADIUS_LG))
                    .bg(colors.surface)
                    .border_1()
                    .border_color(colors.border_subtle)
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
            let mut grid = div().flex().flex_row().flex_wrap().gap(px(SPACE_LG));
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
                    .w(px(166.))
                    .p(px(8.))
                    .rounded(px(RADIUS_LG))
                    .cursor_pointer()
                    .hover(move |s| s.bg(colors.hover))
                    .child(self.track_cover(&track, 150.))
                    .child(
                        div()
                            .px(px(2.))
                            .pt(px(2.))
                            .truncate()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if is_current { colors.accent } else { colors.text })
                            .child(track.title.clone()),
                    )
                    .child(
                        div()
                            .px(px(2.))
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

        self.switch_main_backend(MainScrollBackend::Div);
        self.main_sticky_height.set(0.0);
        let body = div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .min_w(px(0.))
            .gap(px(SPACE_LG + SPACE_XS))
            .px(px(PAGE_PADDING_X))
            .py(px(PAGE_PADDING_Y))
            .child(hero)
            .child(stats)
            .child(section_header)
            .child(recent_section);
        self.page_shell("page-home")
            .child(self.main_scroll_area("page-home-scroll", cx, body))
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
                &format!("共 {} 首歌曲 · 支持 MP3/FLAC/WAV/OGG/M4A", self.library.tracks.len()),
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

        let mut tabs = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .p(px(3.))
            .rounded(px(RADIUS_MD))
            .bg(colors.elevated)
            .border_1()
            .border_color(colors.border_subtle);
        for (tab, label) in [
            (LibraryTab::Songs, "歌曲"),
            (LibraryTab::Albums, "专辑"),
            (LibraryTab::Artists, "歌手"),
        ] {
            let active = self.library_tab == tab;
            tabs = tabs.child(
                div()
                    .id(format!("library-tab-{label}"))
                    .px(px(16.))
                    .py(px(6.))
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .font_weight(if active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if active { colors.accent } else { colors.muted })
                    .when(active, |s| s.bg(colors.surface))
                    .when(!active, |s| s.hover(move |s| s.text_color(colors.text)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.on_library_tab_change(tab, cx);
                    })),
            );
        }

        let top = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(SPACE_MD))
            .child(header)
            .child(tabs);

        if self.library_tab == LibraryTab::Songs {
            return self.list_page(
                "page-library",
                top,
                &self.library.tracks,
                PlayContext::Library,
                None,
                (
                    "disc",
                    "本地曲库为空",
                    "添加音乐文件夹以扫描本地歌曲",
                ),
                cx,
            );
        }

        self.switch_main_backend(MainScrollBackend::Div);
        self.main_sticky_height.set(0.0);
        let band = self.page_band("page-library-header", top, &colors, cx);
        let body = if self.library.tracks.is_empty() {
            div()
                .px(px(PAGE_PADDING_X))
                .pt(px(EMPTY_STATE_TOP_GAP))
                .pb(px(PAGE_PADDING_Y))
                .child(scroll_empty_state(
                    "disc",
                    "本地曲库为空",
                    "添加音乐文件夹以扫描本地歌曲",
                    &colors,
                ))
        } else {
            match self.library_tab {
                LibraryTab::Songs => unreachable!(),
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
                        div()
                            .px(px(PAGE_PADDING_X))
                            .pt(px(EMPTY_STATE_TOP_GAP))
                            .pb(px(PAGE_PADDING_Y))
                            .child(scroll_empty_state(
                                "disc",
                                "还没有专辑信息",
                                "刷新曲库或补充音频标签后显示",
                                &colors,
                            ))
                    } else {
                        let mut grid = div().flex().flex_row().flex_wrap().gap(px(14.)).flex_none();
                        for (name, (artist, tracks)) in albums {
                            let first = tracks.first().cloned();
                            let album_name = name.clone();
                            let count = tracks.len();
                            let card = div()
                                .id(format!("album-card-{name}"))
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .w(px(176.))
                                .p(px(8.))
                                .rounded(px(RADIUS_LG))
                                .cursor_pointer()
                                .hover(move |s| s.bg(colors.hover))
                                .child(match &first {
                                    Some(t) => self.track_cover(t, 160.),
                                    None => placeholder_cover(&name, 160., &colors),
                                })
                                .child(
                                    div()
                                        .px(px(2.))
                                        .pt(px(2.))
                                        .truncate()
                                        .text_size(px(13.5))
                                        .text_color(colors.text)
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .px(px(2.))
                                        .truncate()
                                        .text_size(px(12.))
                                        .text_color(colors.muted)
                                        .child(format!(
                                            "{} · {count} 首",
                                            if artist.is_empty() { "未知歌手" } else { &artist }
                                        )),
                                )
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.on_nav(View::Album(album_name.clone()), window, cx)
                                }));
                            grid = grid.child(card);
                        }
                        self.document_body().child(grid)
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
                        div()
                            .px(px(PAGE_PADDING_X))
                            .pt(px(EMPTY_STATE_TOP_GAP))
                            .pb(px(PAGE_PADDING_Y))
                            .child(scroll_empty_state(
                                "music",
                                "还没有歌手信息",
                                "刷新曲库或补充音频标签后显示",
                                &colors,
                            ))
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
                                    .h(px(56.))
                                    .px(px(10.))
                                    .rounded(px(RADIUS_MD))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(colors.hover))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_none()
                                            .items_center()
                                            .justify_center()
                                            .size(px(40.))
                                            .rounded(px(20.))
                                            .bg(colors.accent_soft)
                                            .border_1()
                                            .border_color(colors.accent_border)
                                            .text_color(colors.accent)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(initial),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(14.))
                                            .font_weight(FontWeight::MEDIUM)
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
                        self.document_body().child(list)
                    }
                }
            }
        };

        self.page_shell("page-library")
            .child(band)
            .child(self.main_scroll_area("page-library-scroll", cx, body))
            .into_any_element()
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
        let header = div()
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
            );
        self.list_page(
            "page-collection",
            header,
            &tracks,
            context,
            None,
            (empty_icon, empty_title, empty_hint),
            cx,
        )
    }

    // ------------------------------------------------------------------ search

    fn page_search(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let query = self.last_search_text.trim().to_string();
        if query.is_empty() {
            return self.document_empty_page(
                "page-search",
                "page-search-scroll",
                self.page_header("搜索", "在顶部搜索框输入歌曲、歌手或专辑名", &colors),
                "search",
                "输入关键词开始搜索",
                "支持按标题、歌手、专辑大小写不敏感匹配",
                cx,
            );
        }
        let results = search_tracks(&self.library.tracks, &query);
        let header = div()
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
            );
        self.list_page(
            "page-search",
            header,
            &results,
            PlayContext::Search,
            None,
            (
                "search",
                "没有找到歌曲",
                "换个关键词试试，或检查本地曲库是否包含相关歌曲",
            ),
            cx,
        )
    }

    // ------------------------------------------------------------------ playlist / album detail helpers

    fn page_playlist(&self, playlist_id: &str, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let Some(playlist) = self.playlists.iter().find(|p| p.id == playlist_id).cloned() else {
            return self.document_empty_page(
                "page-playlist",
                "page-playlist-scroll",
                self.page_header("歌单", "歌单不存在或已被删除", &colors),
                "playlist",
                "歌单不存在",
                "它可能已被删除，请返回本地音乐",
                cx,
            );
        };
        let context = PlayContext::Playlist(playlist.id.clone());
        let tracks = self.tracks_for_context(&context);
        let header = div()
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
            );
        self.list_page(
            "page-playlist",
            header,
            &tracks,
            context,
            Some(playlist.id.clone()),
            (
                "playlist",
                "歌单还是空的",
                "在歌曲列表中点击「添加到歌单」把喜欢的歌加进来",
            ),
            cx,
        )
    }

    // ------------------------------------------------------------------ built-in online search

    // ------------------------------------------------------------------ equalizer & DSP

    fn chip_button(
        &self,
        id: impl Into<gpui::ElementId>,
        label: impl Into<String>,
        active: bool,
        colors: &ThemeColors,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(28.))
            .px(px(10.))
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .text_size(px(11.5))
            .font_weight(if active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(if active { colors.accent } else { colors.text_secondary })
            .bg(if active { colors.accent_soft } else { colors.elevated })
            .border_1()
            .border_color(if active {
                colors.accent_border
            } else {
                colors.border_subtle
            })
            .hover(move |s| s.border_color(colors.border_strong))
            .child(label.into())
    }

    fn plugin_config_form(
        &self,
        manifest: &PluginManifest,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let colors = self.colors();
        if !manifest.has_capability(CAPABILITY_UI) {
            return None;
        }
        let ui = manifest.ui.as_ref()?;
        let schema = ui.config.as_ref()?;
        if schema.properties.is_empty() {
            return None;
        }
        let id = manifest.id.clone();
        let draft = self.plugin_config_drafts.get(&id);
        let secrets = self
            .plugin_secret_keys
            .get(&id)
            .cloned()
            .unwrap_or_default();
        let mut panel = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(10.))
            .p(px(12.))
            .rounded(px(RADIUS_MD))
            .bg(colors.elevated)
            .border_1()
            .border_color(colors.border_subtle)
            .child(
                div()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child(
                        schema
                            .title
                            .clone()
                            .unwrap_or_else(|| "插件配置".to_string()),
                    ),
            );
        for (key, field) in &schema.properties {
            let required = schema.required.iter().any(|required| required == key);
            let mut row = div().flex().flex_col().gap(px(4.)).w_full().child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(colors.text)
                            .child(format!(
                                "{}{}",
                                field.title,
                                if required { " *" } else { "" }
                            )),
                    ),
            );
            if !field.description.trim().is_empty() {
                row = row.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(colors.muted)
                        .child(field.description.clone()),
                );
            }
            let input_key = (id.clone(), key.clone());
            let control: AnyElement = match field.kind {
                ConfigFieldKind::String | ConfigFieldKind::Number => {
                    match self.plugin_config_inputs.get(&input_key) {
                        Some(input) => self
                            .input_box(&colors, input.clone())
                            .into_any_element(),
                        None => div().into_any_element(),
                    }
                }
                ConfigFieldKind::Path => {
                    let path_kind = field.path_type.unwrap_or(PathKind::Any);
                    let pid = id.clone();
                    let pkey = key.clone();
                    let input_el = match self.plugin_config_inputs.get(&input_key) {
                        Some(input) => self
                            .input_box(&colors, input.clone())
                            .into_any_element(),
                        None => div().flex_1().into_any_element(),
                    };
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .w_full()
                        .child(div().flex().flex_1().min_w(px(0.)).child(input_el))
                        .child(
                            self.button(
                                format!("plugin-config-browse-{id}-{key}"),
                                "浏览…",
                                false,
                                &colors,
                            )
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.pick_plugin_config_path(&pid, &pkey, path_kind, cx)
                            })),
                        )
                        .into_any_element()
                }
                ConfigFieldKind::Boolean => {
                    let default = field.default.clone().unwrap_or(Value::Bool(false));
                    let enabled = draft
                        .and_then(|draft| draft.values.get(key))
                        .unwrap_or(&default)
                        .as_bool()
                        .unwrap_or(false);
                    let pid = id.clone();
                    let bkey = key.clone();
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            self.switch(
                                format!("plugin-config-bool-{id}-{key}"),
                                enabled,
                                &colors,
                            )
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.toggle_plugin_bool_config(&pid, &bkey, cx)
                            })),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(colors.muted)
                                .child(if enabled { "已开启" } else { "已关闭" }),
                        )
                        .into_any_element()
                }
                ConfigFieldKind::Enum => {
                    let current = draft
                        .and_then(|draft| draft.values.get(key))
                        .cloned()
                        .or_else(|| field.default.clone())
                        .or_else(|| field.enum_values.first().cloned())
                        .unwrap_or(Value::Null);
                    let label = match &current {
                        Value::String(text) => text.clone(),
                        Value::Number(number) => number.to_string(),
                        Value::Bool(flag) => flag.to_string(),
                        other => other.to_string(),
                    };
                    let pid = id.clone();
                    let ekey = key.clone();
                    self.button(
                        format!("plugin-config-enum-{id}-{key}"),
                        label,
                        false,
                        &colors,
                    )
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.cycle_plugin_enum_config(&pid, &ekey, cx)
                    }))
                    .into_any_element()
                }
                ConfigFieldKind::Secret => {
                    let is_set = secrets.iter().any(|secret| secret == key);
                    let pid = id.clone();
                    let skey = key.clone();
                    let input_el = match self.plugin_config_inputs.get(&input_key) {
                        Some(input) => self
                            .input_box(&colors, input.clone())
                            .into_any_element(),
                        None => div().flex_1().into_any_element(),
                    };
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .w_full()
                        .child(div().flex().flex_1().min_w(px(0.)).child(input_el))
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(11.5))
                                .text_color(if is_set {
                                    colors.success
                                } else {
                                    colors.muted
                                })
                                .child(if is_set { "已设置" } else { "未设置" }),
                        )
                        .child(
                            self.button(
                                format!("plugin-config-secret-save-{id}-{key}"),
                                "保存密钥",
                                false,
                                &colors,
                            )
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.save_plugin_secret(&pid, &skey, cx)
                            })),
                        )
                        .into_any_element()
                }
            };
            row = row.child(control);
            if field.kind == ConfigFieldKind::Secret {
                row = row.child(
                    div()
                        .text_size(px(11.))
                        .text_color(colors.muted)
                        .child("留空点击「保存密钥」可移除已设置密钥；密钥内容不会明文显示"),
                );
            }
            panel = panel.child(row);
        }
        let pid = id.clone();
        panel = panel.child(
            div().flex().justify_end().child(
                self.button(
                    format!("plugin-config-save-{id}"),
                    "保存配置",
                    true,
                    &colors,
                )
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.save_plugin_config(&pid, cx)
                })),
            ),
        );
        Some(panel)
    }

    fn plugin_permission_section(
        &self,
        manifest: &PluginManifest,
        cx: &mut Context<Self>,
    ) -> Div {
        let colors = self.colors();
        let id = manifest.id.clone();
        let grants = self
            .plugin_grants
            .get(&id)
            .cloned()
            .unwrap_or_else(|| PluginGrants::defaults_for(manifest));
        let mut section = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(RADIUS_MD))
            .bg(colors.elevated)
            .border_1()
            .border_color(colors.border_subtle)
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child("权限"),
            );
        if manifest.permissions.network_hosts.is_empty() {
            section = section.child(
                div()
                    .text_size(px(11.5))
                    .text_color(colors.muted)
                    .child("网络：未声明任何主机（全部拒绝）"),
            );
        } else {
            for host in &manifest.permissions.network_hosts {
                let current = grants.network_mode(host);
                let mut chips = div().flex().items_center().gap(px(6.));
                for mode in [GrantMode::Allow, GrantMode::Ask, GrantMode::Deny] {
                    let pid = id.clone();
                    let host_owned = host.clone();
                    chips = chips.child(
                        self.chip_button(
                            format!("plugin-net-{}-{}-{}", id, host, mode.as_str()),
                            grant_mode_label(mode),
                            current == mode,
                            &colors,
                        )
                        .on_click(cx.listener(move |this, _, _window, cx| {
                            this.set_plugin_network_grant(&pid, &host_owned, mode, cx)
                        })),
                    );
                }
                section = section.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(colors.text_secondary)
                                .child(format!("网络 · {host}")),
                        )
                        .child(chips),
                );
            }
        }
        for kind in [PluginFileGrantKind::Read, PluginFileGrantKind::Write] {
            let label = match kind {
                PluginFileGrantKind::Read => "文件读取",
                PluginFileGrantKind::Write => "文件写入",
            };
            if !file_grant_declared(manifest, kind) {
                section = section.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(colors.muted)
                        .child(format!("{label}：未声明（拒绝）")),
                );
                continue;
            }
            let grant = file_grant_for(&grants, kind).clone();
            let mut chips = div().flex().items_center().gap(px(6.));
            for mode in [GrantMode::Deny, GrantMode::Ask, GrantMode::Allow] {
                let pid = id.clone();
                chips = chips.child(
                    self.chip_button(
                        format!(
                            "plugin-file-{}-{}-{}",
                            id,
                            file_field_name(kind),
                            mode.as_str()
                        ),
                        grant_mode_label(mode),
                        grant.mode == mode,
                        &colors,
                    )
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.set_plugin_file_grant_mode(&pid, kind, mode, cx)
                    })),
                );
            }
            section = section.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(colors.text_secondary)
                            .child(label.to_string()),
                    )
                    .child(chips),
            );
            let mut dirs_box = div().flex().flex_col().gap(px(4.)).pl(px(8.));
            if grant.directories.is_empty() {
                dirs_box = dirs_box.child(
                    div()
                        .text_size(px(11.))
                        .text_color(colors.muted)
                        .child("尚未授权目录；选择“允许”前需先添加目录"),
                );
            } else {
                for (dir_index, dir) in grant.directories.iter().enumerate() {
                    let pid = id.clone();
                    let dir_owned = dir.clone();
                    dirs_box = dirs_box.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_size(px(11.))
                                    .text_color(colors.muted)
                                    .child(dir.clone()),
                            )
                            .child(
                                self.button(
                                    format!(
                                        "plugin-file-dir-remove-{}-{}-{}",
                                        id,
                                        file_field_name(kind),
                                        dir_index
                                    ),
                                    "移除",
                                    false,
                                    &colors,
                                )
                                .on_click(cx.listener(move |this, _, _window, cx| {
                                    this.remove_plugin_grant_directory(
                                        &pid, kind, &dir_owned, cx,
                                    )
                                })),
                            ),
                    );
                }
            }
            let pid = id.clone();
            dirs_box = dirs_box.child(
                self.button(
                    format!("plugin-file-dir-add-{}-{}", id, file_field_name(kind)),
                    "添加目录…",
                    false,
                    &colors,
                )
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.pick_plugin_directory(
                        PluginDirTarget::Installed {
                            plugin_id: pid.clone(),
                            kind,
                        },
                        cx,
                    )
                })),
            );
            section = section.child(dirs_box);
        }
        let pid = id.clone();
        section = section.child(
            div().flex().justify_end().child(
                self.button(
                    format!("plugin-revoke-all-{id}"),
                    "撤销全部权限",
                    false,
                    &colors,
                )
                .text_color(colors.error)
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.revoke_all_plugin_grants(&pid, cx)
                })),
            ),
        );
        section
    }

    fn render_install_wizard(
        &self,
        wizard: &PluginInstallWizard,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let colors = self.colors();
        let manifest = &wizard.manifest;
        let capabilities = if manifest.capabilities.is_empty() {
            "无".to_string()
        } else {
            manifest.capabilities.join("、")
        };
        let mut panel = div().flex().flex_col().gap(px(12.)).child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .flex_wrap()
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child(format!("安装插件：{}", manifest.name)),
                )
                .child(
                    div()
                        .px(px(6.))
                        .py(px(1.))
                        .rounded(px(4.))
                        .bg(colors.elevated)
                        .text_size(px(10.5))
                        .text_color(colors.muted)
                        .child(format!("v{}", manifest.version)),
                ),
        );
        panel = panel.child(
            div()
                .text_size(px(11.5))
                .text_color(colors.muted)
                .child(format!(
                    "{} · 作者：{} · 能力：{capabilities}",
                    manifest.id,
                    if manifest.author.is_empty() {
                        "未知"
                    } else {
                        manifest.author.as_str()
                    }
                )),
        );
        if !manifest.description.is_empty() {
            panel = panel.child(
                div()
                    .text_size(px(12.5))
                    .text_color(colors.text_secondary)
                    .child(manifest.description.clone()),
            );
        }
        let mut permissions = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(RADIUS_MD))
            .bg(colors.elevated)
            .border_1()
            .border_color(colors.border_subtle)
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child("权限确认（默认允许已声明的主机）"),
            );
        if manifest.permissions.network_hosts.is_empty() {
            permissions = permissions.child(
                div()
                    .text_size(px(11.5))
                    .text_color(colors.muted)
                    .child("网络：未声明任何主机（全部拒绝）"),
            );
        } else {
            for host in &manifest.permissions.network_hosts {
                let current = wizard.grants.network_mode(host);
                let mut chips = div().flex().items_center().gap(px(6.));
                for mode in [GrantMode::Allow, GrantMode::Ask, GrantMode::Deny] {
                    let host_owned = host.clone();
                    chips = chips.child(
                        self.chip_button(
                            format!("wizard-net-{}-{}", host, mode.as_str()),
                            grant_mode_label(mode),
                            current == mode,
                            &colors,
                        )
                        .on_click(cx.listener(move |this, _, _window, cx| {
                            this.set_wizard_network_grant(&host_owned, mode, cx)
                        })),
                    );
                }
                permissions = permissions.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(colors.text_secondary)
                                .child(format!("网络 · {host}")),
                        )
                        .child(chips),
                );
            }
        }
        for kind in [PluginFileGrantKind::Read, PluginFileGrantKind::Write] {
            let label = match kind {
                PluginFileGrantKind::Read => "文件读取",
                PluginFileGrantKind::Write => "文件写入",
            };
            if !file_grant_declared(manifest, kind) {
                permissions = permissions.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(colors.muted)
                        .child(format!("{label}：未声明（拒绝）")),
                );
                continue;
            }
            let grant = file_grant_for(&wizard.grants, kind).clone();
            let mut chips = div().flex().items_center().gap(px(6.));
            for mode in [GrantMode::Deny, GrantMode::Ask, GrantMode::Allow] {
                chips = chips.child(
                    self.chip_button(
                        format!("wizard-file-{}-{}", file_field_name(kind), mode.as_str()),
                        grant_mode_label(mode),
                        grant.mode == mode,
                        &colors,
                    )
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.set_wizard_file_grant_mode(kind, mode, cx)
                    })),
                );
            }
            permissions = permissions.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(colors.text_secondary)
                            .child(label.to_string()),
                    )
                    .child(chips),
            );
            let mut dirs_box = div().flex().flex_col().gap(px(4.)).pl(px(8.));
            if grant.directories.is_empty() {
                dirs_box = dirs_box.child(
                    div()
                        .text_size(px(11.))
                        .text_color(colors.muted)
                        .child("尚未授权目录；选择“允许”前需先添加目录"),
                );
            } else {
                for (dir_index, dir) in grant.directories.iter().enumerate() {
                    let dir_owned = dir.clone();
                    dirs_box = dirs_box.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_size(px(11.))
                                    .text_color(colors.muted)
                                    .child(dir.clone()),
                            )
                            .child(
                                self.button(
                                    format!(
                                        "wizard-file-dir-remove-{}-{}",
                                        file_field_name(kind),
                                        dir_index
                                    ),
                                    "移除",
                                    false,
                                    &colors,
                                )
                                .on_click(cx.listener(move |this, _, _window, cx| {
                                    this.remove_wizard_grant_directory(
                                        kind, &dir_owned, cx,
                                    )
                                })),
                            ),
                    );
                }
            }
            dirs_box = dirs_box.child(
                self.button(
                    format!("wizard-file-dir-add-{}", file_field_name(kind)),
                    "添加目录…",
                    false,
                    &colors,
                )
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.pick_plugin_directory(PluginDirTarget::Wizard(kind), cx)
                })),
            );
            permissions = permissions.child(dirs_box);
        }
        panel = panel.child(permissions);
        panel = panel.child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    self.button("plugin-wizard-cancel", "取消", false, &colors)
                        .on_click(cx.listener(|this, _, _window, cx| {
                            this.cancel_plugin_install_wizard(cx)
                        })),
                )
                .child(
                    self.button_with_enabled(
                        "plugin-wizard-confirm",
                        if self.plugin_installing {
                            "正在安装…"
                        } else {
                            "确认安装"
                        },
                        true,
                        !self.plugin_installing,
                        &colors,
                    )
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.confirm_plugin_install_wizard(cx)
                    })),
                ),
        );
        div()
            .id("plugin-install-wizard")
            .flex()
            .flex_col()
            .flex_none()
            .p(px(16.))
            .rounded(px(RADIUS_LG))
            .bg(colors.surface)
            .border_1()
            .border_color(colors.accent_border)
            .child(panel)
    }

    fn plugin_audit_section(&self, colors: &ThemeColors) -> Div {
        let section = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .p(px(16.))
            .rounded(px(RADIUS_LG))
            .bg(colors.surface)
            .border_1()
            .border_color(colors.border_subtle)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text)
                            .child("最近权限与调用审计"),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(colors.muted)
                            .child("最近 50 条 · 不记录密钥内容"),
                    ),
            );
        if self.plugin_audit.is_empty() {
            return section.child(
                div()
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child("暂无审计记录"),
            );
        }
        let mut list = div().flex().flex_col().gap(px(6.));
        for entry in self.plugin_audit.iter().rev() {
            let mut row = div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .py(px(5.))
                .border_b_1()
                .border_color(colors.border_subtle)
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(colors.text_secondary)
                        .child(format!(
                            "{} · 插件 {} · {} · 目标 {} · 结果 {}",
                            format_audit_ts(entry.ts_ms),
                            entry.plugin_id,
                            entry.event,
                            entry.target,
                            entry.decision
                        )),
                );
            if let Some(detail) = &entry.detail {
                row = row.child(
                    div()
                        .text_size(px(11.))
                        .text_color(colors.muted)
                        .child(detail.clone()),
                );
            }
            list = list.child(row);
        }
        section.child(list)
    }

    fn page_plugins(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .child(self.page_header(
                "插件管理",
                "安装 .tupkg 插件包扩展搜索、界面与 CLI 能力；插件运行在 WASM 沙箱中，仅能访问清单声明的主机，界面由宿主按声明渲染，权限可逐项管理",
                &colors,
            ))
            .child(
                self.button_with_enabled(
                    "plugin-install",
                    if self.plugin_installing {
                        "正在处理…"
                    } else {
                        "安装插件包…"
                    },
                    true,
                    !self.plugin_installing,
                    &colors,
                )
                .on_click(cx.listener(|this, _, _window, cx| this.install_plugin_pick(cx))),
            );

        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_LG + SPACE_XS))
            .flex_none()
            .w_full()
            .min_w(px(0.));

        if let Some(wizard) = &self.plugin_install_wizard {
            page = page.child(self.render_install_wizard(wizard, cx));
        }

        if let Some(pending) = &self.pending_plugin_overwrite {
            let file_name = pending
                .package_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| pending.package_path.display().to_string());
            page = page.child(
                div()
                    .id("plugin-overwrite-confirm")
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .p(px(14.))
                    .rounded(px(RADIUS_LG))
                    .bg(colors.accent_soft)
                    .border_1()
                    .border_color(colors.accent_border)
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
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors.text)
                                    .child(format!(
                                        "插件 {} 已安装，是否用 {file_name} 覆盖？",
                                        pending.plugin_id
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(colors.muted)
                                    .child("默认不覆盖已有插件；确认后将原子替换，失败时保留原版本。"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                self.button("plugin-overwrite-cancel", "取消", false, &colors)
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.cancel_plugin_overwrite(cx)
                                    })),
                            )
                            .child(
                                self.button("plugin-overwrite-confirm", "覆盖安装", true, &colors)
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.confirm_plugin_overwrite(cx)
                                    })),
                            ),
                    ),
            );
        }

        if self.plugins.is_empty() {
            page = page.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .rounded(px(RADIUS_LG))
                    .bg(colors.surface)
                    .border_1()
                    .border_color(colors.border_subtle)
                    .child(empty_state(
                        "plugin",
                        "还没有安装插件",
                        "点击右上角“安装插件包…”选择 .tupkg 文件；插件包需包含 plugin.json 与入口 WASM",
                        &colors,
                    )),
            );
        } else {
            let mut list = div().flex().flex_col().gap(px(10.)).flex_none();
            for plugin in &self.plugins {
                let valid = plugin.is_valid();
                let enabled = plugin.enabled;
                let plugin_id_toggle = plugin.id.clone();
                let plugin_id_request = plugin.id.clone();
                let plugin_id_confirm = plugin.id.clone();

                let mut info = div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .flex_1()
                    .min_w(px(0.));

                if let Some(manifest) = &plugin.manifest {
                    let status_color = if enabled { colors.success } else { colors.muted };
                    let capabilities = if manifest.capabilities.is_empty() {
                        "无".to_string()
                    } else {
                        manifest.capabilities.join("、")
                    };
                    let hosts = if manifest.permissions.network_hosts.is_empty() {
                        "无".to_string()
                    } else {
                        manifest.permissions.network_hosts.join("、")
                    };
                    info = info
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .flex_wrap()
                                .child(
                                    div()
                                        .text_size(px(15.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(colors.text)
                                        .child(manifest.name.clone()),
                                )
                                .child(
                                    div()
                                        .px(px(6.))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(colors.elevated)
                                        .text_size(px(10.5))
                                        .text_color(colors.muted)
                                        .child(format!("v{}", manifest.version)),
                                )
                                .child(
                                    div()
                                        .px(px(6.))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(if enabled {
                                            colors.accent_soft
                                        } else {
                                            colors.elevated
                                        })
                                        .text_size(px(10.5))
                                        .text_color(status_color)
                                        .child(if enabled { "已启用" } else { "已停用" }),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(colors.muted)
                                .child(format!(
                                    "{} · 作者：{}",
                                    manifest.id,
                                    if manifest.author.is_empty() {
                                        "未知"
                                    } else {
                                        manifest.author.as_str()
                                    }
                                )),
                        );
                    if !manifest.description.is_empty() {
                        info = info.child(
                            div()
                                .text_size(px(12.5))
                                .text_color(colors.text_secondary)
                                .child(manifest.description.clone()),
                        );
                    }
                    info = info.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(colors.muted)
                            .child(format!("能力：{capabilities} · 声明网络：{hosts}")),
                    );
                } else {
                    info = info
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(15.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(colors.text)
                                        .child(plugin.id.clone()),
                                )
                                .child(
                                    div()
                                        .px(px(6.))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(colors.elevated)
                                        .text_size(px(10.5))
                                        .text_color(colors.error)
                                        .child("无效"),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(colors.error)
                                .child(
                                    plugin
                                        .error
                                        .clone()
                                        .unwrap_or_else(|| "插件目录无效".to_string()),
                                ),
                        );
                }

                let mut actions = div().flex().flex_none().items_center().gap(px(8.));
                if valid {
                    actions = actions
                        .child(small_label(if enabled { "启用" } else { "停用" }, colors.muted))
                        .child(
                            self.switch(format!("plugin-switch-{}", plugin.id), enabled, &colors)
                                .aria_label(if enabled { "停用插件" } else { "启用插件" })
                                .on_click(cx.listener(move |this, _, _window, cx| {
                                    this.toggle_plugin_enabled(&plugin_id_toggle, cx)
                                })),
                        );
                    if plugin
                        .manifest
                        .as_ref()
                        .is_some_and(|manifest| {
                            manifest.has_capability(CAPABILITY_UI) && manifest.ui.is_some()
                        })
                    {
                        let page_id = plugin.id.clone();
                        actions = actions.child(
                            self.button(
                                format!("plugin-open-page-{}", plugin.id),
                                "插件页面",
                                false,
                                &colors,
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.on_nav(View::PluginPage(page_id.clone()), window, cx)
                            })),
                        );
                    }
                }
                if self.pending_plugin_uninstall.as_deref() == Some(plugin.id.as_str()) {
                    actions = actions
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(colors.error)
                                .child("确认卸载？"),
                        )
                        .child(
                            self.button("plugin-uninstall-cancel", "取消", false, &colors)
                                .on_click(cx.listener(|this, _, _window, cx| {
                                    this.cancel_plugin_uninstall(cx)
                                })),
                        )
                        .child(
                            self.button("plugin-uninstall-confirm", "确认卸载", false, &colors)
                                .text_color(colors.error)
                                .on_click(cx.listener(move |this, _, _window, cx| {
                                    this.confirm_plugin_uninstall(&plugin_id_confirm, cx)
                                })),
                        );
                } else {
                    actions = actions.child(
                        self.button("plugin-uninstall", "卸载", false, &colors)
                            .on_click(cx.listener(move |this, _, _window, cx| {
                                this.request_plugin_uninstall(plugin_id_request.clone(), cx)
                            })),
                    );
                }

                let top_row = div()
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .child(icon(
                        "plugin",
                        20.,
                        if valid { colors.accent } else { colors.error },
                    ))
                    .child(info)
                    .child(actions);
                let mut card = div()
                    .id(format!("plugin-card-{}", plugin.id))
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(12.))
                    .p(px(16.))
                    .rounded(px(RADIUS_LG))
                    .bg(colors.surface)
                    .border_1()
                    .border_color(if valid {
                        colors.border_subtle
                    } else {
                        colors.error
                    })
                    .child(top_row);
                if valid {
                    if let Some(manifest) = &plugin.manifest {
                        card = card.child(self.plugin_permission_section(manifest, cx));
                        if let Some(form) = self.plugin_config_form(manifest, cx) {
                            card = card.child(form);
                        }
                    }
                }
                list = list.child(card);
            }
            page = page.child(list);
        }
        page = page.child(self.plugin_audit_section(&colors));
        self.document_page(
            "page-plugins",
            "page-plugins-scroll",
            header,
            self.document_body().child(page),
            cx,
        )
    }

    fn page_plugin(&self, plugin_id: &str, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let Some(manifest) = self.plugin_manifest(plugin_id) else {
            return self.document_empty_page(
                "page-plugin",
                "page-plugin-scroll",
                self.page_header("插件页面", "插件未安装或无效", &colors),
                "plugin",
                "未找到插件",
                "请返回「插件管理」确认插件已正确安装",
                cx,
            );
        };
        let Some(ui) = manifest.ui.as_ref() else {
            return self.document_empty_page(
                "page-plugin",
                "page-plugin-scroll",
                self.page_header(&manifest.name, "该插件未声明界面", &colors),
                "plugin",
                "没有可显示的页面",
                "此插件未声明 ui 配置或页面操作",
                cx,
            );
        };
        let title = ui.display_title(&manifest.name).to_string();
        let subtitle = if manifest.description.trim().is_empty() {
            format!("{} · v{}", manifest.id, manifest.version)
        } else {
            manifest.description.clone()
        };
        let enabled = self.plugin_enabled(plugin_id);
        let header = self.page_header(&title, &subtitle, &colors);
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_LG + SPACE_XS))
            .flex_none()
            .w_full()
            .min_w(px(0.));
        if !enabled {
            page = page.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .p(px(12.))
                    .rounded(px(RADIUS_MD))
                    .bg(colors.accent_soft)
                    .border_1()
                    .border_color(colors.accent_border)
                    .text_size(px(12.5))
                    .text_color(colors.text)
                    .child("插件已停用；请在「插件管理」中启用后才能运行页面操作。"),
            );
        }
        if let Some(page_def) = ui.page.as_ref() {
            if !page_def.actions.is_empty() {
                let mut actions_card = self.card(&colors).child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child("操作"),
                );
                for action in &page_def.actions {
                    let description = action.description.clone().unwrap_or_default();
                    let mut row = div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .flex_1()
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(colors.text)
                                        .child(action.label.clone()),
                                )
                                .when(!description.trim().is_empty(), |s| {
                                    s.child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(colors.muted)
                                            .child(description),
                                    )
                                }),
                        );
                    let pending_match = self.pending_plugin_action.as_ref()
                        == Some(&(manifest.id.clone(), action.id.clone()));
                    if pending_match {
                        let pid = manifest.id.clone();
                        let aid = action.id.clone();
                        row = row.child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(colors.error)
                                        .child(
                                            action
                                                .confirm
                                                .clone()
                                                .unwrap_or_else(|| "确认执行？".to_string()),
                                        ),
                                )
                                .child(
                                    self.button(
                                        format!(
                                            "plugin-action-cancel-{}-{}",
                                            manifest.id, action.id
                                        ),
                                        "取消",
                                        false,
                                        &colors,
                                    )
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.clear_pending_plugin_action(cx)
                                    })),
                                )
                                .child(
                                    self.button(
                                        format!(
                                            "plugin-action-confirm-{}-{}",
                                            manifest.id, action.id
                                        ),
                                        "确认执行",
                                        true,
                                        &colors,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.trigger_plugin_action(&pid, &aid, cx)
                                    })),
                                ),
                        );
                    } else {
                        let pid = manifest.id.clone();
                        let aid = action.id.clone();
                        row = row.child(
                            self.button_with_enabled(
                                format!(
                                    "plugin-action-{}-{}",
                                    manifest.id, action.id
                                ),
                                if self.plugin_action_running {
                                    "运行中…"
                                } else {
                                    action.label.as_str()
                                },
                                false,
                                !self.plugin_action_running && enabled,
                                &colors,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.trigger_plugin_action(&pid, &aid, cx)
                            })),
                        );
                    }
                    actions_card = actions_card.child(row);
                }
                page = page.child(actions_card);
            }
        }
        if let Some(result) = &self.plugin_action_result {
            if result.plugin_id == manifest.id {
                page = page.child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .gap(px(8.))
                        .p(px(12.))
                        .rounded(px(RADIUS_LG))
                        .bg(colors.surface)
                        .border_1()
                        .border_color(if result.ok {
                            colors.border_subtle
                        } else {
                            colors.error
                        })
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if result.ok {
                                    colors.success
                                } else {
                                    colors.error
                                })
                                .child(format!(
                                    "{} · {}",
                                    result.action_label,
                                    if result.ok { "执行成功" } else { "执行失败" }
                                )),
                        )
                        .child(self.plugin_output_view(&colors, cx, result.output.clone())),
                );
            }
        }
        if let Some(form) = self.plugin_config_form(&manifest, cx) {
            page = page.child(form);
        }
        let has_actions = ui
            .page
            .as_ref()
            .is_some_and(|page_def| !page_def.actions.is_empty());
        let has_config = ui
            .config
            .as_ref()
            .is_some_and(|schema| !schema.properties.is_empty());
        if !has_actions && !has_config {
            page = page.child(
                self.card(&colors).child(
                    div()
                        .text_size(px(12.5))
                        .text_color(colors.muted)
                        .child("此插件未声明页面操作或配置项"),
                ),
            );
        }
        self.document_page(
            "page-plugin",
            "page-plugin-scroll",
            header,
            self.document_body().child(page),
            cx,
        )
    }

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
                    .px(px(13.))
                    .py(px(6.))
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active { colors.on_accent } else { colors.text_secondary })
                    .bg(if active { colors.accent } else { colors.elevated })
                    .border_1()
                    .border_color(if active { colors.accent } else { colors.border_subtle })
                    .hover(move |s| {
                        if active {
                            s.bg(colors.accent_hover)
                        } else {
                            s.bg(colors.hover).text_color(colors.text)
                        }
                    })
                    .child(preset.label)
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.select_eq_preset(preset.id, cx)
                    })),
            );
        }
        if settings.eq_preset == "custom" {
            presets = presets.child(
                div()
                    .px(px(13.))
                    .py(px(6.))
                    .rounded(px(RADIUS_SM))
                    .bg(colors.accent)
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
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
            let border = colors.border_strong;
            let knob_color = colors.knob;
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
                    window.paint_quad(quad(knob, px(7.), knob_color, px(2.), accent, Default::default()));
                },
            )
                    .size_full(),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                        this.slider_dragging = true;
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
                    .text_size(px(TEXT_HEADING))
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

        let header = self.page_header(
            "均衡与音效",
            "10 段均衡器与 DSP 音效实时作用于播放管线，并随设置自动保存",
            &colors,
        );
        self.document_page(
            "page-equalizer",
            "page-equalizer-scroll",
            header,
            self.document_body().child(eq_card).child(dsp_card),
            cx,
        )
    }

    // ------------------------------------------------------------------ settings

    fn page_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let header = self.page_header("设置", "外观、系统集成、自动更新、下载与缓存管理", &colors);
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_LG + SPACE_XS))
            .flex_none()
            .w_full()
            .min_w(px(0.));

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
                    .gap(px(3.))
                    .w(px(190.))
                    .px(px(16.))
                    .py(px(12.))
                    .rounded(px(RADIUS_LG))
                    .cursor_pointer()
                    .bg(if active { colors.accent_soft } else { colors.elevated })
                    .border_1()
                    .border_color(if active {
                        colors.accent_border
                    } else {
                        colors.border_subtle
                    })
                    .hover(move |s| s.border_color(colors.border_strong))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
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
                    .child("默认不内置任何更新地址、默认不自动检查。仅支持 HTTPS 更新清单地址；环境变量 TUNEUNSEAL_UPDATE_URL 优先于此处设置。"),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(colors.muted)
                    .child("更新清单必须携带 Ed25519 签名（内置公钥校验版本/地址/SHA-256/大小/降级），下载后校验大小与 SHA-256，安装前校验安装包签名并要求您在确认对话框显式同意。"),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(if update::install_policy_block_reason().is_some() {
                        colors.error
                    } else {
                        colors.muted
                    })
                    .child(match update::install_policy_block_reason() {
                        Some(reason) => format!("过渡策略：自动安装已禁用（{reason}）"),
                        None => "自动安装策略：已启用（需通过安装包签名校验）。".to_string(),
                    }),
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
                                    .child("启动时自动检查更新"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(colors.muted)
                                    .child("默认关闭；未填写有效 HTTPS 地址时不会发起任何更新请求"),
                            ),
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
                    self.button("settings-install-update", "下载更新包（校验签名与哈希）", true, &colors)
                        .on_click(cx.listener(|this, _, _window, cx| this.start_update_install(cx))),
                );
                update_card.child(block)
            }
            UpdateUiState::Downloading { version } => update_card.child(
                div()
                    .text_size(px(12.5))
                    .text_color(colors.accent)
                    .child(format!("正在下载并校验更新包 v{version}…")),
            ),
            UpdateUiState::Downloaded { version, path, manifest } => update_card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.success)
                            .child(format!("已下载并校验更新包 v{version}，等待您确认是否安装")),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(colors.muted)
                            .child(format!("来源：{} · SHA-256：{}", manifest.url, manifest.sha256)),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(colors.muted)
                            .child(format!("保存位置：{}", path.display())),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                self.button("settings-open-update-confirm", "查看安装确认", true, &colors)
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.open_update_install_confirm(cx)
                                    })),
                            )
                            .child(
                                self.button("settings-reveal-update", "打开下载目录", false, &colors)
                                    .on_click(cx.listener(|this, _, _window, cx| {
                                        this.reveal_downloaded_update(cx)
                                    })),
                            ),
                    ),
            ),
            UpdateUiState::Installing { version, .. } => update_card.child(
                div()
                    .text_size(px(12.5))
                    .text_color(colors.accent)
                    .child(format!("正在校验安装包签名并启动安装程序 v{version}…")),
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
                        .child("清理远程音频缓存、历史解密缓存与更新包缓存，不影响曲库、歌单、已下载文件与设置。"),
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
                .child("本地音乐文件仅在本机处理，不上传云端。"),
        );
        page = page.child(about);

        // Network & data explanation, legal documents, local data and report/complaint entries.
        let mut legal_card = self
            .card(&colors)
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child("网络与数据说明"),
            )
            .child(
                div()
                    .p(px(12.))
                    .rounded(px(RADIUS_MD))
                    .bg(colors.accent_soft)
                    .border_1()
                    .border_color(colors.accent_border)
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.accent)
                    .child(legal::DISCLAIMER),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child("• 不要求注册账号，不收集姓名、手机号、邮箱等身份信息，不嵌入广告、统计或崩溃上报 SDK，不提供遥测。")
                    .child("• 设置、曲库索引、歌单、收藏、历史、插件配置与授权仅保存在本机数据目录，不会上传。")
                    .child("• 默认不联网、不内置更新地址、默认不自动检查更新；配置 HTTPS 更新地址并启用后才会请求更新清单。")
                    .child("• 只有在您明确安装并启用插件后，插件才可能在授权范围内发起网络请求或读取您授权的目录。")
                    .child("• 举报、投诉与隐私请求请通过 GitHub Issues（github.com/yyn0210/tuneunseal/issues）联系运营者；安全漏洞请使用私有漏洞报告；详见《侵权投诉与举报指引》。"),
            );
        let mut legal_links = div().flex().flex_row().flex_wrap().gap(px(8.));
        for doc in LegalDoc::ALL {
            legal_links = legal_links.child(
                self.button(
                    format!("settings-legal-{}", doc.file_name()),
                    doc.title(),
                    false,
                    &colors,
                )
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.open_legal_doc(doc, cx)
                })),
            );
        }
        legal_card = legal_card.child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(small_label(
                    format!("法律文件 · {}", legal::legal_version_label()),
                    colors.muted,
                ))
                .child(legal_links),
        );
        page = page.child(legal_card);

        // Local data location and reset.
        let data_card = self
            .card(&colors)
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .child("本地数据"),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child(format!("数据目录：{}", self.store.data_dir().display())),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child(format!("缓存目录：{}", self.store.cache_dir().display())),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(colors.muted)
                    .child("清空本地数据将删除设置、曲库索引、歌单、收藏、历史、插件配置与授权及缓存，但不会删除磁盘上的音乐文件及数据目录下 downloads 文件夹中的已下载歌曲。"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(
                        self.button("settings-open-data-dir", "打开数据目录", false, &colors)
                            .on_click(cx.listener(|this, _, _window, cx| this.open_data_dir(cx))),
                    )
                    .child(
                        self.button("settings-clear-all-data", "清空本地数据并重置", false, &colors)
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.request_clear_all_data(cx)
                            })),
                    ),
            );
        page = page.child(data_card);

        // Report / complaint entry.
        page = page.child(
            self.card(&colors)
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text)
                        .child("举报与投诉"),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(colors.muted)
                        .child("如认为本应用仓库、发布包或文档侵犯您的合法权益，可复制投诉模板并填写后通过 GitHub Issues（标题注明“侵权投诉”）提交，或查看完整投诉处理指引。请勿在公开 issue 中粘贴身份证号、住址或签名等敏感个人信息。"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(
                            self.button("settings-copy-complaint-template", "复制投诉模板", false, &colors)
                                .on_click(cx.listener(|this, _, _window, cx| {
                                    this.copy_complaint_template(cx)
                                })),
                        )
                        .child(
                            self.button("settings-open-takedown", "查看投诉指引", false, &colors)
                                .on_click(cx.listener(|this, _, _window, cx| {
                                    this.open_legal_doc(LegalDoc::Takedown, cx)
                                })),
                        ),
                ),
        );

        // Plugin-declared settings sections.
        for (plugin_id, title) in self.plugin_ui_slots(UiPlacement::SettingsSection) {
            let Some(manifest) = self.plugin_manifest(&plugin_id) else {
                continue;
            };
            let Some(ui) = manifest.ui.as_ref() else {
                continue;
            };
            let mut card = self.card(&colors).child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text)
                            .child(title),
                    )
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(colors.elevated)
                            .text_size(px(10.5))
                            .text_color(colors.muted)
                            .child("插件"),
                    ),
            );
            if !manifest.description.trim().is_empty() {
                card = card.child(
                    div()
                        .text_size(px(12.))
                        .text_color(colors.muted)
                        .child(manifest.description.clone()),
                );
            }
            if let Some(form) = self.plugin_config_form(&manifest, cx) {
                card = card.child(form);
            }
            let has_actions = ui
                .page
                .as_ref()
                .is_some_and(|page_def| !page_def.actions.is_empty());
            if has_actions {
                let page_id = manifest.id.clone();
                card = card.child(
                    self.button(
                        format!("settings-plugin-open-{}", manifest.id),
                        "打开插件页面",
                        false,
                        &colors,
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.on_nav(View::PluginPage(page_id.clone()), window, cx)
                    })),
                );
            }
            page = page.child(card);
        }

        self.document_page(
            "page-settings",
            "page-settings-scroll",
            header,
            self.document_body().child(page),
            cx,
        )
    }
}
