//! A place between the wallpaper of Windows and the icons.
//!
//! Explorer makes room there when it is sent a message that has no documentation, the one it uses itself to fade from one
//! wallpaper to the next. Since build 26100 everything stays inside of `Progman`: the icons are a child of it, and ours goes
//! right below them. Before that, a second window appears behind the one with the icons, and ours goes into that.
use std::cell::Cell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::*;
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

/// Wakes the thread that made it when Explorer moves its desktop. That happens some time after Windows has told everybody
/// about a new monitor, and takes our windows along to a wrong place.
pub struct Watch(HWINEVENTHOOK);
thread_local!(static MOVED: Cell<bool> = const { Cell::new(false) });
impl Watch {
    /// Whether it has moved since the last time this was asked.
    pub fn moved() -> bool {
        MOVED.take()
    }
    pub fn new(host: Host) -> Watch {
        unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, _: HWND, object: i32, _: i32, _: u32, _: u32) {
            if object == OBJID_WINDOW.0 {
                MOVED.set(true);
            }
        }
        unsafe {
            let mut pid = 0;
            let thread = GetWindowThreadProcessId(host.parent, Some(&mut pid));
            Watch(SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, None, Some(moved), pid, thread, WINEVENT_OUTOFCONTEXT))
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = UnhookWinEvent(self.0);
        }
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
/// Put it back if it is not where it belongs.
pub fn settle(host: Host, ours: HWND, x: i32, y: i32, w: i32, h: i32) -> Result<()> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(ours, &mut r)? };
    if r == (RECT { left: x, top: y, right: x + w, bottom: y + h }) {
        return Ok(());
    }
    place(host, ours, x, y, w, h)
}
pub fn there(h: HWND) -> bool {
    unsafe { IsWindow(Some(h)).as_bool() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use windows::Win32::System::Threading::INFINITE;

    fn plain(parent: Option<HWND>, style: WINDOW_STYLE, (x, y, w, h): (i32, i32, i32, i32)) -> HWND {
        unsafe { CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("STATIC"), None, style, x, y, w, h, parent, None, None, None).unwrap() }
    }

    /// Two monitors, the second one higher: the desktop begins above the first one, but only after we were told.
    #[test]
    fn stays_on_its_monitor_when_the_desktop_moves_later() {
        let (tell, told) = channel();
        let (go, wait) = channel();
        std::thread::spawn(move || unsafe {
            let desktop = plain(None, WS_POPUP, (0, 0, 1920, 1080));
            tell.send(desktop.0 as isize).unwrap();
            let mut m = MSG::default();
            loop {
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                if wait.try_recv().is_ok() {
                    SetWindowPos(desktop, None, 0, -365, 4480, 1445, SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
                }
                MsgWaitForMultipleObjectsEx(None, 10, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        });
        let host = Host { parent: HWND(told.recv().unwrap() as _), icons: None };
        let _watch = Watch::new(host);
        let ours = plain(Some(host.parent), WS_CHILD, (0, 0, 10, 10));
        place(host, ours, 1920, -365, 2560, 1440).unwrap();
        let at = || unsafe {
            let mut r = RECT::default();
            GetWindowRect(ours, &mut r).unwrap();
            (r.left, r.top, r.right - r.left, r.bottom - r.top)
        };
        assert_eq!(at(), (1920, -365, 2560, 1440));

        unsafe { SetTimer(None, 0, 5000, None) };
        go.send(()).unwrap();
        // As the wall does it: sleep until something comes, take it, look.
        let mut m = MSG::default();
        loop {
            unsafe {
                MsgWaitForMultipleObjectsEx(None, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    assert_ne!(m.message, WM_TIMER, "nobody told us that the desktop has moved");
                    DispatchMessageW(&m);
                }
            }
            if !Watch::moved() {
                continue;
            }
            let before = at();
            settle(host, ours, 1920, -365, 2560, 1440).unwrap();
            assert_eq!(at(), (1920, -365, 2560, 1440));
            if before.1 == -730 {
                return;
            }
        }
    }
}
