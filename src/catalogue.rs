//! The lists the window offers: the keyboard's functions, what the dial's screensaver can show,
//! and ready-made shortcuts for a few programs.

use crate::protocol::{ALT, CTRL, ClockFace, SHIFT};

/// Functions built into the keyboard: its own number, the name, and the heading in the window.
pub const FUNCTIONS: &[(u16, &str, &str)] = &[
    (183, "Play or pause", "Media"),
    (180, "Next track", "Media"),
    (181, "Previous track", "Media"),
    (182, "Stop", "Media"),
    (184, "Mute", "Media"),
    (187, "Volume up", "Media"),
    (188, "Volume down", "Media"),
    (195, "Calculator", "Windows"),
    (129, "Sleep", "Windows"),
    (128, "Shut down", "Windows"),
    (160, "Profile 1", "Profiles"),
    (161, "Profile 2", "Profiles"),
    (162, "Profile 3", "Profiles"),
    (163, "Profile 4", "Profiles"),
    (164, "Profile 5", "Profiles"),
    (210, "Go round the profiles", "Profiles"),
    (212, "Next profile", "Profiles"),
    (211, "Previous profile", "Profiles"),
    (257, "Left click", "Mouse"),
    (258, "Right click", "Mouse"),
    (259, "Middle click", "Mouse"),
    (260, "Forward", "Mouse"),
    (261, "Back", "Mouse"),
    (304, "Scroll up", "Mouse"),
    (305, "Scroll down", "Mouse"),
    (230, "F13", "More F keys"),
    (231, "F14", "More F keys"),
    (232, "F15", "More F keys"),
    (233, "F16", "More F keys"),
    (234, "F17", "More F keys"),
    (235, "F18", "More F keys"),
    (236, "F19", "More F keys"),
    (237, "F20", "More F keys"),
    (238, "F21", "More F keys"),
    (239, "F22", "More F keys"),
    (240, "F23", "More F keys"),
    (241, "F24", "More F keys"),
    (0, "Nothing", "Off"),
];

pub fn is_function(number: u16) -> bool {
    FUNCTIONS.iter().any(|f| f.0 == number)
}

/// What the dial's screensaver can show, by the keyboard's own number. The keyboard has a second
/// number for the clock when its face is digital, see [`saver_for`].
pub const SAVERS: [(u8, &str); 12] = [
    (CLOCK_WITH_HANDS, "Clock"),
    (0, "Your picture"),
    (3, "Timer"),
    (4, "Stopwatch"),
    (7, "Volume"),
    (8, "Brightness"),
    (9, "Processor"),
    (10, "Graphics"),
    (11, "Disk"),
    (12, "Memory"),
    (13, "Network"),
    (14, "Key presses a minute"),
];
const CLOCK_WITH_HANDS: u8 = 2;
const DIGITAL_CLOCK: u8 = 1;

pub fn is_saver(number: u8) -> bool {
    number == DIGITAL_CLOCK || SAVERS.iter().any(|s| s.0 == number)
}

/// The number to send for a choice, so that a clock always has the face the dial has.
pub fn saver_for(chosen: u8, face: ClockFace) -> u8 {
    match chosen {
        DIGITAL_CLOCK | CLOCK_WITH_HANDS if face.digital => DIGITAL_CLOCK,
        DIGITAL_CLOCK => CLOCK_WITH_HANDS,
        other => other,
    }
}

const CTRL_SHIFT: u8 = CTRL | SHIFT;
const CTRL_ALT: u8 = CTRL | ALT;

/// A shortcut: its name, the key by name, and the modifiers.
pub type Shortcut = (&'static str, &'static str, u8);

