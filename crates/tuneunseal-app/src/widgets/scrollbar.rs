//! Overlay scrollbar widget and sticky-header decoration helpers (design §12.6).
//!
//! Scroll containers set `scrollbar_width(px(0.))` so GPUI reserves no layout
//! space; the scrollbar is painted as an absolutely positioned sibling over the
//! right edge of the relative wrapper. The hit area is 12px wide, the visible
//! thumb is 8px, and no hitbox is created when the content fits the viewport.

use crate::state::{
    scrollbar_thumb_geometry, SCROLLBAR_HIT_WIDTH, SCROLLBAR_INSET, SCROLLBAR_RADIUS,
    SCROLLBAR_WIDTH, STICKY_SHADOW_HEIGHT,
};
use crate::theme::ThemeColors;
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, App, Div, ElementId, MouseButton,
    MouseDownEvent, ScrollHandle, Window,
};

/// Snapshot of a scroll handle's geometry for the overlay scrollbar.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScrollModel {
    pub viewport_top: f32,
    pub viewport_height: f32,
    pub max_offset: f32,
    /// Positive pixels scrolled from the top.
    pub offset: f32,
}

impl ScrollModel {
    pub fn from_handle(handle: &ScrollHandle) -> Self {
        let bounds = handle.bounds();
        let viewport_top = f32::from(bounds.origin.y);
        let viewport_height = f32::from(bounds.size.height);
        let max_offset = f32::from(handle.max_offset().y).max(0.0);
        let offset = (-f32::from(handle.offset().y)).max(0.0);
        Self {
            viewport_top,
            viewport_height,
            max_offset,
            offset,
        }
    }

    pub fn is_scrollable(&self) -> bool {
        self.viewport_height > 0.5 && self.max_offset > 0.5
    }

    pub fn thumb(&self) -> Option<(f32, f32)> {
        if !self.is_scrollable() {
            return None;
        }
        scrollbar_thumb_geometry(
            self.viewport_height,
            self.viewport_height + self.max_offset,
            self.offset,
            SCROLLBAR_INSET,
        )
    }
}

/// Alpha for the thumb: rest = muted 75%, hover/active = muted 100%.
pub fn thumb_color(colors: &ThemeColors, hovered: bool, dragging: bool, opacity: f32) -> gpui::Rgba {
    let strength = if hovered || dragging { 1.0 } else { 0.75 };
    colors.muted.opacity(strength * opacity.clamp(0.0, 1.0))
}

/// Paint the overlay scrollbar over the right edge of a relative wrapper.
/// Returns `None` when the content fits (no thumb, no hit area) or while the
/// scrollbar is fully faded out.
pub fn overlay_scrollbar<F>(
    id: impl Into<ElementId>,
    model: ScrollModel,
    opacity: f32,
    hovered: bool,
    dragging: bool,
    colors: &ThemeColors,
    on_mouse_down: F,
) -> Option<gpui::Stateful<Div>>
where
    F: Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
{
    let (top, height) = model.thumb()?;
    // Keep the 12px hit strip mounted whenever the region is scrollable, even
    // before the fade-in tick makes the thumb visible: the first click/drag
    // after entering a scroll area must not fall through to content beneath.
    // The thumb itself is only painted once opacity rises.
    let color = thumb_color(colors, hovered, dragging, opacity);
    let mut overlay = div()
        .id(id)
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .w(px(SCROLLBAR_HIT_WIDTH))
        .cursor_pointer()
        // Block clicks/hover from reaching rows and buttons beneath the hit
        // area while still letting wheel events scroll the content below.
        .block_mouse_except_scroll()
        .on_mouse_down(MouseButton::Left, on_mouse_down);
    if opacity > 0.001 {
        overlay = overlay.child(
            div()
                .absolute()
                .right(px(SCROLLBAR_INSET))
                .top(px(top))
                .w(px(SCROLLBAR_WIDTH))
                .h(px(height))
                .rounded(px(SCROLLBAR_RADIUS))
                .bg(color),
        );
    }
    Some(overlay)
}

/// 6px `player_shadow` gradient directly below a pinned/fixed header boundary.
/// Positioned absolutely so appearing/disappearing never changes layout.
pub fn sticky_shadow_below(colors: &ThemeColors) -> Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(-STICKY_SHADOW_HEIGHT))
        .h(px(STICKY_SHADOW_HEIGHT))
        .bg(linear_gradient(
            180.,
            linear_color_stop(colors.player_shadow, 0.),
            linear_color_stop(colors.player_shadow.alpha(0.0), 1.),
        ))
}

/// 6px `player_shadow` gradient pinned to the top edge of a scroll viewport.
/// Painted after the scroll element so row/card backgrounds cannot cover it.
pub fn scroll_shadow_top(colors: &ThemeColors) -> Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .top_0()
        .h(px(STICKY_SHADOW_HEIGHT))
        .bg(linear_gradient(
            180.,
            linear_color_stop(colors.player_shadow, 0.),
            linear_color_stop(colors.player_shadow.alpha(0.0), 1.),
        ))
}
