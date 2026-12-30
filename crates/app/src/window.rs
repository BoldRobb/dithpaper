//! Windows and their messages. As in Smooth, a window procedure only writes down what happened; the program reads it later,
//! so nothing is ever called back in the middle of something else.
use crate::pics::Pics;
use dithpaper_engine::Gpu;
use dithpaper_paint::{Gfx, Painter};
use dithpaper_platform::tray;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::*;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug)]
pub enum Ev {
    /// In pixels of the window.
    Move(i32, i32),
    Leave,
    Press(i32, i32, bool),
    Release,
    Wheel(f32),
    Key(u16),
    Char(char),
    Size,
    Close,
    Drop(Vec<PathBuf>),
    Read,
    /// The icon in the notification area: with the right button?
    Tray(bool),
    Settings,
    Screens,
    Explorer,
    /// The screens are on and the session is open.
    Visible(bool),
    Ending,
    Call(Call),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Call {
    Show = 1,
    Quit = 2,
    /// Only to find out whether there is one.
    Nothing = 3,
}

thread_local! {
    static QUEUE: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
    /// Where the top of the window is not for moving it: what can be clicked there.
    pub static HOLES: RefCell<Vec<RECT>> = const { RefCell::new(vec![]) };
    static HIGH: Cell<u16> = const { Cell::new(0) };
    static HAND: Cell<bool> = const { Cell::new(false) };
}
pub fn push(e: Ev) {
    QUEUE.with_borrow_mut(|q| {
        if matches!((&e, q.back()), (Ev::Move(..), Some(Ev::Move(..))) | (Ev::Size, Some(Ev::Size)) | (Ev::Screens, Some(Ev::Screens))) {
            q.pop_back();
        }
        q.push_back(e)
    });
}
pub fn next() -> Option<Ev> {
    QUEUE.with_borrow_mut(|q| q.pop_front())
}
/// The hand over what can be clicked.
pub fn hand(on: bool) {
    HAND.set(on);
}

fn call_message() -> u32 {
    unsafe { RegisterWindowMessageW(w!("DithpaperCall")) }
}
fn explorer_message() -> u32 {
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
}
const OWNER: PCWSTR = w!("DithpaperOwner");
const MAIN: PCWSTR = w!("DithpaperWindow");

/// Ask the running copy for something. Returns its process.
pub fn call(c: Call) -> Option<u32> {
    unsafe {
        let h = FindWindowW(OWNER, None).ok()?;
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        PostMessageW(Some(h), call_message(), WPARAM(c as usize), LPARAM(0)).ok()?;
        Some(pid)
    }
}

/// The window nobody sees: it owns the icon and hears of everything that is not about the other one.
pub fn owner() -> Result<HWND> {
    unsafe {
        let me = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(owner_proc), hInstance: me.into(), lpszClassName: OWNER, ..Default::default() });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, OWNER, w!("Dithpaper"), WS_POPUP, 0, 0, 0, 0, None, None, Some(me.into()), None)?;
        let _ = WTSRegisterSessionNotification(h, NOTIFY_FOR_THIS_SESSION);
        let _ = RegisterPowerSettingNotification(h.into(), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        Ok(h)
    }
}
unsafe extern "system" fn owner_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            tray::TRAY => match (l.0 & 0xffff) as u32 {
                WM_LBUTTONUP => push(Ev::Tray(false)),
                WM_CONTEXTMENU => push(Ev::Tray(true)),
                _ => {}
            },
            WM_DISPLAYCHANGE => push(Ev::Screens),
            WM_SETTINGCHANGE => push(Ev::Settings),
            WM_WTSSESSION_CHANGE => match w.0 as u32 {
                WTS_SESSION_LOCK => push(Ev::Visible(false)),
                WTS_SESSION_UNLOCK => push(Ev::Visible(true)),
                _ => {}
            },
            WM_POWERBROADCAST if w.0 as u32 == PBT_POWERSETTINGCHANGE => {
                let s = &*(l.0 as *const POWERBROADCAST_SETTING);
                if s.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
                    push(Ev::Visible(s.Data[0] != 0));
                }
            }
            WM_QUERYENDSESSION => return LRESULT(1),
            WM_ENDSESSION if w.0 != 0 => {
                push(Ev::Ending);
                crate::app::tick();
            }
            m if m == call_message() => match w.0 {
                1 => push(Ev::Call(Call::Show)),
                2 => push(Ev::Call(Call::Quit)),
                _ => {}
            },
            m if m == explorer_message() => push(Ev::Explorer),
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}

