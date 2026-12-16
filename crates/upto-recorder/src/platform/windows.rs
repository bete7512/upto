use anyhow::Result;
use upto_core::filter::{self, Playing, Privacy, Window};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Sessions,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SESSION, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSSessionInfoEx,
};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId};
use windows::core::PWSTR;

use super::Snapshot;

/// `SessionFlags` while the screen is locked. Not named in the crate.
const SESSION_LOCKED: i32 = 0;

pub struct Platform {
    sessions: Option<Sessions>,
}

impl Platform {
    pub fn new() -> Result<Self> {
        Ok(Self { sessions: Sessions::RequestAsync().and_then(|r| r.join()).ok() })
    }

    pub fn poll(&mut self) -> Result<Snapshot> {
        Ok(Snapshot {
            window: window(),
            idle_ms: idle_ms(),
            playing: self.playing(),
            locked: locked(),
            ..Snapshot::default()
        })
    }

    fn playing(&self) -> Vec<Playing> {
        let Some(sessions) = self.sessions.as_ref().and_then(|s| s.GetSessions().ok()) else { return Vec::new() };
        sessions.into_iter().filter_map(|s| read_session(&s).ok().flatten()).collect()
    }
}

fn read_session(s: &Session) -> windows::core::Result<Option<Playing>> {
    if s.GetPlaybackInfo()?.PlaybackStatus()? != PlaybackStatus::Playing {
        return Ok(None);
    }
    let media = s.TryGetMediaPropertiesAsync()?.join()?;
    Ok(Some(Playing {
        app: filter::app_name(&s.SourceAppUserModelId()?.to_string_lossy()),
        title: media.Title()?.to_string_lossy(),
        artist: media.Artist()?.to_string_lossy(),
    }))
}

fn window() -> Option<Window> {
    // SAFETY: the handle comes from the system, and a stale one only makes the
    // calls below fail. The buffer outlives the call that fills it.
    let (hwnd, title) = unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        let mut buffer = [0u16; 1024];
        let length = GetWindowTextW(hwnd, &mut buffer);
        (hwnd, String::from_utf16_lossy(&buffer[..length.max(0) as usize]))
    };
    let program = program(hwnd)?;
    // The desktop and the taskbar belong to Explorer too.
    if program.eq_ignore_ascii_case("explorer") && (title.is_empty() || title == "Program Manager") {
        return None;
    }
    // Store apps all run inside this one, with their name as the title.
    let app = if program.eq_ignore_ascii_case("ApplicationFrameHost") && !title.is_empty() {
        title.clone()
    } else {
        filter::app_name(&program)
    };
    // Chrome doesn't show here whether a window is incognito, and that isn't
    // checked another way yet. So its page titles aren't saved.
    let privacy = if app == "Firefox" { filter::firefox_privacy(&title) } else { Privacy::Unknown };
    Some(Window { app, title, privacy })
}

/// The program's file name, without ".exe".
fn program(hwnd: HWND) -> Option<String> {
    // SAFETY: the buffer and its length match, and the handle is closed once.
    let path = unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length);
        let _ = CloseHandle(process);
        result.ok()?;
        String::from_utf16_lossy(&buffer[..length as usize])
    };
    std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned())
}

fn idle_ms() -> i64 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `cbSize` is set as the call requires.
    unsafe {
        if !GetLastInputInfo(&mut info).as_bool() {
            return 0;
        }
        // Both count from the computer's start and wrap after 49 days.
        i64::from(GetTickCount().wrapping_sub(info.dwTime))
    }
}

fn locked() -> bool {
    let mut data = PWSTR::null();
    let mut length = 0;
    // SAFETY: on success the system returns a WTSINFOEXW that we must free. Its
    // level says which member of the union is set.
    unsafe {
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut data, &mut length).is_err() {
            return false;
        }
        let info = data.0.cast::<WTSINFOEXW>();
        let locked = length as usize >= size_of::<WTSINFOEXW>()
            && (*info).Level == 1
            && (*info).Data.WTSInfoExLevel1.SessionFlags == SESSION_LOCKED;
        WTSFreeMemory(data.0.cast());
        locked
    }
}
