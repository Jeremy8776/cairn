//! When the dial's clock has to be set.
//!
//! Setting it is slow enough on the keyboard that it may be saved to its flash memory, which wears. So
//! it is set as seldom as Base Camp does, and otherwise only when it would be wrong.

use crate::protocol::Time;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Time::SystemTimeToFileTime;

const EVERY: Duration = Duration::from_secs(30 * 60);
/// After the keyboard did not take the time.
const AGAIN: Duration = Duration::from_secs(60);
/// How far the PC's time may move by itself before it counts as changed, in seconds.
const JUMP: u64 = 5;
/// Cairn looks every second. After a silence this long the PC was probably asleep, and the keyboard's
/// clock may have stopped with it.
const ASLEEP: u64 = 60;

/// One moment on two clocks: the PC's local time in seconds, which can be changed, and one that only
/// runs forward.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    local: u64,
    steady: Instant,
}

/// The last time that the clock was sent, and whether the keyboard took it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sent {
    pub at: Moment,
    pub taken: bool,
}

/// Whether to set the clock now. `sent` is `None` after connecting and after a change of the settings,
/// `seen` is when this was last asked.
pub fn due(sent: Option<Sent>, seen: Option<Moment>, now: Moment) -> bool {
    let Some(sent) = sent else { return true };
    let steady = now.steady.duration_since(sent.at.steady);
    if steady >= if sent.taken { EVERY } else { AGAIN } {
        return true;
    }
    if !sent.taken {
        return false;
    }
    let jumped = now.local.abs_diff(sent.at.local + steady.as_secs()) > JUMP;
    // Either clock may count the time asleep. A change of the time itself is a jump anyway.
    let slept = seen.is_some_and(|s| now.local.saturating_sub(s.local) >= ASLEEP);
    jumped || slept
}

/// The time now, for [`due`] and for the keyboard.
pub fn now() -> (Moment, Time) {
    let t = unsafe { GetLocalTime() };
    let mut file = FILETIME::default();
    // It only fails for dates that do not exist, and Windows has just given this one.
    let _ = unsafe { SystemTimeToFileTime(&t, &mut file) };
    let ticks = u64::from(file.dwHighDateTime) << 32 | u64::from(file.dwLowDateTime);
    let time = Time {
        month: t.wMonth as u8,
        day: t.wDay as u8,
        hour: t.wHour as u8,
        minute: t.wMinute as u8,
        second: t.wSecond as u8,
    };
    (Moment { local: ticks / 10_000_000, steady: Instant::now() }, time)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: u64 = 13_000_000_000;

    /// `local` and `steady` are seconds after the clock was set.
    fn after(start: Instant, local: i64, steady: u64) -> Moment {
        Moment { local: NOON.saturating_add_signed(local), steady: start + Duration::from_secs(steady) }
    }

    /// Asks once a second for `seconds`, and sets the clock whenever it is due.
    fn times_set(seconds: u64, taken: bool) -> usize {
        let start = Instant::now();
        let (mut sent, mut seen, mut count) = (None, None, 0);
        for s in 0..seconds {
            let now = after(start, s as i64, s);
            if due(sent, seen, now) {
                sent = Some(Sent { at: now, taken });
                count += 1;
            }
            seen = Some(now);
        }
        count
    }

    #[test]
    fn it_is_set_at_once_and_then_every_half_hour() {
        assert_eq!(times_set(1, true), 1);
        assert_eq!(times_set(30 * 60, true), 1);
        assert_eq!(times_set(8 * 3600, true), 16);
    }

    #[test]
    fn a_keyboard_that_does_not_take_it_is_asked_once_a_minute() {
        assert_eq!(times_set(10 * 60, false), 10);
    }

    #[test]
    fn a_changed_time_is_sent_at_once_in_both_directions() {
        let start = Instant::now();
        let at = after(start, 0, 0);
        let due_at =
            |local| due(Some(Sent { at, taken: true }), Some(after(start, 9, 9)), after(start, local, 10));
        assert!(!due_at(10) && !due_at(13) && !due_at(7), "small corrections can wait");
        assert!(due_at(10 + 3600) && due_at(10 - 3600), "summer time");
    }

    #[test]
    fn waking_up_sends_it_whichever_clock_counted_the_sleep() {
        let start = Instant::now();
        let sent = Some(Sent { at: after(start, 0, 0), taken: true });
        let seen = Some(after(start, 10, 10));
        assert!(due(sent, seen, after(start, 310, 310)));
        assert!(due(sent, seen, after(start, 310, 11)));
        assert!(!due(sent, seen, after(start, 15, 15)), "a slow second is not sleep");
    }

    #[test]
    fn the_local_time_runs_in_seconds() {
        let ((a, t), (b, _)) = (now(), now());
        assert!(b.local - a.local <= 1);
        assert_eq!(a.local % 60, u64::from(t.second));
    }
}
