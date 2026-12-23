//! System integration: Windows tray icon, global media keys and window visibility helpers.
//!
//! The public API in this module is stable and shared with the GPUI application.

use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};

/// Actions produced by the tray menu or global media keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SystemAction {
    ShowWindow,
    TogglePlayPause,
    Previous,
    Next,
    Stop,
    Quit,
}

/// Global media-key identities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaAction {
    PlayPause,
    Next,
    Prev,
    Stop,
}

/// Tray menu definition: (label, command id, action).
pub const TRAY_MENU: &[(&str, u32, SystemAction)] = &[
    ("显示主窗口", 1001, SystemAction::ShowWindow),
    ("播放/暂停", 1002, SystemAction::TogglePlayPause),
    ("上一曲", 1003, SystemAction::Previous),
    ("下一曲", 1004, SystemAction::Next),
    ("退出", 1005, SystemAction::Quit),
];

/// Map a tray menu command id to an action.
pub fn map_menu_id(id: u32) -> Option<SystemAction> {
    TRAY_MENU
        .iter()
        .find(|(_, menu_id, _)| *menu_id == id)
        .map(|(_, _, action)| *action)
}

/// Map a global media key to an action.
pub fn map_media_action(action: MediaAction) -> SystemAction {
    match action {
        MediaAction::PlayPause => SystemAction::TogglePlayPause,
        MediaAction::Next => SystemAction::Next,
        MediaAction::Prev => SystemAction::Previous,
        MediaAction::Stop => SystemAction::Stop,
    }
}

/// Virtual-key codes of the four global media keys (WinUser.h).
#[cfg(any(windows, test))]
const VK_MEDIA_NEXT_TRACK: u32 = 0xB0;
#[cfg(any(windows, test))]
const VK_MEDIA_PREV_TRACK: u32 = 0xB1;
#[cfg(any(windows, test))]
const VK_MEDIA_STOP: u32 = 0xB2;
#[cfg(any(windows, test))]
const VK_MEDIA_PLAY_PAUSE: u32 = 0xB3;

/// One global media-key registration: hotkey id, virtual-key code, resulting media action and
/// human-readable label (used in `SystemStatus::registered_hotkeys` / `errors`).
#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MediaHotkey {
    id: i32,
    vk: u32,
    action: MediaAction,
    label: &'static str,
}

/// Global media keys registered by the Windows tray thread (`MOD_NOREPEAT`, no modifiers).
#[cfg(any(windows, test))]
const MEDIA_HOTKEYS: &[MediaHotkey] = &[
    MediaHotkey {
        id: 1,
        vk: VK_MEDIA_PLAY_PAUSE,
        action: MediaAction::PlayPause,
        label: "播放/暂停",
    },
    MediaHotkey {
        id: 2,
        vk: VK_MEDIA_NEXT_TRACK,
        action: MediaAction::Next,
        label: "下一曲",
    },
    MediaHotkey {
        id: 3,
        vk: VK_MEDIA_PREV_TRACK,
        action: MediaAction::Prev,
        label: "上一曲",
    },
    MediaHotkey {
        id: 4,
        vk: VK_MEDIA_STOP,
        action: MediaAction::Stop,
        label: "停止",
    },
];

/// Map a Windows `WM_HOTKEY` id back to the action produced by that media key.
#[cfg(any(windows, test))]
fn map_hotkey_id(id: i32) -> Option<SystemAction> {
    MEDIA_HOTKEYS
        .iter()
        .find(|hotkey| hotkey.id == id)
        .map(|hotkey| map_media_action(hotkey.action))
}

/// Runtime status of tray icon and media-key registration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SystemStatus {
    pub supported: bool,
    pub tray_ready: bool,
    pub media_keys_ready: bool,
    pub registered_hotkeys: Vec<String>,
    pub errors: Vec<String>,
}

/// Handle to the system integration thread and its action channel.
pub struct SystemIntegration {
    receiver: Receiver<SystemAction>,
    status: Arc<Mutex<SystemStatus>>,
    #[cfg(windows)]
    inner: Option<windows_impl::WindowsIntegration>,
}

