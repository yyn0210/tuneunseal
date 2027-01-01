//! Online search page: search card, result toolbar, summary, table and state panels.

use crate::app::TuneUnsealApp;
use crate::state::*;
use crate::theme::*;
use crate::views::chrome::placeholder_cover_rounded;
use crate::views::scroll::MainScrollBackend;
use crate::widgets::icon;
use crate::widgets::scrollbar::{scroll_shadow_top, sticky_shadow_below};
use gpui::{
    canvas, div, prelude::*, px, rgba, AnyElement, Bounds, BoxShadow, ClickEvent, Context,
    CursorStyle, Div, Focusable, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, Pixels,
    Rgba, Role, ScrollEvent, SharedString, Stateful, Toggled, Window,
};
use std::rc::Rc;
use tuneunseal_core::download;
use tuneunseal_core::online::{self, OnlineTrack};

impl TuneUnsealApp {
    // ------------------------------------------------------------------ keyboard activation & measurement

    /// Measure a focused control's content-relative outer focus bounds during
    /// prepaint so Tab/Shift+Tab can scroll it into the visible band before
    /// focusing it. The canvas occupies the control's padding box (1px inside
    /// its border), so the measured rect is expanded to the border box and any
    /// out-of-box focus ring. Row controls use the row layout instead and skip
    /// this extra element.
    fn online_focus_measure(&self, key: &str) -> Option<AnyElement> {
        self.online_focus_measure_with_outer_ring(key, 0.0)
    }

    fn online_focus_measure_with_outer_ring(
        &self,
        key: &str,
        outer_ring_outset: f32,
    ) -> Option<AnyElement> {
        if online_row_focus_track_key(key).is_some() || key == ONLINE_FOCUS_SELECT_ALL {
            return None;
        }
        Some(self.online_measure_focus_rect(key, outer_ring_outset))
    }

