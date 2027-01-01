//! Bottom player bar and right-side drawer (queue / lyrics / spectrum).

use crate::app::TuneUnsealApp;
use crate::state::*;
use crate::theme::*;
use crate::views::chrome::{placeholder_cover, scroll_empty_state};
use crate::widgets::{icon, icon_button};
use gpui::{
    canvas, div, point, prelude::*, px, quad, size, transparent_black, AnyElement, Bounds,
    Context, Div, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Rgba,
    ScrollEvent, Stateful, Window,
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

/// Slim player-bar slider: 3px rail, accent fill and a white round knob that
/// stays inside the rail bounds at 0% and 100%.
fn draw_player_slider(
    bounds: Bounds<Pixels>,
    ratio: f32,
    colors: &ThemeColors,
    show_knob: bool,
    window: &mut Window,
) {
    let ratio = if ratio.is_finite() { ratio.clamp(0.0, 1.0) } else { 0.0 };
    let left = f32::from(bounds.left());
    let top = f32::from(bounds.top());
    let width = f32::from(bounds.size.width).max(1.0);
    let height = f32::from(bounds.size.height);
    let rail_height = 3.0;
    let rail_y = top + (height - rail_height) / 2.0;
    let rail = Bounds::new(point(px(left), px(rail_y)), size(px(width), px(rail_height)));
    window.paint_quad(quad(rail, px(1.5), colors.border, px(0.), transparent_black(), Default::default()));
    if ratio > 0.0 {
        let fill_width = (width * ratio).max(3.0).min(width);
        let fill = Bounds::new(
            point(px(left), px(rail_y)),
            size(px(fill_width), px(rail_height)),
        );
        window.paint_quad(quad(fill, px(1.5), colors.accent, px(0.), transparent_black(), Default::default()));
    }
    if show_knob {
        let knob_size = 10.0;
        let knob_left = (left + width * ratio - knob_size / 2.0).clamp(left, left + width - knob_size);
        let knob = Bounds::new(
            point(px(knob_left), px(top + (height - knob_size) / 2.0)),
            size(px(knob_size), px(knob_size)),
        );
        window.paint_quad(quad(
            knob,
            px(knob_size / 2.0),
            colors.knob,
            px(1.),
            colors.border,
            Default::default(),
        ));
    }
}

fn player_slider_canvas(
    ratio: f32,
    colors: ThemeColors,
    cell: Rc<Cell<Option<Bounds<Pixels>>>>,
    show_knob: bool,
) -> impl IntoElement {
    canvas(
        move |bounds, _, _| {
            cell.set(Some(bounds));
        },
        move |bounds, _, window, _| {
            draw_player_slider(bounds, ratio, &colors, show_knob, window);
        },
    )
    .size_full()
}

/// Unified player-bar icon button with hover and pressed feedback.
fn player_icon_button(
    id: &'static str,
    name: &'static str,
    size: f32,
    color: Rgba,
    colors: &ThemeColors,
    pad: f32,
) -> Stateful<Div> {
    let hover = colors.hover;
    let pressed = colors.border;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .p(px(pad))
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
        .child(icon(name, size, color))
}

impl TuneUnsealApp {
    pub fn render_player_bar(&self, window: &gpui::Window, cx: &mut Context<Self>) -> Div {
        let colors = self.colors();
        let metrics = player_bar_metrics(f32::from(window.viewport_size().width));
        let snapshot = &self.snapshot;
        let current = snapshot.current.clone();
        let playing = snapshot.is_playing;
        let has_track = current.is_some();

        // ---- left: track info ----
        let left = match current {
            Some(cur) => {
                let track = self.library.tracks.iter().find(|t| t.id == cur.id).cloned();
                let cover = match &track {
                    Some(t) => self.track_cover(t, 50.),
                    None => placeholder_cover(&cur.title, 50., &colors),
                };
                let display_title = track
                    .as_ref()
                    .map(|t| t.title.clone())
                    .unwrap_or_else(|| cur.title.clone());
                let display_artist = track
                    .as_ref()
                    .map(|t| t.artist.clone())
                    .unwrap_or_else(|| cur.artist.clone());
                let artist_line = if display_artist.is_empty() {
                    if cur.source_label.is_none() {
                        "未知歌手".to_string()
                    } else {
                        String::new()
                    }
                } else {
                    display_artist
                };
                let mut text_col = div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text)
                            .truncate()
                            .child(display_title),
                    );
                let mut meta = div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w(px(0.));
                if !artist_line.is_empty() {
                    meta = meta.child(
                        div()
                            .min_w(px(0.))
                            .text_size(px(12.))
                            .text_color(colors.muted)
                            .truncate()
                            .child(artist_line),
                    );
                }
                if let Some(source) = &cur.source_label {
                    meta = meta.child(
                        div()
                            .flex_none()
                            .max_w(px(96.))
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(colors.accent_soft)
                            .text_size(px(10.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(colors.accent)
                            .truncate()
                            .child(source.clone()),
                    );
                }
                text_col = text_col.child(meta);
                let mut block = div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(10.))
                    .w(px(metrics.side_width))
                    .child(cover)
                    .child(text_col);
                if cur.source_label.is_none() {
                    let track_id = cur.id.clone();
                    let is_fav = self.favorites.contains(&cur.id);
                    block = block.child(
                        player_icon_button(
                            "player-favorite",
                            if is_fav { "heart-filled" } else { "heart" },
                            18.,
                            if is_fav { colors.accent } else { colors.muted },
                            &colors,
                            metrics.icon_pad,
                        )
                        .aria_label(if is_fav { "取消收藏" } else { "收藏" })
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
                .gap(px(10.))
                .w(px(metrics.side_width))
                .child(placeholder_cover("未在播放", 50., &colors))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(colors.text)
                                .truncate()
                                .child("未在播放"),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(colors.muted)
                                .truncate()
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
        let mode_label = match snapshot.mode {
            PlayMode::Sequential => "顺序播放",
            PlayMode::RepeatAll => "列表循环",
            PlayMode::RepeatOne => "单曲循环",
            PlayMode::Shuffle => "随机播放",
        };
        let mode_color = if snapshot.mode == PlayMode::Sequential {
            colors.muted
        } else {
            colors.accent
        };
        let play_icon_size = if metrics.compact { 18. } else { 19. };
        let play_hover = if has_track { colors.accent_hover } else { colors.elevated };
        let play_pressed = if has_track { colors.accent_hover } else { colors.elevated };
        let mut play_button = div()
            .id("player-play")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(metrics.play_button_size))
            .rounded(px(metrics.play_button_size / 2.0))
            .bg(if has_track { colors.accent } else { colors.elevated })
            .child(icon(
                if playing && has_track { "pause" } else { "play" },
                play_icon_size,
                if has_track { colors.on_accent } else { colors.muted },
            ))
            .aria_label(if !has_track {
                "播放（无曲目）"
            } else if playing {
                "暂停"
            } else {
                "播放"
            });
        if has_track {
            play_button = play_button
                .cursor_pointer()
                .hover(move |s| s.bg(play_hover))
                .active(move |s| s.bg(play_pressed));
        } else {
            play_button = play_button.cursor_not_allowed();
        }
        let play_button = play_button.on_click(cx.listener(|this, _, _window, cx| {
            this.toggle_playback();
            cx.notify();
        }));

        let controls = div()
            .flex()
            .items_center()
            .gap(px(metrics.controls_gap))
            .child(
                player_icon_button(
                    "player-mode",
                    mode_icon,
                    18.,
                    mode_color,
                    &colors,
                    metrics.icon_pad,
                )
                .aria_label(format!("播放模式：{mode_label}"))
                .on_click(cx.listener(|this, _, _window, cx| this.cycle_play_mode(cx))),
            )
            .child(
                player_icon_button(
                    "player-prev",
                    "prev",
                    20.,
                    colors.text,
                    &colors,
                    metrics.transport_icon_pad,
                )
                .aria_label("上一曲")
                .on_click(cx.listener(|this, _, _window, cx| {
                    this.engine_previous();
                    cx.notify();
                })),
            )
            .child(play_button)
            .child(
                player_icon_button(
                    "player-next",
                    "next",
                    20.,
                    colors.text,
                    &colors,
                    metrics.transport_icon_pad,
                )
                .aria_label("下一曲")
                .on_click(cx.listener(|this, _, _window, cx| {
                    this.engine_next();
                    cx.notify();
                })),
            )
            // Invisible spacer matching the mode button on the left keeps the
            // play button exactly centred on the card.
            .child(
                div()
                    .flex_none()
                    .size(px(18.0 + metrics.icon_pad * 2.0)),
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
            .w_full()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .w(px(metrics.time_width))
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
                    .aria_label("播放进度")
                    .child(player_slider_canvas(ratio, colors, cell_canvas, has_track))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                            this.slider_dragging = true;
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
                    .flex_none()
                    .w(px(metrics.time_width))
                    .text_size(px(12.))
                    .text_color(colors.muted)
                    .child(format_duration(snapshot.duration)),
            );

        let center = div()
            .flex()
            .flex_none()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .w(px(metrics.center_width))
            .child(controls)
            .child(progress);

        // ---- right: speed / sleep / EQ / mute / volume / drawer toggles / mini ----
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
            .w(px(metrics.volume_width))
            .h(px(20.))
            .cursor_pointer()
            .aria_label("音量")
            .child(player_slider_canvas(volume, colors, vol_canvas, true))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                    this.slider_dragging = true;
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

        let speed = self.settings.playback_speed;
        let speed_label = tuneunseal_core::playback_speed_label(speed);
        let speed_active = (speed - 1.0).abs() > 0.001;
        let speed_button = div()
            .id("player-speed")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(metrics.speed_width))
            .h(px(28.))
            .rounded(px(8.))
            .cursor_pointer()
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if speed_active { colors.accent } else { colors.muted })
            .when(speed_active, |s| s.bg(colors.accent_soft))
            .hover(move |s| s.bg(colors.hover))
            .active(move |s| s.bg(colors.border))
            .aria_label(format!("播放速度：{speed_label}"))
            .child(speed_label)
            .on_click(cx.listener(|this, _, window, cx| this.open_speed_modal(window, cx)));

        let sleep_active = snapshot.sleep_remaining_ms.is_some() || snapshot.sleep_after_current;
        let sleep_label = sleep_timer_label(snapshot.sleep_remaining_ms, snapshot.sleep_after_current);
        let sleep_button = player_icon_button(
            "player-sleep",
            "clock",
            18.,
            if sleep_active { colors.accent } else { colors.muted },
            &colors,
            metrics.icon_pad,
        )
        .when(sleep_active, |s| s.bg(colors.accent_soft))
        .aria_label(format!("睡眠定时：{sleep_label}"))
        .on_click(cx.listener(|this, _, window, cx| this.open_sleep_modal(window, cx)));

        let eq_active = self.view == View::Equalizer;
        let eq_button = player_icon_button(
            "player-eq",
            "sliders",
            18.,
            if eq_active { colors.accent } else { colors.muted },
            &colors,
            metrics.icon_pad,
        )
        .when(eq_active, |s| s.bg(colors.accent_soft))
        .aria_label("均衡与音效")
        .on_click(cx.listener(|this, _, window, cx| this.on_nav(View::Equalizer, window, cx)));

        let mute_active = volume_effectively_muted(muted, volume);
        let mute_button = player_icon_button(
            "player-mute",
            mute_icon_name(muted, volume),
            18.,
            if mute_active { colors.accent } else { colors.muted },
            &colors,
            metrics.icon_pad,
        )
        .aria_label(mute_action_label(muted, volume))
        .on_click(cx.listener(|this, _, _window, cx| this.toggle_mute(cx)));

        let drawer_btn = |id: &'static str, tab: DrawerTab, icon_name: &'static str, label: &'static str| {
            let active = self.drawer == Some(tab);
            player_icon_button(
                id,
                icon_name,
                18.,
                if active { colors.accent } else { colors.muted },
                &colors,
                metrics.icon_pad,
            )
            .when(active, |s| s.bg(colors.accent_soft))
            .aria_label(label)
            .on_click(cx.listener(move |this, _, _window, cx| this.toggle_drawer(tab, cx)))
        };

        let divider_height = if metrics.compact { 16. } else { 18. };
        let right = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .gap(px(2.))
            .w(px(metrics.side_width))
            .child(speed_button)
            .child(sleep_button)
            .child(eq_button)
            .child(div().flex_none().w(px(1.)).h(px(divider_height)).bg(colors.border))
            .child(mute_button)
            .child(volume_slider)
            .child(drawer_btn("player-lyrics", DrawerTab::Lyrics, "lyrics", "歌词"))
            .child(drawer_btn("player-spectrum", DrawerTab::Spectrum, "spectrum", "频谱"))
            .child(drawer_btn("player-queue", DrawerTab::Queue, "queue", "播放队列"))
            .child(
                player_icon_button(
                    "player-mini",
                    "mini-player",
                    18.,
                    colors.muted,
                    &colors,
                    metrics.icon_pad,
                )
                .aria_label("迷你播放器")
                .on_click(cx.listener(|this, _, window, cx| this.enter_mini(window, cx))),
            );

        // Integrated bottom bar: full window width, docked above the edge
        // with a single hairline separator instead of a floating card.
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(PLAYER_COLUMN_GAP))
            .w_full()
            .h(px(PLAYER_BAR_HEIGHT))
            .px(px(PLAYER_BAR_PADDING_X))
            .bg(colors.player_card)
            .border_t_1()
            .border_color(colors.border_subtle)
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
        // At minimum height with the status bar visible the regular spacing
        // (158px content + 38px title + status bar) would clip the bottom
        // control row, so tighten padding/gaps and shrink the cover.
        let compact = mini_uses_compact_layout(
            f32::from(window.bounds().size.height),
            self.status_message.is_some(),
        );
        let cover_size = if compact { 48. } else { 64. };
        let content_gap = if compact { 2. } else { 8. };
        let content_vertical_pad = if compact { 4. } else { 12. };

        let track_row = match current {
            Some(cur) => {
                let track = self.library.tracks.iter().find(|t| t.id == cur.id).cloned();
                let cover = match &track {
                    Some(t) => self.track_cover(t, cover_size),
                    None => placeholder_cover(&cur.title, cover_size, &colors),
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
                .child(placeholder_cover("未在播放", cover_size, &colors))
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
                            this.slider_dragging = true;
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
                    this.slider_dragging = true;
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
                            mute_icon_name(muted, volume),
                            17.,
                            colors.text,
                            colors.hover,
                            5.,
                        )
                        .aria_label(mute_action_label(muted, volume))
                        .on_click(cx.listener(|this, _, _window, cx| this.toggle_mute(cx))),
                    )
                    .child(volume_slider),
            );

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .bg(colors.player_card)
            .child(self.render_mini_title_bar(window, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .gap(px(content_gap))
                    .px(px(16.))
                    .py(px(content_vertical_pad))
                    .child(track_row)
                    .child(progress)
                    .child(controls),
            )
    }

    pub fn render_drawer(&self, tab: DrawerTab, cx: &mut Context<Self>) -> Div {
        let colors = self.colors();
        let mut tabs = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .p(px(3.))
            .rounded(px(RADIUS_MD))
            .bg(colors.elevated);
        for (candidate, label) in [
            (DrawerTab::Queue, "队列"),
            (DrawerTab::Lyrics, "歌词"),
            (DrawerTab::Spectrum, "频谱"),
        ] {
            let active = tab == candidate;
            tabs = tabs.child(
                div()
                    .id(format!("drawer-tab-{}", label))
                    .px(px(11.))
                    .py(px(5.))
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .text_size(px(12.5))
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
                        this.drawer = Some(candidate);
                        cx.notify();
                    })),
            );
        }
        let mut header = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(tabs)
            .child(div().flex_1());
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
                    .rounded(px(RADIUS_SM))
                    .cursor_pointer()
                    .text_size(px(12.))
                    .text_color(colors.accent)
                    .bg(colors.accent_soft)
                    .hover(move |s| s.bg(colors.hover))
                    .aria_label("进入沉浸歌词")
                    .child(icon("lyrics", 13., colors.accent))
                    .child("沉浸歌词")
                    .on_click(cx.listener(|this, _, window, cx| this.enter_immersive_lyrics(window, cx))),
            );
        }
        header = header.child(
            icon_button("drawer-close", "close", 14., colors.muted, colors.hover, 5.)
                .aria_label("关闭侧栏")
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
            .w(px(DRAWER_WIDTH))
            .h_full()
            .min_h(px(0.))
            .gap(px(12.))
            .px(px(16.))
            .py(px(14.))
            .bg(colors.panel)
            .border_l_1()
            .border_color(colors.border_subtle)
            .child(header)
            .child(body)
    }

    fn render_queue_drawer(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = self.colors();
        if self.queue_items.is_empty() {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .min_w(px(0.))
                .px(px(12.))
                .pt(px(EMPTY_STATE_TOP_GAP))
                .child(scroll_empty_state(
                    "queue",
                    "播放队列为空",
                    "从曲库选择歌曲开始播放",
                    &colors,
                ))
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
            .min_w(px(0.))
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .pr(px(12.))
            .scrollbar_width(px(0.))
            .track_scroll(&self.queue_scroll)
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                this.on_local_scroll(ScrollRegion::Queue, event, window, cx);
            }));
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
        let mut list_wrap = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(list);
        if let Some(bar) = self.scrollbar_overlay_for(
            ScrollRegion::Queue,
            "queue-scrollbar",
            &colors,
            cx,
        ) {
            list_wrap = list_wrap.child(bar);
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(header_row)
            .child(list_wrap)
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
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .min_w(px(0.))
                .px(px(12.))
                .pt(px(EMPTY_STATE_TOP_GAP))
                .child(scroll_empty_state(
                    "lyrics",
                    "暂无歌词",
                    "当前歌曲没有可显示的歌词",
                    &colors,
                ))
                .into_any_element();
        };
        let parsed = tuneunseal_core::lyrics::Lyrics::parse(&text);
        if parsed.is_empty() {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h(px(0.))
                .min_w(px(0.))
                .px(px(12.))
                .pt(px(EMPTY_STATE_TOP_GAP))
                .child(scroll_empty_state(
                    "lyrics",
                    "暂无歌词",
                    "歌词不含时间标签或为空",
                    &colors,
                ))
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
            .min_w(px(0.))
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .pr(px(12.))
            .scrollbar_width(px(0.))
            .track_scroll(&self.lyrics_scroll)
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                this.on_local_scroll(ScrollRegion::Lyrics, event, window, cx);
            }));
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
        let mut list_wrap = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(list);
        if let Some(bar) = self.scrollbar_overlay_for(
            ScrollRegion::Lyrics,
            "lyrics-scrollbar",
            &colors,
            cx,
        ) {
            list_wrap = list_wrap.child(bar);
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(controls)
            .child(list_wrap)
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
