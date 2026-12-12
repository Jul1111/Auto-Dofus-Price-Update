//! Accès au système : souris, clavier, presse-papier, fenêtre active, écrans.
//!
//! Le moteur passe par [`Input`] : l'outil utilise [`native()`] (Windows), les tests une
//! implémentation simulée qui note les actions.

use std::sync::Arc;

use crate::img::{Point, Region};

/// Touches envoyées au jeu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    End,
    Backspace,
    CtrlA,
    CtrlV,
    Char(char),
}

pub trait Input: Send + Sync {
    fn mouse_position(&self) -> Point;
    fn move_to(&self, p: Point);
    fn click(&self, p: Point);
    /// Molette vers le bas de `notches` crans.
    fn scroll_down(&self, notches: i32);
    fn press(&self, key: Key);
    fn clipboard_get(&self) -> Option<String>;
    fn clipboard_set(&self, text: &str) -> bool;
    /// (titre, nom de l'exe) de la fenêtre active. `None` si inconnu (hors Windows).
    fn foreground(&self) -> Option<(String, String)>;
    /// Fenêtres visibles : (titre, nom de l'exe, rectangle).
    fn windows(&self) -> Vec<(String, String, Region)> {
        Vec::new()
    }
    /// Rectangles des écrans.
    fn monitors(&self) -> Vec<Region> {
        Vec::new()
    }
    /// Une touche ou un clic a-t-il été refusé par le système depuis le dernier appel ?
    /// (Windows bloque les entrées vers un programme lancé en administrateur.) Remet à zéro.
    fn take_blocked(&self) -> bool {
        false
    }
}

/// Rien ne se passe (hors Windows, ou tests qui n'en ont pas besoin).
#[derive(Default)]
pub struct NoInput;

impl Input for NoInput {
    fn mouse_position(&self) -> Point {
        (0, 0)
    }
    fn move_to(&self, _: Point) {}
    fn click(&self, _: Point) {}
    fn scroll_down(&self, _: i32) {}
    fn press(&self, _: Key) {}
    fn clipboard_get(&self) -> Option<String> {
        None
    }
    fn clipboard_set(&self, _: &str) -> bool {
        false
    }
    fn foreground(&self) -> Option<(String, String)> {
        None
    }
}

/// Souris, clavier et écran du système.
pub fn native() -> (Arc<dyn Input>, Arc<dyn crate::screen::Screen>) {
    #[cfg(windows)]
    {
        win::enable_dpi_awareness();
        (Arc::new(win::WinInput::default()), Arc::new(win::WinScreen))
    }
    #[cfg(not(windows))]
    {
        (Arc::new(NoInput), Arc::new(crate::screen::ImageScreen::new(crate::img::Bgr::new(1, 1))))
    }
}

/// État réel du clavier (raccourcis globaux).
pub fn native_key_state() -> Arc<dyn crate::hotkeys::KeyState> {
    #[cfg(windows)]
    {
        Arc::new(win::WinKeyState::start())
    }
    #[cfg(not(windows))]
    {
        struct None_;
        impl crate::hotkeys::KeyState for None_ {
            fn is_down(&self, _: u16) -> bool {
                false
            }
        }
        Arc::new(None_)
    }
}

#[cfg(windows)]
pub mod win {
    use std::sync::{Arc, OnceLock};
    use std::time::Instant;