    fn online_measure_focus_rect(&self, key: &str, outer_ring_outset: f32) -> AnyElement {
        let rects = self.online_focus_rects.clone();
        let handle = self.main_scroll.clone();
        let key = key.to_string();
        canvas(
            move |bounds: Bounds<Pixels>, _window: &mut Window, _cx: &mut gpui::App| {
                let viewport_top = f32::from(handle.bounds().origin.y);
                let scrolled = -f32::from(handle.offset().y);
                let padding_top = f32::from(bounds.origin.y) - viewport_top + scrolled;
                let padding_height = f32::from(bounds.size.height);
                let rect = online_focus_outer_rect(
                    padding_top,
                    padding_height,
                    outer_ring_outset,
                );
                rects.borrow_mut().insert(key.clone(), rect);
            },
            |_bounds: Bounds<Pixels>, _state: (), _window: &mut Window, _cx: &mut gpui::App| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .into_any_element()
    }

    /// Attach mouse click and explicit Enter/Space activation to a focusable
    /// online-search control. GPUI's synthesized keyboard click depends on the
    /// focused element's internal pending-press state and a stable focus
    /// generation; claiming the key in the capture phase runs the same action
    /// exactly once and prevents both a duplicate synthesized click and global
    /// Space shortcuts from firing. Disabled controls and key repeats claim the
    /// key without running the action.
    fn attach_online_activation(
        &self,
        element: Stateful<Div>,
        enabled: bool,
        on_click: Rc<dyn Fn(&mut Self, &mut Window, &mut Context<Self>)>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let click_cb = on_click.clone();
        let key_cb = on_click;
        element
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                if enabled {
                    click_cb(this, window, cx);
                }
            }))
            .capture_key_down(cx.listener(
                move |this, event: &KeyDownEvent, window, cx| {
                    let modifiers = &event.keystroke.modifiers;
                    let decision = online_activation_decision(
                        &event.keystroke.key,
                        modifiers.control || modifiers.platform,
                        modifiers.alt,
                        modifiers.shift,
                        event.is_held,
                        enabled,
                    );
                    if decision != OnlineActivationDecision::Pass {
                        window.prevent_default();
                        cx.stop_propagation();
                        if decision == OnlineActivationDecision::Activate {
                            key_cb(this, window, cx);
                        }
                    }
                },
            ))
    }

    // ------------------------------------------------------------------ small focusable builders

    fn online_focus_border(&self, focused: bool, default: Rgba, colors: &ThemeColors) -> Rgba {
        if focused {
            colors.accent_border
        } else {
            default
        }
    }

    fn online_input_wrapper(
        &self,
        focused: bool,
        min_width: f32,
        colors: &ThemeColors,
        child: impl IntoElement,
    ) -> Div {
        let mut wrapper = div()
            .flex()
            .flex_1()
            .items_center()
            .h(px(40.))
            .px(px(12.))
            .rounded(px(RADIUS_MD))
            .cursor(CursorStyle::IBeam)
            .bg(colors.elevated)
            .border_1()
            .border_color(self.online_focus_border(focused, colors.border_subtle, colors))
            .child(child);
        if min_width > 0. {
            wrapper = wrapper.min_w(px(min_width));
        } else {
            wrapper = wrapper.min_w(px(0.));
        }
        if !focused {
            wrapper = wrapper.hover(move |s| s.border_color(colors.border_strong));
        }
        wrapper
    }

    /// Shared primary / secondary button builder with a visible 1px focus
    /// ring that does not change layout size.
    #[allow(clippy::too_many_arguments)]
    fn online_button<F>(
        &self,
        id: &'static str,
        key: &str,
        label: impl Into<String>,
        primary: bool,
        enabled: bool,
        height: f32,
        padding_x: f32,
        min_width: f32,
        colors: &ThemeColors,
        window: &Window,
        cx: &mut Context<Self>,
        on_click: F,
    ) -> Stateful<Div>
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let handle = self.online_focus_handle(key, cx);
        let focused = handle.is_focused(window);
        let label = label.into();
        let on_click: Rc<dyn Fn(&mut Self, &mut Window, &mut Context<Self>)> = Rc::new(on_click);
        let default_border = if enabled && primary {
            colors.accent
        } else {
            colors.border_subtle
        };
        // `accent_border` composited over the accent fill is indistinguishable
        // from the fill itself, so an enabled primary button renders the
        // required 1px ring just outside its border box when focused. A drop
        // shadow does not affect layout size or alignment, and the control
        // measurement reserves the same 1px outset so reveal keeps the whole
        // ring inside the viewport.
        let primary_focus_ring = focused && enabled && primary;
        let outer_ring_outset = if enabled && primary {
            ONLINE_PRIMARY_FOCUS_RING_OUTSET
        } else {
            0.0
        };
        let button = div()
            .id(id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .h(px(height))
            .px(px(padding_x))
            .when(min_width > 0., |el| el.min_w(px(min_width)))
            .rounded(px(RADIUS_MD))
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .border_1()
            .border_color(self.online_focus_border(focused, default_border, colors))
            .when(primary_focus_ring, |el| {
                el.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), colors.accent_border.into())
                        .spread_radius(px(ONLINE_PRIMARY_FOCUS_RING_OUTSET)),
                ])
            })
            .bg(if !enabled {
                colors.elevated
            } else if primary {
                colors.accent
            } else {
                colors.elevated
            })
            .text_color(if !enabled {
                colors.muted
            } else if primary {
                colors.on_accent
            } else {
                colors.text
            })
            .track_focus(&handle)
            .role(Role::Button)
            .aria_label(label.clone())
            .when_some(
                self.online_focus_measure_with_outer_ring(key, outer_ring_outset),
                |el, measure| el.child(measure),
            )
            .child(label);
        let mut button = self.attach_online_activation(button, enabled, on_click, cx);
        if !enabled {
            button = button.opacity(0.7).cursor(CursorStyle::Arrow);
        } else if primary {
            button = button
                .cursor(CursorStyle::PointingHand)
                .hover(move |s| {
                    let hovered = s.bg(colors.accent_hover);
                    if focused {
                        hovered
                    } else {
                        hovered.border_color(colors.accent_hover)
                    }
                })
                .active(move |s| {
                    let active = s.bg(colors.accent_hover);
                    if focused {
                        active
                    } else {
                        active.border_color(colors.accent_hover)
                    }
                });
        } else {
            button = button.cursor(CursorStyle::PointingHand).hover(move |s| {
                let hovered = s.bg(colors.hover);
                if focused {
                    hovered
                } else {
                    hovered.border_color(colors.border_strong)
                }
            });
        }
        button
    }

    fn online_step_button<F>(
        &self,
        id: &'static str,
        key: &str,
        symbol: &'static str,
        aria_label: &'static str,
        enabled: bool,
        colors: &ThemeColors,
        window: &Window,
        cx: &mut Context<Self>,
        on_click: F,
    ) -> Stateful<Div>
    where
        F: Fn(&mut Self, &mut Context<Self>) + 'static,
    {
        let handle = self.online_focus_handle(key, cx);
        let focused = handle.is_focused(window);
        let on_click: Rc<dyn Fn(&mut Self, &mut Window, &mut Context<Self>)> =
            Rc::new(move |this, _window, cx| on_click(this, cx));
        let button = div()
            .id(id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(28.))
            .rounded(px(RADIUS_SM))
            .border_1()
            .border_color(self.online_focus_border(focused, colors.border_subtle, colors))
            .bg(colors.elevated)
            .text_size(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if enabled { colors.text } else { colors.muted })
            .track_focus(&handle)
            .role(Role::Button)
            .aria_label(aria_label)
            .when_some(self.online_focus_measure(key), |el, measure| {
                el.child(measure)
            })
            .child(symbol);
        let mut button = self.attach_online_activation(button, enabled, on_click, cx);
        if enabled {
            button = button.cursor(CursorStyle::PointingHand).hover(move |s| {
                let hovered = s.bg(colors.hover);
                if focused {
                    hovered
                } else {
                    hovered.border_color(colors.border_strong)
                }
            });
        } else {
            button = button.opacity(0.7).cursor(CursorStyle::Arrow);
        }
        button
    }

    fn online_check_mark(
        &self,
        checked: bool,
        partial: bool,
        enabled: bool,
        colors: &ThemeColors,
    ) -> Div {
        let filled = checked || partial;
        let mut mark = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(16.))
            .rounded(px(5.))
            .bg(if filled {
                colors.accent
            } else if enabled {
                colors.elevated
            } else {
                colors.surface
            })
            .border_1()
            .border_color(if filled {
                colors.accent
            } else if enabled {
                colors.border_strong
            } else {
                colors.border_subtle
            });
        if partial {
            mark = mark.child(
                div()
                    .w(px(12.))
                    .h(px(2.))
                    .rounded(px(1.))
                    .bg(colors.on_accent),
            );
        } else if checked {
            mark = mark.child(icon("check", 11., colors.on_accent));
        }
        if enabled {
            mark = mark.hover(move |s| s.border_color(colors.accent));
        }
        mark
    }

    #[allow(clippy::too_many_arguments)]
    fn online_check_area<F>(
        &self,
        id: impl Into<SharedString>,
        key: &str,
        checked: bool,
        partial: bool,
        enabled: bool,
        colors: &ThemeColors,
        window: &Window,
        cx: &mut Context<Self>,
        aria_label: String,
        toggled: Toggled,
        on_click: F,
    ) -> Stateful<Div>
    where
        F: Fn(&mut Self, &mut Context<Self>) + 'static,
    {
        let handle = self.online_focus_handle(key, cx);
        let focused = handle.is_focused(window);
        let mark = self.online_check_mark(checked, partial, enabled, colors);
        let on_click: Rc<dyn Fn(&mut Self, &mut Window, &mut Context<Self>)> =
            Rc::new(move |this, _window, cx| on_click(this, cx));
        let area = div()
            .id(id.into())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(ONLINE_COL_CHECK))
            .rounded(px(6.))
            .border_1()
            .border_color(self.online_focus_border(focused, rgba(0x00000000), colors))
            .when(enabled, |el| el.cursor(CursorStyle::PointingHand))
            .track_focus(&handle)
            .role(Role::CheckBox)
            .aria_label(aria_label)
            .aria_toggled(toggled)
            .when_some(self.online_focus_measure(key), |el, measure| {
                el.child(measure)
            })
            .child(mark);
        self.attach_online_activation(area, enabled, on_click, cx)
    }

    #[allow(clippy::too_many_arguments)]
    fn online_icon_cell<F>(
        &self,
        id: impl Into<SharedString>,
        key: &str,
        icon_name: &str,
        icon_color: Rgba,
        enabled: bool,
        pressed_border: bool,
        colors: &ThemeColors,
        window: &Window,
        cx: &mut Context<Self>,
        aria_label: String,
        on_click: F,
    ) -> Stateful<Div>
    where
        F: Fn(&mut Self, &mut Context<Self>) + 'static,
    {
        let handle = self.online_focus_handle(key, cx);
        let focused = handle.is_focused(window);
        let on_click: Rc<dyn Fn(&mut Self, &mut Window, &mut Context<Self>)> =
            Rc::new(move |this, _window, cx| on_click(this, cx));
        let cell = div()
            .id(id.into())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(32.))
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(self.online_focus_border(focused, rgba(0x00000000), colors))
            .track_focus(&handle)
            .role(Role::Button)
            .aria_label(aria_label)
            .when_some(self.online_focus_measure(key), |el, measure| {
                el.child(measure)
            })
            .child(icon(icon_name, 16., icon_color));
        let mut cell = self.attach_online_activation(cell, enabled, on_click, cx);
        if enabled {
            cell = cell.cursor(CursorStyle::PointingHand).hover(move |s| s.bg(colors.hover));
            if pressed_border {
                cell = cell.active(move |s| s.bg(colors.border));
            }
        } else {
            cell = cell.cursor(CursorStyle::Arrow);
        }
        cell
    }

    fn online_badge(&self, text: &str, tone: OnlineBadgeTone, colors: &ThemeColors) -> Div {
        let (bg, fg) = match tone {
            OnlineBadgeTone::Neutral => (colors.elevated, colors.muted),
            OnlineBadgeTone::Progress => (colors.accent_soft, colors.accent),
            OnlineBadgeTone::Success => (colors.elevated, colors.success),
            OnlineBadgeTone::Failure => (colors.elevated, colors.error),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(18.))
            .px(px(6.))
            .py(px(1.))
            .rounded(px(6.))
            .whitespace_nowrap()
            .bg(bg)
            .text_size(px(10.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .child(text.to_string())
    }

    fn online_state_panel(
        &self,
        icon_name: &str,
        icon_color: Rgba,
        title: &str,
        hint: &str,
        colors: &ThemeColors,
        action: Option<AnyElement>,
    ) -> Div {
        let mut panel = div()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .justify_center()
            .w_full()
            .min_h(px(240.))
            .px(px(20.))
            .py(px(32.))
            .gap(px(8.))
            .rounded(px(RADIUS_LG))
            .bg(colors.surface)
            .border_1()
            .border_color(colors.border_subtle)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .size(px(52.))
                    .rounded(px(26.))
                    .bg(colors.elevated)
                    .border_1()
                    .border_color(colors.border_subtle)
                    .child(icon(icon_name, 24., icon_color)),
            )
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text)
                    .text_center()
                    .whitespace_normal()
                    .child(title.to_string()),
            )
            .child(
                div()
                    .max_w(px(440.))
                    .text_size(px(13.))
                    .text_color(colors.muted)
                    .text_center()
                    .whitespace_normal()
                    .child(hint.to_string()),
            );
        if let Some(action) = action {
            panel = panel.child(div().mt(px(6.)).flex().items_center().gap(px(8.)).child(action));
        }
        panel
    }

    fn online_settings_trigger(
        &self,
        expanded: bool,
        selected_count: usize,
        limit: u32,
        compact: bool,
        colors: &ThemeColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let handle = self.online_focus_handle(ONLINE_FOCUS_SETTINGS, cx);
        let focused = handle.is_focused(window);
        let summary_text = if selected_count == 0 {
            "未选音源".to_string()
        } else {
            format!("{selected_count} 源 · {limit} 首/源")
        };
        let aria = if selected_count == 0 {
            "搜索设置（未选音源）".to_string()
        } else {
            format!("搜索设置（{selected_count} 个音源，每源 {limit} 首）")
        };
        let base_border = if compact && expanded {
            colors.accent_border
        } else if expanded && !compact {
            colors.border_strong
        } else {
            colors.border_subtle
        };
        let on_click: Rc<dyn Fn(&mut Self, &mut Window, &mut Context<Self>)> =
            Rc::new(|this, _window, cx| {
                this.online_settings_expanded = !this.online_settings_expanded;
                this.preserve_main_scroll_for_layout_change(cx);
                cx.notify();
            });
        let trigger = div()
            .id("online-settings-trigger")
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(40.))
            .when(compact, |el| el.w(px(40.)).justify_center())
            .when(!compact, |el| el.px(px(12.)))
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(self.online_focus_border(focused, base_border, colors))
            .cursor(CursorStyle::PointingHand)
            .track_focus(&handle)
            .role(Role::Button)
            .aria_label(aria)
            .aria_expanded(expanded)
            .when_some(self.online_focus_measure(ONLINE_FOCUS_SETTINGS), |el, measure| {
                el.child(measure)
            });
        let mut trigger = self.attach_online_activation(trigger, true, on_click, cx);
        if compact {
            trigger = trigger
                .bg(if expanded {
                    colors.accent_soft
                } else {
                    colors.elevated
                })
                .child(icon(
                    "sliders",
                    16.,
                    if expanded { colors.accent } else { colors.muted },
                ));
            if !expanded {
                trigger = trigger.hover(move |s| {
                    let hovered = s.bg(colors.hover);
                    if focused {
                        hovered
                    } else {
                        hovered.border_color(colors.border_strong)
                    }
                });
            }
        } else {
            trigger = trigger
                .bg(if expanded { colors.hover } else { colors.elevated })
                .child(icon("sliders", 14., colors.muted))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(colors.text)
                        .child("搜索设置"),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(if selected_count == 0 {
                            colors.error
                        } else {
                            colors.muted
                        })
                        .child(summary_text),
                )
                .child(icon(
                    if expanded {
                        "chevron-up"
                    } else {
                        "chevron-down"
                    },
                    12.,
                    colors.muted,
                ));
            trigger = trigger.hover(move |s| {
                let hovered = s.bg(colors.hover);
                if focused {
                    hovered
                } else {
                    hovered.border_color(colors.border_strong)
                }
            });
        }
        trigger
    }

    // ------------------------------------------------------------------ result table

    fn online_result_header(
        &self,
        visible_rows: &[OnlineTrack],
        compact: bool,
        colors: &ThemeColors,
        window: &Window,
        cx: &mut Context<Self>,
        interactive: bool,
    ) -> Div {
        let columns = online_table_columns(compact);
        let visible_playable_keys: Vec<String> = visible_rows
            .iter()
            .filter(|track| track.playable)
            .map(OnlineTrack::key)
            .collect();
        let select_state =
            online_select_all_state(&self.online_selected_tracks, &visible_playable_keys);
        let select_enabled = !visible_playable_keys.is_empty();
        let select_aria = if select_state == SelectAllState::All {
            "取消全选当前筛选后的可播放歌曲"
        } else {
            "全选当前筛选后的可播放歌曲"
        };
        let select_toggled = match select_state {
            SelectAllState::All => Toggled::True,
            SelectAllState::Partial => Toggled::Mixed,
            SelectAllState::None => Toggled::False,
        };
        let select_all: AnyElement = if interactive {
            let keys_for_all = visible_playable_keys.clone();
            self.online_check_area(
                "online-select-all",
                ONLINE_FOCUS_SELECT_ALL,
                select_state == SelectAllState::All,
                select_state == SelectAllState::Partial,
                select_enabled,
                colors,
                window,
                cx,
                select_aria.to_string(),
                select_toggled,
                move |this, cx| {
                    this.toggle_online_select_all(keys_for_all.clone(), cx);
                },
            )
            .into_any_element()
        } else {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(ONLINE_COL_CHECK))
                .child(self.online_check_mark(
                    select_state == SelectAllState::All,
                    select_state == SelectAllState::Partial,
                    select_enabled,
                    colors,
                ))
                .into_any_element()
        };

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(ONLINE_TABLE_COLUMN_GAP))
            .h(px(ONLINE_TABLE_HEADER_HEIGHT))
            .px(px(ONLINE_TABLE_PAD_X))
            .border_b_1()
            .border_color(colors.border_subtle)
            .text_size(px(11.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.muted)
            .child(
                div()
                    .w(px(columns.check))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(select_all),
            )
            .child(
                div()
                    .w(px(columns.play))
                    .flex_none()
                    .text_center()
                    .child("播放"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(columns.song_min))
                    .child("歌曲"),
            )
            .child(
                div()
                    .w(px(columns.duration))
                    .flex_none()
                    .child("时长"),
            )
            .when_some(columns.quality, |el, quality| {
                el.child(div().w(px(quality)).flex_none().child("音质"))
            })
            .child(
                div()
                    .w(px(columns.source))
                    .flex_none()
                    .child("来源"),
            )
            .child(
                div()
                    .w(px(columns.download))
                    .flex_none()
                    .text_center()
                    .child("下载"),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn online_result_row(
        &self,
        track: &OnlineTrack,
        index: usize,
        compact: bool,
        colors: &ThemeColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let columns = online_table_columns(compact);
        let track_key = track.key();
        let playable = track.playable;
        let searching = self.online_searching;
        let downloading_audio =
            self.online_audio_downloading.as_deref() == Some(track_key.as_str());
        let other_audio_downloading =
            !downloading_audio && self.online_audio_downloading.is_some();
        let pending = searching && !playable;
        let download_state = self.online_download_states.get(&track_key);
        let download_failed = matches!(download_state, Some(OnlineDownloadState::Failed(_)));
        let selected = self.online_selected_tracks.contains(&track_key);
        let badges = online_row_badges(
            downloading_audio,
            download_state,
            pending,
            track.hidden_reason,
        );

        // Checkbox cell
        let check_area = if playable {
            let key_for_toggle = track_key.clone();
            let title_aria = format!("选择歌曲：{}", track.title);
            self.online_check_area(
                format!("online-row-check-{index}"),
                &online_focus_row_check_key(&track_key),
                selected,
                false,
                true,
                colors,
                window,
                cx,
                title_aria,
                Toggled::from(selected),
                move |this, cx| {
                    this.toggle_online_track_selected(key_for_toggle.clone(), cx);
                },
            )
        } else {
            self.online_check_area(
                format!("online-row-check-{index}"),
                &online_focus_row_check_key(&track_key),
                false,
                false,
                false,
                colors,
                window,
                cx,
                "不可播放歌曲无法下载".to_string(),
                Toggled::False,
                |_, _| {},
            )
        };

        // Play button cell
        let (play_icon, play_color, play_enabled, play_aria) = if downloading_audio {
            (
                "refresh",
                colors.accent,
                false,
                "获取音频中".to_string(),
            )
        } else if !playable {
            (
                "play",
                colors.border,
                false,
                if pending {
                    "获取直链中，暂不可播放".to_string()
                } else {
                    "不可播放".to_string()
                },
            )
        } else if other_audio_downloading {
            (
                "play",
                colors.muted,
                false,
                format!("播放：{}", track.title),
            )
        } else {
            (
                "play",
                colors.accent,
                true,
                format!("播放：{}", track.title),
            )
        };
        let track_for_play = track.clone();
        let play_button = self.online_icon_cell(
            format!("online-row-play-{index}"),
            &online_focus_row_play_key(&track_key),
            play_icon,
            play_color,
            play_enabled,
            play_enabled,
            colors,
            window,
            cx,
            play_aria,
            move |this, cx| {
                this.play_online_track(track_for_play.clone(), cx);
            },
        );

        // Song cell
        let title_color = if playable || pending {
            colors.text
        } else {
            colors.muted
        };
        let mut title_row = div()
            .flex()
            .items_center()
            .gap(px(ONLINE_ROW_TITLE_BADGE_GAP))
            .min_w(px(0.))
            .child(
                div()
                    .flex_initial()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(px(13.5))
                    .text_color(title_color)
                    .child(track.title.clone()),
            );
        if !badges.is_empty() {
            let badge_group = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(ONLINE_ROW_BADGE_GAP))
                .children(
                    badges
                        .iter()
                        .map(|badge| self.online_badge(&badge.text, badge.tone, colors)),
                );
            title_row = title_row.child(badge_group);
        }
        let subtitle = if let Some(OnlineDownloadState::Failed(message)) = download_state {
            div()
                .w_full()
                .min_w(px(0.))
                .text_size(px(11.5))
                .text_color(colors.error)
                .line_clamp(2)
                .whitespace_normal()
                .child(message.clone())
        } else {
            div()
                .w_full()
                .min_w(px(0.))
                .truncate()
                .text_size(px(12.))
                .text_color(colors.muted)
                .child(online_track_subtitle(track, compact))
        };
        let song_cell = div()
            .flex()
            .flex_1()
            .min_w(px(columns.song_min))
            .items_center()
            .gap(px(10.))
            .child(placeholder_cover_rounded(&track.title, 36., 8., colors))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .flex_1()
                    .min_w(px(0.))
                    .child(title_row)
                    .child(subtitle),
            );

        let duration_cell = div()
            .w(px(columns.duration))
            .flex_none()
            .truncate()
            .text_size(px(12.))
            .text_color(colors.muted)
            .child(online_duration_text(track.duration_ms));
        let quality_cell = div()
            .w(px(columns.quality.unwrap_or(0.0)))
            .flex_none()
            .truncate()
            .text_size(px(12.))
            .text_color(colors.muted)
            .child(online_quality_text(&track.format, track.size_bytes));
        let source_name = self.online_source_display_name(&track.source_id);
        let source_badge = div()
            .id(format!("online-source-badge-{index}"))
            .flex()
            .items_center()
            .h(px(20.))
            .max_w(px(columns.source))
            .min_w(px(0.))
            .px(px(6.))
            .py(px(2.))
            .rounded(px(RADIUS_XS))
            .bg(colors.elevated)
            .aria_label(source_name.clone())
            .child(
                div()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.text_secondary)
                    .child(source_name),
            );
        let source_cell = div()
            .w(px(columns.source))
            .flex_none()
            .flex()
            .items_center()
            .child(source_badge);

        // Download cell (hidden rows keep the column empty)
        let download_cell = if playable {
            let (download_icon, download_color, download_enabled, download_aria) =
                match download_state {
                    Some(OnlineDownloadState::Downloading) => {
                        ("refresh", colors.muted, false, "下载中".to_string())
                    }
                    Some(OnlineDownloadState::Downloaded(_)) => (
                        "download",
                        colors.success,
                        true,
                        "已下载，可再次下载".to_string(),
                    ),
                    Some(OnlineDownloadState::Failed(_)) => {
                        ("download", colors.error, true, "重试下载".to_string())
                    }
                    None => ("download", colors.accent, true, "下载".to_string()),
                };
            let track_for_download = track.clone();
            let download_button = self.online_icon_cell(
                format!("online-row-download-{index}"),
                &online_focus_row_download_key(&track_key),
                download_icon,
                download_color,
                download_enabled,
                false,
                colors,
                window,
                cx,
                download_aria,
                move |this, cx| {
                    this.download_online_track(track_for_download.clone(), cx);
                },
            );
            div()
                .w(px(columns.download))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(download_button)
        } else {
            div().w(px(columns.download)).flex_none()
        };

        let mut content = div()
            .flex()
            .flex_1()
            .min_w(px(0.))
            .items_center()
            .gap(px(ONLINE_TABLE_COLUMN_GAP))
            .child(song_cell)
            .child(duration_cell)
            .when(!compact, |el| el.child(quality_cell))
            .child(source_cell);
        if playable {
            if play_enabled {
                content = content.cursor(CursorStyle::PointingHand);
            }
            let track_for_dbl = track.clone();
            content = content.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _window, cx| {
                    if play_enabled && event.click_count >= 2 && track_for_dbl.playable {
                        this.play_online_track(track_for_dbl.clone(), cx);
                    }
                }),
            );
        }
        let mut row = div()
            .id(format!("online-row-{index}"))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(ONLINE_TABLE_COLUMN_GAP))
            .h(px(online_row_height(download_failed)))
            .px(px(ONLINE_TABLE_PAD_X))
            .rounded(px(RADIUS_MD))
            .child(
                div()
                    .w(px(columns.check))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(check_area),
            )
            .child(
                div()
                    .w(px(columns.play))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(play_button),
            )
            .child(content)
            .child(download_cell);
        if playable {
            row = row.hover(move |s| s.bg(colors.hover));
        }
        row
    }

    // ------------------------------------------------------------------ page skeleton helpers

    fn online_scroll_div(
        &self,
        id: &'static str,
        cx: &mut Context<Self>,
        content: Div,
    ) -> Stateful<Div> {
        let handle = self.main_scroll.clone();
        div()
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
            .child(content)
    }

    fn finish_online_page(
        &self,
        header: Div,
        scroll_element: AnyElement,
        pinned: Option<Stateful<Div>>,
        scrolled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = self.colors();
        let mut viewport = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(scroll_element)
            .child(self.main_scroll_layout_probe());
        if scrolled {
            viewport = viewport.child(scroll_shadow_top(&colors));
        }
        if let Some(pinned) = pinned {
            viewport = viewport.child(pinned);
        }
        if let Some(bar) =
            self.scrollbar_overlay_for(ScrollRegion::Main, "main-scrollbar", &colors, cx)
        {
            viewport = viewport.child(bar);
        }
        self.page_shell("page-online-search")
            .child(self.page_band("page-online-search-header", header, &colors, cx))
            .child(viewport)
            .into_any_element()
    }

    pub(crate) fn online_table_is_pinned(&self) -> bool {
        if self.view != View::OnlineSearch {
            return false;
        }
        let offset = self.scroll_model(ScrollRegion::Main).offset;
        let top = self.online_top_block_height.get();
        top >= 1.0 && sticky_header_is_pinned(top, offset)
    }

    fn online_pinned_header(
        &self,
        visible_rows: &[OnlineTrack],
        compact: bool,
        colors: &ThemeColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id("online-pinned-table-header")
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .occlude()
            .flex()
            .flex_col()
            .bg(colors.bg)
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                this.forward_scroll(ScrollRegion::Main, event, window, cx);
            }))
            .child(
                div()
                    .px(px(PAGE_PADDING_X))
                    .child(self.online_result_header(
                        visible_rows,
                        compact,
                        colors,
                        window,
                        cx,
                        true,
                    )),
            )
            .child(sticky_shadow_below(colors))
    }

    fn online_measure_canvas(&self) -> AnyElement {
        let height = self.online_top_block_height.clone();
        canvas(
            move |bounds: Bounds<Pixels>, window: &mut Window, _cx: &mut gpui::App| {
                let next = f32::from(bounds.size.height);
                let previous = height.get();
                if (previous - next).abs() > 0.5 {
                    height.set(next);
                    // Re-render so the sticky-header threshold and the virtual
                    // rows range use the freshly measured height.
                    window.request_animation_frame();
                }
            },
            |_bounds: Bounds<Pixels>, _state: (), _window: &mut Window, _cx: &mut gpui::App| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .into_any_element()
    }

    /// Measures the rows area's top relative to the scroll content (independent
    /// of the current scroll offset), so the visible row range can be computed
    /// directly from the scroll model without a one-frame lag.
    fn online_rows_top_canvas(&self) -> AnyElement {
        let rows_top = self.online_rows_top.clone();
        let handle = self.main_scroll.clone();
        canvas(
            move |bounds: Bounds<Pixels>, window: &mut Window, _cx: &mut gpui::App| {
                let viewport_top = f32::from(handle.bounds().origin.y);
                let scrolled = -f32::from(handle.offset().y);
                let content_y = f32::from(bounds.origin.y) - viewport_top + scrolled;
                let previous = rows_top.get();
                if previous.is_nan() || (previous - content_y).abs() > 0.5 {
                    rows_top.set(content_y);
                    window.request_animation_frame();
                }
            },
            |_bounds: Bounds<Pixels>, _state: (), _window: &mut Window, _cx: &mut gpui::App| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .into_any_element()
    }

    fn online_search_top_block(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        compact: bool,
        narrow: bool,
        filter: &str,
        visible_rows: &[OnlineTrack],
    ) -> Div {
        let colors = self.colors();
        let plugin_sources = self.online_plugin_sources();
        let available_ids: Vec<String> = plugin_sources
            .iter()
            .map(|source| source.id.clone())
            .collect();
        let selected_sources = self
            .settings
            .online_selected_sources_for(&available_ids);
        let limit = self.settings.online_limit;
        let searching = self.online_searching;
        let filter_active = !filter.is_empty();
        let has_toolbar = online_has_searched(
            &self.online_search_query,
            self.online_results.len() + self.online_preview.len(),
            self.online_errors.len(),
            self.online_searching,
        );

        // ---- search card ----
        let query_handle = self.online_query_input.read(cx).focus_handle(cx);
        let query_focused = query_handle.is_focused(window);
        let query_wrapper = self.online_input_wrapper(
            query_focused,
            0.,
            &colors,
            self.online_query_input.clone(),
        )
        .relative()
        .child(self.online_measure_focus_rect(ONLINE_FOCUS_QUERY, 0.0));
        let search_label = if searching { "搜索中…" } else { "搜索" };
        let search_button = self.online_button(
            "online-search-btn",
            ONLINE_FOCUS_SEARCH,
            search_label,
            true,
            !searching,
            40.,
            20.,
            92.,
            &colors,
            window,
            cx,
            |this, window, cx| this.start_online_search(window, cx),
        );
        let settings_trigger = self.online_settings_trigger(
            self.online_settings_expanded,
            selected_sources.len(),
            limit,
            compact,
            &colors,
            window,
            cx,
        );

        let mut search_card = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(12.))
            .p(px(16.))
            .rounded(px(RADIUS_LG))
            .bg(colors.surface)
            .border_1()
            .border_color(colors.border_subtle)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(40.))
                    .child(query_wrapper)
                    .child(search_button)
                    .child(settings_trigger),
            );

        if self.online_settings_expanded {
            let mut source_row = div()
                .flex()
                .items_start()
                .gap(px(8.))
                .child(
                    div()
                        .w(px(64.))
                        .h(px(28.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .text_color(colors.muted)
                        .child("音源"),
                );
            let mut chips = div()
                .flex()
                .flex_1()
                .min_w(px(0.))
                .flex_wrap()
                .items_center()
                .gap(px(8.));
            for source in &plugin_sources {
                let selected = selected_sources.iter().any(|id| id == &source.id);
                let source_key = online_focus_source_key(&source.id);
                let handle = self.online_focus_handle(&source_key, cx);
                let focused = handle.is_focused(window);
                let sid = source.id.clone();
                let on_click: Rc<dyn Fn(&mut Self, &mut Window, &mut Context<Self>)> =
                    Rc::new(move |this, _window, cx| {
                        let next = !this.online_source_selected(&sid);
                        this.toggle_online_source(&sid, next, cx);
                    });
                let chip = div()
                    .id(format!("online-source-{}", source.id))
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded(px(RADIUS_SM))
                    .cursor(CursorStyle::PointingHand)
                    .border_1()
                    .border_color(if selected || focused {
                        colors.accent_border
                    } else {
                        colors.border_subtle
                    })
                    .bg(if selected {
                        colors.accent_soft
                    } else {
                        colors.elevated
                    })
                    .track_focus(&handle)
                    .role(Role::CheckBox)
                    .aria_label(source.name.clone())
                    .aria_toggled(Toggled::from(selected))
                    .when_some(self.online_focus_measure(&source_key), |el, measure| {
                        el.child(measure)
                    })
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(15.))
                            .rounded(px(4.))
                            .bg(if selected {
                                colors.accent
                            } else {
                                colors.surface
                            })
                            .border_1()
                            .border_color(if selected {
                                colors.accent
                            } else {
                                colors.border_strong
                            })
                            .when(selected, |el| el.child(icon("check", 10.5, colors.on_accent))),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(if selected {
                                colors.accent
                            } else {
                                colors.text
                            })
                            .child(source.name.clone()),
                    );
                let mut chip = self.attach_online_activation(chip, true, on_click, cx);
                if !focused && !selected {
                    chip = chip.hover(move |s| s.border_color(colors.border_strong));
                }
                chips = chips.child(chip);
            }
            source_row = source_row.child(chips);

            let dec_enabled = limit > online::ONLINE_LIMIT_MIN;
            let inc_enabled = limit < online::ONLINE_LIMIT_MAX;
            let dec = self.online_step_button(
                "online-limit-dec",
                ONLINE_FOCUS_LIMIT_DEC,
                "\u{2212}",
                "减少每源条数",
                dec_enabled,
                &colors,
                window,
                cx,
                |this, cx| this.adjust_online_limit(-5, cx),
            );
            let inc = self.online_step_button(
                "online-limit-inc",
                ONLINE_FOCUS_LIMIT_INC,
                "+",
                "增加每源条数",
                inc_enabled,
                &colors,
                window,
                cx,
                |this, cx| this.adjust_online_limit(5, cx),
            );
            let value = div()
                .w(px(36.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.text)
                .child(format!("{limit}"));
            let hint = div()
                .text_size(px(11.5))
                .text_color(colors.muted)
                .whitespace_normal()
                .child("5–50，默认 20 · 修改后自动保存，下次搜索生效");
            let controls = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .child(dec)
                .child(value)
                .child(inc);
            let limit_right = if narrow {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .flex_1()
                    .min_w(px(0.))
                    .items_start()
                    .child(controls)
                    .child(hint)
            } else {
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .flex_1()
                    .min_w(px(0.))
                    .child(controls)
                    .child(div().flex_1().min_w(px(0.)).child(hint))
            };
            let limit_row = div()
                .flex()
                .items_start()
                .gap(px(8.))
                .child(
                    div()
                        .w(px(64.))
                        .h(px(28.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .text_color(colors.muted)
                        .child("每源条数"),
                )
                .child(limit_right);

            let settings_panel = div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .pt(px(12.))
                .border_t_1()
                .border_color(colors.border_subtle)
                .child(source_row)
                .child(limit_row);
            search_card = search_card.child(settings_panel);
        }

        let mut inner = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_LG + SPACE_XS))
            .child(search_card);

        if has_toolbar {
            // ---- derived result values for toolbar/summary/errors ----
            let (hidden_no_link, hidden_trial) = online::online_hidden_counts(&self.online_results);
            let hidden_total = hidden_no_link + hidden_trial;
            let playable_total =
                online_playable_total(searching, &self.online_preview, &self.online_results);
            let all_failed = online_all_sources_failed(
                playable_total,
                self.online_errors.len(),
                self.online_search_sources.len(),
            );
            let summary_visible = online_summary_visible(
                searching,
                all_failed,
                playable_total,
                hidden_total,
                self.online_show_hidden,
                self.online_errors.len(),
            );
            let selected_count = self.online_selected_count();
            let table_visible = !visible_rows.is_empty();
            let errors_effective = online_errors_effective_expanded(
                self.online_errors_expanded,
                playable_total,
                self.online_errors.len(),
            );
            let show_error_toggle =
                summary_visible && !searching && !all_failed && !self.online_errors.is_empty();

            // ---- toolbar card ----
            let filter_handle = self.online_filter_input.read(cx).focus_handle(cx);
            let filter_focused = filter_handle.is_focused(window);
            let filter_wrapper = self.online_input_wrapper(
                filter_focused,
                if narrow { 160. } else { 0. },
                &colors,
                self.online_filter_input.clone(),
            )
            .relative()
            .child(self.online_measure_focus_rect(ONLINE_FOCUS_FILTER, 0.0));
            let clear_enabled = !self.online_filter_text.is_empty();
            let clear_filter = self.online_button(
                "online-filter-clear",
                ONLINE_FOCUS_FILTER_CLEAR,
                "清除筛选",
                false,
                clear_enabled,
                34.,
                12.,
                0.,
                &colors,
                window,
                cx,
                |this, window, cx| this.clear_online_filter(window, cx),
            );

            let switch_handle = self.online_focus_handle(ONLINE_FOCUS_SHOW_HIDDEN, cx);
            let switch_focused = switch_handle.is_focused(window);
            let switch_click: Rc<dyn Fn(&mut Self, &mut Window, &mut Context<Self>)> =
                Rc::new(|this, _window, cx| this.toggle_online_show_hidden(cx));
            let show_hidden_group = div()
                .id("online-show-hidden-group")
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .rounded(px(6.))
                .border_1()
                .border_color(self.online_focus_border(
                    switch_focused,
                    rgba(0x00000000),
                    &colors,
                ))
                .px(px(4.))
                .py(px(2.))
                .cursor(CursorStyle::PointingHand)
                .track_focus(&switch_handle)
                .role(Role::Switch)
                .aria_label("显示不可播放")
                .aria_toggled(Toggled::from(self.online_show_hidden))
                .when_some(self.online_focus_measure(ONLINE_FOCUS_SHOW_HIDDEN), |el, measure| {
                    el.child(measure)
                })
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(colors.muted)
                        .child("显示不可播放"),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .w(px(40.))
                        .h(px(22.))
                        .px(px(2.))
                        .rounded(px(11.))
                        .bg(if self.online_show_hidden {
                            colors.accent
                        } else {
                            colors.border_strong
                        })
                        .when(self.online_show_hidden, |el| el.justify_end())
                        .when(!self.online_show_hidden, |el| el.justify_start())
                        .child(
                            div()
                                .size(px(18.))
                                .rounded(px(9.))
                                .bg(colors.knob)
                                .border_1()
                                .border_color(colors.border_subtle),
                        ),
                );
            let show_hidden_group =
                self.attach_online_activation(show_hidden_group, true, switch_click, cx);

            let toolbar_row1 = div()
                .flex()
                .items_center()
                .gap(px(8.))
                .min_h(px(40.))
                .when(narrow, |el| el.flex_wrap())
                .child(filter_wrapper)
                .child(clear_filter)
                .child(show_hidden_group);

            let mut toolbar = div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(10.))
                .px(px(16.))
                .py(px(12.))
                .rounded(px(RADIUS_LG))
                .bg(colors.surface)
                .border_1()
                .border_color(colors.border_subtle)
                .child(toolbar_row1);

            if table_visible || selected_count > 0 {
                let download_dir =
                    download::effective_download_dir(&self.settings, self.store.data_dir());
                let full_path = download_dir.to_string_lossy().to_string();
                let hint_text = online_download_dir_hint(&download_dir);
                let download_selected = self.online_button(
                    "online-download-selected",
                    ONLINE_FOCUS_DOWNLOAD_SELECTED,
                    "下载勾选",
                    false,
                    selected_count > 0,
                    34.,
                    15.,
                    0.,
                    &colors,
                    window,
                    cx,
                    |this, _window, cx| this.download_selected_online_tracks(cx),
                );
                toolbar = toolbar.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .min_h(px(34.))
                        .pt(px(10.))
                        .border_t_1()
                        .border_color(colors.border_subtle)
                        .when(narrow, |el| el.flex_wrap())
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
                                .flex()
                                .flex_1()
                                .min_w(px(0.))
                                .justify_end()
                                .child(
                                    div()
                                        .id("online-download-dir-hint")
                                        .truncate()
                                        .max_w(px(if compact { 140. } else { 240. }))
                                        .text_size(px(11.5))
                                        .text_color(colors.muted)
                                        .text_right()
                                        .aria_label(format!("下载目录：{full_path}"))
                                        .child(hint_text),
                                ),
                        ),
                );
            }

            let mut results_section = div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(8.))
                .child(toolbar);

            // ---- summary ----
            if summary_visible {
                let mut summary = div()
                    .flex()
                    .flex_none()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(8.))
                    .gap_y(px(2.))
                    .text_size(px(12.));
                if searching {
                    let done = self.online_done_sources.len();
                    let total = self.online_search_sources.len();
                    let searching_text = if done < total {
                        format!(
                            "正在搜索「{}」… 已完成 {} / {} 个音源",
                            self.online_search_query, done, total
                        )
                    } else {
                        format!(
                            "已收到 {} 条结果，正在逐首获取可用直链…",
                            self.online_preview.len()
                        )
                    };
                    summary = summary
                        .child(icon("refresh", 12., colors.accent))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(colors.muted)
                                .child(searching_text),
                        );
                } else {
                    summary = summary.child(
                        div()
                            .text_size(px(12.))
                            .text_color(colors.muted)
                            .child("搜索完成："),
                    );
                    summary = summary.child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(colors.text)
                            .child(format!("{playable_total} 首可播放")),
                    );
                    if hidden_total > 0 {
                        summary = summary.child(
                            div()
                                .text_size(px(12.))
                                .text_color(colors.muted)
                                .child(format!(
                                    "· 已隐藏 {hidden_total} 首（未找到直链 {hidden_no_link} / 仅试听 {hidden_trial}）"
                                )),
                        );
                    }
                    if show_error_toggle {
                        let toggle_handle = self.online_focus_handle(ONLINE_FOCUS_ERRORS_TOGGLE, cx);
                        let toggle_focused = toggle_handle.is_focused(window);
                        let next_expanded = !errors_effective;
                        let toggle_click: Rc<dyn Fn(&mut Self, &mut Window, &mut Context<Self>)> =
                            Rc::new(move |this, _window, cx| {
                                this.online_errors_expanded = Some(next_expanded);
                                this.preserve_main_scroll_for_layout_change(cx);
                                cx.notify();
                            });
                        let toggle = div()
                            .id("online-errors-toggle")
                            .relative()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(4.))
                            .px(px(6.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(self.online_focus_border(
                                toggle_focused,
                                rgba(0x00000000),
                                &colors,
                            ))
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(12.))
                            .text_color(colors.error)
                            .hover(move |s| s.bg(colors.hover))
                            .track_focus(&toggle_handle)
                            .role(Role::Button)
                            .aria_label(if errors_effective {
                                "收起音源错误"
                            } else {
                                "展开音源错误"
                            })
                            .aria_expanded(errors_effective)
                            .when_some(
                                self.online_focus_measure(ONLINE_FOCUS_ERRORS_TOGGLE),
                                |el, measure| el.child(measure),
                            )
                            .child(format!("{} 个音源失败", self.online_errors.len()))
                            .child(icon(
                                if errors_effective {
                                    "chevron-up"
                                } else {
                                    "chevron-down"
                                },
                                11.,
                                colors.error,
                            ));
                        let toggle =
                            self.attach_online_activation(toggle, true, toggle_click, cx);
                        summary = summary.child(toggle);
                    }
                    if filter_active && playable_total > 0 {
                        let visible_playable = visible_rows
                            .iter()
                            .filter(|track| track.playable)
                            .count();
                        summary = summary.child(
                            div()
                                .text_size(px(12.))
                                .text_color(colors.text_secondary)
                                .child(format!(
                                    "· 筛选后显示 {visible_playable} / {playable_total} 首"
                                )),
                        );
                    }
                }
                results_section = results_section.child(summary);
            }

            // ---- error details ----
            if !self.online_errors.is_empty() && (all_failed || errors_effective) {
                let mut error_block = div().flex().flex_col().flex_none().gap(px(4.));
                for error in &self.online_errors {
                    error_block = error_block.child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(6.))
                            .child(icon("shield", 12., colors.error))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_size(px(12.))
                                    .text_color(colors.error)
                                    .whitespace_normal()
                                    .child(format!(
                                        "{}：{}",
                                        self.online_source_display_name(&error.source_id),
                                        error.message
                                    )),
                            ),
                    );
                }
                results_section = results_section.child(error_block);
            }

            inner = inner.child(results_section);
        }

        div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .min_w(px(0.))
            .px(px(PAGE_PADDING_X))
            .pt(px(PAGE_PADDING_Y))
            .pb(px(8.))
            .child(inner)
            .child(self.online_measure_canvas())
    }

    /// Div-based variable-height virtual rows: the top block and table header
    /// stay outside the virtualized area and are never recycled; only rows in
    /// the viewport + overdraw are mounted, absolutely positioned by the shared
    /// row layout.
    fn online_virtual_rows(
        &self,
        visible_rows: &[OnlineTrack],
        compact: bool,
        colors: &ThemeColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row_heights: Vec<f32> = visible_rows
            .iter()
            .map(|track| {
                let failed = matches!(
                    self.online_download_states.get(&track.key()),
                    Some(OnlineDownloadState::Failed(_))
                );
                online_row_height(failed)
            })
            .collect();
        let layout = online_rows_layout(&row_heights, ONLINE_ROW_GAP, PAGE_PADDING_Y);
        let model = self.scroll_model(ScrollRegion::Main);
        let viewport_height = if model.viewport_height > 0.5 {
            model.viewport_height
        } else {
            f32::from(window.viewport_size().height).max(1.0)
        };
        let measured_top = self.online_rows_top.get();
        let (rows_offset, overdraw) = if measured_top.is_finite() {
            (
                (model.offset - measured_top).max(0.0),
                ONLINE_VIRTUAL_OVERDRAW,
            )
        } else {
            // Before the first measurement, overdraw generously so no row that
            // may be visible is skipped while the rows area settles.
            let estimated_top = self.online_top_block_height.get()
                + ONLINE_TABLE_HEADER_HEIGHT
                + 8.0;
            (
                (model.offset - estimated_top).max(0.0),
                ONLINE_VIRTUAL_OVERDRAW + 1200.0,
            )
        };
        let range = online_visible_row_range(
            &row_heights,
            &layout,
            rows_offset,
            viewport_height,
            overdraw,
        );
        // Keep the focused row mounted even when paging/scrolling moves the
        // visible range away from it: unmounting the element that owns GPUI's
        // focused handle removes it from the dispatch tree, swallowing Tab and
        // PageUp/PageDown until focus is repaired. The row is one extra
        // absolutely positioned child, so layout and virtualization cost stay
        // unchanged.
        let focused_row = window.focused(cx).and_then(|focused| {
            let focus_key = self
                .online_focus_handles
                .borrow()
                .iter()
                .find(|(_, handle)| *handle == &focused)
                .map(|(key, _)| key.clone())?;
            let track_key = online_row_focus_track_key(&focus_key)?;
            visible_rows
                .iter()
                .position(|track| track.key() == track_key)
        });
        let mounted = online_mounted_row_indices(row_heights.len(), range, focused_row);
        let mut rows_container = div()
            .id("online-virtual-rows")
            .relative()
            .flex_none()
            .w_full()
            .min_w(px(0.))
            .h(px(layout.total_height))
            .child(self.online_rows_top_canvas());
        for index in mounted {
            let Some(track) = visible_rows.get(index) else {
                continue;
            };
            let row = self.online_result_row(track, index, compact, colors, window, cx);
            rows_container = rows_container.child(
                div()
                    .absolute()
                    .top(px(layout.tops[index]))
                    .left_0()
                    .right_0()
                    .px(px(PAGE_PADDING_X))
                    .child(row),
            );
        }
        rows_container.into_any_element()
    }

    // ------------------------------------------------------------------ page

    pub(super) fn page_online_search(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = self.colors();
        let window_width = f32::from(window.viewport_size().width);
        let content_width = online_content_width(
            window_width,
            self.sidebar_collapsed,
            self.drawer.is_some(),
        );
        let compact = online_uses_compact_layout(
            window_width,
            self.sidebar_collapsed,
            self.drawer.is_some(),
        );
        let narrow = content_width < ONLINE_FILTER_WRAP_BREAKPOINT;
        self.main_sticky_height.set(0.0);
        let header = self.page_header(
            "在线搜索",
            "聚合已安装的在线搜索插件搜索歌曲，支持在线播放或下载到设置的下载目录",
            &colors,
        );

        let availability = self.online_plugin_availability_state();
        if availability != OnlinePluginAvailability::Ready {
            let (title, hint) = match availability {
                OnlinePluginAvailability::NotInstalled => (
                    "尚未安装在线搜索插件",
                    "在线搜索由插件提供，请前往「插件管理」安装并启用带 online-search 能力的插件",
                ),
                OnlinePluginAvailability::DisabledOrInvalid
                | OnlinePluginAvailability::Ready => (
                    "在线搜索插件未启用",
                    "请在「插件管理」启用带 online-search 能力的插件后再搜索",
                ),
            };
            let action = self.online_button(
                "online-goto-plugins-btn",
                ONLINE_FOCUS_GOTO_PLUGINS,
                "前往插件管理",
                true,
                true,
                34.,
                15.,
                0.,
                &colors,
                window,
                cx,
                |this, _window, cx| {
                    this.set_view_internal(View::Plugins);
                    cx.notify();
                },
            );
            let panel = self.online_state_panel(
                "online-search",
                colors.muted,
                title,
                hint,
                &colors,
                Some(action.into_any_element()),
            );
            self.switch_main_backend(MainScrollBackend::Div);
            let body = div()
                .px(px(PAGE_PADDING_X))
                .pt(px(EMPTY_STATE_TOP_GAP))
                .pb(px(PAGE_PADDING_Y))
                .child(panel);
            let scroll = self.online_scroll_div("page-online-search-scroll", cx, body);
            let scrolled = self.scroll_model(ScrollRegion::Main).offset > 0.5;
            return self.finish_online_page(
                header,
                scroll.into_any_element(),
                None,
                scrolled,
                cx,
            );
        }

        let filter = self.online_filter_text.trim().to_string();
        let visible_rows = self.online_visible_tracks(&filter);
        let searching = self.online_searching;
        let has_toolbar = online_has_searched(
            &self.online_search_query,
            self.online_results.len() + self.online_preview.len(),
            self.online_errors.len(),
            self.online_searching,
        );

        // ---- unsearched state ----
        if !has_toolbar {
            let top =
                self.online_search_top_block(window, cx, compact, narrow, &filter, &visible_rows);
            let panel = self.online_state_panel(
                "search",
                colors.muted,
                "输入关键词开始在线搜索",
                "聚合已安装的在线搜索插件；双击结果或点击播放按钮获取音频后播放",
                &colors,
                None,
            );
            self.switch_main_backend(MainScrollBackend::Div);
            let body = div()
                .flex()
                .flex_col()
                .flex_none()
                .w_full()
                .min_w(px(0.))
                .child(top)
                .child(
                    div()
                        .px(px(PAGE_PADDING_X))
                        .pt(px(EMPTY_STATE_TOP_GAP))
                        .pb(px(PAGE_PADDING_Y))
                        .child(panel),
                );
            let scroll = self.online_scroll_div("page-online-search-scroll", cx, body);
            let scrolled = self.scroll_model(ScrollRegion::Main).offset > 0.5;
            return self.finish_online_page(
                header,
                scroll.into_any_element(),
                None,
                scrolled,
                cx,
            );
        }

        // ---- derived result values ----
        let (hidden_no_link, hidden_trial) = online::online_hidden_counts(&self.online_results);
        let hidden_total = hidden_no_link + hidden_trial;
        let playable_total =
            online_playable_total(searching, &self.online_preview, &self.online_results);
        let all_failed = online_all_sources_failed(
            playable_total,
            self.online_errors.len(),
            self.online_search_sources.len(),
        );
        let filter_active = !filter.is_empty();
        let result_state = online_result_state(
            searching,
            all_failed,
            filter_active,
            visible_rows.len(),
            playable_total,
            hidden_total,
            self.online_show_hidden,
        );
        let table_visible = !visible_rows.is_empty();

        // ---- Div backend page: shared top block + header outside rows ----
        self.switch_main_backend(MainScrollBackend::Div);
        self.main_sticky_height
            .set(if table_visible { STICKY_HEADER_HEIGHT } else { 0.0 });
        let top = self.online_search_top_block(window, cx, compact, narrow, &filter, &visible_rows);
        let mut content = div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .min_w(px(0.))
            .child(top);
        if table_visible {
            let offset = self.scroll_model(ScrollRegion::Main).offset;
            let pinned = self.online_table_is_pinned();
            let header_wrapper = div()
                .px(px(PAGE_PADDING_X))
                .pb(px(8.))
                .child(self.online_result_header(
                    &visible_rows,
                    compact,
                    &colors,
                    window,
                    cx,
                    !pinned,
                ));
            let rows_element: AnyElement =
                if should_virtualize_rows(visible_rows.len()) {
                    self.online_virtual_rows(&visible_rows, compact, &colors, window, cx)
                } else {
                    let mut rows_div = div()
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(px(ONLINE_ROW_GAP))
                        .flex_none()
                        .px(px(PAGE_PADDING_X))
                        .pb(px(PAGE_PADDING_Y))
                        .child(self.online_rows_top_canvas());
                    for (index, track) in visible_rows.iter().enumerate() {
                        rows_div = rows_div.child(self.online_result_row(
                            track, index, compact, &colors, window, cx,
                        ));
                    }
                    rows_div.into_any_element()
                };
            content = content.child(header_wrapper).child(rows_element);
            let overlay = pinned.then(|| {
                self.online_pinned_header(&visible_rows, compact, &colors, window, cx)
            });
            let scroll = self.online_scroll_div("page-online-search-scroll", cx, content);
            return self.finish_online_page(
                header,
                scroll.into_any_element(),
                overlay,
                offset > 0.5,
                cx,
            );
        }

        let panel = match result_state {
            OnlineResultState::Searching => {
                let hidden_preview = self
                    .online_preview
                    .iter()
                    .filter(|track| !track.playable)
                    .count();
                let hint = if !self.online_preview.is_empty()
                    && hidden_preview == self.online_preview.len()
                    && !self.online_show_hidden
                {
                    format!(
                        "已收到 {} 条结果，其中 {} 条暂不可播放已默认隐藏；打开「显示不可播放」可查看",
                        self.online_preview.len(),
                        hidden_preview
                    )
                } else {
                    "各音源返回后结果会逐步显示在这里".to_string()
                };
                self.online_state_panel(
                    "refresh",
                    colors.accent,
                    "正在搜索…",
                    &hint,
                    &colors,
                    None,
                )
            }
            OnlineResultState::AllFailed => self.online_state_panel(
                "shield",
                colors.muted,
                "全部音源搜索失败",
                "请检查网络连接或稍后重试；各音源错误见上方列表",
                &colors,
                None,
            ),
            OnlineResultState::FilterNoHit => {
                let action = self.online_button(
                    "online-state-clear-filter",
                    ONLINE_FOCUS_STATE_CLEAR_FILTER,
                    "清除筛选",
                    false,
                    true,
                    34.,
                    15.,
                    0.,
                    &colors,
                    window,
                    cx,
                    |this, window, cx| this.clear_online_filter(window, cx),
                );
                self.online_state_panel(
                    "search",
                    colors.muted,
                    "没有符合筛选条件的歌曲",
                    "调整筛选关键词，或点击「清除筛选」恢复全部",
                    &colors,
                    Some(action.into_any_element()),
                )
            }
            OnlineResultState::AllHidden => {
                let action = self.online_button(
                    "online-state-show-hidden",
                    ONLINE_FOCUS_STATE_SHOW_HIDDEN,
                    "显示不可播放",
                    false,
                    true,
                    34.,
                    15.,
                    0.,
                    &colors,
                    window,
                    cx,
                    |this, _window, cx| this.toggle_online_show_hidden(cx),
                );
                let title = format!("已隐藏 {hidden_total} 首不可播放曲目");
                let hint = format!(
                    "未找到直链 {hidden_no_link} 首 / 仅试听片段 {hidden_trial} 首；打开「显示不可播放」可查看条目与原因"
                );
                self.online_state_panel(
                    "music",
                    colors.muted,
                    &title,
                    &hint,
                    &colors,
                    Some(action.into_any_element()),
                )
            }
            OnlineResultState::NoResult => self.online_state_panel(
                "search",
                colors.muted,
                "没有找到相关歌曲",
                "换个关键词试试，或展开「搜索设置」勾选更多音源",
                &colors,
                None,
            ),
        };
        content = content.child(
            div()
                .px(px(PAGE_PADDING_X))
                .pt(px(EMPTY_STATE_TOP_GAP))
                .pb(px(PAGE_PADDING_Y))
                .child(panel),
        );
        let scroll = self.online_scroll_div("page-online-search-scroll", cx, content);
        let scrolled = self.scroll_model(ScrollRegion::Main).offset > 0.5;
        self.finish_online_page(header, scroll.into_any_element(), None, scrolled, cx)
    }
}
