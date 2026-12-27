//! Opens the window with made-up settings and prints what the page sends. It does not touch the
//! keyboard or your settings, so the design can be worked on by itself.
//!
//!     cargo run --example window            look at it, then close it
//!     cargo run --example window -- check   try and measure everything at several sizes, out of sight
//!     cargo run --example window -- check 2 the same at one of the four sizes, 0 to 3, to run them side by side
//!     cargo run --example window -- page F  write the page to the file F, to take pictures of it with a browser
//!
//! The check also names every request in `src/request.rs` that the page never sent.

use cairn::actions::{Act, Task};
use cairn::config::{Config, KeyAction, Macro, PcAction};
use cairn::dash::{self, looks::Looks};
use cairn::protocol::{Dock, Lighting, Playback, Step};
use cairn::request::Request;
use cairn::stats::Sample;
use cairn::worker::{Figures, State, Status};
use cairn::{registry, ui, window::Window};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Goes through the page the way a person would. It posts one line for each size: page errors, and
/// anything cut off or lying outside the window.
const CHECK: &str = include_str!("window-check.js");

fn settings() -> Config {
    let step = |key, action| Step { key, page: 0, action, delay_ms: 20 };
    let mut c = Config {
        macros: vec![Macro {
            name: "Speaker".into(),
            playback: Playback::Once,
            steps: vec![step(31, 2), step(31, 1)],
        }],
        colors: vec![[10, 200, 150]],
        ..Config::default()
    };
    c.dashes.own.push(serde_json::from_str(include_str!("own-dash.json")).unwrap());
    let p = c.current_mut();
    p.lighting = Some(Lighting::default());
    p.program = Some(r"C:\Program Files\A program with a rather long name\Photoshop.exe".into());
    let tap = vec![Act::Open(r"C:\Windows\notepad.exe".into()), Act::Wait(500), Act::Type("Hello".into())];
    let hold = vec![Act::Do(Task::Lock)];
    let lost = PcAction { tap: hold.clone(), ..PcAction::default() };
    let keys = [
        ("D1", KeyAction::Macro("Speaker".into())),
        ("D2", KeyAction::Function(195)),
        ("D4", KeyAction::Pc(PcAction { tap, hold, on_release: false })),
        ("KeyA", KeyAction::Shortcut { code: "KeyC".into(), modifiers: 3 }),
        ("CapsLock", KeyAction::Key("Escape".into())),
        ("KeyP", KeyAction::Pc(lost)),
    ];
    p.keys = keys.map(|(k, a)| (k.to_string(), a)).into();
    c
}

fn connected() -> Status {
    Status {
        state: State::Connected,
        error: Some("An example of a problem.".into()),
        dock: Some(Dock::read(&std::array::from_fn(|i| i as u8 + 1))),
        ..Status::default()
    }
}

/// The figures of a PC that is busy, with the dashes that go with them.
fn figures() -> Figures {
    let sample = Sample { cpu: 50, gpu: 47, ram: 62, disk: 30, network: 32 };
    Figures { sample: Some(sample), volume: Some(54), dash: Some(dash::sample()), ..Figures::default() }
}

/// As much of the program's own answer as the page needs to go on. Returns whether to show it.
fn answer(r: Request, c: &mut Config, s: &mut Status) -> bool {
    match r {
        Request::Lighting { lighting } => c.current_mut().lighting = Some(lighting),
        Request::Paint { paint } => c.current_mut().paint = paint,
        Request::Key { key, action } => drop(c.current_mut().keys.insert(key, action)),
        Request::Rename { name } => c.current_mut().name = name,
        Request::Colors { colors } => c.colors = colors,
        Request::Profile { profile } => c.profile = profile,
        Request::Habits { habits } => c.habits = habits,
        Request::Dial { dial } => c.dial = dial,
        Request::Dashes { dashes } => {
            let dashes = Looks { films: c.dashes.films, ..dashes };
            match dashes.check() {
                Ok(_) => c.dashes = dashes,
                Err(e) => println!("REFUSED {e}"),
            }
        }
        // The dial has the figures at once, and the dash with them.
        Request::Shapes => {
            c.dashes.films = true;
            c.dashes.spin();
        }
        Request::Game { game } => c.game = game,
        Request::Indicators { on } => c.indicators = on,
        Request::Face { face } => s.face = face,
        Request::Dock { dock } => s.dock = Some(dock),
        Request::SaveMacro { old, content } => {
            c.macros.retain(|m| Some(&m.name) != old.as_ref());
            c.macros.push(content);
        }
        Request::DeleteMacro { name } => c.macros.retain(|m| m.name != name),
        Request::Ready => {}
        _ => return false,
    }
    true
}

/// The names of all requests, which serde lists when it is given one it does not know.
fn all_requests() -> BTreeSet<String> {
    let e = serde_json::from_str::<Request>(r#"{"do":"?"}"#).unwrap_err().to_string();
    e.split('`').skip(3).step_by(2).map(String::from).collect()
}

/// How the program is doing in this example.
fn around(status: &Status, films: bool) -> ui::Surroundings<'_> {
    ui::Surroundings {
        status,
        pictures: Path::new("app/pictures"),
        startup: true,
        claude: Some(false),
        lights_on: true,
        learning: None,
        shapes: Some(films),
    }
}