impl SystemIntegration {
    /// Start tray + media keys (Windows) or a no-op placeholder (other platforms).
    pub fn start() -> Self {
        let (tx, rx) = mpsc::channel();
        let status = Arc::new(Mutex::new(SystemStatus {
            supported: cfg!(windows),
            ..Default::default()
        }));
        #[cfg(windows)]
        {
            let inner = windows_impl::WindowsIntegration::start(tx, status.clone());
            return Self {
                receiver: rx,
                status,
                inner,
            };
        }
        #[cfg(not(windows))]
        {
            let _ = tx;
            Self {
                receiver: rx,
                status,
            }
        }
    }

    pub fn status(&self) -> SystemStatus {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn try_recv(&self) -> Option<SystemAction> {
        self.receiver.try_recv().ok()
    }

    pub fn drain_actions(&self) -> Vec<SystemAction> {
        let mut actions = Vec::new();
        while let Some(action) = self.try_recv() {
            actions.push(action);
        }
        actions
    }
}

impl Drop for SystemIntegration {
    fn drop(&mut self) {
        #[cfg(windows)]
        if let Some(inner) = &mut self.inner {
            inner.shutdown();
        }
    }
}

/// Show and activate the main window (title `TuneUnseal`). Returns false when unsupported/failed.
pub fn show_main_window() -> bool {
    #[cfg(windows)]
    {
        return windows_impl::show_main_window();
    }
    #[allow(unreachable_code)]
    false
}

/// Hide the main window to the tray. Returns false when unsupported/failed.
pub fn hide_main_window() -> bool {
    #[cfg(windows)]
    {
        return windows_impl::hide_main_window();
    }
    #[allow(unreachable_code)]
    false
}

/// Restore a maximized main window to its normal placement. Returns true when
/// the window was maximized and has been restored.
#[allow(dead_code)]
pub fn restore_main_window() -> bool {
    #[cfg(windows)]
    {
        return windows_impl::restore_main_window();
    }
    #[allow(unreachable_code)]
    false
}

/// Move the main window without changing its size by a logical-pixel delta.
#[allow(dead_code)]
pub fn offset_main_window(_dx: f32, _dy: f32) -> bool {
    #[cfg(windows)]
    {
        return windows_impl::offset_main_window(_dx, _dy);
    }
    #[allow(unreachable_code)]
    false
}

#[cfg(windows)]
mod windows_impl {
    use super::*;
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::sync::mpsc::Sender;
    use std::thread::{self, JoinHandle};

    use windows::core::{w, BOOL, PCWSTR};
    use windows::Win32::Foundation::{
        GetLastError, ERROR_CLASS_ALREADY_EXISTS, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT};
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon,
        DestroyMenu, DestroyWindow, DispatchMessageW, EnumWindows, GetCursorPos, GetMessageW, GetSystemMetrics,
        GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsZoomed, PostMessageW, PostQuitMessage,
        RegisterClassExW, SetForegroundWindow, SetWindowPos, ShowWindow, TrackPopupMenu, TranslateMessage, HICON,
        HMENU, HWND_MESSAGE, IMAGE_FLAGS, MF_STRING, MSG, SM_CXSMICON, SM_CYSMICON, SWP_NOACTIVATE, SWP_NOSIZE,
        SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WINDOW_EX_STYLE,
        WINDOW_STYLE, WM_APP, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_HOTKEY, WM_LBUTTONDBLCLK,
        WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP, WNDCLASSEXW,
    };

    /// Title of the GPUI main window, owned by the application layer.
    const MAIN_WINDOW_TITLE: &str = "TuneUnseal";
    /// Tray icon resource id (`NOTIFYICONDATAW::uID`).
    const TRAY_ICON_ID: u32 = 1;
    /// Callback message posted by the shell to the tray message window.
    const WM_APP_TRAY: u32 = WM_APP + 1;
    /// Tooltip text of the tray icon.
    const TRAY_TIP: &str = "TuneUnseal";
    /// Icon embedded into the executable, independent of the current working directory.
    const TRAY_ICON_BYTES: &[u8] = include_bytes!("../../assets/tray.ico");

    struct SharedState {
        hwnd: Option<isize>,
        closing: bool,
    }

    struct Shared {
        state: Mutex<SharedState>,
    }

