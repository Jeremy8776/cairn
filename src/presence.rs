//! Whether anyone is at the PC, and which program is in front.

use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::PWSTR;

/// Minutes since the last key press or mouse movement.
pub fn idle_minutes() -> u32 {
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut i) }.as_bool() {
        return 0;
    }
    // Both count milliseconds since start-up and wrap after 49 days, together.
    unsafe { GetTickCount() }.wrapping_sub(i.dwTime) / 60_000
}

pub fn locked() -> bool {
    let mut raw = PWSTR::null();
    let mut bytes = 0u32;
    unsafe {
        let asked =
            WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut raw, &mut bytes);
        if asked.is_err() || raw.is_null() {
            return false;
        }
        let whole = bytes as usize >= size_of::<WTSINFOEXW>();
        // SAFETY: Windows filled in one WTSINFOEXW, and its size was checked.
        let locked = whole && {
            let info = &*raw.0.cast::<WTSINFOEXW>();
            info.Level == 1 && info.Data.WTSInfoExLevel1.SessionFlags as u32 == WTS_SESSIONSTATE_LOCK
        };
        WTSFreeMemory(raw.0.cast());
        locked
    }
}

/// The program that owns the window in front, as a full path. `None` for Cairn itself, so that its
/// own window never counts as leaving a program.
pub fn program_in_front() -> Option<String> {
    unsafe {
        let hwnd: HWND = GetForegroundWindow();
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut name = [0u16; 1024];
        let mut len = name.len() as u32;
        let found =
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut len);
        let _ = CloseHandle(process);
        found.ok().map(|()| String::from_utf16_lossy(&name[..len as usize]))
    }
}

/// Decides when to change profile because of the program in front.
///
/// It acts only when another program comes to the front, so a profile picked by hand stays. It
/// remembers the profile it left and goes back to it when the program is no longer in front.
#[derive(Debug, Default)]
pub struct Switcher {
    front: String,
    /// The profile to go back to, and the one that was switched to.
    away: Option<(u8, u8)>,
}

impl Switcher {
    /// `programs` holds the program linked to each profile. Returns the profile to switch to.
    pub fn next(&mut self, current: u8, front: Option<&str>, programs: &[Option<String>; 5]) -> Option<u8> {
        let front = front.filter(|f| *f != self.front)?;
        self.front = front.into();
        if self.away.is_some_and(|(_, to)| to != current) {
            self.away = None;
        }
        let linked = programs
            .iter()
            .position(|p| p.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(front)))
            .map(|n| n as u8 + 1);
        match (linked, self.away) {
            (Some(to), _) if to == current => None,
            (Some(to), away) => {
                self.away = Some((away.map_or(current, |a| a.0), to));
                Some(to)
            }
            (None, Some((home, _))) => {
                self.away = None;
                Some(home)
            }
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn programs() -> [Option<String>; 5] {
        [None, Some(r"C:\Games\play.exe".into()), Some(r"C:\Paint\paint.exe".into()), None, None]
    }

    #[test]
    fn it_follows_programs_and_goes_home() {
        let mut s = Switcher::default();
        let p = programs();
        assert_eq!(s.next(1, Some(r"C:\other.exe"), &p), None);
        assert_eq!(s.next(1, Some(r"c:\games\PLAY.exe"), &p), Some(2));
        assert_eq!(s.next(2, Some(r"C:\Games\play.exe"), &p), None);
        assert_eq!(s.next(2, Some(r"C:\Paint\paint.exe"), &p), Some(3));
        assert_eq!(s.next(3, None, &p), None, "Cairn's own window changes nothing");
        assert_eq!(s.next(3, Some(r"C:\other.exe"), &p), Some(1));
        assert_eq!(s.next(1, Some(r"C:\other.exe"), &p), None);
    }

    #[test]
    fn a_profile_picked_by_hand_is_left_alone() {
        let mut s = Switcher::default();
        let p = programs();
        assert_eq!(s.next(1, Some(r"C:\Games\play.exe"), &p), Some(2));
        // The user turns the dial to profile 4, plays on, and then leaves the program.
        assert_eq!(s.next(4, Some(r"C:\Games\play.exe"), &p), None);
        assert_eq!(s.next(4, Some(r"C:\other.exe"), &p), None);
    }

    #[test]
    fn someone_is_here_while_tests_run() {
        // Only checks that Windows answers. Nobody may have touched the PC for a while.
        let _ = (idle_minutes(), locked(), program_in_front());
    }
}
