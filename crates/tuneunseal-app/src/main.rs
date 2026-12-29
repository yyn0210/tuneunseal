//! TuneUnseal entry point: CLI handling and GPUI desktop application startup.

// Release builds use the Windows GUI subsystem so launching from Explorer, a shortcut,
// or `Start-Process` never creates a console window. CLI invocations attach to the
// caller's console (or keep inherited redirected handles) in `attach_parent_console`.
// Debug builds stay on the console subsystem to keep `cargo run` and tests unchanged.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod assets;
mod cli;
mod legal;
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

/// Attach a GUI-subsystem Windows process to the caller's console for CLI commands.
///
/// The release binary has no console of its own; without this, output from `--help`,
/// `--version`, and argument errors would be lost when run interactively from
/// cmd/PowerShell/Windows Terminal. Redirection and pipes keep the handles inherited at
/// process startup, so only missing standard handles are replaced.
#[cfg(all(windows, not(debug_assertions)))]
fn attach_parent_console() {
    use std::fs::OpenOptions;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
    use windows::Win32::System::Console::{
        AttachConsole, GetConsoleWindow, GetStdHandle, SetStdHandle, ATTACH_PARENT_PROCESS,
        STD_ERROR_HANDLE, STD_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };

    unsafe fn existing_std_handle(which: STD_HANDLE) -> Option<HANDLE> {
        let handle = GetStdHandle(which).ok()?;
        if handle.0.is_null() || handle.0 == INVALID_HANDLE_VALUE.0 {
            None
        } else {
            Some(handle)
        }
    }

    unsafe {
        // Already attached to a console: keep the existing handles untouched.
        if !GetConsoleWindow().0.is_null() {
            return;
        }
        let stdout = existing_std_handle(STD_OUTPUT_HANDLE);
        let stderr = existing_std_handle(STD_ERROR_HANDLE);
        let stdin = existing_std_handle(STD_INPUT_HANDLE);
        if stdout.is_some() && stderr.is_some() && stdin.is_some() {
            return;
        }
        if AttachConsole(ATTACH_PARENT_PROCESS).is_err() {
            return;
        }
        if stdout.is_none() || stderr.is_none() {
            if let Ok(file) = OpenOptions::new().read(true).write(true).open("CONOUT$") {
                let handle = HANDLE(file.as_raw_handle());
                if stdout.is_none() {
                    let _ = SetStdHandle(STD_OUTPUT_HANDLE, handle);
                }
                if stderr.is_none() {
                    let _ = SetStdHandle(STD_ERROR_HANDLE, handle);
                }
                // Keep the console handle open for the lifetime of the process.
                std::mem::forget(file);
            }
        }
        if stdin.is_none() {
            if let Ok(file) = OpenOptions::new().read(true).write(true).open("CONIN$") {
                let _ = SetStdHandle(STD_INPUT_HANDLE, HANDLE(file.as_raw_handle()));
                std::mem::forget(file);
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // GUI launches (no arguments) must never attach to or create a console window.
    #[cfg(all(windows, not(debug_assertions)))]
    if !args.is_empty() {
        attach_parent_console();
    }
    match cli::parse_args(&args) {
        Ok(CliAction::Gui) => run_gui(),
        Ok(CliAction::Help) => {
            print!("{}", cli::help_text());
        }
        Ok(CliAction::Version) => {
            println!("tuneunseal {APP_VERSION}");
        }
        Err(message) => {
            if let Some(code) = cli::try_run_plugin_command(&args) {
                std::process::exit(code);
            }
            eprintln!("错误：{message}\n");
            eprint!("{}", cli::help_text());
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
                // Keep the X11 WM_CLASS and Wayland xdg_toplevel app_id in sync
                // with StartupWMClass=tuneunseal in packaging/linux/tuneunseal.desktop.
                app_id: Some("tuneunseal".into()),
                ..Default::default()
            };
            cx.open_window(options, move |window, cx| {
                cx.new(|cx| TuneUnsealApp::new(cx, window, min_size))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
