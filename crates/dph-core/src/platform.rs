//! Accès au système : souris, clavier, presse-papier, fenêtre active, écrans.
//!
//! Le moteur passe par [`Input`] : l'outil utilise [`native()`] (Windows, macOS, Linux X11),
//! les tests une implémentation simulée qui note les actions.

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
    /// (titre, nom de l'exe ou de l'application) de la fenêtre active. `None` si inconnu.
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

/// Rien ne se passe (système non pris en charge, ou tests qui n'en ont pas besoin).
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
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        (Arc::new(unix::UnixInput::start()), Arc::new(unix::UnixScreen))
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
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
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    {
        Arc::new(unix::UnixKeyState::start())
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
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

/// Ce qui empêche l'outil de voir l'écran ou d'agir sur le jeu, à afficher au démarrage :
/// autorisations de macOS (la demande système s'ouvre), session Wayland sous Linux.
pub fn setup_problems() -> Vec<String> {
    #[allow(unused_mut)]
    let mut out = Vec::new();
    #[cfg(target_os = "macos")]
    {
        if !unix::mac::screen_capture_allowed() {
            out.push(
                "macOS : autorisez l'outil dans Réglages Système > Confidentialité et sécurité > « Enregistrement de l'écran », \
                 puis relancez-le (sans ça, le jeu n'apparaît pas sur les captures)."
                    .to_string(),
            );
        }
        if !unix::mac::accessibility_allowed() {
            out.push(
                "macOS : autorisez l'outil dans Réglages Système > Confidentialité et sécurité > « Accessibilité » \
                 (clics, saisie du prix et raccourcis clavier), puis relancez-le."
                    .to_string(),
            );
        }
    }
    #[cfg(target_os = "linux")]
    {
        let wayland = std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t.eq_ignore_ascii_case("wayland"))
            || (std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var_os("DISPLAY").is_none());
        if wayland {
            out.push(
                "Linux : session Wayland détectée. La capture, les clics et les raccourcis ne marchent de façon fiable \
                 qu'en session X11 (Xorg) : choisissez « Xorg » sur l'écran de connexion."
                    .to_string(),
            );
        }
    }
    out
}

#[cfg(windows)]
pub mod win {
    use std::sync::{Arc, OnceLock};
    use std::time::Instant;

    use windows::core::BOOL;
    use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC, GetDIBits, GetMonitorInfoW,
        ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, HDC, HMONITOR, MONITORINFO, SRCCOPY,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, VIRTUAL_KEY, VK_BACK, VK_CONTROL,
        VK_END, VK_RETURN,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, EnumWindows, GetCursorPos, GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindowRect,
        GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetCursorPos, SetWindowsHookExW,
        TranslateMessage, KBDLLHOOKSTRUCT, MSG, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
        WH_KEYBOARD_LL, WM_KEYDOWN, WM_SYSKEYDOWN,
    };

    use super::{Input, Key};
    use crate::error::{Error, Result};
    use crate::hotkeys::{KeyState, ModifierTracker, Mods};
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

