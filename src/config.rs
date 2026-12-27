//! Settings, kept as `cairn.json` beside the program so the folder can move between PCs.
//!
//! The keyboard itself stores the lighting, key functions, macros and pictures of its five
//! profiles. This file remembers what was last chosen, so the window can show it, together with
//! everything that Cairn does while it runs.

use crate::actions::Act;
use crate::dash::looks::Looks;
use crate::live::Paint;
use crate::protocol::{GameMode, LONGEST_MACRO, Lighting, Playback, Step};
use crate::{catalogue, layout};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum KeyAction {
    /// Never set from here: whatever the keyboard holds stays.
    #[default]
    Unknown,
    /// The key's own job, put back.
    Normal,
    /// A function built into the keyboard, by number.
    Function(u16),
    /// The job of another key, by name.
    Key(String),
    /// Another key, by name, with modifiers as in `protocol::keys`.
    Shortcut { code: String, modifiers: u8 },
    /// A macro, by name.
    Macro(String),
    /// Something the PC does.
    Pc(PcAction),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PcAction {
    pub tap: Vec<Act>,
    /// Done instead when the key is held down.
    pub hold: Vec<Act>,
    /// Waits for the key to come up. It always does when there is a `hold`.
    pub on_release: bool,
}

impl KeyAction {
    /// Whether this makes sense. Macro names are checked where the macros are known.
    pub fn valid(&self) -> bool {
        match self {
            KeyAction::Key(code) | KeyAction::Shortcut { code, .. } => layout::find(code).is_some(),
            KeyAction::Pc(a) => {
                !(a.tap.is_empty() && a.hold.is_empty()) && Act::all_valid(&a.tap) && Act::all_valid(&a.hold)
            }
            KeyAction::Function(f) => catalogue::is_function(*f),
            KeyAction::Unknown | KeyAction::Normal | KeyAction::Macro(_) => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Macro {
    pub name: String,
    pub playback: Playback,
    pub steps: Vec<Step>,
}

impl Macro {
    pub fn valid(&self) -> bool {
        let known = |s: &Step| s.page <= 1 && (1..=3).contains(&s.action);
        let name = self.name.trim();
        !name.is_empty()
            && name.len() <= 60
            && (1..=LONGEST_MACRO).contains(&self.steps.len())
            && self.steps.iter().all(known)
    }
}

/// One of the keyboard's five profiles.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    /// Cairn switches to this profile while this program is in front.
    pub program: Option<String>,
    /// `None` until an effect is imported or chosen.
    pub lighting: Option<Lighting>,
    pub paint: Paint,
    /// Only keys that were changed, by name.
    pub keys: BTreeMap<String, KeyAction>,
}

/// What the dial is fed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dial {
    pub clock: bool,
    pub volume: bool,
    pub gauges: bool,
    /// Our own dashes, for a dial with our program on it.
    pub dashes: bool,
}

impl Default for Dial {
    fn default() -> Self {
        Dial { clock: true, volume: true, gauges: true, dashes: true }
    }
}

/// What the key lights do by themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Habits {
    pub off_when_locked: bool,
    /// Minutes without a key press or mouse movement, or 0 for never.
    pub off_after: u16,
    pub show_caps_lock: bool,
    pub show_microphone: bool,
    /// How far ComfyUI and builds are, on the number row.
    pub show_comfy: bool,
    pub show_builds: bool,
    /// The processor and graphics on the two ends, while they are busy.
    pub show_load: bool,
    /// The keys with a shortcut, while Ctrl is held in a program Cairn knows.
    pub show_hints: bool,
}

impl Default for Habits {
    fn default() -> Habits {
        Habits {
            off_when_locked: false,
            off_after: 0,
            show_caps_lock: false,
            show_microphone: false,
            show_comfy: true,
            show_builds: true,
            show_load: true,
            show_hints: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// The profile in use, 1 to 5.
    pub profile: u8,
    pub profiles: [Profile; 5],
    pub macros: Vec<Macro>,
    pub dial: Dial,
    #[serde(deserialize_with = "Looks::lenient")]
    pub dashes: Looks,
    pub habits: Habits,
    pub game: GameMode,
    pub indicators: bool,
    /// Profiles whose keys here differ from the ones in the keyboard, because they were copied or
    /// restored. The keyboard only takes keys for the profile in use, so each is sent when it is.
    pub unsent: [bool; 5],
    /// Colours the user saved.
    pub colors: Vec<[u8; 3]>,
    /// Where each key shows up in the keyboard's reports (byte and bit), learnt one at a time.
    pub places: BTreeMap<String, (u8, u8)>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            profile: 1,
            profiles: Default::default(),
            macros: Vec::new(),
            dial: Dial::default(),
            dashes: Looks::default(),
            habits: Habits::default(),
            game: GameMode::default(),
            indicators: true,
            unsent: [false; 5],
            colors: Vec::new(),
            places: BTreeMap::new(),
        }
    }
}

pub fn path() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.with_file_name("cairn.json")
}

