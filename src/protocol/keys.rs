//! What a key does, as far as the keyboard can do it alone: functions, shortcuts and macros.
//! All of these change the profile in use.

use super::{Report, packet};
use serde::{Deserialize, Serialize};

/// The function number that puts a key back to normal.
pub const NORMAL: u16 = 255;
/// The function number that makes a key do nothing. The keyboard still reports the press.
pub const NOTHING: u16 = 0;

/// Gives a key one of the keyboard's built-in functions, or the job of another key.
pub fn set_key_function(key: u8, function: u16) -> Report {
    let [lo, hi] = function.to_le_bytes();
    packet(&[0x14, 0x20, key, 0, lo, hi], &[])
}

/// Modifier keys held during a shortcut, as the keyboard numbers them.
pub const CTRL: u8 = 1;
pub const SHIFT: u8 = 2;
pub const ALT: u8 = 4;
pub const WIN: u8 = 8;

pub fn set_key_shortcut(key: u8, press: u8, modifiers: u8) -> Report {
    packet(&[0x14, 0x21, key, 0, press, modifiers & 15], &[])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Playback {
    Once,
    WhileHeld,
    Loop,
}

/// One step of a macro: a key or mouse button going down or up, or a wheel notch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub key: u8,
    /// 0 for the keyboard, 1 for the mouse.
    pub page: u8,
    /// 1 release, 2 press, 3 wheel.
    pub action: u8,
    pub delay_ms: u16,
}

/// The most steps one macro can have.
pub const LONGEST_MACRO: usize = 999;

/// Stores a macro on a key.
pub fn set_macro(key: u8, playback: Playback, steps: &[Step]) -> Vec<Report> {
    let mode = match playback {
        Playback::Once => 1,
        Playback::Loop => 3,
        Playback::WhileHeld => 4,
    };
    let mut data: Vec<u8> = steps
        .iter()
        .take(LONGEST_MACRO)
        .flat_map(|s| {
            let [lo, hi] = s.delay_ms.to_le_bytes();
            [s.key, s.page << 4 | (s.action & 15), lo, hi]
        })
        .collect();
    data.extend([0xFF, 0xFF, 0, 0]);
    let mut out = vec![packet(&[0x14, 0x18, mode, 0, 1], &[])];
    out.extend(
        data.chunks(60)
            .enumerate()
            .map(|(i, c)| packet(&[0x15, key, (c.len() / 4) as u8, u8::from(i > 0)], c)),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_macros_split_after_fifteen_steps_and_end_with_a_marker() {
        let steps: Vec<Step> = (0..16).map(|key| Step { key, page: 1, action: 2, delay_ms: 300 }).collect();
        let r = set_macro(170, Playback::Loop, &steps);
        assert_eq!(r.len(), 3);
        assert_eq!(&r[0][..5], &[0x14, 0x18, 3, 0, 1]);
        assert_eq!(&r[1][..8], &[0x15, 170, 15, 0, 0, 0x12, 0x2C, 0x01]);
        assert_eq!(&r[2][..12], &[0x15, 170, 2, 1, 15, 0x12, 0x2C, 0x01, 0xFF, 0xFF, 0, 0]);
    }

    #[test]
    fn functions_and_shortcuts() {
        assert_eq!(&set_key_function(31, 305)[..6], &[0x14, 0x20, 31, 0, 0x31, 0x01]);
        assert_eq!(&set_key_shortcut(170, 48, CTRL | SHIFT)[..6], &[0x14, 0x21, 170, 0, 48, 3]);
    }
}
