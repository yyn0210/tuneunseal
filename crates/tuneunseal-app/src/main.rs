//! TuneUnseal entry point: CLI handling and GPUI desktop application startup.

mod app;
mod assets;
mod cli;
mod platform;
mod state;
mod theme;
mod views;
mod widgets;

use app::TuneUnsealApp;
use assets::Assets;
use cli::CliAction;
use gpui::{
    point, prelude::*, px, size, App, Bounds, Pixels, QuitMode, Size, TitlebarOptions, WindowBounds,
    WindowDecorations, WindowOptions,
};
use state::{FULL_MIN_HEIGHT, FULL_MIN_WIDTH};
use tuneunseal_core::APP_VERSION;

#[cfg(windows)]
fn system_scale_factor() -> f32 {
    // GPUI's Windows backend reports display bounds in physical pixels while window
    // bounds are scaled by the system DPI. Convert to logical units before centering.
    #[link(name = "user32")]
    extern "system" {
        fn GetDC(hwnd: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
        fn ReleaseDC(hwnd: *mut core::ffi::c_void, hdc: *mut core::ffi::c_void) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn GetDeviceCaps(hdc: *mut core::ffi::c_void, index: i32) -> i32;
    }
    const LOGPIXELSX: i32 = 88;
    unsafe {
        let hdc = GetDC(std::ptr::null_mut());
        if hdc.is_null() {
            return 1.0;
        }
        let dpi = GetDeviceCaps(hdc, LOGPIXELSX);
        ReleaseDC(std::ptr::null_mut(), hdc);
        if dpi >= 96 {
            dpi as f32 / 96.0
        } else {
            1.0
        }
    }
}

#[cfg(not(windows))]
fn system_scale_factor() -> f32 {
    1.0
}

/// Compute the initial window bounds and minimum size in logical pixels, clamped to
/// the primary display's visible area so the window stays on screen at any DPI.
fn window_geometry(cx: &App) -> (Bounds<Pixels>, Size<Pixels>) {
    let preferred = (1280.0_f32, 820.0_f32);
    let minimum = (FULL_MIN_WIDTH, FULL_MIN_HEIGHT);
    let work = cx.primary_display().map(|display| {
        let bounds = display.visible_bounds();
        let mut x = f32::from(bounds.origin.x);
        let mut y = f32::from(bounds.origin.y);
        let mut width = f32::from(bounds.size.width);
        let mut height = f32::from(bounds.size.height);
        if cfg!(windows) {
            let scale = system_scale_factor();
            x /= scale;
            y /= scale;
            width /= scale;
            height /= scale;
        }
        (x, y, width, height)
    });
    match work {
        Some((x, y, display_width, display_height))
            if display_width > 0.0 && display_height > 0.0 =>
        {
            let margin = 24.0_f32;
            let width = preferred
                .0
                .min(display_width - margin)
                .clamp(320.0, display_width);
            let height = preferred
                .1
                .min(display_height - margin)
                .clamp(320.0, display_height);
            let origin = point(
                px(x + ((display_width - width) / 2.0).max(0.0)),
                px(y + ((display_height - height) / 2.0).max(0.0)),
            );
            let min_size = size(
                px(minimum.0.min(display_width)),
                px(minimum.1.min(display_height)),
            );
            (Bounds::new(origin, size(px(width), px(height))), min_size)
        }
        _ => (
            Bounds::new(
                point(px(80.), px(60.)),
                size(px(preferred.0), px(preferred.1)),
            ),
            size(px(minimum.0), px(minimum.1)),
        ),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::parse_args(&args) {
        Ok(CliAction::Gui) => run_gui(),
        Ok(CliAction::Help) => {
            print!("{}", cli::HELP_TEXT);
        }
        Ok(CliAction::Version) => {
            println!("tuneunseal {APP_VERSION}");
        }
        Ok(CliAction::Decrypt { input, out_dir }) => {
            let code = cli::run_decrypt(&input, out_dir.as_deref());
            std::process::exit(code);
        }
        Err(message) => {
            eprintln!("错误：{message}\n");
            eprint!("{}", cli::HELP_TEXT);
            std::process::exit(2);
        }
    }
}

fn run_gui() {
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .with_assets(Assets)
        .run(|cx: &mut App| {
            widgets::text_input::bind_keys(cx);
            let (bounds, min_size) = window_geometry(cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // The minimum size depends on the active presentation mode
                // (mini player vs. full layout) and is enforced by TuneUnsealApp
                // from its window bounds observer.
                window_min_size: None,
                titlebar: Some(TitlebarOptions {
                    title: Some("TuneUnseal".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                app_owns_titlebar_drag: true,
                window_decorations: Some(WindowDecorations::Client),
                ..Default::default()
            };
            cx.open_window(options, move |window, cx| {
                cx.new(|cx| TuneUnsealApp::new(cx, window, min_size))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