/// macOS et Linux (X11) : capture par `xcap`, souris et clavier par `enigo`, état du clavier par
/// `device_query`.
///
/// Repère : celui de la souris (points sous macOS, pixels sous X11). Sur un écran Retina, la
/// capture (en pixels physiques) est réduite à la taille en points : le moteur voit l'écran
/// comme sur un écran classique et ses coordonnées sont directement celles des clics.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub mod unix {
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex, OnceLock};
    use std::time::Duration;

    use device_query::{DeviceQuery, Keycode};
    use enigo::{Axis, Button, Coordinate, Direction, Enigo, Keyboard, Mouse, Settings};
    use xcap::{Monitor, Window};

    use super::{Input, Key};
    use crate::error::{Error, Result};
    use crate::hotkeys::KeyState;
    use crate::img::{Bgr, Point, Region};
    use crate::screen::Screen;
    use crate::sync::LockExt;

    /// Pause après chaque clic / mouvement (comme sous Windows).
    const CLICK_PAUSE: Duration = Duration::from_millis(20);
    /// Une action de souris / clavier qui ne revient pas : considérée refusée.
    const JOB_TIMEOUT: Duration = Duration::from_secs(3);

    /// Modificateur des raccourcis d'édition (tout sélectionner, coller) : Cmd sous macOS.
    #[cfg(target_os = "macos")]
    const EDIT_MOD: enigo::Key = enigo::Key::Meta;
    #[cfg(not(target_os = "macos"))]
    const EDIT_MOD: enigo::Key = enigo::Key::Control;

    // ------------------------------------------------------------------ capture

    fn monitor_rect(m: &Monitor) -> Option<Region> {
        Some((m.x().ok()?, m.y().ok()?, m.width().ok()? as i32, m.height().ok()? as i32))
    }

    fn intersect(a: Region, b: Region) -> Option<Region> {
        let (x0, y0) = (a.0.max(b.0), a.1.max(b.1));
        let (x1, y1) = ((a.0 + a.2).min(b.0 + b.2), (a.1 + a.3).min(b.1 + b.3));
        (x1 > x0 && y1 > y0).then_some((x0, y0, x1 - x0, y1 - y0))
    }

    pub struct UnixScreen;

    impl Screen for UnixScreen {
        fn grab(&self, (x, y, w, h): Region) -> Result<Bgr> {
            if w <= 0 || h <= 0 {
                return Ok(Bgr::new(0, 0));
            }
            let monitors = Monitor::all().map_err(|e| Error::Screen(format!("écrans introuvables : {e}")))?;
            // Hors de tout écran : noir, comme la capture de Windows.
            let mut out = Bgr::new(w as usize, h as usize);
            for m in &monitors {
                let Some(mr) = monitor_rect(m) else { continue };
                let Some((ix, iy, iw, ih)) = intersect((x, y, w, h), mr) else { continue };
                let img = m
                    .capture_region((ix - mr.0) as u32, (iy - mr.1) as u32, iw as u32, ih as u32)
                    .map_err(|e| Error::Screen(format!("capture impossible : {e}")))?;
                // Retina : pixels physiques -> points.
                let img = if (img.width(), img.height()) != (iw as u32, ih as u32) {
                    image::imageops::resize(&img, iw as u32, ih as u32, image::imageops::FilterType::Triangle)
                } else {
                    img
                };
                let (ox, oy) = ((ix - x) as usize, (iy - y) as usize);
                for row in 0..ih as usize {
                    for col in 0..iw as usize {
                        let p = img.get_pixel(col as u32, row as u32).0;
                        let i = ((oy + row) * out.w + ox + col) * 3;
                        out.data[i..i + 3].copy_from_slice(&[p[2], p[1], p[0]]);
                    }
                }
            }
            Ok(out)
        }

        fn bounds(&self) -> Region {
            let rects: Vec<Region> = Monitor::all().unwrap_or_default().iter().filter_map(monitor_rect).collect();
            if rects.is_empty() {
                return (0, 0, 0, 0);
            }
            let x0 = rects.iter().map(|r| r.0).min().unwrap_or(0);
            let y0 = rects.iter().map(|r| r.1).min().unwrap_or(0);
            let x1 = rects.iter().map(|r| r.0 + r.2).max().unwrap_or(0);
            let y1 = rects.iter().map(|r| r.1 + r.3).max().unwrap_or(0);
            (x0, y0, x1 - x0, y1 - y0)
        }
    }

    // ------------------------------------------------------------------ souris / clavier

    type Job = Box<dyn FnOnce(&mut Enigo) -> bool + Send>;

    /// `enigo` n'est pas utilisable depuis plusieurs fils sur tous les systèmes : un fil dédié
    /// le garde et exécute les actions une par une.
    pub struct UnixInput {
        jobs: Mutex<mpsc::Sender<(Job, mpsc::Sender<bool>)>>,
        blocked: AtomicBool,
        clipboard: Mutex<Option<arboard::Clipboard>>,
    }

    impl UnixInput {
        pub fn start() -> Self {
            let (tx, rx) = mpsc::channel::<(Job, mpsc::Sender<bool>)>();
            std::thread::Builder::new()
                .name("souris-clavier".into())
                .spawn(move || {
                    let mut enigo: Option<Enigo> = None;
                    let mut asked = false;
                    for (job, reply) in rx {
                        if enigo.is_none() {
                            // Réessayé à chaque action : l'autorisation (macOS) peut arriver après.
                            // La demande de macOS ne s'ouvre qu'à la première tentative.
                            let settings = Settings { open_prompt_to_get_permissions: !asked, ..Settings::default() };
                            asked = true;
                            match Enigo::new(&settings) {
                                Ok(e) => enigo = Some(e),
                                Err(e) => eprintln!("[Entrées] Souris / clavier indisponibles : {e}"),
                            }
                        }
                        let ok = enigo.as_mut().is_some_and(job);
                        let _ = reply.send(ok);
                    }
                })
                .ok();
            Self { jobs: Mutex::new(tx), blocked: AtomicBool::new(false), clipboard: Mutex::new(None) }
        }

        /// Exécute l'action dans le fil d'`enigo`. Faux : refusée ou impossible.
        fn run(&self, job: impl FnOnce(&mut Enigo) -> bool + Send + 'static) -> bool {
            let (tx, rx) = mpsc::channel();
            if self.jobs.lock_safe().send((Box::new(job), tx)).is_err() {
                return false;
            }
            rx.recv_timeout(JOB_TIMEOUT).unwrap_or(false)
        }

        fn note(&self, sent: bool) {
            if !sent {
                self.blocked.store(true, Ordering::Relaxed);
            }
        }

        fn with_clipboard<T>(&self, f: impl FnOnce(&mut arboard::Clipboard) -> Option<T>) -> Option<T> {
            // Gardé ouvert : sous X11, le contenu copié disparaît avec le dernier presse-papier.
            let mut g = self.clipboard.lock_safe();
            if g.is_none() {
                *g = arboard::Clipboard::new().ok();
            }
            f(g.as_mut()?)
        }
    }

    fn tap(e: &mut Enigo, k: enigo::Key) -> bool {
        e.key(k, Direction::Click).is_ok()
    }

    fn chord(e: &mut Enigo, m: enigo::Key, c: char) -> bool {
        if e.key(m, Direction::Press).is_err() {
            return false;
        }
        let ok = e.key(enigo::Key::Unicode(c), Direction::Click).is_ok();
        e.key(m, Direction::Release).is_ok() && ok
    }

    impl Input for UnixInput {
        fn mouse_position(&self) -> Point {
            let (tx, rx) = mpsc::channel();
            self.run(move |e| {
                let p = e.location();
                let ok = p.is_ok();
                let _ = tx.send(p.unwrap_or((0, 0)));
                ok
            });
            rx.recv_timeout(JOB_TIMEOUT).unwrap_or((0, 0))
        }

        fn move_to(&self, (x, y): Point) {
            self.run(move |e| e.move_mouse(x, y, Coordinate::Abs).is_ok());
            std::thread::sleep(CLICK_PAUSE);
        }

        fn click(&self, (x, y): Point) {
            let sent = self.run(move |e| e.move_mouse(x, y, Coordinate::Abs).is_ok() && e.button(Button::Left, Direction::Click).is_ok());
            self.note(sent);
            std::thread::sleep(CLICK_PAUSE);
        }

        fn scroll_down(&self, notches: i32) {
            let n = notches.abs();
            self.note(self.run(move |e| e.scroll(n, Axis::Vertical).is_ok()));
            std::thread::sleep(CLICK_PAUSE);
        }

        fn press(&self, k: Key) {
            let sent = self.run(move |e| match k {
                Key::Enter => tap(e, enigo::Key::Return),
                Key::End => tap(e, enigo::Key::End),
                Key::Backspace => tap(e, enigo::Key::Backspace),
                Key::CtrlA => chord(e, EDIT_MOD, 'a'),
                Key::CtrlV => chord(e, EDIT_MOD, 'v'),
                // tel quel, sans dépendre de la disposition du clavier (AZERTY…)
                Key::Char(c) => e.text(&c.to_string()).is_ok(),
            });
            self.note(sent);
        }

        fn take_blocked(&self) -> bool {
            self.blocked.swap(false, Ordering::Relaxed)
        }

        fn clipboard_get(&self) -> Option<String> {
            self.with_clipboard(|c| c.get_text().ok())
        }

        fn clipboard_set(&self, text: &str) -> bool {
            self.with_clipboard(|c| c.set_text(text.to_string()).ok()).is_some()
        }

        fn foreground(&self) -> Option<(String, String)> {
            // Fenêtres de l'avant vers l'arrière : la première active est celle du dessus.
            Window::all()
                .ok()?
                .into_iter()
                .filter(|w| !w.is_minimized().unwrap_or(false))
                .find(|w| w.is_focused().unwrap_or(false))
                .map(|w| (w.title().unwrap_or_default(), w.app_name().unwrap_or_default()))
        }

        fn windows(&self) -> Vec<(String, String, Region)> {
            let mut found = Vec::new();
            for w in Window::all().unwrap_or_default() {
                let title = w.title().unwrap_or_default();
                if title.is_empty() || w.is_minimized().unwrap_or(true) {
                    continue;
                }
                let (Ok(x), Ok(y), Ok(ww), Ok(wh)) = (w.x(), w.y(), w.width(), w.height()) else { continue };
                if ww > 0 && wh > 0 {
                    found.push((title, w.app_name().unwrap_or_default(), (x, y, ww as i32, wh as i32)));
                }
            }
            found
        }

        fn monitors(&self) -> Vec<Region> {
            Monitor::all().unwrap_or_default().iter().filter_map(monitor_rect).collect()
        }
    }

    // ------------------------------------------------------------------ état du clavier

    /// Codes de touche virtuelle Windows (ceux de [`crate::hotkeys`]) d'une touche.
    pub fn keycode_vks(k: &Keycode) -> &'static [u16] {
        use Keycode as K;
        match k {
            K::LControl => &[0x11, 0xA2],
            K::RControl => &[0x11, 0xA3],
            K::LShift => &[0x10, 0xA0],
            K::RShift => &[0x10, 0xA1],
            K::LAlt | K::LOption => &[0x12, 0xA4],
            K::RAlt | K::ROption => &[0x12, 0xA5],
            // Cmd (macOS), Super (Linux) : « Windows » dans les réglages.
            K::Command | K::LMeta => &[0x5B],
            K::RCommand | K::RMeta => &[0x5C],
            K::Backspace => &[0x08],
            K::Tab => &[0x09],
            K::Enter | K::NumpadEnter => &[0x0D],
            K::CapsLock => &[0x14],
            K::Escape => &[0x1B],
            K::Space => &[0x20],
            K::PageUp => &[0x21],
            K::PageDown => &[0x22],
            K::End => &[0x23],
            K::Home => &[0x24],
            K::Left => &[0x25],
            K::Up => &[0x26],
            K::Right => &[0x27],
            K::Down => &[0x28],
            K::Insert => &[0x2D],
            K::Delete => &[0x2E],
            K::NumpadMultiply => &[0x6A],
            K::Key0 => &[0x30],
            K::Key1 => &[0x31],
            K::Key2 => &[0x32],
            K::Key3 => &[0x33],
            K::Key4 => &[0x34],
            K::Key5 => &[0x35],
            K::Key6 => &[0x36],
            K::Key7 => &[0x37],
            K::Key8 => &[0x38],
            K::Key9 => &[0x39],
            K::A => &[0x41],
            K::B => &[0x42],
            K::C => &[0x43],
            K::D => &[0x44],
            K::E => &[0x45],
            K::F => &[0x46],
            K::G => &[0x47],
            K::H => &[0x48],
            K::I => &[0x49],
            K::J => &[0x4A],
            K::K => &[0x4B],
            K::L => &[0x4C],
            K::M => &[0x4D],
            K::N => &[0x4E],
            K::O => &[0x4F],
            K::P => &[0x50],
            K::Q => &[0x51],
            K::R => &[0x52],
            K::S => &[0x53],
            K::T => &[0x54],
            K::U => &[0x55],
            K::V => &[0x56],
            K::W => &[0x57],
            K::X => &[0x58],
            K::Y => &[0x59],
            K::Z => &[0x5A],
            K::F1 => &[0x70],
            K::F2 => &[0x71],
            K::F3 => &[0x72],
            K::F4 => &[0x73],
            K::F5 => &[0x74],
            K::F6 => &[0x75],
            K::F7 => &[0x76],
            K::F8 => &[0x77],
            K::F9 => &[0x78],
            K::F10 => &[0x79],
            K::F11 => &[0x7A],
            K::F12 => &[0x7B],
            K::F13 => &[0x7C],
            K::F14 => &[0x7D],
            K::F15 => &[0x7E],
            K::F16 => &[0x7F],
            K::F17 => &[0x80],
            K::F18 => &[0x81],
            K::F19 => &[0x82],
            K::F20 => &[0x83],
            _ => &[],
        }
    }

    /// Touches enfoncées, relues en continu par un fil (comme GetAsyncKeyState sous Windows).
    pub struct UnixKeyState {
        down: Arc<Mutex<HashSet<u16>>>,
    }

    impl UnixKeyState {
        pub fn start() -> Self {
            static DOWN: OnceLock<Arc<Mutex<HashSet<u16>>>> = OnceLock::new();
            let mut first = false;
            let down = DOWN
                .get_or_init(|| {
                    first = true;
                    Arc::new(Mutex::new(HashSet::new()))
                })
                .clone();
            if first {
                let d = down.clone();
                std::thread::Builder::new()
                    .name("etat-clavier".into())
                    .spawn(move || {
                        // Sans autorisation (macOS) ou sans serveur X : réessayé de temps en temps.
                        let state = loop {
                            if let Some(s) = device_query::DeviceState::checked_new() {
                                break s;
                            }
                            std::thread::sleep(Duration::from_secs(2));
                        };
                        loop {
                            let keys: HashSet<u16> = state.get_keys().iter().flat_map(|k| keycode_vks(k).iter().copied()).collect();
                            *d.lock_safe() = keys;
                            std::thread::sleep(crate::hotkeys::HOTKEY_POLL / 2);
                        }
                    })
                    .ok();
            }
            Self { down }
        }
    }

    impl KeyState for UnixKeyState {
        fn is_down(&self, vk: u16) -> bool {
            self.down.lock_safe().contains(&vk)
        }
    }

    // ------------------------------------------------------------------ autorisations (macOS)

    #[cfg(target_os = "macos")]
    pub mod mac {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGPreflightScreenCaptureAccess() -> bool;
            fn CGRequestScreenCaptureAccess() -> bool;
        }

        #[link(name = "ApplicationServices", kind = "framework")]
        extern "C" {
            fn AXIsProcessTrusted() -> bool;
        }

        /// « Enregistrement de l'écran » accordé ? Sinon, ouvre la demande de macOS.
        pub fn screen_capture_allowed() -> bool {
            unsafe { CGPreflightScreenCaptureAccess() || CGRequestScreenCaptureAccess() }
        }

        /// « Accessibilité » accordée (clics, touches, état du clavier) ? La demande de macOS
        /// s'ouvre à la première action de souris / clavier.
        pub fn accessibility_allowed() -> bool {
            unsafe { AXIsProcessTrusted() }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn intersections() {
            assert_eq!(intersect((0, 0, 100, 100), (50, 50, 100, 100)), Some((50, 50, 50, 50)));
            assert_eq!(intersect((0, 0, 10, 10), (10, 0, 10, 10)), None);
            assert_eq!(intersect((-20, 0, 40, 10), (0, 0, 1920, 1080)), Some((0, 0, 20, 10)));
        }

        #[test]
        fn hotkey_vks_are_known_keys() {
            for name in ["f1", "f12", "a", "1", "enter", "esc", "*"] {
                let vk = crate::hotkeys::key_vk(name).unwrap();
                assert!(
                    [Keycode::F1, Keycode::F12, Keycode::A, Keycode::Key1, Keycode::Enter, Keycode::Escape, Keycode::NumpadMultiply]
                        .iter()
                        .any(|k| keycode_vks(k).contains(&vk)),
                    "{name}"
                );
            }
            for (_, vks) in crate::hotkeys::MOD_VKS {
                assert!(vks.iter().any(|vk| [Keycode::LControl, Keycode::LAlt, Keycode::LShift, Keycode::LMeta]
                    .iter()
                    .any(|k| keycode_vks(k).contains(vk))));
            }
        }
    }
}
