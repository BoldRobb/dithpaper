//! The icon in the notification area, and its menu.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Sent to the window that owns the icon.
pub const TRAY: u32 = WM_APP + 10;

fn data(owner: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: owner, uID: 1, ..Default::default() }
}
pub fn add(owner: HWND, tip: &str) {
    unsafe {
        let mut d = data(owner);
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        d.uCallbackMessage = TRAY;
        d.hIcon = icon(GetSystemMetrics(SM_CXSMICON));
        for (to, from) in d.szTip.iter_mut().zip(tip.encode_utf16().take(127)) {
            *to = from;
        }
        let _ = Shell_NotifyIconW(NIM_ADD, &d);
        d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &d);
    }
}
pub fn remove(owner: HWND) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data(owner));
    }
}
/// The icon of the program itself.
pub fn icon(size: i32) -> HICON {
    unsafe {
        let me = GetModuleHandleW(None).unwrap_or_default();
        LoadImageW(Some(me.into()), PCWSTR(1 as _), IMAGE_ICON, size, size, LR_SHARED).map(|h| HICON(h.0)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default()
    }
}

pub struct Item {
    pub id: usize,
    pub text: String,
    pub checked: bool,
}
/// Show a menu at the pointer; an empty text is a line. Returns what was chosen, 0 for nothing.
pub fn menu(owner: HWND, items: &[Item]) -> usize {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        for i in items {
            let kind = if i.text.is_empty() { MF_SEPARATOR } else { MF_STRING };
            let _ = AppendMenuW(m, kind | if i.checked { MF_CHECKED } else { MF_UNCHECKED }, i.id, &HSTRING::from(&i.text));
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // Or the menu would stay open when one clicks elsewhere.
        let _ = SetForegroundWindow(owner);
        let r = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY).0, p.x, p.y, owner, None);
        let _ = DestroyMenu(m);
        r.0 as usize
    }
}
