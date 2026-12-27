//! Settings, single profiles and macros as files of their own, to keep or to pass on.

use crate::config::{Config, KeyAction, Macro, Profile};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cairn", rename_all = "lowercase")]
pub enum Backup {
    Settings {
        settings: Box<Config>,
    },
    /// A profile with the macros that its keys use.
    Profile {
        profile: Box<Profile>,
        macros: Vec<Macro>,
    },
    Macro {
        content: Macro,
    },
}

impl Backup {
    pub fn of_profile(c: &Config) -> Backup {
        let profile = c.current().clone();
        let used = |m: &&Macro| profile.keys.values().any(|a| *a == KeyAction::Macro(m.name.clone()));
        let macros = c.macros.iter().filter(used).cloned().collect();
        Backup::Profile { profile: Box::new(profile), macros }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn load(path: &Path) -> Result<Backup, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("This is not a file that Cairn made. ({e})"))
    }

    /// What it would replace or add, for the question before it does.
    pub fn describe(&self, c: &Config) -> String {
        let acting = |p: &Profile| p.keys.values().filter(|a| matches!(a, KeyAction::Pc(_))).count();
        let (what, acting) = match self {
            Backup::Settings { settings } => (
                "This replaces all settings, all five profiles and all macros.".to_string(),
                settings.profiles.iter().map(acting).sum(),
            ),
            Backup::Profile { profile, .. } => {
                (format!("This replaces profile {} and its keys.", c.profile), acting(profile))
            }
            Backup::Macro { content } => (format!("This adds the macro {}.", content.name), 0),
        };
        match acting {
            0 => what,
            n => format!(
                "{what}\n\nIn this file, keys that open programs, type text or do something else on the PC: \
                 {n}. Go on only if you trust where it came from."
            ),
        }
    }

    /// Puts it into the settings and marks what the keyboard still has to be sent. Everything goes
    /// through the same checks as the settings file.
    pub fn apply(self, c: &mut Config) -> Result<(), String> {
        let mut next = c.clone();
        let everything = matches!(self, Backup::Settings { .. });
        match self {
            Backup::Settings { settings } => {
                next = *settings;
                // These belong to this keyboard, so a file only fills gaps.
                next.places.extend(c.places.clone());
            }
            Backup::Profile { mut profile, macros } => {
                for m in macros {
                    let old = KeyAction::Macro(m.name.clone());
                    let name = add_macro(&mut next.macros, m)?;
                    for a in profile.keys.values_mut().filter(|a| **a == old) {
                        *a = KeyAction::Macro(name.clone());
                    }
                }
                *next.current_mut() = *profile;
            }
            Backup::Macro { content } => drop(add_macro(&mut next.macros, content)?),
        }
        let text = serde_json::to_string(&next).map_err(|e| e.to_string())?;
        let mut next = Config::parse(&text)?;
        next.macros.retain(Macro::valid);
        next.unsent = c.unsent;
        for (n, old) in c.profiles.iter().enumerate() {
            if everything || next.profiles[n] != *old {
                let new = std::mem::replace(&mut next.profiles[n], old.clone());
                next.replace(n as u8 + 1, new);
            }
        }
        *c = next;
        Ok(())
    }
}

/// Adds a macro and returns its name, which gets a number if another macro has it already.
pub fn add_macro(macros: &mut Vec<Macro>, mut m: Macro) -> Result<String, String> {
    if !m.valid() {
        return Err(format!("The macro {} cannot be used.", m.name));
    }
    if !macros.contains(&m) {
        m.name = free_name(macros, &m.name);
        macros.push(m.clone());
    }
    Ok(m.name)
}

pub fn free_name(macros: &[Macro], wanted: &str) -> String {
    let taken = |name: &str| macros.iter().any(|m| m.name == name);
    let numbered = (2..).map(|n| format!("{wanted} {n}"));
    std::iter::once(wanted.to_string()).chain(numbered).find(|n| !taken(n)).expect("numbers do not run out")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Playback, Step};

    fn a_macro(name: &str, key: u8) -> Macro {
        let steps = vec![Step { key, page: 0, action: 2, delay_ms: 0 }];
        Macro { name: name.into(), playback: Playback::Once, steps }
    }

    fn with_key(macro_name: &str, macros: Vec<Macro>) -> Config {
        let mut c = Config { macros, ..Config::default() };
        c.current_mut().keys.insert("D1".into(), KeyAction::Macro(macro_name.into()));
        c
    }

    #[test]
    fn a_profile_takes_its_macros_along_and_clashes_are_renamed() {
        let from = with_key("A", vec![a_macro("A", 1), a_macro("Unused", 2)]);
        let file = Backup::of_profile(&from);
        let text = serde_json::to_string(&file).unwrap();
        assert!(!text.contains("Unused"));
        let file: Backup = serde_json::from_str(&text).unwrap();
        let mut to = Config { profile: 4, macros: vec![a_macro("A", 9)], ..Config::default() };
        file.apply(&mut to).unwrap();
        assert_eq!(to.current().keys["D1"], KeyAction::Macro("A 2".into()));
        assert_eq!(to.macros.len(), 2);
        assert_eq!(to.profiles[0], Profile::default());
        assert_eq!(to.unsent, [false, false, false, true, false]);
    }

    #[test]
    fn all_settings_come_back_and_the_same_macro_is_not_added_twice() {
        let from = with_key("A", vec![a_macro("A", 1)]);
        let mut to = Config::default();
        Backup::Settings { settings: Box::new(from.clone()) }.apply(&mut to).unwrap();
        assert_eq!(to.unsent, [true; 5]);
        assert_eq!(Config { unsent: [false; 5], ..to.clone() }, from);
        Backup::Macro { content: a_macro("A", 1) }.apply(&mut to).unwrap();
        assert_eq!(to.macros.len(), 1);
    }

    #[test]
    fn a_file_with_keys_that_act_on_the_pc_says_so() {
        use crate::actions::{Act, Task};
        use crate::config::PcAction;
        let mut c = with_key("A", vec![a_macro("A", 1)]);
        assert!(!Backup::of_profile(&c).describe(&c).contains("trust"));
        let tap = vec![Act::Do(Task::Lock)];
        c.current_mut().keys.insert("KeyA".into(), KeyAction::Pc(PcAction { tap, ..PcAction::default() }));
        assert!(Backup::of_profile(&c).describe(&c).contains("PC: 1."));
    }

    #[test]
    fn an_empty_macro_changes_nothing() {
        let mut c = Config::default();
        let content = Macro { steps: vec![], ..a_macro("A", 1) };
        assert!(Backup::Macro { content }.apply(&mut c).is_err());
        assert_eq!(c, Config::default());
    }
}