    pub struct WindowsIntegration {
        shared: Arc<Shared>,
        thread: Option<JoinHandle<()>>,
    }

    /// Per-thread tray state; only ever touched by the `tuneunseal-tray` message thread.
    struct TrayContext {
        hwnd: HWND,
        tx: Sender<SystemAction>,
        status: Arc<Mutex<SystemStatus>>,
        shared: Arc<Shared>,
        tray_added: bool,
        icon: Option<HICON>,
        menu: Option<HMENU>,
        hotkeys: Vec<i32>,
        menu_open: bool,
    }

    thread_local! {
        static TRAY_CTX: RefCell<Option<TrayContext>> = const { RefCell::new(None) };
    }

    // ------------------------------------------------------------------
    // status helpers
    // ------------------------------------------------------------------

    fn lock_status(status: &Arc<Mutex<SystemStatus>>) -> std::sync::MutexGuard<'_, SystemStatus> {
        status.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn push_error(status: &Arc<Mutex<SystemStatus>>, message: impl Into<String>) {
        lock_status(status).errors.push(message.into());
    }

    // ------------------------------------------------------------------
    // icon / menu / tray
    // ------------------------------------------------------------------

    fn wide_string(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn wide_fixed<const N: usize>(text: &str) -> [u16; N] {
        let mut buffer = [0u16; N];
        for (slot, unit) in buffer.iter_mut().zip(text.encode_utf16()) {
            *slot = unit;
        }
        buffer
    }

    /// Parse the embedded ICO directory and turn the largest frame into an `HICON` scaled to the
    /// system small-icon metric (the size used by the notification area).
    fn load_tray_icon() -> Result<HICON, String> {
        let data = TRAY_ICON_BYTES;
        if data.len() < 6 {
            return Err("内嵌 tray.ico 数据过短".to_string());
        }
        let reserved = u16::from_le_bytes([data[0], data[1]]);
        let kind = u16::from_le_bytes([data[2], data[3]]);
        let count = u16::from_le_bytes([data[4], data[5]]) as usize;
        if reserved != 0 || kind != 1 || count == 0 {
            return Err("内嵌 tray.ico 文件头无效".to_string());
        }
        let mut frames: Vec<(u16, &[u8])> = Vec::new();
        for index in 0..count {
            let Some(entry) = data.get(6 + index * 16..6 + (index + 1) * 16) else {
                break;
            };
            let width = match entry[0] {
                0 => 256,
                value => u16::from(value),
            };
            let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
            let offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
            if let Some(frame) = offset.checked_add(size).and_then(|end| data.get(offset..end)) {
                frames.push((width, frame));
            }
        }
        frames.sort_by(|a, b| b.0.cmp(&a.0));

        let mut cx = unsafe { GetSystemMetrics(SM_CXSMICON) };
        let mut cy = unsafe { GetSystemMetrics(SM_CYSMICON) };
        if cx <= 0 || cy <= 0 {
            cx = 16;
            cy = 16;
        }
        let mut last_error = String::from("内嵌 tray.ico 不包含有效图像帧");
        for (_, frame) in frames {
            match unsafe { CreateIconFromResourceEx(frame, true, 0x0003_0000, cx, cy, IMAGE_FLAGS(0)) } {
                Ok(icon) => return Ok(icon),
                Err(error) => last_error = format!("CreateIconFromResourceEx 失败：{error}"),
            }
        }
        Err(last_error)
    }

    fn create_tray_menu() -> Result<HMENU, String> {
        let menu = unsafe { CreatePopupMenu() }.map_err(|error| format!("创建托盘菜单失败：{error}"))?;
        for (label, id, _) in TRAY_MENU {
            let wide = wide_string(label);
            if let Err(error) = unsafe { AppendMenuW(menu, MF_STRING, *id as usize, PCWSTR(wide.as_ptr())) } {
                let _ = unsafe { DestroyMenu(menu) };
                return Err(format!("添加托盘菜单项“{label}”失败：{error}"));
            }
        }
        Ok(menu)
    }

    /// Add the notification-area icon; failures are recorded in the status and never fatal.
    fn init_tray(ctx: &mut TrayContext) {
        let icon = match load_tray_icon() {
            Ok(icon) => icon,
            Err(error) => {
                push_error(&ctx.status, format!("加载内嵌托盘图标失败：{error}"));
                return;
            }
        };
        let menu = match create_tray_menu() {
            Ok(menu) => menu,
            Err(error) => {
                let _ = unsafe { DestroyIcon(icon) };
                push_error(&ctx.status, error);
                return;
            }
        };

        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = ctx.hwnd;
        nid.uID = TRAY_ICON_ID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_APP_TRAY;
        nid.hIcon = icon;
        nid.szTip = wide_fixed(TRAY_TIP);

        if unsafe { Shell_NotifyIconW(NIM_ADD, &nid) }.0 != 0 {
            ctx.tray_added = true;
            ctx.icon = Some(icon);
            ctx.menu = Some(menu);
            lock_status(&ctx.status).tray_ready = true;
        } else {
            let _ = unsafe { DestroyIcon(icon) };
            let _ = unsafe { DestroyMenu(menu) };
            push_error(
                &ctx.status,
                "添加系统托盘图标失败（Shell_NotifyIconW NIM_ADD 返回 FALSE）".to_string(),
            );
        }
    }

    fn register_media_hotkeys(ctx: &mut TrayContext) {
        let mut registered = Vec::new();
        let mut errors = Vec::new();
        for def in MEDIA_HOTKEYS {
            match unsafe { RegisterHotKey(Some(ctx.hwnd), def.id, MOD_NOREPEAT, def.vk) } {
                Ok(()) => {
                    ctx.hotkeys.push(def.id);
                    registered.push(def.label.to_string());
                }
                Err(error) => errors.push(format!("注册全局媒体键“{}”失败：{error}", def.label)),
            }
        }
        let ready = !registered.is_empty();
        let mut status = lock_status(&ctx.status);
        status.media_keys_ready = ready;
        status.registered_hotkeys = registered;
        status.errors.extend(errors);
    }

    fn cleanup_ctx(ctx: &mut TrayContext) {
        if ctx.tray_added {
            let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = ctx.hwnd;
            nid.uID = TRAY_ICON_ID;
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
            ctx.tray_added = false;
        }
        if let Some(icon) = ctx.icon.take() {
            let _ = unsafe { DestroyIcon(icon) };
        }
        for id in ctx.hotkeys.drain(..) {
            let _ = unsafe { UnregisterHotKey(Some(ctx.hwnd), id) };
        }
        if let Some(menu) = ctx.menu.take() {
            let _ = unsafe { DestroyMenu(menu) };
        }
        let mut state = ctx.shared.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if state.hwnd == Some(ctx.hwnd.0 as isize) {
            state.hwnd = None;
        }
    }

    // ------------------------------------------------------------------
    // window procedure helpers
    // ------------------------------------------------------------------

    fn send_action(action: SystemAction) {
        TRAY_CTX.with(|cell| {
            if let Some(ctx) = cell.borrow().as_ref() {
                let _ = ctx.tx.send(action);
            }
        });
    }

    fn handle_menu_command(hwnd: HWND, command: u32) {
        let Some(action) = map_menu_id(command) else {
            return;
        };
        send_action(action);
        if action == SystemAction::Quit {
            // "退出" removes the tray icon and stops the tray thread; the action itself tells the
            // GPUI layer to leave its event loop.
            let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
    }

    fn show_tray_menu(hwnd: HWND) {
        let menu = TRAY_CTX.with(|cell| {
            let mut borrow = cell.borrow_mut();
            match borrow.as_mut() {
                Some(ctx) if !ctx.menu_open => {
                    ctx.menu_open = true;
                    ctx.menu
                }
                _ => None,
            }
        });
        let Some(menu) = menu else {
            return;
        };

        // Never hold a `TRAY_CTX` borrow across `TrackPopupMenu`: its modal loop can dispatch
        // WM_HOTKEY / WM_APP_TRAY back into `wndproc` re-entrantly.
        let mut cursor = POINT::default();
        let _ = unsafe { SetForegroundWindow(hwnd) };
        let _ = unsafe { GetCursorPos(&mut cursor) };
        let command = unsafe {
            TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                cursor.x,
                cursor.y,
                Some(0),
                hwnd,
                None,
            )
            .0 as u32
        };
        // Classic tray-menu workaround so a click elsewhere dismisses the menu correctly.
        let _ = unsafe { PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0)) };

