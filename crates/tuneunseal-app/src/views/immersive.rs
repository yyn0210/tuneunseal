//! Full-window immersive lyrics page with offset controls and compact playback bar.

use crate::app::TuneUnsealApp;
use crate::state::*;
use crate::theme::ThemeColors;
use crate::views::chrome::{empty_state, placeholder_cover};
use crate::views::player::{ratio_from_x, slider_canvas};
use crate::widgets::{icon, icon_button};
use gpui::{
    div, point, prelude::*, px, AnyElement, Context, Div, FontWeight, MouseButton, MouseDownEvent,
    MouseMoveEvent, Window,
};
use std::cell::Cell;
use std::rc::Rc;

impl TuneUnsealApp {
    fn center_immersive_lyric(&self, index: usize) -> bool {
        let handle = &self.immersive_scroll;
        let Some(item_bounds) = handle.bounds_for_item(index) else {
            return false;
        };
        let viewport = handle.bounds();
        if f32::from(viewport.size.height) <= 1.0 || f32::from(item_bounds.size.height) <= 1.0 {
            return false;
        }
        let desired = lyric_center_scroll_offset(
            f32::from(viewport.center().y),
            f32::from(item_bounds.center().y),
        );
        let max_scroll = f32::from(handle.max_offset().y);
        let offset_y = clamp_scroll_offset_y(desired, max_scroll);
        let offset_x = handle.offset().x;
        handle.set_offset(point(offset_x, px(offset_y)));
        true
    }

