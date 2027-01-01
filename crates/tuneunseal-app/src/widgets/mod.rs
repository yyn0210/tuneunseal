//! Custom GPUI widgets and small visual helpers.

pub mod scrollbar;
pub mod text_area;
pub mod text_input;

use gpui::{div, prelude::*, px, Rgba, SharedString, Svg};

pub use text_area::TextArea;
pub use text_input::TextInput;

/// Render an embedded SVG icon tinted with `color`.
pub fn icon(name: &str, size: f32, color: Rgba) -> Svg {
    gpui::svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .flex_none()
        .size(px(size))
        .text_color(color)
}

/// A clickable icon button with a rounded hover background.
pub fn icon_button(
    id: impl Into<SharedString>,
    name: &str,
    size: f32,
    color: Rgba,
    hover_bg: Rgba,
    pad: f32,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .justify_center()
        .p(px(pad))
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .child(icon(name, size, color))
}