/// The window with the gallery and the editor, and everything that belongs to it on the graphics card.
pub struct Win {
    pub h: HWND,
    pub gpu: Gpu,
    pub gfx: Gfx,
    pub pics: Pics,
    chain: IDXGISwapChain1,
    _shown: (IDCompositionDevice, IDCompositionTarget),
    size: (u32, u32),
}

impl Win {
    pub fn open(dark: bool) -> Result<Win> {
        unsafe {
            let me = GetModuleHandleW(None)?;
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_DBLCLKS,
                lpfnWndProc: Some(main_proc),
                hInstance: me.into(),
                hIcon: tray::icon(GetSystemMetrics(SM_CXICON)),
                hIconSm: tray::icon(GetSystemMetrics(SM_CXSMICON)),
                lpszClassName: MAIN,
                ..Default::default()
            };
            RegisterClassExW(&class);
            // In the middle of the screen with the pointer.
            let mut at = POINT::default();
            let _ = GetCursorPos(&mut at);
            let m = MonitorFromPoint(at, MONITOR_DEFAULTTOPRIMARY);
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(m, &mut i);
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let (k, r) = (dx as f32 / 96.0, i.rcWork);
            let (w, h) = (((1240.0 * k) as i32).min(r.right - r.left - 40), ((800.0 * k) as i32).min(r.bottom - r.top - 40));
            let (x, y) = ((r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2);
            // With a system menu Windows would draw its own three buttons below ours.
            let h = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_ACCEPTFILES, MAIN, w!("Dithpaper"), WS_OVERLAPPEDWINDOW & !WS_SYSMENU, x, y, w, h, None, None, Some(me.into()), None)?;
            let made = Win::fill(h);
            if made.is_err() {
                let _ = DestroyWindow(h);
            }
            let win = made?;
            win.theme(dark);
            let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 });
            // Now the frame of Windows goes away, see `WM_NCCALCSIZE`.
            SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER)?;
            Ok(win)
        }
    }
    fn fill(h: HWND) -> Result<Win> {
        unsafe {
            let gpu = Gpu::new()?;
            let gfx = Gfx::new(&gpu.dev)?;
            let dxgi: IDXGIDevice = gpu.dev.cast()?;
            let f: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let size = client(h);
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: size.0,
                Height: size.1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let chain = f.CreateSwapChainForComposition(&gpu.dev, &desc, None)?;
            let dev: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let target = dev.CreateTargetForHwnd(h, true)?;
            let v = dev.CreateVisual()?;
            v.SetContent(&chain)?;
            target.SetRoot(&v)?;
            dev.Commit()?;
            Ok(Win { h, gpu, gfx, pics: Pics::new(h.0 as isize), chain, _shown: (dev, target), size })
        }
    }
    pub fn theme(&self, dark: bool) {
        unsafe {
            let on = BOOL::from(dark);
            let _ = DwmSetWindowAttribute(self.h, DWMWA_USE_IMMERSIVE_DARK_MODE, &on as *const _ as _, 4);
            let glass = DWMSBT_TRANSIENTWINDOW;
            let _ = DwmSetWindowAttribute(self.h, DWMWA_SYSTEMBACKDROP_TYPE, &glass as *const _ as _, 4);
        }
    }
    pub fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.h, if IsIconic(self.h).as_bool() { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(self.h);
        }
    }
    pub fn scale(&self) -> f32 {
        unsafe { GetDpiForWindow(self.h) as f32 / 96.0 }
    }
    pub fn seen(&self) -> bool {
        unsafe { !IsIconic(self.h).as_bool() }
    }
    pub fn paint(&mut self, draw: impl FnOnce(&mut Painter, &Gpu, &mut Pics)) -> Result<()> {
        unsafe {
            let size = client(self.h);
            if size != self.size {
                self.gpu.ctx.ClearState();
                self.chain.ResizeBuffers(0, size.0, size.1, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
                self.size = size;
            }
            let k = self.scale();
            let back: ID3D11Texture2D = self.chain.GetBuffer(0)?;
            let (gpu, pics) = (&self.gpu, &mut self.pics);
            self.gfx.paint(&back.cast()?, k, (size.0 as f32 / k, size.1 as f32 / k), |p| draw(p, gpu, pics))?;
            self.chain.Present(1, DXGI_PRESENT(0)).ok()
        }
    }
}
impl Drop for Win {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.h);
        }
    }
}
fn client(h: HWND) -> (u32, u32) {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(h, &mut r);
    }
    (r.right.max(1) as u32, r.bottom.max(1) as u32)
}

