//! Every key of the UK Everest Max: where it sits, which light it has, and the numbers that the
//! keyboard and Windows use for it. The drawing in the window is made from this list too.
//!
//! A key is called by its browser code (`KeyA`, `Digit1`), which names the place on the keyboard
//! and not the letter. Sizes are in key units: a letter key is 1 by 1.

use serde::Serialize;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Key {
    pub code: &'static str,
    pub legend: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Its place among the lights.
    #[serde(skip)]
    pub light: u8,
    /// The keyboard's own number for it.
    pub id: u8,
    /// Its Windows virtual key code, or 0 when it has none.
    #[serde(skip)]
    pub vk: u16,
}

impl Key {
    pub fn centre(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// How far the keys reach.
pub const WIDTH: f32 = 22.5;
pub const HEIGHT: f32 = 6.25;

/// Each row: its height, then `code:legend:light:id:windows[:width[:height]]`, or a gap.
const ROWS: [(f32, &str); 6] = [
    (
        0.0,
        "Escape:Esc:0:110:1B 1 F1:F1:9:112:70 F2:F2:18:113:71 F3:F3:27:114:72 F4:F4:36:115:73 0.5
         F5:F5:45:116:74 F6:F6:54:117:75 F7:F7:63:118:76 F8:F8:72:119:77 0.5
         F9:F9:81:120:78 F10:F10:90:121:79 F11:F11:99:122:7A F12:F12:108:123:7B 0.25
         PrintScreen:Prt:117:124:2C ScrollLock:Scr:114:125:91 Pause:Pau:123:126:13",
    ),
    (
        1.25,
        "Backquote:`:1:1:DF Digit1:1:10:2:31 Digit2:2:19:3:32 Digit3:3:28:4:33 Digit4:4:37:5:34
         Digit5:5:46:6:35 Digit6:6:55:7:36 Digit7:7:64:8:37 Digit8:8:73:9:38 Digit9:9:82:10:39
         Digit0:0:91:11:30 Minus:-:100:12:BD Equal:=:109:13:BB Backspace:Back:87:15:08:2 0.25
         Insert:Ins:96:75:2D Home:Hm:105:80:24 PageUp:PU:115:85:21 0.25
         NumLock:Num:6:90:90 NumpadDivide:/:24:95:6F NumpadMultiply:*:16:100:6A NumpadSubtract:-:15:105:6D",
    ),
    (
        2.25,
        "Tab:Tab:2:16:09:1.5 KeyQ:Q:11:17:51 KeyW:W:20:18:57 KeyE:E:29:19:45 KeyR:R:38:20:52 KeyT:T:47:21:54
         KeyY:Y:56:22:59 KeyU:U:65:23:55 KeyI:I:74:24:49 KeyO:O:83:25:4F KeyP:P:92:26:50
         BracketLeft:[:101:27:DB BracketRight:]:110:28:DD 0.25 Enter:Enter:120:43:0D:1.25:2 0.25
         Delete:Del:88:76:2E End:End:97:81:23 PageDown:PD:106:86:22 0.25
         Numpad7:7:61:91:67 Numpad8:8:69:96:68 Numpad9:9:70:101:69 NumpadAdd:+:7:106:6B:1:2",
    ),
    (
        3.25,
        "CapsLock:Caps:3:30:14:1.75 KeyA:A:12:31:41 KeyS:S:21:32:53 KeyD:D:30:33:44 KeyF:F:39:34:46
         KeyG:G:48:35:47 KeyH:H:57:36:48 KeyJ:J:66:37:4A KeyK:K:75:38:4B KeyL:L:84:39:4C
         Semicolon:;:93:40:BA Quote:':102:41:C0 Backslash:#:111:42:DE 4.75
         Numpad4:4:51:92:64 Numpad5:5:52:97:65 Numpad6:6:60:102:66",
    ),
    (
        4.25,
        "ShiftLeft:Shift:4:44:A0:1.25 IntlBackslash:\\:13:45:DC KeyZ:Z:22:46:5A KeyX:X:31:47:58
         KeyC:C:40:48:43 KeyV:V:49:49:56 KeyB:B:58:50:42 KeyN:N:67:51:4E KeyM:M:76:52:4D
         Comma:,:85:53:BC Period:.:94:54:BE Slash:/:103:55:BF ShiftRight:Shift:121:57:A1:2.75 1.25
         ArrowUp:\u{2191}:124:83:26 1.25
         Numpad1:1:34:93:61 Numpad2:2:42:98:62 Numpad3:3:43:103:63 NumpadEnter:Ent:33:108:0D:1:2",
    ),
    (
        5.25,
        "ControlLeft:Ctrl:5:58:A2:1.25 MetaLeft:Win:14:59:5B:1.25 AltLeft:Alt:23:60:A4:1.25 Space::41:61:20:6.25
         AltRight:Alt:68:62:A5:1.25 MetaRight:Win:77:63:5C:1.25 Fn:Fn:86:154:00:1.25
         ControlRight:Ctrl:95:64:A3:1.25 0.25
         ArrowLeft:\u{2190}:104:79:25 ArrowDown:\u{2193}:113:84:28 ArrowRight:\u{2192}:122:89:27 0.25
         Numpad0:0:78:99:60:2 NumpadDecimal:.:79:104:6E",
    ),
];

pub static KEYS: LazyLock<Vec<Key>> = LazyLock::new(|| {
    let mut keys = Vec::new();
    for (y, row) in ROWS {
        let mut x = 0.0;
        for item in row.split_whitespace() {
            let f: Vec<&'static str> = item.split(':').collect();
            if let [gap] = f[..] {
                x += gap.parse::<f32>().expect("a gap");
                continue;
            }
            let size = |n: usize| f.get(n).map_or(1.0, |v| v.parse().expect("a size"));
            let (w, h) = (size(5), size(6));
            keys.push(Key {
                code: f[0],
                legend: f[1],
                x,
                y,
                w,
                h,
                light: f[2].parse().expect("a light"),
                id: f[3].parse().expect("an id"),
                vk: u16::from_str_radix(f[4], 16).expect("a Windows code"),
            });
            x += w;
        }
    }
    keys
});

/// The keys with a screen, and the dock's buttons: name and the keyboard's own number.
pub const DISPLAY_KEYS: [(&str, u8); 4] = [("D1", 170), ("D2", 171), ("D3", 172), ("D4", 173)];
pub const DOCK_KEYS: [(&str, u8); 4] =
    [("DockPrevious", 181), ("DockPlay", 183), ("DockNext", 180), ("DockMute", 184)];

pub fn find(code: &str) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.code == code)
}

