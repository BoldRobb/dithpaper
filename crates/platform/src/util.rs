//! Small helpers shared by the other modules. Many of them come from Smooth.
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::GetUserDefaultLocaleName;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn hwnd(h: isize) -> HWND {
    HWND(h as _)
}
/// Text of a fixed-size, zero-terminated buffer.
pub fn text(buf: &[u16]) -> String {
    String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())])
}
/// Take over a string allocated by COM.
pub fn take(p: PWSTR) -> String {
    unsafe {
        if p.is_null() {
            return String::new();
        }
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}
/// `%LOCALAPPDATA%\Dithpaper`, or `DITHPAPER_HOME` for tests and portable use.
pub fn data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("DITHPAPER_HOME") {
        return p.into();
    }
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join(dithpaper_core::APP)
}

pub fn reg_u32(root: HKEY, path: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }.is_ok().then_some(v)
}
pub fn reg_text(root: HKEY, path: &str, name: &str) -> Option<String> {
    let (path, name) = (HSTRING::from(path), HSTRING::from(name));
    unsafe {
        let mut n = 0u32;
        RegGetValueW(root, &path, &name, RRF_RT_REG_SZ, None, None, Some(&mut n)).ok().ok()?;
        let mut v = vec![0u16; n as usize / 2 + 1];
        RegGetValueW(root, &path, &name, RRF_RT_REG_SZ, None, Some(v.as_mut_ptr() as _), Some(&mut n)).ok().ok()?;
        Some(text(&v))
    }
}
fn reg_set(root: HKEY, path: &str, name: &str, kind: REG_VALUE_TYPE, v: &[u8]) -> Result<()> {
    unsafe { RegSetKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name), kind.0, Some(v.as_ptr() as _), v.len() as u32).ok() }
}
pub fn reg_set_text(root: HKEY, path: &str, name: &str, value: &str) -> Result<()> {
    let v: Vec<u8> = value.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    reg_set(root, path, name, REG_SZ, &v)
}
pub fn reg_set_u32(root: HKEY, path: &str, name: &str, value: u32) -> Result<()> {
    reg_set(root, path, name, REG_DWORD, &value.to_le_bytes())
}
pub fn reg_delete(root: HKEY, path: &str, name: &str) {
    unsafe {
        let _ = RegDeleteKeyValueW(root, &HSTRING::from(path), &HSTRING::from(name));
    }
}
pub fn reg_delete_tree(root: HKEY, path: &str) {
    unsafe {
        let _ = RegDeleteTreeW(root, &HSTRING::from(path));
    }
}

/// Whether programs are to be dark.
pub fn dark() -> bool {
    reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") != Some(1)
}
/// The colour chosen in Windows, as `0xrrggbb`.
pub fn accent() -> Option<u32> {
    reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\DWM", "AccentColor").map(|c| c.swap_bytes() >> 8)
}
pub fn transparency() -> bool {
    reg_u32(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency") != Some(0)
}
/// Whether Windows is told to show animations.
pub fn animations() -> bool {
    let mut on = BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), Default::default());
    }
    on.as_bool()
}
/// Such as `es-MX`.
pub fn language() -> String {
    let mut b = [0u16; 85];
    unsafe { GetUserDefaultLocaleName(&mut b) };
    text(&b)
}
pub fn on_battery() -> bool {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).is_ok() && s.ACLineStatus == 0 }
}

/// Open a file, a folder or an address with whatever it belongs to.
pub fn open(target: &str) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL);
    }
}

pub fn thread(name: &str, f: impl FnOnce() + Send + 'static) {
    let r = std::thread::Builder::new().name(name.into()).spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        f();
    });
    if let Err(e) = r {
        eprintln!("cannot start a thread: {e}");
    }
}

fn filter(name: &str, ends: &[&str]) -> (HSTRING, HSTRING) {
    (HSTRING::from(name), HSTRING::from(ends.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";")))
}
/// Let the user choose files. The window stays usable for as long.
pub fn choose_files(owner: isize, name: &str, ends: &[&str], many: bool) -> Vec<PathBuf> {
    let ask = || -> Result<Vec<PathBuf>> {
        unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let (n, e) = filter(name, ends);
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(e.as_ptr()) }])?;
            let more = if many { FOS_ALLOWMULTISELECT } else { FOS_FILEMUSTEXIST };
            d.SetOptions(d.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | more)?;
            d.Show(Some(hwnd(owner)))?;
            let all = d.GetResults()?;
            (0..all.GetCount()?).map(|i| Ok(take(all.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?).into())).collect()
        }
    };
    ask().unwrap_or_default()
}
/// Let the user choose where to save something.
pub fn choose_place(owner: isize, name: &str, end: &str, suggested: &str) -> Option<PathBuf> {
    let ask = || -> Result<PathBuf> {
        unsafe {
            let d: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
            let (n, e) = filter(name, &[end]);
            d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(n.as_ptr()), pszSpec: PCWSTR(e.as_ptr()) }])?;
            d.SetDefaultExtension(&HSTRING::from(end))?;
            d.SetFileName(&HSTRING::from(suggested))?;
            d.Show(Some(hwnd(owner)))?;
            Ok(take(d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?).into())
        }
    };
    ask().ok()
}
/// Show a file in its folder.
pub fn reveal(path: &Path) {
    unsafe {
        let args = HSTRING::from(format!("/select,\"{}\"", path.display()));
        ShellExecuteW(None, w!("open"), w!("explorer.exe"), &args, None, SW_SHOWNORMAL);
    }
}
/// Make a still picture the wallpaper of Windows itself.
pub fn set_still(path: &Path) -> bool {
    unsafe { CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL).and_then(|d| d.SetWallpaper(PCWSTR::null(), &HSTRING::from(path.as_os_str()))).is_ok() }
}
