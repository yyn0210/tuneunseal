//! Design tokens for the dark (crimson accent) and light (emerald accent) themes.
//!
//! Token values are intentionally centralised here so every view shares the
//! same surface ramp, text hierarchy, radius scale and control sizing.

use gpui::{linear_color_stop, linear_gradient, rgb, rgba, Background, Rgba};
use tuneunseal_core::ThemeMode;

#[derive(Clone, Copy, Debug)]
pub struct ThemeColors {
    /// Window backdrop.
    pub bg: Rgba,
    /// Navigation sidebar surface.
    pub sidebar: Rgba,
    /// Raised card surface.
    pub surface: Rgba,
    /// Inputs and secondary controls.
    pub elevated: Rgba,
    /// Standard border.
    pub border: Rgba,
    /// Hairline divider / quiet border.
    pub border_subtle: Rgba,
    /// Emphasised border for hovered / focused controls.
    pub border_strong: Rgba,
    /// Hover fill for rows and controls.
    pub hover: Rgba,
    /// Primary text.
    pub text: Rgba,
    /// Secondary text for descriptions and metadata.
    pub text_secondary: Rgba,
    /// Muted text for captions and hints.
    pub muted: Rgba,
    /// Brand accent.
    pub accent: Rgba,
    /// Accent hover state.
    pub accent_hover: Rgba,
    /// Text / glyphs placed on the accent fill.
    pub on_accent: Rgba,
    pub success: Rgba,
    pub error: Rgba,
    /// Translucent accent fill for selected rows and chips.
    pub accent_soft: Rgba,
    /// Translucent accent border for selected chips.
    pub accent_border: Rgba,
    /// Bottom player bar / mini surface.
    pub player_card: Rgba,
    /// Soft drop shadow under floating layers (modal / mini).
    pub player_shadow: Rgba,
    /// Slender slider knob.
    pub knob: Rgba,
    /// Right-hand drawer surface.
    pub panel: Rgba,
    /// Modal scrim.
    pub overlay: Rgba,
    /// Ambient wash derived from the accent behind the content area.
    pub ambient: Rgba,
}

/// Corner radii (logical pixels).
pub const RADIUS_XS: f32 = 6.0;
pub const RADIUS_SM: f32 = 8.0;
pub const RADIUS_MD: f32 = 10.0;
pub const RADIUS_LG: f32 = 14.0;
pub const RADIUS_XL: f32 = 18.0;

/// Spacing scale (logical pixels).
pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;
pub const SPACE_XL: f32 = 24.0;

/// Shell layout metrics.
pub const TOP_BAR_HEIGHT: f32 = 56.0;
pub const SIDEBAR_WIDTH: f32 = 236.0;
pub const SIDEBAR_COLLAPSED_WIDTH: f32 = 64.0;
pub const DRAWER_WIDTH: f32 = 320.0;
pub const PAGE_PADDING_X: f32 = 28.0;
pub const PAGE_PADDING_Y: f32 = 24.0;

/// Control metrics.
pub const CONTROL_HEIGHT: f32 = 34.0;
pub const INPUT_HEIGHT: f32 = 40.0;

/// Type scale (logical pixels).
pub const TEXT_DISPLAY: f32 = 28.0;
pub const TEXT_TITLE: f32 = 24.0;
pub const TEXT_HEADING: f32 = 15.0;
pub const TEXT_BODY: f32 = 13.5;
pub const TEXT_SMALL: f32 = 12.0;
pub const TEXT_CAPTION: f32 = 11.0;