/// The keyboard's own number for any key, by name.
pub fn id(code: &str) -> Option<u8> {
    let extra = DISPLAY_KEYS.iter().chain(&DOCK_KEYS).find(|k| k.0 == code).map(|k| k.1);
    extra.or_else(|| find(code).map(|k| k.id))
}

/// Whether a key can be given another job. Fn cannot: the keyboard needs it for itself.
pub fn can_change(code: &str) -> bool {
    code != "Fn" && id(code).is_some()
}

/// What to call a key in a sentence.
pub fn label(code: &str) -> &str {
    match find(code) {
        // Names say more than the short lettering, and the letters and numbers are their own names.
        Some(k) if code.starts_with("Key") || code.starts_with("Digit") => k.legend,
        _ => code,
    }
}

/// Which screen a display key is, 0 to 3.
pub fn screen(code: &str) -> Option<usize> {
    DISPLAY_KEYS.iter().position(|k| k.0 == code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::KEY_LIGHTS;
    use std::collections::HashSet;

    #[test]
    fn every_key_is_there_once() {
        assert_eq!(KEYS.len(), 105);
        let lights: HashSet<u8> = KEYS.iter().map(|k| k.light).collect();
        let ids: HashSet<u8> = KEYS.iter().map(|k| k.id).collect();
        let codes: HashSet<&str> = KEYS.iter().map(|k| k.code).collect();
        assert_eq!((lights.len(), ids.len(), codes.len()), (105, 105, 105));
        assert!(lights.iter().all(|l| (*l as usize) < KEY_LIGHTS));
    }

    #[test]
    fn keys_stay_inside_the_board_and_do_not_overlap() {
        for (n, a) in KEYS.iter().enumerate() {
            assert!(a.x + a.w <= WIDTH + 0.01 && a.y + a.h <= HEIGHT + 0.01, "{}", a.code);
            for b in &KEYS[n + 1..] {
                let apart = a.x + a.w <= b.x + 0.01
                    || b.x + b.w <= a.x + 0.01
                    || a.y + a.h <= b.y
                    || b.y + b.h <= a.y;
                assert!(apart, "{} is over {}", a.code, b.code);
            }
        }
    }

    #[test]
    fn known_keys_have_the_right_numbers() {
        assert_eq!(id("KeyA"), Some(31));
        assert_eq!(id("Backslash"), Some(42));
        assert_eq!(id("D3"), Some(172));
        assert_eq!(id("DockMute"), Some(184));
        assert_eq!(id("KeyÄ"), None);
        assert!(can_change("KeyA") && can_change("D1") && !can_change("Fn"));
        assert_eq!((label("KeyA"), label("Numpad4"), label("D2")), ("A", "Numpad4", "D2"));
        assert_eq!((screen("D4"), screen("KeyA")), (Some(3), None));
    }
}
