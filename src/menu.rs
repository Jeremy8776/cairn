//! The tray icon's menu: the window, profiles, quick effects, and the few things needed without a window.
//!
//! Every entry carries a [`Command`] written as its id, so the menu can be rebuilt freely and
//! there is no table of handles to keep in step.

use crate::protocol::Effect;
use crate::worker::State;
use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Open,
    Effect(Effect),
    Profile(u8),
    /// Key lights on or off.
    Lights,
    Quit,
}

impl Command {
    fn id(&self) -> String {
        match self {
            Command::Open => "open".into(),
            Command::Effect(e) => format!("effect {}", e.name()),
            Command::Profile(p) => format!("profile {p}"),
            Command::Lights => "lights".into(),
            Command::Quit => "quit".into(),
        }
    }

    pub fn parse(id: &str) -> Option<Command> {
        Some(match id {
            "open" => Command::Open,
            "lights" => Command::Lights,
            "quit" => Command::Quit,
            _ => match id.split_once(' ')? {
                ("effect", name) => Command::Effect(Effect::ALL.into_iter().find(|e| e.name() == name)?),
                ("profile", n) => Command::Profile(n.parse().ok().filter(|p| (1..=5).contains(p))?),
                _ => return None,
            },
        })
    }
}

/// Everything the menu shows. It is rebuilt only when this changes.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub headline: String,
    pub state: State,
    pub busy: bool,
    pub effect: Option<Effect>,
    pub profile: u8,
    pub profiles: [String; 5],
    pub lights_on: bool,
}

pub fn build(v: &View) -> Result<Menu, tray_icon::menu::Error> {
    let menu = Menu::new();
    menu.append(&MenuItem::with_id(Command::Open.id(), "Open Cairn", true, None))?;
    menu.append(&MenuItem::new(&v.headline, false, None))?;
    menu.append(&PredefinedMenuItem::separator())?;
    let ready = v.state == State::Connected && !v.busy;
    let choice = |c: Command, name: &str, chosen| CheckMenuItem::with_id(c.id(), name, true, chosen, None);
    let profiles = Submenu::new("Profile", ready);
    for (n, name) in (1..).zip(&v.profiles) {
        // Windows takes & for an underlined letter, and two for a real one.
        profiles.append(&choice(Command::Profile(n), &name.replace('&', "&&"), v.profile == n))?;
    }
    menu.append(&profiles)?;
    let effects = Submenu::new("Lighting", ready);
    for e in Effect::ALL {
        effects.append(&choice(Command::Effect(e), e.name(), v.effect == Some(e)))?;
    }
    menu.append(&effects)?;
    menu.append(&CheckMenuItem::with_id(Command::Lights.id(), "Key lights", ready, v.lights_on, None))?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&MenuItem::with_id(Command::Quit.id(), "Quit", true, None))?;
    Ok(menu)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_survives_its_id() {
        let mut all = vec![Command::Open, Command::Lights, Command::Quit];
        all.extend((1..=5).map(Command::Profile));
        all.extend(Effect::ALL.map(Command::Effect));
        for c in all {
            assert_eq!(Command::parse(&c.id()), Some(c));
        }
        for id in ["", "effect", "effect Disco", "profile 6", "profile x"] {
            assert_eq!(Command::parse(id), None, "{id}");
        }
    }
}
