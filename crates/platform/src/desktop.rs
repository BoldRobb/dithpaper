//! A place between the wallpaper of Windows and the icons.
//!
//! Explorer makes room there when it is sent a message that has no documentation, the one it uses itself to fade from one
//! wallpaper to the next. Since build 26100 everything stays inside of `Progman`: the icons are a child of it, and ours goes
//! right below them. Before that, a second window appears behind the one with the icons, and ours goes into that.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Host {
    pub parent: HWND,
    /// The window with the icons, if it has the same parent.
    icons: Option<HWND>,
}

pub fn host() -> Option<Host> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None).ok()?;
        let mut r = 0;
        // 0xD and 1 are what Explorer itself sends along.
        SendMessageTimeoutW(progman, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, Some(&mut r));
        if let Ok(icons) = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None) {
            let inside = GetWindowLongW(progman, GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP.0 != 0;
            if inside {
                return Some(Host { parent: progman, icons: Some(icons) });
            }
        }
        struct Found(Option<HWND>);
        unsafe extern "system" fn look(h: HWND, l: LPARAM) -> BOOL {
            unsafe {
                if FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok() {
                    // The one right behind the icons.
                    (*(l.0 as *mut Found)).0 = FindWindowExW(None, Some(h), w!("WorkerW"), None).ok();
                }
                true.into()
            }
        }
        let mut f = Found(None);
        let _ = EnumWindows(Some(look), LPARAM(&mut f as *mut _ as isize));
        Some(Host { parent: f.0.unwrap_or(progman), icons: None })
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        // Painted by the graphics card alone.
        WM_ERASEBKGND => LRESULT(1),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

/// Make a window there, at a place of the desktop. The thread that calls this must go on taking messages: Windows ties its
/// queue to the one of Explorer, and the desktop would stand still if ours did.
pub fn window(host: Host, x: i32, y: i32, w: i32, h: i32) -> Result<HWND> {
    unsafe {
        let me = GetModuleHandleW(None)?;
        let class = w!("DithpaperWall");
        // Fails when it is there already.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me.into(), lpszClassName: class, ..Default::default() });
        let made = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE, class, w!("Dithpaper"), WS_CHILD, 0, 0, w, h, Some(host.parent), None, Some(me.into()), None)?;
        SetLayeredWindowAttributes(made, COLORREF(0), 255, LWA_ALPHA)?;
        place(host, made, x, y, w, h)?;
        Ok(made)
    }
}
pub fn place(host: Host, ours: HWND, x: i32, y: i32, w: i32, h: i32) -> Result<()> {
    unsafe {
        let mut r = RECT::default();
        GetWindowRect(host.parent, &mut r)?;
        SetWindowPos(ours, Some(host.icons.unwrap_or(HWND_TOP)), x - r.left, y - r.top, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW)
    }
}
pub fn there(h: HWND) -> bool {
    unsafe { IsWindow(Some(h)).as_bool() }
}