/// The page with everything in it, for a browser. It runs what stands behind the # of its address, and knows
/// the answers about the dashes there are, as long as they are not changed.
fn page_for_pictures() -> String {
    let (mut config, status) = (settings(), Status { error: None, ..connected() });
    config.dashes.films = true;
    let view = serde_json::to_value(ui::View::new(&config, &around(&status, true))).unwrap();
    let answer = |l: &serde_json::Value| {
        let name = l["name"].as_str().unwrap();
        let old = l["own"].as_bool().unwrap().then_some(name);
        let look = serde_json::from_value(l.clone()).unwrap();
        (name.to_string(), serde_json::to_value(config.dashes.draft(old, &look)).unwrap())
    };
    let answers: serde_json::Map<_, _> =
        view["dashes"]["looks"].as_array().unwrap().iter().map(answer).collect();
    let ipc = "<script>window.ipc = { postMessage(text) { const r = JSON.parse(text);
        if (r.do === 'draft') setTimeout(() => cairn.drafted(ANSWERS[r.look.name])); } };</script><script>";
    let last = format!(
        "<script>cairn.show({view}); cairn.figures({}); eval(decodeURIComponent(location.hash.slice(1)));</script></body>",
        serde_json::to_string(&figures()).unwrap()
    );
    ui::page()
        .replacen("<script>", &ipc.replace("ANSWERS", &serde_json::Value::from(answers).to_string()), 1)
        .replace("script-src 'unsafe-inline'", "script-src 'unsafe-inline' 'unsafe-eval'")
        .replace("</body>", &last)
}

fn main() {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("page") {
        let file = args.next().expect("the file to write");
        return std::fs::write(file, page_for_pictures()).unwrap();
    }
    let check = std::env::args().any(|a| a == "check");
    let only = std::env::args().next_back().and_then(|a| a.parse::<usize>().ok());
    let (post, inbox) = channel();
    let data = std::env::temp_dir().join(format!("cairn-window-example{}", only.unwrap_or(9)));
    let page = ui::page().replacen(
        "<script>",
        "<script>addEventListener('error', (e) => window.ipc.postMessage('ERROR ' + e.message + ' ' + e.lineno));</script><script>",
        1,
    );
    let page = page.replace("script-src 'unsafe-inline'", "script-src 'unsafe-inline' 'unsafe-eval'");
    let w = Window::open(page, &data, registry::dark_mode(), post).unwrap();
    let mut config = settings();
    let mut status = connected();
    let show = |config: &Config, status: &Status| {
        w.call("show", &ui::View::new(config, &around(status, config.dashes.films)));
    };
    let place = |wide, high| unsafe {
        // Far away from every screen, and without taking the keyboard from whoever is typing.
        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        SetWindowPos(w.hwnd(), None, -20000, -20000, wide, high, flags).unwrap();
    };
    if check {
        place(1120, 860)
    } else {
        w.bring_forward()
    }
    let mut sizes = vec![(1120, 860), (880, 700), (1500, 950), (1900, 760)];
    if let Some(n) = only {
        sizes = vec![sizes[n]];
    }
    let (mut next, mut due) = (0, None);
    let mut unasked = all_requests();
    println!("{} requests to try", unasked.len());
    let started = Instant::now();
    unsafe {
        SetTimer(None, 0, 100, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() && !w.close_requested() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
            while let Ok(text) = inbox.try_recv() {
                let request = Request::parse(&text);
                let known = request.is_some();
                let other = text.starts_with("CHECK") || text.starts_with("ERROR");
                println!(
                    "{}{}",
                    if known || other { "" } else { "NOT UNDERSTOOD " },
                    text.chars().take(if other { usize::MAX } else { 1500 }).collect::<String>()
                );
                if check && text.starts_with("ERROR") {
                    return;
                }
                if known && let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                    unasked.remove(v["do"].as_str().unwrap_or_default());
                }
                if let Some(Request::OpenMacro { name }) = &request {
                    config.macros.iter().filter(|m| m.name == *name).for_each(|m| w.call("macro", m));
                }
                if let Some(Request::Draft { old, look }) = &request {
                    w.call("drafted", &config.dashes.draft(old.as_deref(), look));
                }
                if request.is_some_and(|r| answer(r, &mut config, &mut status)) {
                    show(&config, &status);
                }
                if text.contains(r#""ready""#) {
                    w.call("figures", &figures());
                }
                if check && (text.contains(r#""ready""#) || text.starts_with("CHECK")) {
                    let Some((wide, high)) = sizes.get(next) else {
                        return println!("NEVER ASKED FOR: {unasked:?}");
                    };
                    next += 1;
                    (config, status) = (settings(), connected());
                    show(&config, &status);
                    place(*wide, *high);
                    due = Some(Instant::now() + Duration::from_millis(500));
                }
            }
            if due.is_some_and(|d| Instant::now() > d) {
                due = None;
                let mut r = RECT::default();
                GetClientRect(w.hwnd(), &mut r).unwrap();
                w.page().evaluate_script(&format!("window.wanted = {}; {CHECK}", r.right)).unwrap();
            }
            if check && started.elapsed() > Duration::from_secs(120) {
                return println!("The page did not answer");
            }
        }
    }
}