    fn render_immersive_track_header(&self, colors: &ThemeColors) -> Div {
        let current = self.snapshot.current.clone();
        match current {
            Some(cur) => {
                let track = self.library.tracks.iter().find(|t| t.id == cur.id).cloned();
                let cover = match &track {
                    Some(t) => self.track_cover(t, 44.),
                    None => placeholder_cover(&cur.title, 44., colors),
                };
                let display_title = track
                    .as_ref()
                    .map(|t| t.title.clone())
                    .unwrap_or_else(|| cur.title.clone());
                let display_artist = track
                    .as_ref()
                    .map(|t| t.artist.clone())
                    .unwrap_or_else(|| cur.artist.clone());
                let artist_line = match &cur.source_label {
                    Some(source) => {
                        if display_artist.is_empty() {
                            source.clone()
                        } else {
                            format!("{} · {}", display_artist, source)
                        }
                    }
                    None => {
                        if display_artist.is_empty() {
                            "未知歌手".to_string()
                        } else {
                            display_artist
                        }
                    }
                };
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(12.))
                    .child(cover)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .min_w(px(0.))
                            .flex_1()
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors.text)
                                    .truncate()
                                    .child(display_title),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(colors.muted)
                                    .truncate()
                                    .child(artist_line),
                            ),
                    )
            }
            None => div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(12.))
                .child(placeholder_cover("未在播放", 44., colors))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .min_w(px(0.))
                        .flex_1()
                        .child(
                            div()
                                .text_size(px(16.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(colors.text)
                                .child("未在播放"),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(colors.muted)
                                .child("选择一首歌曲开始播放"),
                        ),
                ),
        }
    }

    fn render_immersive_progress(&self, colors: &ThemeColors, cx: &mut Context<Self>) -> Div {
        let snapshot = &self.snapshot;
        let duration_ms = snapshot.duration.as_millis() as f32;
        let position_ms = snapshot.position.as_millis() as f32;
        let ratio = if duration_ms > 0.0 {
            (position_ms / duration_ms).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let progress_cell = Rc::new(Cell::new(None));
        let cell_canvas = progress_cell.clone();
        let cell_down = progress_cell.clone();
        let cell_move = progress_cell.clone();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .w(px(320.))
            .child(
                div()
                    .w(px(42.))
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child(format_duration(snapshot.position)),
            )
            .child(
                div()
                    .id("immersive-progress")
                    .flex()
                    .flex_1()
                    .min_w(px(0.))
                    .h(px(20.))
                    .cursor_pointer()
                    .child(slider_canvas(ratio, *colors, cell_canvas))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                            if let Some(bounds) = cell_down.get() {
                                this.seek_ratio(ratio_from_x(event.position.x, bounds));
                                cx.notify();
                            }
                        }),
                    )
                    .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _window, cx| {
                        if event.dragging() {
                            if let Some(bounds) = cell_move.get() {
                                this.seek_ratio(ratio_from_x(event.position.x, bounds));
                                cx.notify();
                            }
                        }
                    })),
            )
            .child(
                div()
                    .w(px(42.))
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child(format_duration(snapshot.duration)),
            )
    }

    pub fn render_immersive_lyrics(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let colors = self.colors();
        let offset = self.current_lyric_offset();
        let offset_btn = |id: &'static str, label: &'static str, delta: i64| {
            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .px(px(10.))
                .py(px(6.))
                .rounded(px(7.))
                .bg(colors.elevated)
                .cursor_pointer()
                .text_size(px(12.))
                .text_color(colors.text)
                .hover(move |s| s.bg(colors.hover))
                .aria_label(label)
                .child(label)
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.adjust_lyric_offset(delta, cx)
                }))
        };
        let offset_controls = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .child(offset_btn("immersive-offset-earlier", "提前 0.5s", -500))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(if offset == 0 { colors.muted } else { colors.accent })
                    .child(lyric_offset_label(offset)),
            )
            .child(offset_btn("immersive-offset-later", "延后 0.5s", 500))
            .child(
                div()
                    .id("immersive-offset-reset")
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .hover(move |s| s.bg(colors.hover))
                    .aria_label("重置歌词偏移")
                    .child("重置")
                    .on_click(cx.listener(|this, _, _window, cx| this.reset_lyric_offset(cx))),
            );

        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .px(px(32.))
            .pt(px(14.))
            .pb(px(8.))
            .child(self.render_immersive_track_header(&colors))
            .child(div().flex_1())
            .child(offset_controls);

        let current_id = self.snapshot.current.as_ref().map(|c| c.id.clone());
        let lyrics_text = current_id.as_ref().and_then(|id| {
            self.library
                .tracks
                .iter()
                .find(|t| &t.id == id)
                .and_then(|t| t.lyrics.clone())
        });
        let parsed = lyrics_text
            .as_deref()
            .map(tuneunseal_core::lyrics::Lyrics::parse)
            .filter(|parsed| !parsed.is_empty());

        let lyrics_area: AnyElement = match parsed {
            None => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .child(empty_state(
                    "lyrics",
                    "暂无歌词",
                    "当前歌曲没有可显示的歌词或无时间标签",
                    &colors,
                ))
                .into_any_element(),
            Some(parsed) => {
                let position_ms = self.snapshot.position.as_millis() as u64;
                let active = parsed.active_line_at_with_offset(position_ms, offset);
                if active != self.immersive_last_active.get() {
                    self.immersive_last_active.set(active);
                    if active.is_some() {
                        self.immersive_center_pending.set(true);
                        // Render one more frame so item bounds reflect the new
                        // active font size before centering it.
                        cx.notify();
                    } else {
                        self.immersive_center_pending.set(false);
                    }
                } else if self.immersive_center_pending.get() {
                    match active {
                        Some(index) => {
                            if !self.center_immersive_lyric(index) {
                                self.immersive_scroll.scroll_to_item(index);
                            }
                            self.immersive_center_pending.set(false);
                        }
                        None => self.immersive_center_pending.set(false),
                    }
                }
                let mut list = div()
                    .id("immersive-lyrics-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .track_scroll(&self.immersive_scroll)
                    .px(px(48.))
                    .pt(px(230.))
                    .pb(px(260.));
                for (index, line) in parsed.lines.iter().enumerate() {
                    let emphasis = lyric_line_emphasis(index, active);
                    let is_active = emphasis == LyricLineEmphasis::Active;
                    let font_size = lyric_line_font_size(emphasis);
                    let (color, weight) = match emphasis {
                        LyricLineEmphasis::Active => (colors.accent, FontWeight::SEMIBOLD),
                        LyricLineEmphasis::Adjacent => (colors.text, FontWeight::NORMAL),
                        LyricLineEmphasis::Distant => (colors.muted, FontWeight::NORMAL),
                    };
                    let timestamp_ms = line.timestamp_ms;
                    let mut row = div()
                        .id(format!("immersive-lyric-line-{index}"))
                        .flex()
                        .flex_none()
                        .w_full()
                        .items_center()
                        .justify_center()
                        .px(px(12.))
                        .py(px(if is_active { 12. } else { 8. }))
                        .rounded(px(10.))
                        .cursor_pointer()
                        .hover(move |s| s.bg(colors.hover));
                    if is_active {
                        row = row.bg(colors.accent_soft);
                    }
                    row = row
                        .child(
                            div()
                                .max_w(px(900.))
                                .text_size(px(font_size))
                                .font_weight(weight)
                                .text_color(color)
                                .child(line.text.clone()),
                        )
                        .on_click(cx.listener(move |this, _, _window, cx| {
                            this.seek_to_lyric(timestamp_ms, cx)
                        }));
                    list = list.child(row);
                }
                list.into_any_element()
            }
        };

        let snapshot = &self.snapshot;
        let playing = snapshot.is_playing;
        let has_track = snapshot.current.is_some();
        let play_button = div()
            .id("immersive-play")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(40.))
            .rounded(px(20.))
            .cursor_pointer()
            .bg(if has_track { colors.accent } else { colors.elevated })
            .hover(move |s| s.bg(if has_track { colors.accent_hover } else { colors.hover }))
            .aria_label(if playing { "暂停" } else { "播放" })
            .child(icon(
                if playing { "pause" } else { "play" },
                18.,
                if has_track { colors.on_accent } else { colors.muted },
            ))
            .on_click(cx.listener(|this, _, _window, cx| {
                this.toggle_playback();
                cx.notify();
            }));
        let controls = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .child(
                icon_button("immersive-prev", "prev", 19., colors.text, colors.hover, 6.)
                    .aria_label("上一曲")
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.engine_previous();
                        cx.notify();
                    })),
            )
            .child(play_button)
            .child(
                icon_button("immersive-next", "next", 19., colors.text, colors.hover, 6.)
                    .aria_label("下一曲")
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.engine_next();
                        cx.notify();
                    })),
            );
        let exit_button = div()
            .id("immersive-exit")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(8.))
            .bg(colors.elevated)
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(colors.text)
            .hover(move |s| s.bg(colors.hover))
            .aria_label("退出沉浸歌词")
            .child(icon("chevron-down", 14., colors.muted))
            .child("退出")
            .on_click(cx.listener(|this, _, window, cx| this.exit_immersive_lyrics(window, cx)));
        let bottom = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(76.))
            .px(px(28.))
            .bg(colors.sidebar)
            .border_t_1()
            .border_color(colors.border)
            .child(div().flex().items_center().w(px(120.)).child(exit_button))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(px(0.))
                    .items_center()
                    .justify_center()
                    .gap(px(18.))
                    .child(controls)
                    .child(self.render_immersive_progress(&colors, cx)),
            )
            .child(div().w(px(120.)));

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .child(self.render_immersive_title_bar(window, cx))
            .child(header)
            .child(lyrics_area)
            .child(bottom)
    }
}
