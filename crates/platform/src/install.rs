//! Everything written outside the data folder: starting with Windows and the installed copy. All of it belongs to the
//! current user and can be undone. Follows Smooth.
use crate::util::*;
use dithpaper_core::APP;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::{CREATE_NO_WINDOW, DETACHED_PROCESS};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Dithpaper";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(e: std::io::Error) -> Error {
    Error::new(E_FAIL, e.to_string())
}
fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
fn home() -> PathBuf {
    folder("LOCALAPPDATA", r"Programs\Dithpaper")
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Dithpaper.lnk")
}
fn command(exe: &std::path::Path) -> String {
    format!("\"{}\" --quiet", exe.display())
}

pub fn autostart() -> bool {
    reg_text(HKEY_CURRENT_USER, RUN, APP).is_some_and(|e| e == command(&exe()))
}
pub fn set_autostart(on: bool) -> Result<()> {
    reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    if on {
        reg_set_text(HKEY_CURRENT_USER, RUN, APP, &command(&exe()))
    } else {
        reg_delete(HKEY_CURRENT_USER, RUN, APP);
        Ok(())
    }
}

/// Copy this program to the user's programs, with a shortcut and an entry in *Installed apps*, and start that copy.
/// The running one must have ended before.
pub fn install() -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), home().join("dithpaper.exe"));
    if from != to {
        std::fs::create_dir_all(home()).map_err(wrong)?;
        // The old copy may need a moment to let go of its file.
        let mut left = 50;
        while let Err(e) = std::fs::copy(&from, &to) {
            left -= 1;
            if left == 0 {
                return Err(wrong(e));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let path = to.to_string_lossy();
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(&*path))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(shortcut().as_os_str()), true)?;
    }
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", env!("CARGO_PKG_AUTHORS")),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        reg_set_text(HKEY_CURRENT_USER, REMOVE, k, v)?;
    }
    for k in ["NoModify", "NoRepair"] {
        reg_set_u32(HKEY_CURRENT_USER, REMOVE, k, 1)?;
    }
    if reg_text(HKEY_CURRENT_USER, RUN, APP).is_some() {
        reg_set_text(HKEY_CURRENT_USER, RUN, APP, &command(&to))?;
    }
    if from != to {
        Command::new(&to).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(DETACHED_PROCESS.0).spawn().map_err(wrong)?;
    }
    Ok(())
}
pub fn installed() -> bool {
    exe() == home().join("dithpaper.exe")
}
/// Undo all of it. Wallpapers and settings stay where they are.
pub fn uninstall() -> Result<()> {
    let to = home().join("dithpaper.exe");
    reg_delete(HKEY_CURRENT_USER, APPROVED, APP);
    reg_delete(HKEY_CURRENT_USER, RUN, APP);
    let _ = std::fs::remove_file(shortcut());
    reg_delete_tree(HKEY_CURRENT_USER, REMOVE);
    if exe() == to {
        // A running program cannot delete itself, so a command does it a moment later.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), home().display());
        Command::new("cmd.exe").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(home());
    }
    Ok(())
}