    use windows::core::BOOL;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC,
        GetDIBits, GetMonitorInfoW, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT,
        DIB_RGB_COLORS, HDC, HMONITOR, MONITORINFO, SRCCOPY,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS,
        KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, VIRTUAL_KEY,
        VK_BACK, VK_CONTROL, VK_END, VK_RETURN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, EnumWindows, GetCursorPos, GetForegroundWindow, GetMessageW,
        GetSystemMetrics, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
        IsWindowVisible, SetCursorPos, SetWindowsHookExW, TranslateMessage, KBDLLHOOKSTRUCT, MSG, SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
    };

    use super::{Input, Key};
    use crate::error::{Error, Result};
    use crate::hotkeys::{KeyState, Mods, ModifierTracker};
    use crate::img::{Bgr, Point, Region};
    use crate::screen::Screen;

    /// Sans ça, souris et capture n'ont pas le même repère quand l'affichage est à 125 / 150 %.
    pub fn enable_dpi_awareness() {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
    }

    // ------------------------------------------------------------------ capture (GDI)

    pub struct WinScreen;

    impl Screen for WinScreen {
        fn grab(&self, (x, y, w, h): Region) -> Result<Bgr> {
            if w <= 0 || h <= 0 {
                return Ok(Bgr::new(0, 0));
            }
            unsafe {
                let screen = GetDC(None);
                let mem = CreateCompatibleDC(Some(screen));
                let bmp = CreateCompatibleBitmap(screen, w, h);
                let old = SelectObject(mem, bmp.into());
                let ok = BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT);
                let mut info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h, // de haut en bas
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut buf = vec![0u8; (w * h * 4) as usize];
                let lines = GetDIBits(mem, bmp, 0, h as u32, Some(buf.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
                SelectObject(mem, old);
                let _ = DeleteObject(bmp.into());
                let _ = DeleteDC(mem);
                ReleaseDC(None, screen);
                if ok.is_err() || lines == 0 {
                    return Err(Error::Screen("capture impossible".into()));
                }
                Ok(Bgr::from_bgra(w as usize, h as usize, &buf))
            }
        }

        fn bounds(&self) -> Region {
            unsafe {
                (
                    GetSystemMetrics(SM_XVIRTUALSCREEN),
                    GetSystemMetrics(SM_YVIRTUALSCREEN),
                    GetSystemMetrics(SM_CXVIRTUALSCREEN),
                    GetSystemMetrics(SM_CYVIRTUALSCREEN),
                )
            }
        }
    }

    // ------------------------------------------------------------------ souris / clavier

    #[derive(Default)]
    pub struct WinInput {
        /// Une entrée a été refusée par Windows (voir [`Input::take_blocked`]).
        blocked: std::sync::atomic::AtomicBool,
    }

    impl WinInput {
        fn note(&self, sent: bool) {
            if !sent {
                self.blocked.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
    }

    /// Vrai si Windows a bien pris TOUTES les entrées (faux : bloquées, ex. jeu en administrateur).
    fn send(inputs: &[INPUT]) -> bool {
        let n = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        n as usize == inputs.len()
    }

    fn mouse(flags: windows::Win32::UI::Input::KeyboardAndMouse::MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 { mi: MOUSEINPUT { mouseData: data as u32, dwFlags: flags, ..Default::default() } },
        }
    }

    fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() },
            },
        }
    }

    fn tap(vk: VIRTUAL_KEY) -> bool {
        send(&[key(vk, false), key(vk, true)])
    }

    /// Caractère tapé tel quel (KEYEVENTF_UNICODE) : ne dépend pas de la disposition du clavier
    /// (en AZERTY, la touche « 1 » sans Maj donne « & »).
    fn unicode(c: char, up: bool) -> INPUT {
        let flags = if up { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE };
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: c as u16, dwFlags: flags, ..Default::default() } },
        }
    }

    fn ctrl_tap(vk: VIRTUAL_KEY) -> bool {
        send(&[key(VK_CONTROL, false), key(vk, false), key(vk, true), key(VK_CONTROL, true)])
    }

    /// Pause après chaque clic / mouvement (pyautogui.PAUSE de la version Python).
    const CLICK_PAUSE: std::time::Duration = std::time::Duration::from_millis(20);

    impl Input for WinInput {
        fn mouse_position(&self) -> Point {
            let mut p = POINT::default();
            unsafe {
                let _ = GetCursorPos(&mut p);
            }
            (p.x, p.y)
        }

        fn move_to(&self, (x, y): Point) {
            unsafe {
                let _ = SetCursorPos(x, y);
            }
            std::thread::sleep(CLICK_PAUSE);
        }

        fn click(&self, p: Point) {
            unsafe {
                let _ = SetCursorPos(p.0, p.1);
            }
            self.note(send(&[mouse(MOUSEEVENTF_LEFTDOWN, 0), mouse(MOUSEEVENTF_LEFTUP, 0)]));
            std::thread::sleep(CLICK_PAUSE);
        }

        fn scroll_down(&self, notches: i32) {
            self.note(send(&[mouse(MOUSEEVENTF_WHEEL, -120 * notches.abs())]));
            std::thread::sleep(CLICK_PAUSE);
        }

        fn press(&self, k: Key) {
            let sent = match k {
                Key::Enter => tap(VK_RETURN),
                Key::End => tap(VK_END),
                Key::Backspace => tap(VK_BACK),
                Key::CtrlA => ctrl_tap(VIRTUAL_KEY(b'A' as u16)),
                Key::CtrlV => ctrl_tap(VIRTUAL_KEY(b'V' as u16)),
                Key::Char(c) => send(&[unicode(c, false), unicode(c, true)]),
            };
            self.note(sent);
        }

        fn take_blocked(&self) -> bool {
            self.blocked.swap(false, std::sync::atomic::Ordering::Relaxed)
        }

        fn clipboard_get(&self) -> Option<String> {
            arboard::Clipboard::new().ok()?.get_text().ok()
        }

        fn clipboard_set(&self, text: &str) -> bool {
            arboard::Clipboard::new().and_then(|mut c| c.set_text(text.to_string())).is_ok()
        }

        fn foreground(&self) -> Option<(String, String)> {
            unsafe {
                let hwnd = GetForegroundWindow();
                Some((window_title(hwnd), window_exe(hwnd)))
            }
        }

        fn windows(&self) -> Vec<(String, String, Region)> {
            let mut found: Vec<(String, String, Region)> = Vec::new();
            unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
                let found = &mut *(lp.0 as *mut Vec<(String, String, Region)>);
                if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || GetWindowTextLengthW(hwnd) <= 0 {
                    return true.into();
                }
                let mut r = RECT::default();
                if GetWindowRect(hwnd, &mut r).is_ok() && r.right > r.left && r.bottom > r.top {
                    found.push((window_title(hwnd), window_exe(hwnd), (r.left, r.top, r.right - r.left, r.bottom - r.top)));
                }
                true.into()
            }
            unsafe {
                let _ = EnumWindows(Some(cb), LPARAM(&mut found as *mut _ as isize));
            }
            found
        }

        fn monitors(&self) -> Vec<Region> {
            let mut out: Vec<Region> = Vec::new();
            unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
                let out = &mut *(lp.0 as *mut Vec<Region>);
                let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                if GetMonitorInfoW(m, &mut info).as_bool() {
                    let r = info.rcMonitor;
                    out.push((r.left, r.top, r.right - r.left, r.bottom - r.top));
                }
                true.into()
            }
            unsafe {
                let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut out as *mut _ as isize));
            }
            out
        }
    }

    unsafe fn window_title(hwnd: HWND) -> String {
        let n = GetWindowTextLengthW(hwnd);
        if n <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; n as usize + 1];
        let got = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..got.max(0) as usize])
    }

    unsafe fn window_exe(hwnd: HWND) -> String {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = vec![0u16; 1024];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut size);
        let _ = CloseHandle(h);
        if ok.is_err() {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..size as usize]);
        path.rsplit(['\\', '/']).next().unwrap_or("").to_string()
    }

    // ------------------------------------------------------------------ état du clavier

    static TRACKER: OnceLock<Arc<ModifierTracker>> = OnceLock::new();

    unsafe extern "system" fn hook_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
        if code == 0 {
            if let Some(t) = TRACKER.get() {
                let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
                let down = w.0 as u32 == WM_KEYDOWN || w.0 as u32 == WM_SYSKEYDOWN;
                t.event(k.vkCode as u16, down, Instant::now());
            }
        }
        CallNextHookEx(None, code, w, l)
    }

    /// GetAsyncKeyState + hook bas niveau des modificateurs (qui ne bloque rien).
    pub struct WinKeyState {
        tracker: Arc<ModifierTracker>,
    }

    impl WinKeyState {
        pub fn start() -> Self {
            let tracker = TRACKER.get_or_init(|| Arc::new(ModifierTracker::default())).clone();
            static STARTED: OnceLock<()> = OnceLock::new();
            STARTED.get_or_init(|| {
                std::thread::Builder::new()
                    .name("hook-modificateurs".into())
                    .spawn(|| unsafe {
                        let Ok(_hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), None, 0) else {
                            eprintln!("[Hotkeys] Hook des modificateurs impossible.");
                            return;
                        };
                        let mut msg = MSG::default();
                        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                            let _ = TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                    })
                    .ok();
            });
            Self { tracker }
        }
    }

    impl KeyState for WinKeyState {
        fn is_down(&self, vk: u16) -> bool {
            unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 }
        }

        fn hook_mods(&self) -> Mods {
            self.tracker.mods(Instant::now())
        }
    }
}
