//! Shortcut hints: while Ctrl is held in a program Cairn knows, only the keys that have a shortcut
//! light up. Adding Shift or Alt shows the keys for that combination.
//!
//! The keys come from the programs' own default shortcuts, so ones the user changed are not seen.

mod lists;

use crate::layout;
use crate::protocol::{ALT, CTRL, Frame, KEY_LIGHTS, SHIFT};
use std::path::Path;
use std::time::{Duration, Instant};

/// Keys by name with a space between, for Ctrl, Ctrl+Shift, Ctrl+Alt and all three.
type Levels = [&'static str; 4];

/// Long enough that a quick Ctrl+Z does not make the keyboard flash.
const WAIT: Duration = Duration::from_millis(300);
/// How long after a key press to look again, because Windows hears of it a moment after Cairn.
const STIRRED: Duration = Duration::from_millis(100);

const MODIFIERS: [(u8, [&str; 2]); 3] = [
    (CTRL, ["ControlLeft", "ControlRight"]),
    (SHIFT, ["ShiftLeft", "ShiftRight"]),
    (ALT, ["AltLeft", "AltRight"]),
];

/// The lists for a program, given the path of its file.
fn find(program: &str) -> Option<&'static Levels> {
    let name = Path::new(program).file_stem()?.to_str()?.to_lowercase();
    let name = name.trim_end_matches(" (beta)");
    lists::LISTS.iter().find(|(program, _)| *program == name).map(|(_, levels)| levels)
}

/// What to show while the modifiers are held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hint {
    levels: &'static Levels,
    /// Always with Ctrl.
    held: u8,
}

impl Hint {
    fn keys(&self, held: u8) -> &'static str {
        self.levels[usize::from(held & SHIFT != 0) + 2 * usize::from(held & ALT != 0)]
    }

    /// Lights the keys with a shortcut and darkens the others. The side strips stay as they are.
    pub fn draw(&self, f: &mut Frame) {
        const LIT: [u8; 3] = [255; 3];
        /// A modifier that has more shortcuts behind it.
        const MORE: [u8; 3] = [40; 3];
        f.keys = [[0; 3]; KEY_LIGHTS];
        let mut set = |code: &str, c| {
            if let Some(k) = layout::find(code) {
                f.keys[k.light as usize] = c;
            }
        };
        self.keys(self.held).split_whitespace().for_each(|code| set(code, LIT));
        for (bit, codes) in MODIFIERS {
            let held = self.held & bit != 0;
            if held || !self.keys(self.held | bit).is_empty() {
                codes.iter().for_each(|code| set(code, if held { LIT } else { MORE }));
            }
        }
    }
}

/// Decides when hints show.
#[derive(Debug, Default)]
pub struct Hints {
    /// Since when Ctrl is held.
    since: Option<Instant>,
    /// The lists of the program in front, looked up once each time Ctrl is held.
    levels: Option<Option<&'static Levels>>,
    stirred: Option<Instant>,
}

impl Hints {
    /// `held` is the modifiers that are down, and `front` finds the program in front.
    pub fn next(&mut self, held: u8, now: Instant, front: impl FnOnce() -> Option<String>) -> Option<Hint> {
        if held & CTRL == 0 {
            (self.since, self.levels) = (None, None);
            return None;
        }
        if now.duration_since(*self.since.get_or_insert(now)) < WAIT {
            return None;
        }
        let levels = *self.levels.get_or_insert_with(|| front().and_then(|program| find(&program)));
        levels.map(|levels| Hint { levels, held })
    }

    /// The keyboard reported a key.
    pub fn stir(&mut self, now: Instant) {
        self.stirred = Some(now);
    }

    /// Whether to look again soon.
    pub fn waiting(&self, now: Instant) -> bool {
        self.since.is_some() || self.stirred.is_some_and(|t| now.duration_since(t) < STIRRED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHOTOSHOP: &str = r"C:\Program Files\Adobe\Adobe Photoshop 2027\Photoshop.exe";

    fn shown(held: u8) -> Frame {
        let mut f = Frame { keys: [[9; 3]; KEY_LIGHTS], ..Frame::default() };
        Hint { levels: find(PHOTOSHOP).unwrap(), held }.draw(&mut f);
        f
    }

    fn light(f: &Frame, code: &str) -> u8 {
        f.keys[layout::find(code).unwrap().light as usize][0]
    }

    #[test]
    fn every_listed_key_exists_and_every_level_has_some() {
        for (program, levels) in lists::LISTS {
            for keys in levels {
                assert!(!keys.is_empty(), "{program}");
                for code in keys.split_whitespace() {
                    assert!(layout::find(code).is_some_and(|k| k.vk != 0), "{program}: {code}");
                }
            }
        }
    }

    #[test]
    fn programs_are_known_by_file_name() {
        assert!(find(r"D:\x\PHOTOSHOP.EXE").is_some());
        assert_eq!(find(r"C:\a\Adobe Premiere Pro (Beta).exe"), find(r"C:\b\Adobe Premiere Pro.exe"));
        assert!(find(r"C:\a\Adobe Premiere Pro.exe").is_some() && find(r"C:\a\notepad.exe").is_none());
    }

    #[test]
    fn only_keys_with_a_shortcut_light_up() {
        let f = shown(CTRL);
        // Ctrl+T is Free Transform. F1 has nothing with Ctrl.
        assert_eq!((light(&f, "KeyT"), light(&f, "F1")), (255, 0));
        assert_eq!((light(&f, "ControlLeft"), light(&f, "ShiftLeft")), (255, 40));
        // Ctrl+0 fits the page. With Shift there is nothing on it.
        assert_eq!((light(&f, "Digit0"), light(&shown(CTRL | SHIFT), "Digit0")), (255, 0));
        assert_eq!(light(&shown(CTRL | SHIFT | ALT), "KeyW"), 255, "Export As");
    }

    #[test]
    fn they_wait_for_a_long_press_and_go_at_once() {
        let (start, mut h) = (Instant::now(), Hints::default());
        let at = |ms| start + Duration::from_millis(ms);
        let front = || Some(PHOTOSHOP.to_string());
        assert_eq!(h.next(CTRL, at(0), front), None);
        assert_eq!(h.next(CTRL, at(200), front), None, "a quick shortcut");
        assert_eq!(h.next(0, at(250), front), None);
        assert_eq!(h.next(CTRL, at(300), front), None, "counting starts again");
        assert!(h.next(CTRL, at(600), front).is_some());
        let more = h.next(CTRL | SHIFT, at(650), || panic!("the program is looked up once"));
        assert_eq!(more.map(|m| m.held), Some(CTRL | SHIFT));
        assert_eq!(h.next(SHIFT, at(700), front), None, "Ctrl was let go");
        assert!(!h.waiting(at(700)));
    }

    #[test]
    fn other_programs_get_none() {
        let (start, mut h) = (Instant::now(), Hints::default());
        h.next(CTRL, start, || None);
        assert_eq!(h.next(CTRL, start + WAIT, || Some(r"C:\a\notepad.exe".into())), None);
    }

    #[test]
    fn a_key_press_makes_it_look_again_soon() {
        let (now, mut h) = (Instant::now(), Hints::default());
        assert!(!h.waiting(now));
        h.stir(now);
        assert!(h.waiting(now) && !h.waiting(now + STIRRED));
    }
}
