//! Scroll runtime: per-region handles, overlay scrollbar state, keyboard
//! paging and session-only scroll memory (design §12.6–§12.8).

use crate::app::TuneUnsealApp;
use crate::state::*;
use crate::theme::ThemeColors;
use crate::widgets::scrollbar::{overlay_scrollbar, ScrollModel};
use gpui::{
    canvas, point, px, AnyElement, Bounds, Context, DispatchPhase, Div, IntoElement, MouseButton,
    MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollEvent,
    Stateful, Styled, Window,
};
use std::time::Instant;

/// Which GPUI scroll primitive drives the main content viewport right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MainScrollBackend {
    #[default]
    Div,
    Uniform,
}

#[derive(Clone, Debug)]
pub struct ScrollbarUiState {
    pub hovered: bool,
    pub dragging: bool,
    pub last_activity: Instant,
    pub opacity: f32,
}

impl Default for ScrollbarUiState {
    fn default() -> Self {
        Self {
            hovered: false,
            dragging: false,
            last_activity: Instant::now(),
            opacity: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ScrollbarDrag {
    pub region: ScrollRegion,
    pub grab_offset: f32,
}

impl TuneUnsealApp {
    // ------------------------------------------------------------------ handles & models

    fn main_handle_opt(&self) -> Option<gpui::ScrollHandle> {
        match self.main_scroll_backend.get() {
            MainScrollBackend::Div => Some(self.main_scroll.clone()),
            MainScrollBackend::Uniform => {
                Some(self.main_uniform_scroll.0.borrow().base_handle.clone())
            }
        }
    }

    pub(crate) fn scroll_handle_for(&self, region: ScrollRegion) -> Option<gpui::ScrollHandle> {
        match region {
            ScrollRegion::Main => self.main_handle_opt(),
            ScrollRegion::Sidebar => Some(self.sidebar_scroll.clone()),
            ScrollRegion::Queue => Some(self.queue_scroll.clone()),
            ScrollRegion::Lyrics => Some(self.lyrics_scroll.clone()),
            ScrollRegion::Immersive => Some(self.immersive_scroll.clone()),
            ScrollRegion::PluginOutput => Some(self.plugin_output_scroll.clone()),
            ScrollRegion::Modal => Some(self.modal_scroll.clone()),
        }
    }

    pub(crate) fn scroll_model(&self, region: ScrollRegion) -> ScrollModel {
        self.scroll_handle_for(region)
            .map(|handle| ScrollModel::from_handle(&handle))
            .unwrap_or_default()
    }

    pub(crate) fn scroll_region_bounds(&self, region: ScrollRegion) -> Option<Bounds<Pixels>> {
        let handle = self.scroll_handle_for(region)?;
        let bounds = handle.bounds();
        (bounds.size.height > px(0.)).then_some(bounds)
    }

    pub(crate) fn set_scroll_offset(&self, region: ScrollRegion, offset: f32) {
        let model = self.scroll_model(region);
        let clamped = clamp_scroll_offset(offset, model.max_offset);
        if let Some(handle) = self.scroll_handle_for(region) {
            handle.set_offset(point(px(0.), px(-clamped)));
        }
    }

    // ------------------------------------------------------------------ activity & tick

    pub(crate) fn mark_scroll_activity(&mut self, region: ScrollRegion) {
        let ui = self.scrollbar_ui.entry(region).or_default();
        ui.last_activity = Instant::now();
        if region == ScrollRegion::Main {
            // Only a user action on the main viewport supersedes a pending
            // main-page restore; local regions must never cancel it.
            self.pending_scroll_restore = None;
        }
    }

    pub(crate) fn on_region_scroll(&mut self, region: ScrollRegion, cx: &mut Context<Self>) {
        self.mark_scroll_activity(region);
        let mut notify = false;
        if region == ScrollRegion::Main {
            notify |= self.refresh_pinned_state();
        }
        if cx.reduce_motion() {
            let ui = self.scrollbar_ui.entry(region).or_default();
            ui.opacity = 1.0;
            notify = true;
        }
        if notify {
            cx.notify();
        }
    }

    /// Update the cached sticky-header pinned state; returns true only when the
    /// pinned flag changed so scrolling does not trigger redundant redraws.
    pub(crate) fn refresh_pinned_state(&self) -> bool {
        if self.view != View::OnlineSearch {
            return self.last_pinned_state.replace(false);
        }
        let pinned = self.online_table_is_pinned();
        self.last_pinned_state.replace(pinned) != pinned
    }

    /// Scroll listener for local scroll regions nested inside the main page
    /// (plugin action output): stop propagation so reaching the boundary never
    /// chains into the main page scroll.
    pub(crate) fn on_local_scroll(
        &mut self,
        region: ScrollRegion,
        _event: &ScrollEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mark_scroll_activity(region);
        if cx.reduce_motion() {
            let ui = self.scrollbar_ui.entry(region).or_default();
            ui.opacity = 1.0;
            cx.notify();
        }
        cx.stop_propagation();
    }

    /// Forward wheel scrolling from a fixed page header / pinned table header
    /// to the scroll region it belongs to.
    pub(crate) fn forward_scroll(
        &mut self,
        region: ScrollRegion,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.modal.is_some() && region != ScrollRegion::Modal {
            cx.stop_propagation();
            return;
        }
        let line_height = window.line_height();
        let delta = event.delta.pixel_delta(line_height);
        let model = self.scroll_model(region);
        if !model.is_scrollable() {
            cx.stop_propagation();
            return;
        }
        let target = model.offset - f32::from(delta.y);
        let clamped = clamp_scroll_offset(target, model.max_offset);
        if (clamped - model.offset).abs() > 0.01 {
            self.set_scroll_offset(region, clamped);
            self.mark_scroll_activity(region);
            cx.notify();
        }
        cx.stop_propagation();
    }

    /// Switch the scroll backend without losing the current pixel offset.
    pub(crate) fn switch_main_backend(&self, backend: MainScrollBackend) {
        let current = self.main_scroll_backend.get();
        if current == backend {
            return;
        }
        let offset = self.scroll_model(ScrollRegion::Main).offset;
        self.main_scroll_backend.set(backend);
        let offset = offset.max(0.0);
        match backend {
            MainScrollBackend::Div => {
                self.main_scroll
                    .set_offset(point(px(0.), px(-offset)));
            }
            MainScrollBackend::Uniform => {
                self.main_uniform_scroll
                    .0
                    .borrow()
                    .base_handle
                    .set_offset(point(px(0.), px(-offset)));
            }
        }
    }

    pub(crate) fn tick_scrollbars(&mut self, cx: &mut Context<Self>) -> bool {
        let now = Instant::now();
        let dt_ms = now
            .saturating_duration_since(self.last_scroll_tick)
            .as_secs_f32()
            * 1000.0;
        self.last_scroll_tick = now;
        let reduce_motion = cx.reduce_motion();
        let mut changed = false;
        for region in SCROLL_REGIONS {
            let dragging = self
                .scrollbar_drag
                .as_ref()
                .is_some_and(|drag| drag.region == region);
            let cursor_idle = self
                .scrollbar_ui
                .get(&region)
                .map(|ui| now.saturating_duration_since(ui.last_activity).as_millis() as u64)
                .unwrap_or(u64::MAX);
            let state = self.scrollbar_ui.entry(region).or_default();
            state.dragging = dragging;
            let target = scrollbar_target_opacity(state.hovered, dragging, cursor_idle);
            let next = advance_scrollbar_opacity(state.opacity, target, dt_ms, reduce_motion);
            if (next - state.opacity).abs() > 0.001 {
                state.opacity = next;
                changed = true;
            }
        }
        changed
    }

    pub(crate) fn clear_scroll_hover(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        for ui in self.scrollbar_ui.values_mut() {
            if ui.hovered {
                ui.hovered = false;
                changed = true;
            }
        }
        if changed {
            cx.notify();
        }
    }

    // ------------------------------------------------------------------ mouse interactions

    pub(crate) fn on_scrollbar_mouse_down(
        &mut self,
        region: ScrollRegion,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        let model = self.scroll_model(region);
        let Some((thumb_top, thumb_height)) = model.thumb() else {
            return;
        };
        let local_y = f32::from(event.position.y) - model.viewport_top;
        self.mark_scroll_activity(region);
        if local_y >= thumb_top && local_y <= thumb_top + thumb_height {
            self.scrollbar_drag = Some(ScrollbarDrag {
                region,
                grab_offset: local_y - thumb_top,
            });
            if let Some(ui) = self.scrollbar_ui.get_mut(&region) {
                ui.dragging = true;
            }
        } else {
            let step = scroll_page_step(model.viewport_height, self.sticky_height_for(region));
            let target = if local_y < thumb_top {
                model.offset - step
            } else {
                model.offset + step
            };
            self.set_scroll_offset(region, target);
        }
        cx.notify();
    }

    pub(crate) fn end_scrollbar_drag(&mut self, cx: &mut Context<Self>) {
        if let Some(drag) = self.scrollbar_drag.take() {
            if let Some(ui) = self.scrollbar_ui.get_mut(&drag.region) {
                ui.dragging = false;
                ui.last_activity = Instant::now();
            }
            cx.notify();
        }
    }

    /// Window-level capture mouse-move handler. Registered from the root
    /// canvas so it still receives events over `.occlude()` overlays (modal
    /// scrim, pinned table header) where the root hitbox is not hovered.
    pub(crate) fn on_window_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        cx: &mut Context<Self>,
    ) {
        let pointer: Point<Pixels> = event.position;
        // Recover if a release was missed outside the window: a move without
        // the left button held must never keep a drag alive.
        if event.pressed_button != Some(MouseButton::Left) {
            self.end_scrollbar_drag(cx);
            self.release_slider_drag(cx);
        }
        if let Some(drag) = self.scrollbar_drag {
            // Capture stops here while dragging the scrollbar so sliders and
            // other content controls underneath never see the drag moves.
            cx.stop_propagation();
            let region = drag.region;
            let model = self.scroll_model(region);
            let content_height = model.viewport_height + model.max_offset;
            if let Some(target) = scrollbar_drag_offset(
                f32::from(pointer.y),
                model.viewport_top,
                model.viewport_height,
                content_height,
                drag.grab_offset,
                SCROLLBAR_INSET,
            ) {
                let before = model.offset;
                self.set_scroll_offset(region, target);
                self.mark_scroll_activity(region);
                if (target - before).abs() > 0.01 {
                    cx.notify();
                }
            }
            return;
        }
        self.update_scroll_hover(pointer, cx);
    }

    fn update_scroll_hover(&mut self, pointer: Point<Pixels>, cx: &mut Context<Self>) {
        let mode = self.ui_mode.mode();
        let modal_open = self.modal.is_some();
        let mut changed = false;
        for region in SCROLL_REGIONS {
            let active = match region {
                ScrollRegion::Main => mode == UiMode::Normal && !modal_open,
                ScrollRegion::Sidebar => mode == UiMode::Normal && !modal_open,
                ScrollRegion::Queue => {
                    mode == UiMode::Normal && !modal_open && self.drawer == Some(DrawerTab::Queue)
                }
                ScrollRegion::Lyrics => {
                    mode == UiMode::Normal && !modal_open && self.drawer == Some(DrawerTab::Lyrics)
                }
                ScrollRegion::Immersive => mode == UiMode::ImmersiveLyrics && !modal_open,
                ScrollRegion::PluginOutput => {
                    mode == UiMode::Normal
                        && !modal_open
                        && matches!(self.view, View::PluginPage(_))
                }
                ScrollRegion::Modal => modal_open,
            };
            let hovered = active
                && self.scroll_model(region).is_scrollable()
                && self
                    .scroll_region_bounds(region)
                    .is_some_and(|bounds| bounds.contains(&pointer));
            let ui = self.scrollbar_ui.entry(region).or_default();
            if ui.hovered != hovered {
                ui.hovered = hovered;
                if hovered {
                    ui.last_activity = Instant::now();
                }
                changed = true;
            }
        }
        if changed {
            cx.notify();
        }
    }

    pub(crate) fn on_window_mouse_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        if event.button != MouseButton::Left {
            return;
        }
        self.end_scrollbar_drag(cx);
        self.release_slider_drag(cx);
    }

    pub(crate) fn on_window_mouse_exit(&mut self, event: &MouseExitEvent, cx: &mut Context<Self>) {
        self.clear_scroll_hover(cx);
        // While a button is still held the platform keeps delivering moves to
        // the window (pointer capture); only end drags once the button is up.
        if event.pressed_button.is_none() {
            self.end_scrollbar_drag(cx);
            self.release_slider_drag(cx);
        }
    }

    /// Suppress all wheel scrolling while a slider/progress drag is active.
    /// A window-level capture handler covers Div, uniform_list and any other
    /// scroll element uniformly.
    pub(crate) fn on_window_scroll(&mut self, _event: &ScrollEvent, cx: &mut Context<Self>) {
        if self.slider_dragging {
            cx.stop_propagation();
        }
    }

    fn release_slider_drag(&mut self, cx: &mut Context<Self>) {
        if self.slider_dragging {
            self.slider_dragging = false;
            cx.notify();
        }
    }

    /// End pointer drags when the window loses focus or a drag is cancelled.
    pub(crate) fn end_pointer_interactions(&mut self, cx: &mut Context<Self>) {
        self.end_scrollbar_drag(cx);
        self.release_slider_drag(cx);
    }

    /// Invisible full-size root canvas that registers the window-level capture
    /// listeners every frame. It is the root's first child so its listeners are
    /// registered before any scroll container or virtual list listener.
    pub(crate) fn scroll_event_bridge(&self, cx: &mut Context<Self>) -> AnyElement {
        let weak = cx.entity().downgrade();
        let move_weak = weak.clone();
        let up_weak = weak.clone();
        let exit_weak = weak.clone();
        let scroll_weak = weak;
        canvas(
            |_bounds: Bounds<Pixels>, _window: &mut Window, _cx: &mut gpui::App| (),
            move |_bounds: Bounds<Pixels>, (), window: &mut Window, _cx: &mut gpui::App| {
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _window, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ =
                            move_weak.update(cx, |app, cx| app.on_window_mouse_move(event, cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _window, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ = up_weak.update(cx, |app, cx| app.on_window_mouse_up(event, cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseExitEvent, phase, _window, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ =
                            exit_weak.update(cx, |app, cx| app.on_window_mouse_exit(event, cx));
                    }
                });
                window.on_mouse_event(move |event: &ScrollEvent, phase, _window, cx| {
                    if phase == DispatchPhase::Capture {
                        let _ =
                            scroll_weak.update(cx, |app, cx| app.on_window_scroll(event, cx));
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .into_any_element()
    }

    // ------------------------------------------------------------------ overlay builder

    pub(crate) fn scrollbar_overlay_for(
        &self,
        region: ScrollRegion,
        id: &'static str,
        colors: &ThemeColors,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let model = self.scroll_model(region);
        if !model.is_scrollable() {
            return None;
        }
        let ui = self.scrollbar_ui.get(&region).cloned().unwrap_or_default();
        let dragging = self
            .scrollbar_drag
            .as_ref()
            .is_some_and(|drag| drag.region == region);
        overlay_scrollbar(
            id,
            model,
            ui.opacity,
            ui.hovered,
            dragging,
            colors,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.on_scrollbar_mouse_down(region, event, window, cx);
            }),
        )
    }

    // ------------------------------------------------------------------ keyboard paging

    pub(crate) fn sticky_height_for(&self, region: ScrollRegion) -> f32 {
        if region == ScrollRegion::Main {
            self.main_sticky_height.get()
        } else {
            0.0
        }
    }

    /// Handle PageUp/PageDown/Home/End for the active scroll region.
    /// Returns true when the key was consumed by page scrolling.
    pub(crate) fn handle_scroll_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let scroll_key = match key {
            "pageup" => ScrollKey::PageUp,
            "pagedown" => ScrollKey::PageDown,
            "home" => ScrollKey::Home,
            "end" => ScrollKey::End,
            _ => return false,
        };
        let mode = self.ui_mode.mode();
        if mode != UiMode::Normal {
            return false;
        }
        if self.text_input_focused(window, cx)
            || self.online_query_input.read(cx).is_composing()
            || self.online_filter_input.read(cx).is_composing()
        {
            return false;
        }
        if self.pending_plugin_permission.is_some() {
            return true;
        }
        if self.modal.is_some() {
            let region = ScrollRegion::Modal;
            let model = self.scroll_model(region);
            if let Some(target) =
                keyboard_scroll_target(model.offset, model.max_offset, scroll_key, model.viewport_height, 0.0)
            {
                self.set_scroll_offset(region, target);
                self.mark_scroll_activity(region);
                cx.notify();
            }
            return true;
        }
        let region = ScrollRegion::Main;
        let model = self.scroll_model(region);
        let sticky = self.sticky_height_for(region);
        if let Some(target) = keyboard_scroll_target(
            model.offset,
            model.max_offset,
            scroll_key,
            model.viewport_height,
            sticky,
        ) {
            self.set_scroll_offset(region, target);
            self.mark_scroll_activity(region);
            cx.notify();
        }
        true
    }

    // ------------------------------------------------------------------ scroll memory

    pub(crate) fn record_main_scroll(&mut self) {
        let key = self.scroll_key.clone();
        let model = self.scroll_model(ScrollRegion::Main);
        if model.viewport_height > 0.0 || model.offset > 0.0 {
            self.scroll_memory.record(key, model.offset);
        }
    }

    /// Seed both main scroll handles so the target page's first frame renders
    /// at the remembered offset before GPUI prepaint clamps it to the new
    /// content height.
    fn seed_main_scroll_offsets(&self, target: f32) {
        let offset = point(px(0.), px(-target.max(0.0)));
        self.main_scroll.set_offset(offset);
        self.main_uniform_scroll.0.borrow().base_handle.set_offset(offset);
    }

    fn queue_main_scroll_restore(&mut self, key: ScrollMemoryKey, target: f32) {
        self.pending_scroll_restore = Some(PendingScrollRestore {
            key,
            target,
            created_generation: self.main_scroll_layout_generation.get(),
            wait_ticks: 0,
        });
    }

    /// Record the outgoing page and start restoring the new context.
    pub(crate) fn begin_main_scroll_context(&mut self, key: ScrollMemoryKey, reset: bool) {
        self.record_main_scroll();
        self.scroll_key = key.clone();
        let target = if reset {
            self.scroll_memory.remove(&key);
            0.0
        } else {
            self.scroll_memory.get(&key).unwrap_or(0.0)
        };
        self.queue_main_scroll_restore(key, target);
        self.seed_main_scroll_offsets(target);
        self.last_pinned_state.set(false);
    }

    /// Reset the active page offset to the top (new search, cleared data...).
    pub(crate) fn reset_main_scroll_to_top(&mut self, key: Option<ScrollMemoryKey>) {
        if let Some(key) = &key {
            self.scroll_memory.remove(key);
        }
        match &key {
            Some(k) if k != &self.scroll_key => return,
            _ => {}
        }
        let current_key = self.scroll_key.clone();
        self.queue_main_scroll_restore(current_key, 0.0);
        self.seed_main_scroll_offsets(0.0);
        self.last_pinned_state.set(false);
    }

    /// Preserve the current offset across a layout change (expanding error
    /// details, settings panels...) and clamp it once the new layout settles.
    pub(crate) fn preserve_main_scroll_for_layout_change(&mut self, cx: &mut Context<Self>) {
        let model = self.scroll_model(ScrollRegion::Main);
        let current_key = self.scroll_key.clone();
        self.queue_main_scroll_restore(current_key, model.offset.max(0.0));
        cx.notify();
    }

    pub(crate) fn apply_pending_scroll_restore(&mut self, cx: &mut Context<Self>) -> bool {
        let current_key = self.scroll_key.clone();
        let layout_generation = self.main_scroll_layout_generation.get();
        let model = self.scroll_model(ScrollRegion::Main);
        let step = step_main_scroll_restore(
            &mut self.pending_scroll_restore,
            &current_key,
            layout_generation,
            model.viewport_height,
            model.max_offset,
        );
        match step {
            MainScrollRestoreStep::Apply(offset) => {
                if (model.offset - offset).abs() > 0.5 {
                    self.set_scroll_offset(ScrollRegion::Main, offset);
                }
                self.last_pinned_state.set(false);
                cx.notify();
                true
            }
            MainScrollRestoreStep::Idle
            | MainScrollRestoreStep::Waiting
            | MainScrollRestoreStep::Cancelled => false,
        }
    }

    pub(crate) fn on_library_tab_change(&mut self, tab: LibraryTab, cx: &mut Context<Self>) {
        if self.library_tab == tab {
            return;
        }
        self.record_main_scroll();
        self.library_tab = tab;
        let key = ScrollMemoryKey::Library(tab);
        self.scroll_key = key.clone();
        let target = self.scroll_memory.get(&key).unwrap_or(0.0);
        self.queue_main_scroll_restore(key, target);
        self.seed_main_scroll_offsets(target);
        self.last_pinned_state.set(false);
        cx.notify();
    }

    /// Prepaint probe placed immediately after the active main scroll
    /// container. By the time it prepaints, GPUI has refreshed that handle's
    /// bounds and max_offset, so advancing the generation confirms the target
    /// page's first layout is complete.
    pub(crate) fn main_scroll_layout_probe(&self) -> AnyElement {
        let generation = self.main_scroll_layout_generation.clone();
        canvas(
            move |_bounds: Bounds<Pixels>, _window: &mut Window, _cx: &mut gpui::App| {
                generation.set(generation.get().wrapping_add(1));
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
}
