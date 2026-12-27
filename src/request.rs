//! What the window's page may ask for. Everything it sends is checked here, and anything that does
//! not parse or make sense is dropped.

use crate::catalogue;
use crate::config::{Dial, Habits, KeyAction, Macro};
use crate::dash::looks::{Look, Looks};
use crate::layout;
use crate::live::Paint;
use crate::protocol::{ClockFace, Dock, GameMode, Lighting, Place};
use serde::Deserialize;

/// The number the page uses for the dial's screen. The display keys are 0 to 3.
pub const DIAL_SCREEN: u8 = 4;
const MOST_COLOURS: usize = 24;
const LONGEST_NAME: usize = 60;
/// A picture as large as the dial's, as uncompressed as a PNG gets, with room to spare.
const LARGEST_PICTURE: usize = 1 << 20;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case")]
pub enum Request {
    /// The page has loaded and wants its first view.
    Ready,

    Lighting {
        lighting: Lighting,
    },
    Paint {
        paint: Paint,
    },
    Lights {
        on: bool,
    },
    Colors {
        colors: Vec<[u8; 3]>,
    },

    Key {
        key: String,
        action: KeyAction,
    },
    ResetKeys,
    /// Find out where a key shows up, or stop trying.
    Learn {
        key: Option<String>,
    },
    /// Choose a file for the picture editor.
    OpenPicture {
        screen: u8,
    },
    /// A finished picture, as a `data:` address.
    Picture {
        screen: u8,
        image: String,
    },
    /// Choose a program or file for a key to open.
    ChooseFile,
    ChooseFolder,

    OpenMacro {
        name: String,
    },
    /// `old` is the name it had, if it is not new.
    SaveMacro {
        old: Option<String>,
        content: Macro,
    },
    DeleteMacro {
        name: String,
    },
    ExportMacro {
        name: String,
    },

    Dial {
        dial: Dial,
    },
    /// A dash that is being changed, to hear how it looks and what is wrong with it. `old` is the name it has
    /// in the settings, if it is not new.
    Draft {
        old: Option<String>,
        look: Look,
    },
    /// All dashes of one's own, and which ones are on the dial. [`Looks::check`] has the last word on them.
    Dashes {
        dashes: Looks,
    },
    /// Send the figures of the spinning dash to the dial.
    Shapes,
    Face {
        face: ClockFace,
    },
    Dock {
        dock: Dock,
    },
    Timer {
        minutes: Option<u16>,
    },

    Profile {
        profile: u8,
    },
    Rename {
        name: String,
    },
    ChooseProgram,
    ForgetProgram,
    CopyProfile {
        to: u8,
    },
    ExportProfile,

    Habits {
        habits: Habits,
    },
    /// Have Claude Code tell Cairn when it waits, or stop that.
    Claude {
        on: bool,
    },
    /// Show every status light once.
    Demo,
    Game {
        game: GameMode,
    },
    Indicators {
        on: bool,
    },
    ExportSettings,
    Import,
    Startup {
        on: bool,
    },
    Firmware,
    Folder,
}

impl Request {
    pub fn parse(text: &str) -> Option<Request> {
        let mut r: Request = serde_json::from_str(text).ok()?;
        r.tidy();
        r.valid().then_some(r)
    }

    fn tidy(&mut self) {
        match self {
            Request::Paint { paint } => paint.tidy(),
            Request::Rename { name } => *name = name.trim().chars().take(LONGEST_NAME).collect(),
            Request::SaveMacro { content, .. } => content.name = content.name.trim().into(),
            Request::Dashes { dashes } => {
                dashes.own.iter_mut().for_each(|l| l.name = l.name.trim().into());
                dashes.shown.iter_mut().for_each(|name| *name = name.trim().into());
            }
            _ => {}
        }
    }

