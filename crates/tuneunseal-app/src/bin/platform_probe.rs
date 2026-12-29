//! Manual smoke probe for the system tray / global media-key integration.
//!
//! Run with:
//!   cargo run -p tuneunseal-app --bin platform_probe
//!   cargo run -p tuneunseal-app --bin platform_probe -- --race
//!   cargo run -p tuneunseal-app --bin platform_probe -- --inject
//!
//! Default mode starts the integration, waits for the tray thread to initialise, prints the
//! status, exercises the window helpers (no `TuneUnseal` main window is expected in this probe,
//! so both return `false`), and finally measures how long shutdown/drop takes.
//!
//! `--race` starts and immediately drops the integration 20 times to exercise the
//! shutdown-before-window-exists race and reports the slowest start/drop durations.
//!
//! `--inject` (Windows only) posts synthetic tray/hotkey/menu messages to the tray message window
//! and checks the resulting `SystemAction` sequence, then creates a real native window titled
//! `TuneUnseal` to verify `show_main_window` / `hide_main_window`.

#[path = "../platform/mod.rs"]
mod platform;

use std::time::{Duration, Instant};

fn probe_once() {
    println!("platform_probe: starting system integration...");
    let started = Instant::now();
    let sys = platform::SystemIntegration::start();
    println!("start() returned in {:?}", started.elapsed());

    std::thread::sleep(Duration::from_millis(1200));

    let status = sys.status();
    println!("status after 1200ms: {status:?}");
    println!(
        "show_main_window (false expected without a main window): {}",
        platform::show_main_window()
    );
    println!(
        "hide_main_window (false expected without a main window): {}",
        platform::hide_main_window()
    );
    println!("pending actions: {:?}", sys.drain_actions());

    let before_drop = Instant::now();
    drop(sys);
    println!("drop/shutdown took {:?}", before_drop.elapsed());
    println!("platform_probe: done");
}

fn race_probe() {
    let mut max_start = Duration::ZERO;
    let mut max_drop = Duration::ZERO;
    for round in 0..20 {
        let t0 = Instant::now();
        let sys = platform::SystemIntegration::start();
        let start = t0.elapsed();
        let t1 = Instant::now();
        drop(sys);
        let drop_time = t1.elapsed();
        max_start = max_start.max(start);
        max_drop = max_drop.max(drop_time);
        if round == 0 || round == 19 {
            println!("race round {round}: start={start:?} drop={drop_time:?}");
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    println!("race probe: max start={max_start:?}, max drop={max_drop:?}");
}

#[cfg(windows)]
fn interaction_probe() {
    use windows::core::w;
    use windows::Win32::Foundation::{HINSTANCE, LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, FindWindowExW, GetWindowTextW, IsWindowVisible, PostMessageW,
        HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_COMMAND, WM_HOTKEY, WM_LBUTTONUP,
    };

    let sys = platform::SystemIntegration::start();
    std::thread::sleep(Duration::from_millis(600));
    println!("status before interaction: {:?}", sys.status());

    // 1) Synthetic tray / hotkey / menu messages routed through the real window procedure.
    match unsafe {
        FindWindowExW(
            Some(HWND_MESSAGE),
            None,
            w!("TuneUnsealTrayMessageWindow"),
            w!("TuneUnsealTray"),
        )
    } {
        Ok(hwnd) => {
            println!("found tray message window: {hwnd:?}");
            let _ = unsafe { PostMessageW(Some(hwnd), WM_APP + 1, WPARAM(1), LPARAM(WM_LBUTTONUP as isize)) };
            for id in 1..=4usize {
                let _ = unsafe { PostMessageW(Some(hwnd), WM_HOTKEY, WPARAM(id), LPARAM(0)) };
            }
            for id in 1001..=1004usize {
                let _ = unsafe { PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(id), LPARAM(0)) };
            }
            std::thread::sleep(Duration::from_millis(300));
            let actions = sys.drain_actions();
            println!("injected actions ({}): {:?}", actions.len(), actions);
        }
        Err(error) => println!("tray message window not found: {error}"),
    }

    // 2) Main-window helpers against a real native window titled `TuneUnseal`.
    unsafe {
        if let Ok(module) = GetModuleHandleW(None) {
            let instance = HINSTANCE(module.0);
            let created = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("TuneUnseal"),
                WINDOW_STYLE(0x00CF_0000), // WS_OVERLAPPEDWINDOW (starts hidden)
                80,
                80,
                320,
                200,
                None,
                None,
                Some(instance),
                None,
            );
            match created {
                Ok(window) => {
                    println!("created test window titled TuneUnseal: {window:?}");
                    let shown = platform::show_main_window();
                    println!("show_main_window -> {shown} (visible now: {})", IsWindowVisible(window).0 != 0);
                    let hidden = platform::hide_main_window();
                    println!("hide_main_window -> {hidden} (visible now: {})", IsWindowVisible(window).0 != 0);
                    let mut title = [0u16; 32];
                    let len = GetWindowTextW(window, &mut title);
                    println!("test window title length = {len}");
                    let _ = DestroyWindow(window);
                    println!(
                        "show_main_window after destroy -> {} (false expected)",
                        platform::show_main_window()
                    );
                }
                Err(error) => println!("could not create test window: {error}"),
            }
        }
    }

    let before_drop = Instant::now();
    drop(sys);
    println!("drop/shutdown took {:?}", before_drop.elapsed());
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|arg| arg == "--race") {
        race_probe();
    } else if args.iter().any(|arg| arg == "--inject") {
        #[cfg(windows)]
        interaction_probe();
        #[cfg(not(windows))]
        println!("--inject is only available on Windows");
    } else {
        probe_once();
    }
}
