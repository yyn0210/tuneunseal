//! Bottom player bar and right-side drawer (queue / lyrics / spectrum).

use crate::app::TuneUnsealApp;
use crate::state::*;
use crate::theme::ThemeColors;
use crate::views::chrome::{empty_state, placeholder_cover};
use crate::widgets::{icon, icon_button};
use gpui::{
    canvas, div, point, prelude::*, px, quad, size, transparent_black, AnyElement, Bounds, Context,
    Div, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Window,
};
use std::cell::Cell;
use std::rc::Rc;
use tuneunseal_core::PlayMode;

pub fn ratio_from_x(x: Pixels, bounds: Bounds<Pixels>) -> f32 {
    let left = f32::from(bounds.left());
    let width = f32::from(bounds.size.width).max(1.0);
    ((f32::from(x) - left) / width).clamp(0.0, 1.0)
}

fn draw_slider(bounds: Bounds<Pixels>, ratio: f32, colors: &ThemeColors, window: &mut Window) {
    let ratio = if ratio.is_finite() { ratio.clamp(0.0, 1.0) } else { 0.0 };
    let left = f32::from(bounds.left());
    let top = f32::from(bounds.top());
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    let rail_y = top + (height - 4.0) / 2.0;
    let rail = Bounds::new(point(px(left), px(rail_y)), size(px(width), px(4.)));
    window.paint_quad(quad(rail, px(2.), colors.border, px(0.), transparent_black(), Default::default()));
    if ratio > 0.0 {
        let fill = Bounds::new(point(px(left), px(rail_y)), size(px((width * ratio).max(2.0)), px(4.)));
        window.paint_quad(quad(fill, px(2.), colors.accent, px(0.), transparent_black(), Default::default()));
    }
    let knob_center = left + width * ratio;
    let knob = Bounds::new(
        point(px(knob_center - 6.0), px(top + (height - 12.0) / 2.0)),
        size(px(12.), px(12.)),
    );
    window.paint_quad(quad(knob, px(6.), colors.accent, px(0.), transparent_black(), Default::default()));
}

pub(crate) fn slider_canvas(
    ratio: f32,
    colors: ThemeColors,
    cell: Rc<Cell<Option<Bounds<Pixels>>>>,
) -> impl IntoElement {
    canvas(
        move |bounds, _, _| {
            cell.set(Some(bounds));
        },
        move |bounds, _, window, _| {
            draw_slider(bounds, ratio, &colors, window);
        },
    )
    .size_full()
}