    fn valid(&self) -> bool {
        match self {
            Request::Key { key, action } => layout::can_change(key) && action.valid(),
            Request::Learn { key: Some(key) } => layout::can_change(key),
            Request::OpenPicture { screen } => *screen <= DIAL_SCREEN,
            Request::Picture { screen, image } => *screen <= DIAL_SCREEN && image.len() <= LARGEST_PICTURE,
            Request::SaveMacro { content, .. } => content.valid(),
            Request::Colors { colors } => colors.len() <= MOST_COLOURS,
            Request::Dock { dock } => catalogue::is_saver(dock.saver),
            Request::Timer { minutes: Some(m) } => (1..=600).contains(m),
            Request::Profile { profile: p } | Request::CopyProfile { to: p } => (1..=5).contains(p),
            _ => true,
        }
    }
}

/// Where a picture for one of the page's screens goes.
pub fn place(screen: u8, profile: u8) -> Place {
    if screen == DIAL_SCREEN { Place::Dial } else { Place::Key { profile, key: screen } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::{Act, Task};
    use crate::config::PcAction;
    use crate::protocol::Effect;

    #[test]
    fn requests_from_the_page_are_understood() {
        let light = r#"{"do":"lighting","lighting":{"effect":"wave","color":[1,2,3],"color2":[4,5,6],
            "direction":"left","background":[0,0,0],"speed":25,"brightness":80}}"#;
        let Some(Request::Lighting { lighting }) = Request::parse(light) else { panic!() };
        assert_eq!((lighting.effect, lighting.color2, lighting.speed), (Effect::Wave, Some([4, 5, 6]), 25));
        let key = Request::parse(r#"{"do":"key","key":"D3","action":{"macro":"A"}}"#);
        assert_eq!(key, Some(Request::Key { key: "D3".into(), action: KeyAction::Macro("A".into()) }));
        let pc = Request::parse(
            r#"{"do":"key","key":"KeyA","action":{"pc":{"tap":[{"do":"lock"}],"hold":[],"on_release":true}}}"#,
        );
        let action = PcAction { tap: vec![Act::Do(Task::Lock)], hold: vec![], on_release: true };
        assert_eq!(pc, Some(Request::Key { key: "KeyA".into(), action: KeyAction::Pc(action) }));
        assert_eq!(
            Request::parse(r#"{"do":"timer","minutes":null}"#),
            Some(Request::Timer { minutes: None })
        );
    }

    #[test]
    fn bad_requests_are_dropped() {
        for text in [
            "",
            r#"{"do":"flash"}"#,
            r#"{"do":"open-picture","screen":5}"#,
            r#"{"do":"key","key":"Fn","action":"normal"}"#,
            r#"{"do":"key","key":"D9","action":{"function":195}}"#,
            r#"{"do":"key","key":"D1","action":{"function":9999}}"#,
            r#"{"do":"key","key":"D1","action":{"key":"Nonsense"}}"#,
            r#"{"do":"key","key":"D1","action":{"pc":{"tap":[]}}}"#,
            r#"{"do":"lighting","lighting":{"color":[300,0,0]}}"#,
            r#"{"do":"save-macro","content":{"name":"A","playback":"once","steps":[]}}"#,
            r#"{"do":"profile","profile":0}"#,
            r#"{"do":"copy-profile","to":6}"#,
            r#"{"do":"timer","minutes":0}"#,
            r#"{"do":"dashes","dashes":{"own":[{"name":"A","parts":[{"kind":"claude","x":-1,"y":9}]}],"shown":[]}}"#,
            r#"{"do":"draft","look":{"name":"A","parts":[{"kind":"ring","x":1,"y":1,"outer":9,"value":"cpu"}]}}"#,
        ] {
            assert_eq!(Request::parse(text), None, "{text}");
        }
    }

    #[test]
    fn names_are_trimmed_and_unknown_paint_is_left_out() {
        let r = Request::parse(r#"{"do":"rename","name":"  Games  "}"#);
        assert_eq!(r, Some(Request::Rename { name: "Games".into() }));
        let r = Request::parse(r#"{"do":"paint","paint":{"keys":{"KeyA":[1,2,3],"What":[1,2,3]}}}"#);
        let Some(Request::Paint { paint }) = r else { panic!() };
        assert_eq!(paint.keys.len(), 1);
    }

    #[test]
    fn screens_have_places() {
        assert_eq!(place(2, 5), Place::Key { profile: 5, key: 2 });
        assert_eq!(place(DIAL_SCREEN, 5), Place::Dial);
    }
}
