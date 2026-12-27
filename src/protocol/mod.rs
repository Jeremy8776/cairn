//! Packets for the Mountain Everest Max (USB 3282:0001), as pure functions.
//!
//! Every packet is 64 bytes and unlisted bytes are zero. Nothing here talks to the keyboard.
//! The commands come from the protocol notes and code of `everest-max-linux` and `everest-mac`
//! (both MIT, see THIRD-PARTY.md), checked against what Base Camp sends. There is deliberately no
//! firmware, sector-erase or bulk-reset command here: those are the only ones that can leave the
//! keyboard unusable or wipe it.
//!
//! This file has the general commands and the dial's figures. The rest is split by subject.

mod dock;
mod keys;
mod lighting;
mod pictures;

pub use dock::*;
pub use keys::*;
pub use lighting::*;
pub use pictures::*;

pub type Report = [u8; 64];

/// The only firmware these commands have been tested on. The keyboard reports it as BCD.
pub const FIRMWARE: u8 = 0x57;

fn packet(head: &[u8], data: &[u8]) -> Report {
    let mut r = [0u8; 64];
    r[..head.len()].copy_from_slice(head);
    r[head.len()..head.len() + data.len()].copy_from_slice(data);
    r
}

/// Asks for the firmware version (byte 4 of the reply, BCD) and the profile in use (byte 10).
pub fn get_device_info() -> Report {
    packet(&[0x11, 0x00], &[])
}

/// The profile in use, from the reply to [`get_device_info`].
pub fn profile_in(reply: &Report) -> Option<u8> {
    (1..=5).contains(&reply[10]).then_some(reply[10])
}

// ---- Clock, volume and figures ---------------------------------------------------------------

/// How the dial shows the time, in the two bytes the keyboard uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClockFace {
    pub digital: bool,
    pub twelve_hour: bool,
}

/// Asks for the clock. Read the face from the reply with [`face_in`].
pub fn get_clock() -> Report {
    packet(&[0x11, 0x84], &[])
}

pub fn face_in(reply: &Report) -> ClockFace {
    ClockFace { digital: reply[11] != 0, twelve_hour: reply[12] != 0 }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Time {
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

pub fn set_clock(t: Time, face: ClockFace) -> Report {
    let time = [t.month, t.day, t.hour, t.minute, t.second, face.digital.into(), face.twelve_hour.into()];
    packet(&[0x11, 0x84, 0, 1, 0, 0], &time)
}

pub fn set_volume(percent: u8) -> Report {
    packet(&[0x11, 0x83, 0, 0, percent.min(100)], &[])
}

/// The figures the dial can show. The number is the command's own index.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gauge {
    Cpu = 0,
    Gpu = 1,
    Disk = 2,
    /// Megabytes per second. Every other gauge is a percentage, except actions per minute.
    Network = 3,
    Ram = 4,
    Actions = 5,
}

pub fn set_gauge(gauge: Gauge, value: u16) -> Report {
    let [lo, hi] = value.min(999).to_le_bytes();
    packet(&[0x11, 0x81, gauge as u8, 0, lo, hi], &[])
}

// ---- Switches --------------------------------------------------------------------------------

/// Lights on or off without touching the chosen effect.
pub fn set_lights(on: bool) -> Report {
    packet(&[0x12, if on { 0x03 } else { 0x02 }], &[])
}

/// Key combinations that game mode ignores.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GameMode {
    pub on: bool,
    pub alt_tab: bool,
    pub windows: bool,
    pub alt_f4: bool,
    pub shift_tab: bool,
}

pub fn set_game_mode(g: GameMode) -> [Report; 2] {
    let flags =
        u8::from(g.alt_tab) << 3 | u8::from(g.windows) << 2 | u8::from(g.alt_f4) << 1 | u8::from(g.shift_tab);
    [packet(&[0x12, 0x06, 0, 1, flags], &[]), packet(&[0x12, 0x09, 0, 1, g.on.into()], &[])]
}

/// The small Caps Lock, Num Lock and Scroll Lock lights.
pub fn set_indicators(on: bool) -> Report {
    packet(&[0x12, 0x07, 0, 1, on.into()], &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_of_range_values_are_clamped() {
        assert_eq!(set_volume(150)[4], 100);
        assert_eq!(&set_gauge(Gauge::Actions, 5000)[2..6], &[5, 0, 0xE7, 0x03]);
    }

    #[test]
    fn the_clock_carries_its_face_both_ways() {
        let t = Time { month: 12, day: 26, hour: 17, minute: 5, second: 9 };
        let face = ClockFace { digital: false, twelve_hour: true };
        let r = set_clock(t, face);
        assert_eq!(&r[..13], &[0x11, 0x84, 0, 1, 0, 0, 12, 26, 17, 5, 9, 0, 1]);
        assert_eq!(face_in(&r), face);
    }

    #[test]
    fn only_real_profiles_are_read() {
        let mut r = [0u8; 64];
        for (byte, profile) in [(0, None), (1, Some(1)), (5, Some(5)), (6, None)] {
            r[10] = byte;
            assert_eq!(profile_in(&r), profile);
        }
    }

    #[test]
    fn switches_match_the_vendor_layout() {
        let g = GameMode { on: true, alt_tab: true, alt_f4: true, ..GameMode::default() };
        let [keys, status] = set_game_mode(g);
        assert_eq!(&keys[..5], &[0x12, 0x06, 0, 1, 0b1010]);
        assert_eq!(&status[..5], &[0x12, 0x09, 0, 1, 1]);
        assert_eq!((set_lights(false)[1], set_lights(true)[1]), (2, 3));
    }
}
