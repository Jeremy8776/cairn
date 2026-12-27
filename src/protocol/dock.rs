//! The media dock's own settings: 29 bytes that are read, changed in place and written back, so
//! that anything not understood here stays as it was.

use super::{Report, packet};
use serde::{Deserialize, Serialize};

pub type DockBytes = [u8; 29];

const MENUS: usize = 1;
const COLOR: usize = 3;
const SAVER: usize = 6;
const SAVER_SECONDS: usize = 7;
const OFF_SECONDS: usize = 9;
const PROFILES: usize = 11;
/// The longest wait the keyboard takes, and the shortest that leaves the dial usable.
const SECONDS: std::ops::RangeInclusive<u16> = 5..=1800;

/// Which menus the dial offers when it is turned. In the keyboard's bit order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Menus {
    pub clock: bool,
    pub profile: bool,
    pub lighting: bool,
    pub volume: bool,
    pub brightness: bool,
    pub figures: bool,
    pub actions: bool,
    pub custom: bool,
}

impl Menus {
    fn from_bits(b: u8) -> Menus {
        let on = |n: u8| b >> n & 1 == 1;
        Menus {
            clock: on(0),
            profile: on(1),
            lighting: on(2),
            volume: on(3),
            brightness: on(4),
            figures: on(5),
            actions: on(6),
            custom: on(7),
        }
    }

    fn bits(self) -> u8 {
        [
            self.clock,
            self.profile,
            self.lighting,
            self.volume,
            self.brightness,
            self.figures,
            self.actions,
            self.custom,
        ]
        .iter()
        .enumerate()
        .map(|(n, on)| u8::from(*on) << n)
        .sum()
    }
}

/// The part of the dock's settings that Cairn shows and changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dock {
    pub menus: Menus,
    pub color: [u8; 3],
    pub saver_on: bool,
    /// The keyboard's number for what the screensaver shows, see `SAVERS` in `ui`.
    pub saver: u8,
    pub saver_seconds: u16,
    pub off_on: bool,
    pub off_seconds: u16,
    /// Which profiles the dial and the profile keys go through.
    pub profiles: [bool; 5],
}

impl Dock {
    pub fn read(b: &DockBytes) -> Dock {
        let seconds = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let mut profiles = [false; 5];
        for &p in b[PROFILES..PROFILES + 5].iter().filter(|p| (1..=5).contains(*p)) {
            profiles[p as usize - 1] = true;
        }
        Dock {
            menus: Menus::from_bits(b[MENUS]),
            color: [b[COLOR], b[COLOR + 1], b[COLOR + 2]],
            saver_on: b[SAVER] & 1 != 0,
            saver: b[SAVER] >> 4,
            saver_seconds: seconds(SAVER_SECONDS),
            off_on: b[SAVER] & 2 != 0,
            off_seconds: seconds(OFF_SECONDS),
            profiles,
        }
    }

    /// Puts these settings into bytes that were just read from the keyboard.
    pub fn write_into(&self, b: &mut DockBytes) {
        // With no menu at all the dial would show nothing and could not be turned to anything.
        b[MENUS] = self.menus.bits().max(1);
        b[COLOR..COLOR + 3].copy_from_slice(&self.color);
        b[SAVER] = self.saver << 4 | b[SAVER] & 0b1100 | u8::from(self.off_on) << 1 | u8::from(self.saver_on);
        for (at, seconds) in [(SAVER_SECONDS, self.saver_seconds), (OFF_SECONDS, self.off_seconds)] {
            let s = seconds.clamp(*SECONDS.start(), *SECONDS.end());
            b[at..at + 2].copy_from_slice(&s.to_le_bytes());
        }
        // Profiles in use first, then the rest marked with 0x10. At least one has to be in use.
        let used = |p: &u8| self.profiles[*p as usize - 1] || (*p == 1 && self.profiles == [false; 5]);
        let table = (1..=5).filter(used).chain((1..=5).filter(|p| !used(p)).map(|p| 0x10 | p));
        for (at, p) in table.enumerate() {
            b[PROFILES + at] = p;
        }
    }
}

/// Asks for the dock's settings. Take them from the reply with [`dock_in`].
pub fn get_dock() -> Report {
    packet(&[0x11, 0x14], &[])
}

pub fn dock_in(reply: &Report) -> DockBytes {
    reply[4..33].try_into().expect("29 bytes")
}

/// Which of the five screens that our dashes are drawn on is up, from 0 on. The same reply says so. With our
/// program, and all of the board there, it is always one of these.
pub fn dash_up(reply: &Report) -> Option<u8> {
    reply[6].checked_sub(0x61).filter(|page| *page < 5)
}

pub fn set_dock(b: &DockBytes) -> Report {
    packet(&[0x11, 0x14, 0, 1], b)
}

/// Bytes that the keyboard passes on to the dial from its unused equaliser command.
pub const DIAL_PARCEL: usize = 20;

/// A parcel for our own dashes on the dial, see [`crate::dash`]. Mountain's dial program ignores it.
pub fn dial_parcel(parcel: &[u8; DIAL_PARCEL]) -> Report {
    packet(&[0x11, 0x82, 0, 0], parcel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reply_says_which_dash_can_be_up() {
        let mut reply = get_dock();
        for (screen, page) in
            [(0, None), (0x41, None), (0x60, None), (0x61, Some(0)), (0x65, Some(4)), (0x66, None)]
        {
            reply[6] = screen;
            assert_eq!(dash_up(&reply), page, "{screen:#x}");
        }
    }

    #[test]
    fn settings_survive_and_unknown_bytes_stay() {
        let mut b: DockBytes = std::array::from_fn(|i| 200 + i as u8);
        let dock = Dock {
            menus: Menus { clock: true, custom: true, ..Menus::default() },
            color: [1, 2, 3],
            saver_on: true,
            saver: 14,
            saver_seconds: 600,
            off_on: false,
            off_seconds: 1800,
            profiles: [true, false, true, false, false],
        };
        let before = b;
        dock.write_into(&mut b);
        assert_eq!(Dock::read(&b), dock);
        assert_eq!(b[MENUS], 0b1000_0001);
        assert_eq!(b[PROFILES..PROFILES + 5], [1, 3, 0x12, 0x14, 0x15]);
        for at in [0, 2, 16, 17, 18, 28] {
            assert_eq!(b[at], before[at], "byte {at}");
        }
        assert_eq!(&set_dock(&b)[4..33], &b);
    }

    #[test]
    fn the_dial_always_keeps_a_menu_a_profile_and_a_sensible_wait() {
        let mut b = [0u8; 29];
        let mut dock = Dock::read(&b);
        dock.off_seconds = 60_000;
        dock.write_into(&mut b);
        assert_eq!(b[MENUS], 1);
        assert_eq!(Dock::read(&b).profiles, [true, false, false, false, false]);
        assert_eq!((Dock::read(&b).saver_seconds, Dock::read(&b).off_seconds), (5, 1800));
    }
}