/// The programs' own default shortcuts on Windows.
pub const PRESETS: [(&str, &[Shortcut]); 5] = [
    (
        "Photoshop",
        &[
            ("Undo", "KeyZ", CTRL),
            ("Redo", "KeyZ", CTRL_SHIFT),
            ("Move tool", "KeyV", 0),
            ("Brush", "KeyB", 0),
            ("Eraser", "KeyE", 0),
            ("Smaller brush", "BracketLeft", 0),
            ("Bigger brush", "BracketRight", 0),
            ("Free transform", "KeyT", CTRL),
            ("New layer", "KeyN", CTRL_SHIFT),
            ("Copy layer", "KeyJ", CTRL),
            ("Merge down", "KeyE", CTRL),
            ("Deselect", "KeyD", CTRL),
            ("Invert selection", "KeyI", CTRL_SHIFT),
            ("Levels", "KeyL", CTRL),
            ("Curves", "KeyM", CTRL),
            ("Hue and saturation", "KeyU", CTRL),
            ("Export as", "KeyW", CTRL_SHIFT | ALT),
        ],
    ),
    (
        "Illustrator",
        &[
            ("Undo", "KeyZ", CTRL),
            ("Selection tool", "KeyV", 0),
            ("Direct selection tool", "KeyA", 0),
            ("Pen", "KeyP", 0),
            ("Type", "KeyT", 0),
            ("Group", "KeyG", CTRL),
            ("Ungroup", "KeyG", CTRL_SHIFT),
            ("Bring to front", "BracketRight", CTRL_SHIFT),
            ("Send to back", "BracketLeft", CTRL_SHIFT),
            ("Make clipping mask", "Digit7", CTRL),
            ("Join", "KeyJ", CTRL),
            ("Outline view", "KeyY", CTRL),
            ("Place", "KeyP", CTRL_SHIFT),
            ("Export for screens", "KeyE", CTRL_ALT),
        ],
    ),
    (
        "Premiere Pro",
        &[
            ("Play or stop", "Space", 0),
            ("Selection tool", "KeyV", 0),
            ("Razor", "KeyC", 0),
            ("Ripple edit", "KeyB", 0),
            ("Cut at the playhead", "KeyK", CTRL),
            ("Ripple delete", "Delete", SHIFT),
            ("Mark in", "KeyI", 0),
            ("Mark out", "KeyO", 0),
            ("Default transition", "KeyD", CTRL),
            ("Render the preview", "Enter", 0),
            ("Export", "KeyM", CTRL),
        ],
    ),
    (
        "DaVinci Resolve",
        &[
            ("Play or stop", "Space", 0),
            ("Selection mode", "KeyA", 0),
            ("Blade mode", "KeyB", 0),
            ("Cut at the playhead", "KeyB", CTRL),
            ("Mark in", "KeyI", 0),
            ("Mark out", "KeyO", 0),
            ("Add transition", "KeyT", CTRL),
            ("Snapping", "KeyN", 0),
            ("Insert", "F9", 0),
            ("Overwrite", "F10", 0),
            ("Edit page", "Digit4", SHIFT),
            ("Colour page", "Digit6", SHIFT),
            ("Deliver page", "Digit8", SHIFT),
        ],
    ),
    (
        "Zoom",
        &[
            ("Mute or unmute", "KeyA", ALT),
            ("Camera on or off", "KeyV", ALT),
            ("Share screen", "KeyS", ALT),
            ("Raise or lower hand", "KeyY", ALT),
            ("Record on this PC", "KeyR", ALT),
            ("Chat", "KeyH", ALT),
            ("Participants", "KeyU", ALT),
            ("Full screen", "KeyF", ALT),
            ("Leave", "KeyQ", ALT),
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout;
    use std::collections::HashSet;

    #[test]
    fn numbers_are_listed_once() {
        let functions: HashSet<u16> = FUNCTIONS.iter().map(|f| f.0).collect();
        let savers: HashSet<u8> = SAVERS.iter().map(|s| s.0).collect();
        assert_eq!((functions.len(), savers.len()), (FUNCTIONS.len(), SAVERS.len()));
        assert!(is_function(0) && !is_function(255));
        assert!(is_saver(1) && !is_saver(5));
    }

    #[test]
    fn a_clock_screensaver_follows_the_face() {
        let digital = ClockFace { digital: true, twelve_hour: false };
        assert_eq!((saver_for(2, digital), saver_for(1, digital)), (1, 1));
        assert_eq!((saver_for(2, ClockFace::default()), saver_for(1, ClockFace::default())), (2, 2));
        assert_eq!(saver_for(14, digital), 14);
    }

    #[test]
    fn preset_shortcuts_use_real_keys() {
        for (program, list) in PRESETS {
            for (name, code, _) in list {
                assert!(layout::find(code).is_some(), "{program}: {name}");
            }
        }
    }
}
