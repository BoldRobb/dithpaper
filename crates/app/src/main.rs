#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod dropper;
mod pics;
mod state;
mod ui;
mod views;
mod wall;
mod window;

use dithpaper_core::controls::reference;
use dithpaper_core::library::Library;
use dithpaper_core::wallpaper::{Source, Wallpaper};
use dithpaper_core::{lang, APP};
use dithpaper_platform::{install, util};
use std::path::Path;
use std::time::{Duration, Instant};
use window::Call;
use windows::core::{Error, HSTRING};
use windows::Win32::Foundation::{CloseHandle, E_INVALIDARG};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const HELP: &str = "dithpaper [option]
  (nothing)                     start and open the window, or open it in the running copy
  --quiet                       start without the window
  --quit                        end the running copy
  --render <what> <png> [w h]   draw a wallpaper once: its name, a .toml, or a picture
  --reference                   list all settings as Markdown
  --install                     copy to your programs, with a shortcut
  --uninstall                   remove that copy; wallpapers and settings stay
  --version";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map_or("", |s| s.as_str());
    if !matches!(arg(0), "" | "--quiet") {
        // A program without a console can still write to the one it was started from.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    lang::choose(app::read_config().language, &util::language());
    let done = match arg(0) {
        "" | "--quiet" => start(arg(0) == "--quiet"),
        "--quit" => {
            stop();
            Ok(())
        }
        "--install" => {
            stop();
            install::install()
        }
        "--uninstall" => {
            stop();
            install::uninstall()
        }
        "--render" => render(&args[1..]),
        "--reference" => {
            print!("{}", reference());
            Ok(())
        }
        "--version" => {
            println!("{APP} {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "--help" | "-h" | "/?" => {
            println!("{HELP}");
            Ok(())
        }
        other => {
            eprintln!("unknown option: {other}\n{HELP}");
            std::process::exit(2);
        }
    };
    if let Err(e) = done {
        if arg(0) == "--render" {
            eprintln!("{}", e.message());
        } else {
            failed(&e);
        }
        std::process::exit(1);
    }
}

fn start(quiet: bool) -> windows::core::Result<()> {
    if window::call(if quiet { Call::Nothing } else { Call::Show }).is_some() {
        return Ok(());
    }
    // What went wrong stays readable after the program is gone.
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = format!("{APP} {}\n{p}\n{}\n", env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::write(util::data_dir().join("crash.txt"), text);
        before(p);
    }));
    app::run(quiet)
}
/// End the running copy, and come back when it is gone.
fn stop() {
    if let Some(pid) = window::call(Call::Quit) {
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                WaitForSingleObject(h, Duration::from_secs(8).as_millis() as u32);
                let _ = CloseHandle(h);
            }
        }
    }
}

fn render(args: &[String]) -> windows::core::Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let wrong = |t: String| Error::new(E_INVALIDARG, t);
    let (Some(what), Some(to)) = (args.first(), args.get(1)) else { return Err(wrong(HELP.into())) };
    let size = |i: usize, usual: u32| args.get(i).and_then(|s| s.parse().ok()).filter(|n| (16..=16384).contains(n)).unwrap_or(usual);
    let lib = Library::open(&util::data_dir());
    let w = if what.to_lowercase().ends_with(".toml") {
        Wallpaper::read(&std::fs::read_to_string(what)?).map_err(wrong)?
    } else if let Some(e) = lib.get(what) {
        e.w.clone()
    } else if Path::new(what).is_file() {
        Wallpaper { source: Source::File(std::path::absolute(what)?.to_string_lossy().into_owned()), ..Default::default() }
    } else {
        return Err(wrong(format!("there is no wallpaper called {what}")));
    };
    let since = Instant::now();
    app::picture(&w, lib.path(&w).as_deref(), (size(2, 1920), size(3, 1080)), Path::new(to))?;
    println!("{to}, {} ms", since.elapsed().as_millis());
    Ok(())
}

fn failed(e: &Error) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), &HSTRING::from(APP), MB_OK | MB_ICONERROR);
    }
}