pub fn theme(mode: ThemeMode) -> ThemeColors {
    match mode {
        ThemeMode::Dark => ThemeColors {
            bg: rgb(0x0B0C10),
            sidebar: rgb(0x0F1015),
            surface: rgb(0x15171E),
            elevated: rgb(0x1C1F28),
            border: rgb(0x262A36),
            border_subtle: rgb(0x1C1F29),
            border_strong: rgb(0x383D4D),
            hover: rgb(0x1E222D),
            text: rgb(0xF4F5F8),
            text_secondary: rgb(0xC7CAD5),
            muted: rgb(0x8E92A3),
            accent: rgb(0xFF3B5C),
            accent_hover: rgb(0xFF5672),
            on_accent: rgb(0xFFFFFF),
            success: rgb(0x3DD68C),
            error: rgb(0xFF6B6B),
            accent_soft: rgba(0xFF3B5C24),
            accent_border: rgba(0xFF3B5C66),
            player_card: rgb(0x101116),
            player_shadow: rgba(0x00000073),
            knob: rgb(0xFFFFFF),
            panel: rgb(0x101117),
            overlay: rgba(0x000000B8),
            ambient: rgba(0xFF3B5C1F),
        },
        ThemeMode::Light => ThemeColors {
            bg: rgb(0xF3F5F9),
            sidebar: rgb(0xFAFBFD),
            surface: rgb(0xFFFFFF),
            elevated: rgb(0xEEF1F6),
            border: rgb(0xE1E5EE),
            border_subtle: rgb(0xE8EBF2),
            border_strong: rgb(0xC9CFDC),
            hover: rgb(0xE9EDF4),
            text: rgb(0x13151A),
            text_secondary: rgb(0x3C4150),
            muted: rgb(0x626879),
            accent: rgb(0x087A4E),
            accent_hover: rgb(0x06663F),
            on_accent: rgb(0xFFFFFF),
            success: rgb(0x087A4E),
            error: rgb(0xC92532),
            accent_soft: rgba(0x087A4E1F),
            accent_border: rgba(0x087A4E59),
            player_card: rgb(0xFFFFFF),
            player_shadow: rgba(0x13151A14),
            knob: rgb(0xFFFFFF),
            panel: rgb(0xFFFFFF),
            overlay: rgba(0x13151A66),
            ambient: rgba(0x087A4E14),
        },
    }
}

/// Subtle top-to-transparent ambient wash for the content backdrop.
pub fn ambient_wash(colors: &ThemeColors, angle: f32) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(colors.ambient, 0.0),
        linear_color_stop(rgba(0x00000000), 0.86),
    )
}

/// Platform Chinese UI font family.
pub fn ui_font() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "Microsoft YaHei UI"
    }
    #[cfg(target_os = "macos")]
    {
        "PingFang SC"
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        "Noto Sans CJK SC"
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
    {
        "sans-serif"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Rgba) -> f32 {
        let channel = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
    }

    fn contrast(a: Rgba, b: Rgba) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn themes_share_token_structure_with_distinct_palettes() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let c = theme(mode);
            assert!(c.accent_soft.a < 0.3, "accent_soft should stay translucent");
            assert!(c.ambient.a > 0.0 && c.ambient.a < 0.25);
            assert!(c.overlay.a > 0.3);
            assert!(SIDEBAR_COLLAPSED_WIDTH < SIDEBAR_WIDTH);
            assert!(RADIUS_SM < RADIUS_MD && RADIUS_MD < RADIUS_LG && RADIUS_LG < RADIUS_XL);
            assert!(TEXT_CAPTION < TEXT_SMALL && TEXT_SMALL < TEXT_BODY && TEXT_BODY < TEXT_HEADING);
        }
        let dark = theme(ThemeMode::Dark);
        let light = theme(ThemeMode::Light);
        assert!(luminance(dark.bg) < luminance(light.bg));
        assert!(luminance(dark.text) > luminance(dark.surface));
        assert!(luminance(light.text) < luminance(light.surface));
    }

    #[test]
    fn text_tokens_meet_contrast_targets() {
        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let c = theme(mode);
            for surface in [c.bg, c.sidebar, c.surface, c.elevated, c.panel, c.player_card] {
                assert!(
                    contrast(c.text, surface) >= 7.0,
                    "{mode:?}: primary text contrast too low"
                );
                assert!(
                    contrast(c.text_secondary, surface) >= 5.5,
                    "{mode:?}: secondary text contrast too low"
                );
                assert!(
                    contrast(c.muted, surface) >= 4.5,
                    "{mode:?}: muted text contrast too low"
                );
            }
            assert!(
                contrast(c.accent, c.bg) >= 4.5 && contrast(c.accent, c.surface) >= 4.5,
                "{mode:?}: accent text contrast too low"
            );
            assert!(
                contrast(c.error, c.surface) >= 4.5 && contrast(c.success, c.surface) >= 4.5,
                "{mode:?}: status text contrast too low"
            );
            assert!(
                contrast(c.on_accent, c.accent) >= 3.0,
                "{mode:?}: text on accent fill needs at least 3:1"
            );
            assert!(
                contrast(c.border_strong, c.surface) >= 1.2,
                "{mode:?}: strong border must stay visible against cards"
            );
        }
    }
}
