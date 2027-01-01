//! What the window's page is given: the page itself, the lists built into it, and a [`View`] of the
//! settings whenever something changes.
//!
//! The page (in `ui/`) is built into the program and loads nothing from the internet. What it sends
//! back is in [`crate::request`].

use crate::config::{Config, Dial, Habits, KeyAction, Macro};
use crate::live::{KEY_EFFECTS, Paint};
use crate::protocol::{ClockFace, Dock, Effect, GameMode, Lighting, Place, Playback};
use crate::request::{DIAL_SCREEN, place};
use crate::worker::{State, Status};
use crate::{actions, catalogue, dash, layout, obs, picture};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;

/// Everything the view needs besides the settings.
pub struct Surroundings<'a> {
    pub status: &'a Status,
    /// The folder with the copies of the pictures.
    pub pictures: &'a Path,
    pub startup: bool,
    /// Whether Claude Code reports to Cairn, or `None` if it is not on this PC.
    pub claude: Option<bool>,
    pub lights_on: bool,
    /// The key that has to be pressed so that Cairn can find it.
    pub learning: Option<&'a str>,
    /// Whether the dial has the figures of the spinning dash, or `None` if its program cannot draw them.
    pub shapes: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View<'a> {
    status: StatusView,
    profile: u8,
    profiles: Vec<ProfileView<'a>>,
    lighting: Option<&'a Lighting>,
    paint: &'a Paint,
    keys: &'a BTreeMap<String, KeyAction>,
    /// Keys whose place in the keyboard's reports is known, other than the display keys.
    found: Vec<&'a str>,
    learning: Option<&'a str>,
    macros: Vec<MacroView<'a>>,
    colors: &'a [[u8; 3]],
    lights_on: bool,
    dial: Dial,
    dashes: dash::looks::View,
    shapes: Option<bool>,
    face: ClockFace,
    dock: Option<&'a Dock>,
    habits: Habits,
    game: GameMode,
    indicators: bool,
    /// The four display keys of this profile, then the dial.
    pictures: Vec<Option<String>>,
    startup: bool,
    claude: Option<bool>,
}

#[derive(Serialize)]
struct StatusView {
    kind: &'static str,
    text: String,
    error: Option<String>,
    progress: Option<u8>,
}

#[derive(Serialize)]
struct ProfileView<'a> {
    name: String,
    program: Option<&'a str>,
    /// Drawn small in the list of profiles.
    lighting: Option<&'a Lighting>,
    paint: &'a Paint,
}

/// The steps stay out of the general view. Only a macro that is opened for editing is sent whole.
#[derive(Serialize)]
struct MacroView<'a> {
    name: &'a str,
    playback: Playback,
    length: usize,
}

impl<'a> View<'a> {
    pub fn new(c: &'a Config, s: &Surroundings<'a>) -> View<'a> {
        let p = c.current();
        let macro_view =
            |m: &'a Macro| MacroView { name: &m.name, playback: m.playback, length: m.steps.len() };
        View {
            status: StatusView {
                kind: match s.status.state {
                    State::Starting => "starting",
                    State::Connected => "connected",
                    State::StandingBy => "standby",
                    State::Unavailable(_) => "missing",
                },
                text: headline(&s.status.state),
                error: s.status.error.clone(),
                progress: s.status.progress,
            },
            profile: c.profile,
            profiles: (1..=5)
                .zip(&c.profiles)
                .map(|(n, p)| ProfileView {
                    name: profile_name(c, n),
                    program: p.program.as_deref(),
                    lighting: p.lighting.as_ref(),
                    paint: &p.paint,
                })
                .collect(),
            lighting: p.lighting.as_ref(),
            paint: &p.paint,
            keys: &p.keys,
            found: c.places.keys().map(String::as_str).collect(),
            learning: s.learning,
            macros: c.macros.iter().map(macro_view).collect(),
            colors: &c.colors,
            lights_on: s.lights_on,
            dial: c.dial,
            dashes: c.dashes.view(),
            shapes: s.shapes,
            face: s.status.face,
            dock: s.status.dock.as_ref(),
            habits: c.habits,
            game: c.game,
            indicators: c.indicators,
            pictures: (0..=DIAL_SCREEN)
                .map(|screen| place(screen, c.profile))
                // The figures are where the dial's own picture was.
                .map(|place| {
                    let there = place != Place::Dial || s.shapes != Some(true);
                    picture::kept(&picture::file(s.pictures, place)).filter(|_| there)
                })
                .collect(),
            startup: s.startup,
            claude: s.claude,
        }
    }
}

/// What a profile is called: its own name, or its number.
pub fn profile_name(c: &Config, profile: u8) -> String {
    let name = &c.profiles[profile as usize - 1].name;
    if name.is_empty() { format!("Profile {profile}") } else { name.clone() }
}

/// One line on how things are, for the window, the menu and the icon's tooltip.
pub fn headline(s: &State) -> String {
    match s {
        State::Starting => "Looking for the keyboard".into(),
        State::Connected => "Connected".into(),
        State::StandingBy => "Standing by while Base Camp runs".into(),
        State::Unavailable(why) => why.clone(),
    }
}