impl TuneUnsealApp {
    pub fn render_player_bar(&self, cx: &mut Context<Self>) -> Div {
        let colors = self.colors();
        let snapshot = &self.snapshot;
        let current = snapshot.current.clone();
        let playing = snapshot.is_playing;
        let has_track = current.is_some();

        // ---- left: track info ----
        let left = match current {
            Some(cur) => {
                let track = self.library.tracks.iter().find(|t| t.id == cur.id).cloned();
                let cover = match &track {
                    Some(t) => self.track_cover(t, 56.),
                    None => placeholder_cover(&cur.title, 56., &colors),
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
                let mut block = div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(12.))
                    .w(px(300.))
                    .child(cover)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(px(14.))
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
                    );
                if cur.source_label.is_none() {
                    let track_id = cur.id.clone();
                    let is_fav = self.favorites.contains(&cur.id);
                    block = block.child(
                        icon_button(
                            "player-favorite",
                            if is_fav { "heart-filled" } else { "heart" },
                            18.,
                            if is_fav { colors.accent } else { colors.muted },
                            colors.hover,
                            6.,
                        )
                        .on_click(cx.listener(move |this, _, _window, cx| {
                            this.toggle_favorite(&track_id, cx)
                        })),
                    );
                }
                block
            }
            None => div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(12.))
                .w(px(300.))
                .child(placeholder_cover("未在播放", 56., &colors))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(14.))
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
        };

        // ---- center: controls + progress ----
        let mode_icon = match snapshot.mode {
            PlayMode::Sequential => "repeat",
            PlayMode::RepeatAll => "repeat",
            PlayMode::RepeatOne => "repeat-one",
            PlayMode::Shuffle => "shuffle",
        };
        let mode_color = if snapshot.mode == PlayMode::Sequential {
            colors.muted
        } else {
            colors.accent
        };
        let play_button = div()
            .id("player-play")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(42.))
            .rounded(px(21.))
            .cursor_pointer()
            .bg(if has_track { colors.accent } else { colors.elevated })
            .hover(move |s| s.bg(if has_track { colors.accent_hover } else { colors.hover }))
            .child(icon(
                if playing { "pause" } else { "play" },
                19.,
                if has_track { colors.on_accent } else { colors.muted },
            ))
            .on_click(cx.listener(|this, _, _window, cx| {
                this.toggle_playback();
                cx.notify();
            }));

        let controls = div()
            .flex()
            .items_center()
            .gap(px(14.))
            .child(
                icon_button("player-mode", mode_icon, 18., mode_color, colors.hover, 6.)
                    .on_click(cx.listener(|this, _, _window, cx| this.cycle_play_mode(cx))),
            )
            .child(
                icon_button("player-prev", "prev", 20., colors.text, colors.hover, 6.)
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.engine_previous();
                        cx.notify();
                    })),
            )
            .child(play_button)
            .child(
                icon_button("player-next", "next", 20., colors.text, colors.hover, 6.)
                    .on_click(cx.listener(|this, _, _window, cx| {
                        this.engine_next();
                        cx.notify();
                    })),
            );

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
        let progress = div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.))
            .px(px(28.))
            .child(
                div()
                    .w(px(44.))
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child(format_duration(snapshot.position)),
            )
            .child(
                div()
                    .id("player-progress")
                    .flex()
                    .flex_1()
                    .min_w(px(0.))
                    .h(px(20.))
                    .cursor_pointer()
                    .child(slider_canvas(ratio, colors, cell_canvas))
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
                    .w(px(44.))
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child(format_duration(snapshot.duration)),
            );

        let center = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.))
            .items_center()
            .gap(px(4.))
            .child(controls)
            .child(progress);

        // ---- right: EQ / volume / drawer toggles ----
        let muted = self.settings.muted;
        let volume = self.settings.volume;
        let volume_cell = Rc::new(Cell::new(None));
        let vol_canvas = volume_cell.clone();
        let vol_down = volume_cell.clone();
        let vol_move = volume_cell.clone();
        let volume_slider = div()
            .id("player-volume-slider")
            .flex()
            .flex_none()
            .items_center()
            .w(px(88.))
            .h(px(20.))
            .cursor_pointer()
            .child(slider_canvas(volume, colors, vol_canvas))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                    if let Some(bounds) = vol_down.get() {
                        this.set_volume(ratio_from_x(event.position.x, bounds));
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _window, cx| {
                if event.dragging() {
                    if let Some(bounds) = vol_move.get() {
                        this.set_volume(ratio_from_x(event.position.x, bounds));
                        cx.notify();
                    }
                }
            }));

        let drawer_btn = |id: &'static str, tab: DrawerTab, icon_name: &'static str, active: bool| {
            icon_button(
                id,
                icon_name,
                18.,
                if active { colors.accent } else { colors.text },
                colors.hover,
                6.,
            )
            .on_click(cx.listener(move |this, _, _window, cx| this.toggle_drawer(tab, cx)))
        };

        let speed = self.settings.playback_speed;
        let speed_label = tuneunseal_core::playback_speed_label(speed);
        let speed_active = (speed - 1.0).abs() > 0.001;
        let speed_button = div()
            .id("player-speed")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(28.))
            .px(px(7.))
            .rounded(px(7.))
            .cursor_pointer()
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if speed_active { colors.accent } else { colors.text })
            .hover(move |s| s.bg(colors.hover))
            .child(speed_label)
            .on_click(cx.listener(|this, _, window, cx| this.open_speed_modal(window, cx)));

        let sleep_active = snapshot.sleep_remaining_ms.is_some() || snapshot.sleep_after_current;
        let sleep_label = sleep_timer_label(snapshot.sleep_remaining_ms, snapshot.sleep_after_current);
        let sleep_button = div()
            .id("player-sleep")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(28.))
            .px(px(7.))
            .rounded(px(7.))
            .cursor_pointer()
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if sleep_active { colors.accent } else { colors.text })
            .hover(move |s| s.bg(colors.hover))
            .child(sleep_label)
            .on_click(cx.listener(|this, _, window, cx| this.open_sleep_modal(window, cx)));

        let right = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .child(speed_button)
            .child(sleep_button)
            .child(
                icon_button(
                    "player-eq",
                    "sliders",
                    18.,
                    if self.view == View::Equalizer {
                        colors.accent
                    } else {
                        colors.text
                    },
                    colors.hover,
                    6.,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.on_nav(View::Equalizer, window, cx)
                })),
            )
            .child(
                icon_button(
                    "player-mute",
                    if muted || volume <= 0.001 { "volume-x" } else { "volume" },
                    18.,
                    colors.text,
                    colors.hover,
                    6.,
                )
                .on_click(cx.listener(|this, _, _window, cx| this.toggle_mute(cx))),
            )
            .child(volume_slider)
            .child(drawer_btn(
                "player-lyrics",
                DrawerTab::Lyrics,
                "lyrics",
                self.drawer == Some(DrawerTab::Lyrics),
            ))
            .child(drawer_btn(
                "player-spectrum",
                DrawerTab::Spectrum,
                "spectrum",
                self.drawer == Some(DrawerTab::Spectrum),
            ))
            .child(drawer_btn(
                "player-queue",
                DrawerTab::Queue,
                "queue",
                self.drawer == Some(DrawerTab::Queue),
            ))
            .child(
                icon_button("player-mini", "mini-player", 18., colors.text, colors.hover, 6.)
                    .aria_label("迷你播放器")
                    .on_click(cx.listener(|this, _, window, cx| this.enter_mini(window, cx))),
            );

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(92.))
            .px(px(16.))
            .bg(colors.sidebar)
            .border_t_1()
            .border_color(colors.border)
            .child(left)
            .child(center)
            .child(right)
    }

    pub fn render_mini_player(&self, window: &gpui::Window, cx: &mut Context<Self>) -> Div {
        let colors = self.colors();
        let snapshot = &self.snapshot;
        let current = snapshot.current.clone();
        let playing = snapshot.is_playing;
        let has_track = current.is_some();

        let track_row = match current {
            Some(cur) => {
                let track = self.library.tracks.iter().find(|t| t.id == cur.id).cloned();
                let cover = match &track {
                    Some(t) => self.track_cover(t, 64.),
                    None => placeholder_cover(&cur.title, 64., &colors),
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
                let mut row = div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(12.))
                    .child(cover)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .flex_1()
                            .min_w(px(0.))
                            .child(
                                div()
                                    .text_size(px(15.))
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
                    );
                if cur.source_label.is_none() {
                    let track_id = cur.id.clone();
                    let is_fav = self.favorites.contains(&cur.id);
                    row = row.child(
                        icon_button(
                            "mini-favorite",
                            if is_fav { "heart-filled" } else { "heart" },
                            18.,
                            if is_fav { colors.accent } else { colors.muted },
                            colors.hover,
                            6.,
                        )
                        .aria_label(if is_fav { "取消收藏" } else { "收藏" })
                        .on_click(cx.listener(move |this, _, _window, cx| {
                            this.toggle_favorite(&track_id, cx)
                        })),
                    );
                }
                row
            }
            None => div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(12.))
                .child(placeholder_cover("未在播放", 64., &colors))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .text_size(px(15.))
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
        };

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
        let progress = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(px(20.))
            .child(
                div()
                    .w(px(36.))
                    .text_size(px(11.))
                    .text_color(colors.muted)
                    .child(format_duration(snapshot.position)),
            )
            .child(
                div()
                    .id("mini-progress")
                    .flex()
                    .flex_1()
                    .min_w(px(0.))
                    .h(px(20.))
                    .cursor_pointer()
                    .child(slider_canvas(ratio, colors, cell_canvas))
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
                    .w(px(36.))
                    .text_size(px(11.))
                    .text_color(colors.muted)
                    .child(format_duration(snapshot.duration)),
            );

        let mode_icon = match snapshot.mode {
            PlayMode::Sequential => "repeat",
            PlayMode::RepeatAll => "repeat",
            PlayMode::RepeatOne => "repeat-one",
            PlayMode::Shuffle => "shuffle",
        };
        let mode_color = if snapshot.mode == PlayMode::Sequential {
            colors.muted
        } else {
            colors.accent
        };
        let play_button = div()
            .id("mini-play")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(38.))
            .rounded(px(19.))
            .cursor_pointer()
            .bg(if has_track { colors.accent } else { colors.elevated })
            .hover(move |s| s.bg(if has_track { colors.accent_hover } else { colors.hover }))
            .aria_label(if playing { "暂停" } else { "播放" })
            .child(icon(
                if playing { "pause" } else { "play" },
                17.,
                if has_track { colors.on_accent } else { colors.muted },
            ))
            .on_click(cx.listener(|this, _, _window, cx| {
                this.toggle_playback();
                cx.notify();
            }));

        let muted = self.settings.muted;
        let volume = self.settings.volume;
        let volume_cell = Rc::new(Cell::new(None));
        let vol_canvas = volume_cell.clone();
        let vol_down = volume_cell.clone();
        let vol_move = volume_cell.clone();
        let volume_slider = div()
            .id("mini-volume-slider")
            .flex()
            .flex_none()
            .items_center()
            .w(px(72.))
            .h(px(20.))
            .cursor_pointer()
            .child(slider_canvas(volume, colors, vol_canvas))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                    if let Some(bounds) = vol_down.get() {
                        this.set_volume(ratio_from_x(event.position.x, bounds));
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _window, cx| {
                if event.dragging() {
                    if let Some(bounds) = vol_move.get() {
                        this.set_volume(ratio_from_x(event.position.x, bounds));
                        cx.notify();
                    }
                }
            }));

        let controls = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(42.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        icon_button("mini-mode", mode_icon, 17., mode_color, colors.hover, 5.)
                            .aria_label("切换播放模式")
                            .on_click(cx.listener(|this, _, _window, cx| this.cycle_play_mode(cx))),
                    )
                    .child(
                        icon_button("mini-prev", "prev", 18., colors.text, colors.hover, 5.)
                            .aria_label("上一曲")
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.engine_previous();
                                cx.notify();
                            })),
                    )
                    .child(play_button)
                    .child(
                        icon_button("mini-next", "next", 18., colors.text, colors.hover, 5.)
                            .aria_label("下一曲")
                            .on_click(cx.listener(|this, _, _window, cx| {
                                this.engine_next();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        icon_button(
                            "mini-mute",
                            if muted || volume <= 0.001 { "volume-x" } else { "volume" },
                            17.,
                            colors.text,
                            colors.hover,
                            5.,
                        )
                        .aria_label(if muted || volume <= 0.001 { "取消静音" } else { "静音" })
                        .on_click(cx.listener(|this, _, _window, cx| this.toggle_mute(cx))),
                    )
                    .child(volume_slider),
            );

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .child(self.render_mini_title_bar(window, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .gap(px(6.))
                    .px(px(14.))
                    .py(px(10.))
                    .child(track_row)
                    .child(progress)
                    .child(controls),
            )
    }

    pub fn render_drawer(&self, tab: DrawerTab, cx: &mut Context<Self>) -> Div {
        let colors = self.colors();
        let mut header = div().flex().items_center().gap(px(4.));
        for (candidate, label) in [
            (DrawerTab::Queue, "队列"),
            (DrawerTab::Lyrics, "歌词"),
            (DrawerTab::Spectrum, "频谱"),
        ] {
            let active = tab == candidate;
            header = header.child(
                div()
                    .id(format!("drawer-tab-{}", label))
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .text_color(if active { colors.accent } else { colors.muted })
                    .when(!active, |s| s.hover(move |s| s.bg(colors.hover)))
                    .when(active, |s| s.bg(colors.accent_soft))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.drawer = Some(candidate);
                        cx.notify();
                    })),
            );
        }
        header = header.child(div().flex_1());
        if tab == DrawerTab::Lyrics {
            header = header.child(
                div()
                    .id("drawer-lyrics-immersive")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(4.))
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .text_color(colors.text)
                    .hover(move |s| s.bg(colors.hover))
                    .aria_label("进入沉浸歌词")
                    .child(icon("lyrics", 13., colors.accent))
                    .child("沉浸歌词")
                    .on_click(cx.listener(|this, _, window, cx| this.enter_immersive_lyrics(window, cx))),
            );
        }
        header = header.child(
            icon_button("drawer-close", "close", 14., colors.muted, colors.hover, 4.)
                .on_click(cx.listener(|this, _, _window, cx| this.close_drawer(cx))),
        );

        let body: AnyElement = match tab {
            DrawerTab::Queue => self.render_queue_drawer(cx),
            DrawerTab::Lyrics => self.render_lyrics_drawer(cx),
            DrawerTab::Spectrum => self.render_spectrum_drawer(cx).into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(300.))
            .h_full()
            .min_h(px(0.))
            .gap(px(10.))
            .px(px(12.))
            .py(px(14.))
            .bg(colors.sidebar)
            .border_l_1()
            .border_color(colors.border)
            .child(header)
            .child(body)
    }

    fn render_queue_drawer(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        if self.queue_items.is_empty() {
            return empty_state("queue", "播放队列为空", "从曲库选择歌曲开始播放", &colors)
                .into_any_element();
        }
        let current_index = self.snapshot.queue_index;
        let header_row = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .px(px(4.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child(format!("共 {} 首", self.queue_items.len())),
            )
            .child(
                div()
                    .id("queue-clear")
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .hover(move |s| s.bg(colors.hover))
                    .child("清空")
                    .on_click(cx.listener(|this, _, _window, cx| this.clear_queue(cx))),
            );
        let mut list = div()
            .id("queue-scroll")
            .flex()
            .flex_col()
            .gap(px(2.))
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll();
        for (index, item) in self.queue_items.iter().enumerate() {
            let active = current_index == Some(index);
            let artist = if item.artist.is_empty() {
                "未知歌手".to_string()
            } else {
                item.artist.clone()
            };
            let row = div()
                .id(format!("queue-item-{index}"))
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(8.))
                .py(px(8.))
                .rounded(px(8.))
                .when(active, |s| s.bg(colors.accent_soft))
                .when(!active, |s| s.hover(move |s| s.bg(colors.hover)))
                .child(
                    div()
                        .id(format!("queue-item-main-{index}"))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .flex_1()
                        .min_w(px(0.))
                        .cursor_pointer()
                        .child(
                            div()
                                .w(px(20.))
                                .flex_none()
                                .text_size(px(12.))
                                .text_color(if active { colors.accent } else { colors.muted })
                                .child(if active {
                                    "▶".to_string()
                                } else {
                                    format!("{}", index + 1)
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w(px(0.))
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(if active { colors.accent } else { colors.text })
                                        .truncate()
                                        .child(item.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(colors.muted)
                                        .truncate()
                                        .child(artist),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, _window, cx| {
                            this.jump_to_queue_index(index, cx)
                        })),
                )
                .child(
                    icon_button(
                        format!("queue-remove-{index}"),
                        "close",
                        13.,
                        colors.muted,
                        colors.hover,
                        4.,
                    )
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.remove_queue_item(index, cx)
                    })),
                );
            list = list.child(row);
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .flex_1()
            .min_h(px(0.))
            .child(header_row)
            .child(list)
            .into_any_element()
    }

    fn render_lyrics_drawer(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        let current_id = self.snapshot.current.as_ref().map(|c| c.id.clone());
        let lyrics_text = current_id.as_ref().and_then(|id| {
            self.library
                .tracks
                .iter()
                .find(|t| &t.id == id)
                .and_then(|t| t.lyrics.clone())
        });
        let Some(text) = lyrics_text else {
            return empty_state("lyrics", "暂无歌词", "当前歌曲没有可显示的歌词", &colors)
                .into_any_element();
        };
        let parsed = tuneunseal_core::lyrics::Lyrics::parse(&text);
        if parsed.is_empty() {
            return empty_state("lyrics", "暂无歌词", "歌词不含时间标签或为空", &colors)
                .into_any_element();
        }
        let position_ms = self.snapshot.position.as_millis() as u64;
        let offset = self.current_lyric_offset();
        let active = parsed.active_line_at_with_offset(position_ms, offset);
        if active != self.lyrics_last_active.get() {
            self.lyrics_last_active.set(active);
            if let Some(index) = active {
                self.lyrics_scroll.scroll_to_item(index);
            }
        }
        let offset_btn = |id: &'static str, label: &'static str, delta: i64| {
            div()
                .id(id)
                .px(px(7.))
                .py(px(4.))
                .rounded(px(6.))
                .bg(colors.elevated)
                .cursor_pointer()
                .text_size(px(11.5))
                .text_color(colors.text)
                .hover(move |s| s.bg(colors.hover))
                .child(label)
                .on_click(cx.listener(move |this, _, _window, cx| {
                    this.adjust_lyric_offset(delta, cx)
                }))
        };
        let controls = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(4.))
            .child(offset_btn("lyrics-offset-earlier", "提前 0.5s", -500))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(if offset == 0 { colors.muted } else { colors.accent })
                    .child(lyric_offset_label(offset)),
            )
            .child(offset_btn("lyrics-offset-later", "延后 0.5s", 500))
            .child(
                div()
                    .id("lyrics-offset-reset")
                    .px(px(7.))
                    .py(px(4.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .text_color(colors.muted)
                    .hover(move |s| s.bg(colors.hover))
                    .child("重置")
                    .on_click(cx.listener(|this, _, _window, cx| this.reset_lyric_offset(cx))),
            );
        let mut list = div()
            .id("lyrics-scroll")
            .flex()
            .flex_col()
            .gap(px(6.))
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .track_scroll(&self.lyrics_scroll);
        for (index, line) in parsed.lines.iter().enumerate() {
            let is_active = active == Some(index);
            let timestamp_ms = line.timestamp_ms;
            list = list.child(
                div()
                    .id(format!("lyric-line-{index}"))
                    .w_full()
                    .px(px(8.))
                    .py(px(4.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(colors.hover))
                    .text_size(px(if is_active { 15. } else { 13. }))
                    .text_color(if is_active { colors.accent } else { colors.muted })
                    .font_weight(if is_active {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(line.text.clone())
                    .on_click(cx.listener(move |this, _, _window, cx| {
                        this.seek_to_lyric(timestamp_ms, cx)
                    })),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .flex_1()
            .min_h(px(0.))
            .child(controls)
            .child(list)
            .into_any_element()
    }

    fn render_spectrum_drawer(&self, cx: &mut Context<Self>) -> Div {
        let colors = self.colors();
        let _ = cx;
        let values = self.spectrum;
        let playing = self.snapshot.is_playing;
        let max = values.iter().cloned().fold(0.0f32, f32::max);
        let mut bars = div()
            .flex()
            .items_end()
            .justify_center()
            .gap(px(3.))
            .h(px(190.))
            .w_full()
            .px(px(4.));
        for value in values {
            let value = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
            let height = 4.0 + value * 160.0;
            let active = playing && value > 0.02;
            bars = bars.child(
                div()
                    .w(px(5.))
                    .h(px(height))
                    .rounded(px(2.))
                    .bg(if active { colors.accent } else { colors.border }),
            );
        }
        let mut panel = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .flex_1()
            .min_h(px(0.))
            .items_center()
            .justify_center()
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child("实时频谱 · 32 频段"),
            )
            .child(bars)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .w_full()
                    .px(px(4.))
                    .text_size(px(11.))
                    .text_color(colors.muted)
                    .child("30 Hz")
                    .child("16 kHz"),
            );
        if !playing || max <= 0.001 {
            panel = panel.child(
                div()
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child("播放歌曲后显示实时频谱"),
            );
        }
        panel
    }
}