unsafe extern "system" fn main_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let (x, y) = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
        let scale = |v: i32| v * GetDpiForWindow(h) as i32 / 96;
        match m {
            // All of the window is ours. A maximised one sticks out over the edges of the screen.
            WM_NCCALCSIZE if w.0 != 0 => {
                if IsZoomed(h).as_bool() {
                    let dpi = GetDpiForWindow(h);
                    let e = GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    let r = &mut (*(l.0 as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                    r.left += e;
                    r.top += e;
                    r.right -= e;
                    r.bottom -= e;
                }
                return LRESULT(0);
            }
            WM_NCHITTEST => {
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                let e = if IsZoomed(h).as_bool() { 0 } else { scale(6) };
                let (left, right, top, bottom) = (x < r.left + e, x >= r.right - e, y < r.top + e, y >= r.bottom - e);
                let mut p = POINT { x, y };
                let _ = ScreenToClient(h, &mut p);
                let hole = HOLES.with_borrow(|v| v.iter().any(|r| p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom));
                let hit = match (left, right, top, bottom) {
                    (true, _, true, _) => HTTOPLEFT,
                    (_, true, true, _) => HTTOPRIGHT,
                    (true, _, _, true) => HTBOTTOMLEFT,
                    (_, true, _, true) => HTBOTTOMRIGHT,
                    (true, ..) => HTLEFT,
                    (_, true, ..) => HTRIGHT,
                    (_, _, true, _) => HTTOP,
                    (_, _, _, true) => HTBOTTOM,
                    _ if p.y < scale(crate::views::CAPTION as i32 + 26) && !hole => HTCAPTION,
                    _ => HTCLIENT,
                };
                return LRESULT(hit as isize);
            }
            WM_GETMINMAXINFO => {
                let i = &mut *(l.0 as *mut MINMAXINFO);
                i.ptMinTrackSize = POINT { x: scale(980), y: scale(640) };
            }
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                push(Ev::Move(x, y));
            }
            WM_MOUSELEAVE => push(Ev::Leave),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetCapture(h);
                push(Ev::Press(x, y, m == WM_LBUTTONDBLCLK));
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                push(Ev::Release);
            }
            WM_CAPTURECHANGED => push(Ev::Release),
            WM_MOUSEWHEEL => push(Ev::Wheel((w.0 >> 16) as i16 as f32 / 120.0)),
            WM_SETCURSOR if (l.0 & 0xffff) as u32 == HTCLIENT => {
                if let Ok(c) = LoadCursorW(None, if HAND.get() { IDC_HAND } else { IDC_ARROW }) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_KEYDOWN => push(Ev::Key(w.0 as u16)),
            WM_CHAR => {
                let u = w.0 as u16;
                if (0xD800..0xDC00).contains(&u) {
                    HIGH.set(u);
                } else {
                    let pair = [HIGH.take(), u];
                    let s = if (0xDC00..0xE000).contains(&u) { &pair[..] } else { &pair[1..] };
                    if let Some(Ok(c)) = char::decode_utf16(s.iter().copied()).next() {
                        push(Ev::Char(c));
                    }
                }
            }
            WM_DROPFILES => {
                let d = HDROP(w.0 as _);
                let n = DragQueryFileW(d, u32::MAX, None);
                let all = (0..n)
                    .map(|i| {
                        let mut b = vec![0; DragQueryFileW(d, i, None) as usize + 1];
                        DragQueryFileW(d, i, Some(&mut b));
                        PathBuf::from(dithpaper_platform::util::text(&b))
                    })
                    .collect();
                DragFinish(d);
                push(Ev::Drop(all));
            }
            WM_DPICHANGED => {
                let r = &*(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                push(Ev::Size);
            }
            WM_SIZE => {
                push(Ev::Size);
                // While the edge is dragged, Windows has a loop of its own.
                crate::app::tick();
            }
            WM_CLOSE => push(Ev::Close),
            crate::pics::READ => push(Ev::Read),
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}
