//! Which programs play something, and what Windows knows about them.
use crate::util::{take, text};
use dithpaper_core::hear::{nameless, same, Program};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Media::Control::*;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows_future::AsyncStatus;

type Manager = GlobalSystemMediaTransportControlsSessionManager;

/// A program and its processes with sound.
#[derive(Clone, Debug)]
pub struct Source {
    pub program: Program,
    pub pids: Vec<u32>,
}

#[derive(Default)]
pub struct Look {
    media: Option<Manager>,
    asked: Option<Instant>,
    /// The file and the name of each process, as neither changes.
    known: HashMap<u32, (String, String)>,
}

impl Look {
    pub fn sources(&mut self) -> Vec<Source> {
        let mut out: Vec<Source> = vec![];
        let sessions = sessions().unwrap_or_default();
        self.known.retain(|pid, _| sessions.iter().any(|s| s.0 == *pid));
        for (pid, playing) in sessions {
            let Some((exe, name)) = self.known.get(&pid).cloned().or_else(|| describe(pid)) else { continue };
            self.known.entry(pid).or_insert_with(|| (exe.clone(), name.clone()));
            match out.iter_mut().find(|s| s.program.exe == exe) {
                Some(s) => {
                    s.program.playing |= playing;
                    s.pids.push(pid);
                }
                None => out.push(Source { program: Program { exe, name, player: false, playing }, pids: vec![pid] }),
            }
        }
        let players = self.players();
        for app in &players {
            let mut any = false;
            for s in out.iter_mut().filter(|s| same(app, &s.program.exe)) {
                (s.program.player, any) = (true, true);
            }
            // Then it is whoever plays and is not known otherwise.
            if !any && nameless(app) {
                let others: Vec<usize> = (0..out.len()).filter(|i| out[*i].program.playing && !players.iter().any(|a| same(a, &out[*i].program.exe))).collect();
                if let [one] = others[..] {
                    out[one].program.player = true;
                }
            }
        }
        out.sort_by_key(|s| (!s.program.player, s.program.name.to_lowercase()));
        out
    }
    /// What offers buttons to play and pause at the moment, by the names they gave.
    fn players(&mut self) -> Vec<String> {
        if self.media.is_none() && self.asked.is_none_or(|a| a.elapsed() > Duration::from_secs(20)) {
            self.asked = Some(Instant::now());
            self.media = manager().ok();
        }
        let read = |m: &Manager| -> Result<Vec<String>> { m.GetSessions()?.into_iter().map(|s| Ok(s.SourceAppUserModelId()?.to_string())).collect() };
        match self.media.as_ref().map(read) {
            Some(Ok(v)) => v,
            Some(Err(_)) => {
                self.media = None;
                vec![]
            }
            None => vec![],
        }
    }
}

/// Windows sometimes takes its time, and this thread has other things to do.
fn manager() -> Result<Manager> {
    let (a, until) = (Manager::RequestAsync()?, Instant::now() + Duration::from_secs(2));
    while a.Status()? == AsyncStatus::Started {
        if Instant::now() > until {
            return Err(E_ABORT.into());
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    a.GetResults()
}

/// Every process that has opened something towards any of the outputs, and whether it plays now.
fn sessions() -> Result<Vec<(u32, bool)>> {
    unsafe {
        let mut out: Vec<(u32, bool)> = vec![];
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for d in (0..all.GetCount()?).filter_map(|i| all.Item(i).ok()) {
            let Ok(list) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) else { continue };
            for i in 0..list.GetCount().unwrap_or(0) {
                let Ok(s) = list.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
                // The sounds of Windows itself are nobody's music.
                let (pid, system) = (s.GetProcessId().unwrap_or(0), s.IsSystemSoundsSession() == S_OK);
                let state = s.GetState().unwrap_or(AudioSessionStateExpired);
                if pid == 0 || system || pid == std::process::id() || state == AudioSessionStateExpired {
                    continue;
                }
                let playing = state == AudioSessionStateActive;
                match out.iter_mut().find(|o| o.0 == pid) {
                    Some(o) => o.1 |= playing,
                    None => out.push((pid, playing)),
                }
            }
        }
        Ok(out)
    }
}

/// The file of a process in small letters, and what the program calls itself.
fn describe(pid: u32) -> Option<(String, String)> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        let path = text(&b);
        let file = path.rsplit('\\').next()?.to_string();
        let name = product(&path).unwrap_or_else(|| file.trim_end_matches(".exe").to_string());
        Some((file.to_lowercase(), name))
    }
}
fn product(path: &str) -> Option<String> {
    unsafe {
        let p = HSTRING::from(path);
        let n = GetFileVersionInfoSizeW(&p, None);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).ok()?;
        let read = |q: &str| {
            let (mut at, mut n) = (std::ptr::null_mut(), 0);
            let ok = VerQueryValueW(b.as_ptr() as _, &HSTRING::from(q), &mut at, &mut n).as_bool();
            (ok && n > 0 && !at.is_null()).then_some((at, n))
        };
        let (at, _) = read(r"\VarFileInfo\Translation")?;
        let (lang, page) = (*(at as *const u16), *(at as *const u16).add(1));
        let (at, n) = read(&format!(r"\StringFileInfo\{lang:04x}{page:04x}\FileDescription"))?;
        let t = text(std::slice::from_raw_parts(at as *const u16, n as usize)).trim().to_string();
        (!t.is_empty()).then_some(t)
    }
}
/// The output that is used for everything that has not chosen another.
pub fn usual_output() -> Result<(IMMDevice, String)> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let d = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let id = take(d.GetId()?);
        Ok((d, id))
    }
}
