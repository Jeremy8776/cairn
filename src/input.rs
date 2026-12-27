//! Pressing keys on the PC's behalf.

use crate::layout;
use crate::protocol::{ALT, CTRL, SHIFT, WIN};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub const PLAY_PAUSE: VIRTUAL_KEY = VK_MEDIA_PLAY_PAUSE;
pub const NEXT_TRACK: VIRTUAL_KEY = VK_MEDIA_NEXT_TRACK;
pub const PREVIOUS_TRACK: VIRTUAL_KEY = VK_MEDIA_PREV_TRACK;
pub const MUTE: VIRTUAL_KEY = VK_VOLUME_MUTE;
pub const VOLUME_UP: VIRTUAL_KEY = VK_VOLUME_UP;
pub const VOLUME_DOWN: VIRTUAL_KEY = VK_VOLUME_DOWN;

fn event(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    let ki = KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, ..Default::default() };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
}

fn key(vk: VIRTUAL_KEY, down: bool) -> INPUT {
    let scan = unsafe { MapVirtualKeyW(vk.0.into(), MAPVK_VK_TO_VSC) } as u16;
    let up = if down { KEYBD_EVENT_FLAGS(0) } else { KEYEVENTF_KEYUP };
    event(vk, scan, if extended(vk) { up | KEYEVENTF_EXTENDEDKEY } else { up })
}

/// Keys that Windows tells apart from the numpad by an extra flag.
fn extended(vk: VIRTUAL_KEY) -> bool {
    matches!(vk.0, 0x21..=0x28 | 0x2C..=0x2E | 0x5B..=0x5D | 0x6F | 0xA3 | 0xA5 | 0xAD..=0xB3)
}

fn send(events: &[INPUT]) -> Result<(), String> {
    let sent = unsafe { SendInput(events, size_of::<INPUT>() as i32) };
    if sent as usize == events.len() {
        Ok(())
    } else {
        Err("Windows did not let Cairn press that key. The program in front may be running as administrator."
            .into())
    }
}

pub fn tap(vk: VIRTUAL_KEY) -> Result<(), String> {
    send(&[key(vk, true), key(vk, false)])
}

/// The modifiers that are down right now, on either side.
pub fn held() -> u8 {
    [(CTRL, VK_CONTROL), (SHIFT, VK_SHIFT), (ALT, VK_MENU)]
        .into_iter()
        .filter(|m| unsafe { GetAsyncKeyState(m.1.0.into()) } < 0)
        .fold(0, |all, m| all | m.0)
}

/// Presses a key by name while holding the modifiers.
pub fn press(code: &str, modifiers: u8) -> Result<(), String> {
    let k = layout::find(code).filter(|k| k.vk != 0).ok_or("That key cannot be pressed by Windows.")?;
    let held: Vec<VIRTUAL_KEY> = [(CTRL, VK_LCONTROL), (SHIFT, VK_LSHIFT), (ALT, VK_LMENU), (WIN, VK_LWIN)]
        .into_iter()
        .filter(|m| modifiers & m.0 != 0)
        .map(|m| m.1)
        .collect();
    let mut events: Vec<INPUT> = held.iter().map(|m| key(*m, true)).collect();
    events.extend([key(VIRTUAL_KEY(k.vk), true), key(VIRTUAL_KEY(k.vk), false)]);
    events.extend(held.iter().rev().map(|m| key(*m, false)));
    send(&events)
}

/// Types text as characters, so it does not depend on the keyboard layout. A new line is Enter.
pub fn type_text(text: &str) -> Result<(), String> {
    let mut events = Vec::new();
    for c in text.replace("\r\n", "\n").encode_utf16() {
        if c == u16::from(b'\n') {
            events.extend([key(VK_RETURN, true), key(VK_RETURN, false)]);
        } else {
            let none = VIRTUAL_KEY(0);
            events.push(event(none, c, KEYEVENTF_UNICODE));
            events.push(event(none, c, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
    }
    // Some programs lose characters when a long text arrives at once.
    for part in events.chunks(40) {
        send(part)?;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_are_extended_and_letters_are_not() {
        assert!(extended(VK_LEFT) && extended(VK_DELETE) && extended(VK_LWIN) && extended(VOLUME_UP));
        assert!(!extended(VK_A) && !extended(VK_NUMPAD4) && !extended(VK_LSHIFT));
    }

    #[test]
    fn keys_that_windows_does_not_know_are_refused() {
        assert!(press("Fn", 0).is_err());
        assert!(press("Nonsense", 0).is_err());
    }
}
