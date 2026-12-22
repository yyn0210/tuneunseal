//! Design tokens for dark (red accent) and light (green accent) themes.

use gpui::{rgb, rgba, Rgba};
use tuneunseal_core::ThemeMode;

#[derive(Clone, Copy, Debug)]
pub struct ThemeColors {
    pub bg: Rgba,
    pub sidebar: Rgba,
    pub surface: Rgba,
    pub elevated: Rgba,
    pub border: Rgba,
    pub hover: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub on_accent: Rgba,
    pub success: Rgba,
    pub error: Rgba,
    pub accent_soft: Rgba,
    pub accent_border: Rgba,
}

pub fn theme(mode: ThemeMode) -> ThemeColors {
    match mode {
        ThemeMode::Dark => ThemeColors {
            bg: rgb(0x0F1014),
            sidebar: rgb(0x121318),
            surface: rgb(0x191A21),
            elevated: rgb(0x22232C),
            border: rgb(0x2A2C38),
            hover: rgb(0x252733),
            text: rgb(0xF3F4F8),
            muted: rgb(0x989BAC),
            accent: rgb(0xFF3B5C),
            accent_hover: rgb(0xFF5C77),
            on_accent: rgb(0xFFFFFF),
            success: rgb(0x35C759),
            error: rgb(0xFF6B6B),
            accent_soft: rgba(0xFF3B5C26),
            accent_border: rgba(0xFF3B5C66),
        },
        ThemeMode::Light => ThemeColors {
            bg: rgb(0xF5F6FA),
            sidebar: rgb(0xFFFFFF),
            surface: rgb(0xFFFFFF),
            elevated: rgb(0xF0F1F6),
            border: rgb(0xE2E4ED),
            hover: rgb(0xECEEF5),
            text: rgb(0x17181D),
            muted: rgb(0x6C7082),
            accent: rgb(0x12B76A),
            accent_hover: rgb(0x0EA45E),
            on_accent: rgb(0xFFFFFF),
            success: rgb(0x12B76A),
            error: rgb(0xE5484D),
            accent_soft: rgba(0x12B76A26),
            accent_border: rgba(0x12B76A66),
        },
    }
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
