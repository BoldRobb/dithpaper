//! The monitors, and whether anybody can see the desktop on them.
use crate::util::text;
use std::collections::HashMap;
use windows::core::BOOL;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// Names the device and where it is plugged in, so it survives a restart.
    pub path: String,
    /// What the monitor calls itself.
    pub label: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub primary: bool,
}

/// Main one first, then from left to right.
pub fn all() -> Vec<Screen> {
    unsafe extern "system" fn add(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe {
            let out = &mut *(l.0 as *mut Vec<Screen>);
            let mut i = MONITORINFOEXW::default();
            i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(m, &mut i as *mut _ as _).as_bool() {
                let r = i.monitorInfo.rcMonitor;
                out.push(Screen { path: text(&i.szDevice), label: String::new(), x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top, primary: i.monitorInfo.dwFlags & 1 != 0 });
            }
            true.into()
        }
    }
    let mut v: Vec<Screen> = vec![];
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut v as *mut _ as isize));
    }
    let names = names();
    for s in &mut v {
        if let Some((path, label)) = names.get(&s.path) {
            (s.path, s.label) = (path.clone(), label.clone());
        }
    }
    v.sort_by_key(|m| (!m.primary, m.x, m.y));
    v
}
/// Device path and name, by the name Windows has for the output.
fn names() -> HashMap<String, (String, String)> {
    let mut out = HashMap::new();
    unsafe {
        let mut paths = vec![];
        // One may be plugged in between the two calls.
        for _ in 0..3 {
            let (mut np, mut nm) = (0, 0);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() {
                return out;
            }
            paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
            let e = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None);
            paths.truncate(if e.is_ok() { np as usize } else { 0 });
            if e != ERROR_INSUFFICIENT_BUFFER {
                break;
            }
        }
        for p in &paths {
            let mut s = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            s.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            s.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            (s.header.adapterId, s.header.id) = (p.sourceInfo.adapterId, p.sourceInfo.id);
            let mut t = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
            t.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
            t.header.size = size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32;
            (t.header.adapterId, t.header.id) = (p.targetInfo.adapterId, p.targetInfo.id);
            if DisplayConfigGetDeviceInfo(&mut s.header) == 0 && DisplayConfigGetDeviceInfo(&mut t.header) == 0 {
                let path = text(&t.monitorDevicePath);
                if !path.is_empty() {
                    // Of two that show the same picture the first speaks for both.
                    out.entry(text(&s.viewGdiDeviceName)).or_insert((path, text(&t.monitorFriendlyDeviceName).trim().to_owned()));
                }
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Nothing,
    /// A window fills the room beside the taskbar.
    Filled,
    /// It covers the taskbar too, as games and videos do.
    Full,
}

/// What lies over each of these places of the desktop.
pub fn covered(places: &[RECT]) -> Vec<Over> {
    struct Look<'a> {
        places: &'a [RECT],
        out: Vec<Over>,
        ours: u32,
    }
    unsafe extern "system" fn look(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let s = &mut *(l.0 as *mut Look);
            let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || ex & (WS_EX_TRANSPARENT.0 | WS_EX_LAYERED.0) != 0 || ex & WS_EX_TOOLWINDOW.0 != 0 {
                return true.into();
            }
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let mut cloaked = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
            if pid == s.ours || cloaked != 0 {
                return true.into();
            }
            let mut name = [0u16; 64];
            GetClassNameW(h, &mut name);
            if matches!(text(&name).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                return true.into();
            }
            let mut r = RECT::default();
            // Without the invisible frame around a window.
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() {
                return true.into();
            }
            let zoomed = IsZoomed(h).as_bool();
            for (p, o) in s.places.iter().zip(&mut s.out) {
                let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                if r.left <= p.left && r.top <= p.top && r.right >= p.right && r.bottom >= p.bottom {
                    *o = Over::Full;
                } else if zoomed && *o == Over::Nothing && x >= p.left && x < p.right && y >= p.top && y < p.bottom {
                    *o = Over::Filled;
                }
            }
            true.into()
        }
    }
    let mut s = Look { places, out: vec![Over::Nothing; places.len()], ours: std::process::id() };
    unsafe {
        let _ = EnumWindows(Some(look), LPARAM(&mut s as *mut _ as isize));
    }
    s.out
}