impl Config {
    pub fn current(&self) -> &Profile {
        &self.profiles[self.profile as usize - 1]
    }

    pub fn current_mut(&mut self) -> &mut Profile {
        &mut self.profiles[self.profile as usize - 1]
    }

    /// Replaces a profile and marks it as unsent. Keys that only the old one changed are put back
    /// to normal, because the keyboard still holds what they did.
    pub fn replace(&mut self, profile: u8, mut with: Profile) {
        let at = profile as usize - 1;
        for code in self.profiles[at].keys.keys() {
            with.keys.entry(code.clone()).or_insert(KeyAction::Normal);
        }
        self.profiles[at] = with;
        self.unsent[at] = true;
    }

    /// Where a macro is in use, in words, or `None`.
    pub fn uses_macro(&self, name: &str) -> Option<String> {
        self.profiles.iter().enumerate().find_map(|(n, p)| {
            let on = p.keys.iter().find(|k| *k.1 == KeyAction::Macro(name.into()))?.0;
            Some(format!("{} in profile {}", layout::label(on), n + 1))
        })
    }

    /// Reads settings and drops what does not make sense in them.
    pub fn parse(text: &str) -> Result<Config, String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        // Read with defaults, a file without them would be taken for empty and then written over.
        if value.get("profiles").is_none() {
            return Err("There are no profiles in it.".into());
        }
        let mut c = Config::deserialize(value).map_err(|e| e.to_string())?;
        c.profile = c.profile.clamp(1, 5);
        for p in &mut c.profiles {
            p.paint.tidy();
            p.keys.retain(|code, a| layout::can_change(code) && a.valid());
        }
        Ok(c)
    }

    /// A missing file gives the defaults. A damaged one is an error, so that it is never overwritten.
    pub fn load(path: &Path) -> Result<Config, String> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        Config::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Writes beside the old file first, so a crash cannot leave half a file.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let temp = path.with_extension("json.new");
        std::fs::write(&temp, text)
            .and_then(|()| std::fs::rename(&temp, path))
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Task;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("cairn-{}-{name}.json", std::process::id()))
    }

    #[test]
    fn saved_settings_come_back() {
        let p = temp("round-trip");
        let step = Step { key: 1, page: 1, action: 2, delay_ms: 1 };
        let mut c = Config {
            profile: 3,
            macros: vec![Macro { name: "M".into(), playback: Playback::Loop, steps: vec![step] }],
            colors: vec![[1, 2, 3]],
            ..Config::default()
        };
        c.places.insert("KeyA".into(), (5, 2));
        let tap = vec![Act::Do(Task::Lock)];
        let keys = [
            ("D1", KeyAction::Function(195)),
            ("D2", KeyAction::Macro("M".into())),
            ("KeyA", KeyAction::Pc(PcAction { tap, ..PcAction::default() })),
            ("KeyB", KeyAction::Shortcut { code: "KeyC".into(), modifiers: 1 }),
        ];
        c.current_mut().keys = keys.map(|(k, a)| (k.to_string(), a)).into();
        c.current_mut().lighting = Some(Lighting::default());
        c.save(&p).unwrap();
        assert_eq!(Config::load(&p).unwrap(), c);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn missing_is_default_but_damaged_is_an_error() {
        assert_eq!(Config::load(&temp("missing")).unwrap(), Config::default());
        let p = temp("damaged");
        for text in ["{ not json", r#"{"profile":1,"keys":[]}"#] {
            std::fs::write(&p, text).unwrap();
            assert!(Config::load(&p).is_err(), "{text}");
        }
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn replacing_a_profile_puts_its_other_keys_back() {
        let mut c = Config::default();
        c.profiles[1].keys.insert("KeyA".into(), KeyAction::Function(195));
        c.profiles[1].keys.insert("KeyB".into(), KeyAction::Function(195));
        let mut new = Profile::default();
        new.keys.insert("KeyB".into(), KeyAction::Macro("M".into()));
        c.replace(2, new);
        assert_eq!(c.profiles[1].keys["KeyA"], KeyAction::Normal);
        assert_eq!(c.profiles[1].keys["KeyB"], KeyAction::Macro("M".into()));
        assert_eq!(c.unsent, [false, true, false, false, false]);
        assert_eq!(c.uses_macro("M").unwrap(), "B in profile 2");
        assert_eq!(c.uses_macro("N"), None);
    }

    #[test]
    fn keys_and_actions_that_do_not_exist_are_dropped() {
        let c = Config::parse(
            r#"{"profile":9,"profiles":[{},{},{},{},
            {"keys":{"D1":"normal","KeyÄ":"normal","KeyA":{"function":9999},"KeyB":{"pc":{"tap":[]}}}}]}"#,
        )
        .unwrap();
        assert_eq!(c.profile, 5);
        assert_eq!(c.current().keys.keys().collect::<Vec<_>>(), ["D1"]);
    }
}