        TRAY_CTX.with(|cell| {
            if let Some(ctx) = cell.borrow_mut().as_mut() {
                ctx.menu_open = false;
            }
        });

        if command != 0 {
            handle_menu_command(hwnd, command);
        }
    }

    fn handle_tray_event(hwnd: HWND, lparam: LPARAM) {
        let event = (lparam.0 as usize & 0xFFFF) as u32;
        match event {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => send_action(SystemAction::ShowWindow),
            WM_RBUTTONUP | WM_CONTEXTMENU => show_tray_menu(hwnd),
            _ => {}
        }
    }

    fn handle_hotkey(id: i32) {
        if let Some(action) = map_hotkey_id(id) {
            send_action(action);
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_CLOSE => {
                // DestroyWindow synchronously delivers WM_DESTROY, where resources are released.
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                cleanup_context(Some(hwnd));
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_APP_TRAY => {
                handle_tray_event(hwnd, lparam);
                LRESULT(0)
            }
            WM_HOTKEY => {
                handle_hotkey(wparam.0 as i32);
                LRESULT(0)
            }
            WM_COMMAND => {
                let command = (wparam.0 & 0xFFFF) as u32;
                handle_menu_command(hwnd, command);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    /// Take the thread context (if any) and release every Win32 resource it owns.
    fn cleanup_context(expected_hwnd: Option<HWND>) {
        let context = TRAY_CTX.with(|cell| {
            let mut borrow = cell.borrow_mut();
            let matches = match (borrow.as_ref(), expected_hwnd) {
                (Some(ctx), Some(hwnd)) => ctx.hwnd == hwnd,
                (Some(_), None) => true,
                _ => false,
            };
            if matches {
                borrow.take()
            } else {
                None
            }
        });
        if let Some(mut ctx) = context {
            cleanup_ctx(&mut ctx);
        }
    }

    // ------------------------------------------------------------------
    // message thread
    // ------------------------------------------------------------------

    fn create_message_window() -> Result<HWND, String> {
        unsafe {
            let module = GetModuleHandleW(None).map_err(|error| format!("获取模块句柄失败：{error}"))?;
            let instance = HINSTANCE(module.0);
            let class_name = w!("TuneUnsealTrayMessageWindow");

            let mut window_class: WNDCLASSEXW = std::mem::zeroed();
            window_class.cbSize = size_of::<WNDCLASSEXW>() as u32;
            window_class.lpfnWndProc = Some(wndproc);
            window_class.hInstance = instance;
            window_class.lpszClassName = class_name;
            if RegisterClassExW(&window_class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err("注册托盘消息窗口类失败（RegisterClassExW）".to_string());
            }

            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class_name,
                w!("TuneUnsealTray"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(instance),
                None,
            )
            .map_err(|error| format!("创建托盘消息窗口失败（CreateWindowExW）：{error}"))
        }
    }

    unsafe fn tray_thread(tx: Sender<SystemAction>, status: Arc<Mutex<SystemStatus>>, shared: Arc<Shared>) {
        let hwnd = match create_message_window() {
            Ok(hwnd) => hwnd,
            Err(error) => {
                push_error(&status, error);
                return;
            }
        };

        let closing = {
            let mut state = shared.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            state.hwnd = Some(hwnd.0 as isize);
            state.closing
        };

        if closing {
            // Shutdown was requested while the window was being created: never publish any tray
            // icon or hotkey, just tear the message window down and leave.
            let _ = DestroyWindow(hwnd);
            let mut state = shared.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            state.hwnd = None;
            return;
        }

        let mut ctx = TrayContext {
            hwnd,
            tx,
            status,
            shared,
            tray_added: false,
            icon: None,
            menu: None,
            hotkeys: Vec::new(),
            menu_open: false,
        };
        lock_status(&ctx.status).supported = true;
        init_tray(&mut ctx);
        register_media_hotkeys(&mut ctx);

        TRAY_CTX.with(|cell| {
            *cell.borrow_mut() = Some(ctx);
        });

        let mut msg = MSG::default();
        loop {
            let result = GetMessageW(&mut msg, None, 0, 0);
            if result.0 <= 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // Safety net in case the loop ended without WM_DESTROY.
        cleanup_context(None);
    }

    impl WindowsIntegration {
        pub fn start(tx: Sender<SystemAction>, status: Arc<Mutex<SystemStatus>>) -> Option<Self> {
            let shared = Arc::new(Shared {
                state: Mutex::new(SharedState {
                    hwnd: None,
                    closing: false,
                }),
            });
            let thread_shared = Arc::clone(&shared);
            let thread_status = Arc::clone(&status);
            let spawned = thread::Builder::new()
                .name("tuneunseal-tray".to_string())
                .spawn(move || unsafe {
                    tray_thread(tx, thread_status, thread_shared);
                });
            match spawned {
                Ok(thread) => Some(Self {
                    shared,
                    thread: Some(thread),
                }),
                Err(error) => {
                    push_error(&status, format!("启动托盘线程失败：{error}"));
                    None
                }
            }
        }

        /// Ask the message thread to remove the tray icon, unregister hotkeys and exit, then join
        /// it. Returns quickly even when the thread was still starting up.
        pub fn shutdown(&mut self) {
            let hwnd = {
                let mut state = self.shared.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                state.closing = true;
                state.hwnd
            };
            if let Some(raw) = hwnd {
                let hwnd = HWND(raw as *mut c_void);
                let _ = unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    // ------------------------------------------------------------------
    // main-window helpers
    // ------------------------------------------------------------------

    struct FindWindowState {
        process_id: u32,
        found: Option<HWND>,
    }

    unsafe fn window_has_main_title(hwnd: HWND) -> bool {
        let mut buffer = [0u16; 64];
        let len = GetWindowTextW(hwnd, &mut buffer);
        if len <= 0 {
            return false;
        }
        let len = len as usize;
        if len > buffer.len() {
            return false;
        }
        let expected: Vec<u16> = MAIN_WINDOW_TITLE.encode_utf16().collect();
        len == expected.len() && buffer[..len] == expected[..]
    }

    unsafe extern "system" fn enum_main_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam.0 as *mut FindWindowState);
        let mut process_id = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut process_id as *mut u32));
        if process_id == state.process_id && window_has_main_title(hwnd) {
            state.found = Some(hwnd);
            return BOOL(0);
        }
        BOOL(1)
    }

    /// Find a top-level window of this process whose title is exactly `TuneUnseal`.
    fn find_main_window() -> Option<HWND> {
        let mut state = FindWindowState {
            process_id: std::process::id(),
            found: None,
        };
        let _ = unsafe {
            EnumWindows(
                Some(enum_main_window),
                LPARAM(&mut state as *mut FindWindowState as isize),
            )
        };
        state.found
    }

    pub fn show_main_window() -> bool {
        let Some(hwnd) = find_main_window() else {
            return false;
        };
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
        true
    }

    pub fn hide_main_window() -> bool {
        let Some(hwnd) = find_main_window() else {
            return false;
        };
        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
        true
    }

    #[allow(dead_code)]
    pub fn restore_main_window() -> bool {
        let Some(hwnd) = find_main_window() else {
            return false;
        };
        unsafe {
            if IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
                true
            } else {
                false
            }
        }
    }

    #[allow(dead_code)]
    pub fn offset_main_window(dx: f32, dy: f32) -> bool {
        let Some(hwnd) = find_main_window() else {
            return false;
        };
        unsafe {
            let dpi = GetDpiForWindow(hwnd);
            let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect).is_err() {
                return false;
            }
            let x = rect.left + (dx * scale).round() as i32;
            let y = rect.top + (dy * scale).round() as i32;
            SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE).is_ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_menu_maps_back_and_forth() {
        assert_eq!(map_menu_id(1001), Some(SystemAction::ShowWindow));
        assert_eq!(map_menu_id(1002), Some(SystemAction::TogglePlayPause));
        assert_eq!(map_menu_id(1003), Some(SystemAction::Previous));
        assert_eq!(map_menu_id(1004), Some(SystemAction::Next));
        assert_eq!(map_menu_id(1005), Some(SystemAction::Quit));
        assert_eq!(map_menu_id(9999), None);
        assert_eq!(TRAY_MENU.len(), 5);
    }

    #[test]
    fn media_keys_map_actions() {
        assert_eq!(map_media_action(MediaAction::PlayPause), SystemAction::TogglePlayPause);
        assert_eq!(map_media_action(MediaAction::Next), SystemAction::Next);
        assert_eq!(map_media_action(MediaAction::Prev), SystemAction::Previous);
        assert_eq!(map_media_action(MediaAction::Stop), SystemAction::Stop);
    }

    #[test]
    fn tray_menu_preserves_order_labels_and_unique_ids() {
        let labels: Vec<&str> = TRAY_MENU.iter().map(|(label, _, _)| *label).collect();
        assert_eq!(
            labels,
            vec!["显示主窗口", "播放/暂停", "上一曲", "下一曲", "退出"]
        );
        let ids: Vec<u32> = TRAY_MENU.iter().map(|(_, id, _)| *id).collect();
        assert_eq!(ids, vec![1001, 1002, 1003, 1004, 1005]);
        let actions: Vec<SystemAction> = TRAY_MENU.iter().map(|(_, _, action)| *action).collect();
        assert_eq!(
            actions,
            vec![
                SystemAction::ShowWindow,
                SystemAction::TogglePlayPause,
                SystemAction::Previous,
                SystemAction::Next,
                SystemAction::Quit,
            ]
        );
        for (label, id, action) in TRAY_MENU {
            assert!(!label.is_empty());
            assert_eq!(map_menu_id(*id), Some(*action));
        }
        let unique: std::collections::HashSet<u32> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "菜单命令 id 必须互不相同");
    }

    #[test]
    fn media_hotkeys_cover_play_pause_next_prev_stop() {
        assert_eq!(MEDIA_HOTKEYS.len(), 4);
        let expected = [
            (1, VK_MEDIA_PLAY_PAUSE, MediaAction::PlayPause, "播放/暂停"),
            (2, VK_MEDIA_NEXT_TRACK, MediaAction::Next, "下一曲"),
            (3, VK_MEDIA_PREV_TRACK, MediaAction::Prev, "上一曲"),
            (4, VK_MEDIA_STOP, MediaAction::Stop, "停止"),
        ];
        for (hotkey, (id, vk, action, label)) in MEDIA_HOTKEYS.iter().zip(expected) {
            assert_eq!(hotkey.id, id);
            assert_eq!(hotkey.vk, vk);
            assert_eq!(hotkey.action, action);
            assert_eq!(hotkey.label, label);
            assert_eq!(map_hotkey_id(id), Some(map_media_action(action)));
            assert_eq!(map_hotkey_id(id), Some(map_media_action(hotkey.action)));
        }
        let unique: std::collections::HashSet<i32> = MEDIA_HOTKEYS.iter().map(|h| h.id).collect();
        assert_eq!(unique.len(), MEDIA_HOTKEYS.len(), "热键 id 必须互不相同");
        assert_eq!(map_hotkey_id(0), None);
        assert_eq!(map_hotkey_id(99), None);
    }

    #[test]
    fn media_virtual_key_codes_match_winuser() {
        assert_eq!(VK_MEDIA_NEXT_TRACK, 0xB0);
        assert_eq!(VK_MEDIA_PREV_TRACK, 0xB1);
        assert_eq!(VK_MEDIA_STOP, 0xB2);
        assert_eq!(VK_MEDIA_PLAY_PAUSE, 0xB3);
    }

    #[test]
    fn status_default_is_disabled_and_empty() {
        let status = SystemStatus::default();
        assert!(!status.supported);
        assert!(!status.tray_ready);
        assert!(!status.media_keys_ready);
        assert!(status.registered_hotkeys.is_empty());
        assert!(status.errors.is_empty());
    }

    #[cfg(not(windows))]
    #[test]
    fn non_windows_placeholder_is_supported_false_and_no_actions() {
        let integration = SystemIntegration::start();
        assert!(!integration.status().supported);
        assert!(!integration.status().tray_ready);
        assert!(!integration.status().media_keys_ready);
        assert!(integration.drain_actions().is_empty());
        assert!(!show_main_window());
        assert!(!hide_main_window());
    }
}