/// The lists that never change, for the page to build itself from.
fn data() -> serde_json::Value {
    let effect = |e: Effect| json!({ "id": e, "name": e.name(), "live": e.live() });
    json!({
        "keys": *layout::KEYS,
        "displayKeys": layout::DISPLAY_KEYS,
        "dockKeys": layout::DOCK_KEYS,
        "width": layout::WIDTH,
        "height": layout::HEIGHT,
        "effects": Effect::ALL.map(effect),
        "keyEffects": KEY_EFFECTS.map(effect),
        "functions": catalogue::FUNCTIONS,
        "savers": catalogue::SAVERS,
        "presets": catalogue::PRESETS,
        "tasks": actions::TASKS,
        "obs": obs::REQUESTS,
        "dashes": dash::facts(),
    })
}

/// The parts of the page's script, in the order they run.
const SCRIPTS: [&str; 20] = [
    include_str!("../ui/frames.js"),
    include_str!("../ui/light.js"),
    include_str!("../ui/app.js"),
    include_str!("../ui/controls.js"),
    include_str!("../ui/keyboard.js"),
    include_str!("../ui/mixer.js"),
    include_str!("../ui/lighting.js"),
    include_str!("../ui/picture.js"),
    include_str!("../ui/acts.js"),
    include_str!("../ui/keys.js"),
    include_str!("../ui/macros.js"),
    include_str!("../ui/dash.js"),
    include_str!("../ui/face.js"),
    include_str!("../ui/dashes.js"),
    include_str!("../ui/arrange.js"),
    include_str!("../ui/draft.js"),
    include_str!("../ui/dial.js"),
    include_str!("../ui/signals.js"),
    include_str!("../ui/sheets.js"),
    include_str!("../ui/start.js"),
];

/// The whole page as one document.
pub fn page() -> String {
    let scripts: String = SCRIPTS.iter().map(|s| format!("<script>{s}</script>\n")).collect();
    include_str!("../ui/index.html")
        .replace("/*STYLE*/", include_str!("../ui/style.css"))
        .replace("/*DATA*/", &data().to_string())
        .replace("<!--SCRIPTS-->", &scripts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Step;

    #[test]
    fn the_view_has_the_names_the_page_reads_and_no_macro_steps() {
        let step = Step { key: 31, page: 0, action: 2, delay_ms: 5 };
        let mut c = Config {
            profile: 2,
            macros: vec![Macro { name: "A".into(), playback: Playback::WhileHeld, steps: vec![step] }],
            ..Config::default()
        };
        c.current_mut().keys.insert("D2".into(), KeyAction::Function(195));
        c.profiles[0].name = "Work".into();
        c.places.insert("KeyA".into(), (4, 1));
        let status = Status::default();
        let s = Surroundings {
            status: &status,
            pictures: Path::new("nowhere"),
            startup: true,
            claude: Some(true),
            lights_on: true,
            learning: None,
            shapes: Some(false),
        };
        let v = serde_json::to_value(View::new(&c, &s)).unwrap();
        assert_eq!(v["status"]["kind"], "starting");
        assert_eq!(v["keys"]["D2"]["function"], 195);
        assert_eq!(v["macros"][0]["playback"], "whileheld");
        assert_eq!(v["macros"][0]["length"], 1);
        assert_eq!(
            (&v["profiles"][0]["name"], &v["profiles"][1]["name"]),
            (&json!("Work"), &json!("Profile 2"))
        );
        assert!(v["profiles"][4]["lighting"].is_null() && v["profiles"][4]["paint"]["keys"].is_object());
        assert_eq!(v["found"][0], "KeyA");
        assert_eq!(v["lightsOn"], true);
        assert_eq!((&v["claude"], &v["habits"]["show_comfy"]), (&json!(true), &json!(true)));
        assert_eq!(v["pictures"].as_array().unwrap().len(), 5);
        assert_eq!((&v["shapes"], &v["dashes"]["shape"]), (&json!(false), &json!("Smiley")));
        assert_eq!(
            (&v["dashes"]["looks"][3]["name"], &v["dashes"]["free"]),
            (&json!("Processor"), &json!(117))
        );
        assert!(!v.to_string().contains("steps") && !v.to_string().contains("delay"));
    }

    #[test]
    fn the_page_is_complete() {
        let p = page();
        for mark in ["/*STYLE*/", "/*DATA*/", "<!--SCRIPTS-->", "http://", "https://"] {
            assert!(!p.contains(mark), "{mark}");
        }
        assert_eq!(p.matches("</script>").count(), SCRIPTS.len() + 1, "nothing may end a script early");
    }

    #[test]
    fn the_lists_have_the_shape_the_page_reads() {
        let d = data();
        assert_eq!(d["keys"][0]["code"], "Escape");
        assert_eq!(d["effects"][8]["id"], "custom");
        assert_eq!(d["effects"][9]["live"], true);
        assert_eq!(d["tasks"][0], json!(["lock", "Lock the PC"]));
        assert_eq!(d["presets"][0][1][0], json!(["Undo", "KeyZ", 1]));
        assert_eq!(d["dashes"]["shares"][0], json!(["cpu", "Processor"]));
        assert_eq!(d["dashes"]["sample"].as_str().unwrap().len(), 2 * 0x100);
        assert_eq!(d["obs"][3], json!(["scene", "Show a scene", true]));
    }
}
