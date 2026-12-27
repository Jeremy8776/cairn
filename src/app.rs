//! The program behind the tray icon and the window: it owns the settings, passes choices to the
//! worker and keeps both faces showing the same thing.
//!
//! What the window asks for is answered in [`answers`]. What the keyboard, the PC and the clock
//! bring about is dealt with here.

mod answers;
mod profiles;
mod shapes;

use crate::actions::{Act, Handed, Hands, Task};
use crate::config::{self, Config, KeyAction};
use crate::flash::{self, Flash};
use crate::menu::{self, Command};
use crate::news::claude;
use crate::presence::{self, Switcher};
use crate::protocol::{Effect, Lighting};
use crate::request::Request;
use crate::ui::{self, Surroundings};
use crate::watch::{self, Watched};
use crate::window::Window;
use crate::worker::{self, Event, Figures, Setup, State, Status, Worker};
use crate::{dialogs, registry};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use tray_icon::TrayIcon;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};
use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_APP};

type Outcome = Result<(), String>;

/// How often to look at the program in front and at Caps Lock.
const LOOK: Duration = Duration::from_millis(400);
/// How much one press changes the brightness, in percent.
const BRIGHTNESS_STEP: i16 = 20;

pub struct App {
    path: PathBuf,
    config: Config,
    flash: Flash,
    worker: Worker,
    hands: Hands,
    handed: Receiver<Handed>,
    tray: TrayIcon,
    window: Option<Window>,
    post: Sender<String>,
    inbox: Receiver<String>,
    switcher: Switcher,
    looked: Instant,
    caps_lock: bool,
    /// Switched by hand, and not kept.
    lights_on: bool,
    learning: Option<String>,
    /// What the menu and the window show now, so each is only touched when something changed.
    menu: Option<menu::View>,
    status: Option<Status>,
    figures: Figures,
}

/// Has the message loop come round. The message may get lost while a menu is open, and then the
/// loop's own timer brings it round a little later.
fn waker() -> impl Fn() + Send + 'static {
    let thread = unsafe { GetCurrentThreadId() };
    move || drop(unsafe { PostThreadMessageW(thread, WM_APP, WPARAM(0), LPARAM(0)) })
}

impl App {
    /// Must be called on the thread with the message loop.
    pub fn new(path: PathBuf, mut config: Config, tray: TrayIcon) -> App {
        let (post, inbox) = channel();
        let (hand, handed) = channel();
        let wake = waker();
        let hands = Hands::start(move |h| {
            let _ = hand.send(h);
            wake();
        });
        let flash = Flash::load(&path.with_file_name(flash::FILE));
        config.dashes.films = flash.films() == Some(true);
        let setup = Setup {
            profile: config.profile,
            look: look(&config),
            dial: config.dial,
            dashes: config.dashes.to_show(),
            habits: config.habits,
            watched: watched(&config),
        };
        App {
            worker: Worker::start(setup, waker()),
            path,
            config,
            flash,
            hands,
            handed,
            tray,
            window: None,
            post,
            inbox,
            switcher: Switcher::default(),
            looked: Instant::now(),
            caps_lock: false,
            lights_on: true,
            learning: None,
            menu: None,
            status: None,
            figures: Figures::default(),
        }
    }

    pub fn open_window(&mut self) {
        if let Some(w) = &self.window {
            return w.bring_forward();
        }
        let data = self.beside("webview");
        match Window::open(ui::page(), &data, registry::dark_mode(), self.post.clone()) {
            Ok(w) => {
                w.bring_forward();
                self.window = Some(w);
            }
            Err(e) => dialogs::problem(None, &e),
        }
    }

    /// Takes in everything new since the last call. Run it after every Windows message.
    pub fn catch_up(&mut self) {
        while let Ok(text) = self.inbox.try_recv() {
            match Request::parse(&text) {
                // One comes with every step of a drag, and nothing changes, so no new view for it.
                Some(Request::Draft { old, look }) => {
                    self.call("drafted", &self.config.dashes.draft(old.as_deref(), &look));
                }
                Some(r) => {
                    let outcome = self.answer(r);
                    self.report(outcome);
                }
                None => {}
            }
        }
        while let Ok(e) = self.worker.events.try_recv() {
            self.happened(e);
        }
        while let Ok(h) = self.handed.try_recv() {
            let outcome = match h {
                Handed::Act(a) => self.act(a),
                Handed::Problem(e) => Err(e),
            };
            self.report(outcome);
        }
        if self.looked.elapsed() >= LOOK {
            self.looked = Instant::now();
            self.look_around();
        }
        if self.window.as_ref().is_some_and(Window::close_requested) {
            self.window = None;
            self.stop_learning();
        }
        self.refresh();
    }

    /// Gives the keyboard back its stored lighting. The program ends after this.
    pub fn quit(&mut self) {
        self.window = None;
        self.worker.stop();
    }

    // ---- Things that happen ------------------------------------------------------------------

    fn happened(&mut self, e: Event) {
        match e {
            Event::Pressed(acts) => self.hands.run(acts),
            Event::Profile(profile) => {
                self.config.profile = profile;
                self.worker.send(worker::Request::Adopt { profile, look: look(&self.config) });
                self.watch();
                let outcome = self.save();
                self.report(outcome);
            }
            Event::Learnt { code, place } => {
                let outcome = self.learnt(code, place);
                self.report(outcome);
            }
            Event::Shapes => {
                let outcome = self.shapes_there();
                self.report(outcome);
            }
        }
    }

    fn learnt(&mut self, code: String, place: watch::Place) -> Outcome {
        self.learning = None;
        if crate::layout::DISPLAY_KEYS.iter().any(|k| watch::known_place(k.0) == Some(place)) {
            return Err("That was a display key. Choose the key again and press the one you chose.".into());
        }
        // A place belongs to one key. The latest answer counts, in case an earlier one was wrong.
        self.config.places.retain(|_, p| *p != place);
        self.config.places.insert(code, place);
        self.watch();
        self.save()
    }

    fn stop_learning(&mut self) {
        if self.learning.take().is_some() {
            self.worker.send(worker::Request::Learn(None));
        }
    }

    /// Notices what Windows does not tell by itself.
    fn look_around(&mut self) {
        let caps_lock = unsafe { GetKeyState(VK_CAPITAL.0.into()) } & 1 != 0;
        if caps_lock != self.caps_lock {
            self.caps_lock = caps_lock;
            self.worker.send(worker::Request::CapsLock(caps_lock));
        }
        let status = self.worker.status();
        if status.state != State::Connected || status.progress.is_some() {
            return;
        }
        let programs = std::array::from_fn(|n| self.config.profiles[n].program.clone());
        let front = presence::program_in_front();
        let outcome = match self.switcher.next(self.config.profile, front.as_deref(), &programs) {
            Some(profile) => self.switch_profile(profile),
            None if status.profile == Some(self.config.profile) => self.send_unsent(),
            None => return,
        };
        if outcome.is_err() {
            self.report(outcome);
        }
    }

    /// Something a key asked for that belongs to Cairn itself.
    fn act(&mut self, a: Act) -> Outcome {
        match a {
            Act::Profile(p) => self.switch_profile(p),
            Act::Timer(minutes) => {
                let running = self.worker.figures().timer.is_some();
                self.worker.send(worker::Request::Timer((!running).then_some(minutes)));
                Ok(())
            }
            Act::Do(Task::Lights) => self.lights(!self.lights_on),
            Act::Do(Task::Brighter) => self.brightness(BRIGHTNESS_STEP),
            Act::Do(Task::Dimmer) => self.brightness(-BRIGHTNESS_STEP),
            Act::Do(Task::NextEffect) => {
                let now = self.config.current().lighting.as_ref().map(|l| l.effect);
                self.effect(effect_after(now))
            }
            Act::Do(Task::OpenCairn) => {
                self.open_window();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    // ---- Showing it --------------------------------------------------------------------------

    fn refresh(&mut self) {
        let status = self.worker.status();
        let busy = status.progress.is_some();
        let headline = if busy {
            "Sending to the keyboard, do not unplug it".into()
        } else {
            ui::headline(&status.state)
        };
        let view = menu::View {
            headline,
            state: status.state.clone(),
            busy,
            effect: self.config.current().lighting.as_ref().map(|l| l.effect),
            profile: self.config.profile,
            profiles: std::array::from_fn(|n| ui::profile_name(&self.config, n as u8 + 1)),
            lights_on: self.lights_on,
        };
        if self.menu.as_ref() != Some(&view) {
            if let Ok(m) = menu::build(&view) {
                self.tray.set_menu(Some(Box::new(m)));
            }
            // Windows cuts tooltips at 127 characters.
            let tip: String = format!("Cairn: {}", view.headline).chars().take(120).collect();
            let _ = self.tray.set_tooltip(Some(tip));
            self.menu = Some(view);
        }
        let Some(w) = &self.window else { return };
        if self.status.as_ref() != Some(&status) {
            let s = Surroundings {
                status: &status,
                pictures: &self.beside("pictures"),
                startup: registry::starts_with_windows(),
                claude: claude::installed().then(claude::listening),
                lights_on: self.lights_on,
                learning: self.learning.as_deref(),
                shapes: self.flash.films(),
            };
            w.call("show", &ui::View::new(&self.config, &s));
            self.status = Some(status);
        }
        let figures = self.worker.figures();
        if self.figures != figures {
            w.call("figures", &figures);
            self.figures = figures;
        }
    }

    /// Shows a problem, and has the window drawn again so that it never shows a choice that failed.
    fn report(&mut self, outcome: Outcome) {
        if let Err(e) = outcome {
            dialogs::problem(self.owner(), &e);
        }
        self.status = None;
    }

    /// Carries out a menu entry. Quitting is up to the caller.
    pub fn choose(&mut self, c: Command) {
        let outcome = match c {
            Command::Open => {
                self.open_window();
                Ok(())
            }
            Command::Effect(e) => self.effect(e),
            Command::Profile(p) => self.switch_profile(p),
            Command::Lights => self.lights(!self.lights_on),
            Command::Quit => Ok(()),
        };
        self.report(outcome);
    }

    // ---- Shared by the window, the menu and the keys -----------------------------------------

    fn light(&mut self, l: Lighting) -> Outcome {
        self.config.current_mut().lighting = Some(l);
        self.worker.send(worker::Request::Look(look(&self.config)));
        self.save()
    }

    fn effect(&mut self, effect: Effect) -> Outcome {
        self.light(Lighting { effect, ..self.config.current().lighting.clone().unwrap_or_default() })
    }

    fn brightness(&mut self, by: i16) -> Outcome {
        let l = self.config.current().lighting.clone().unwrap_or_default();
        let brightness = (i16::from(l.brightness) + by).clamp(BRIGHTNESS_STEP, 100) as u8;
        if brightness == l.brightness { Ok(()) } else { self.light(Lighting { brightness, ..l }) }
    }

    fn lights(&mut self, on: bool) -> Outcome {
        self.lights_on = on;
        self.worker.send(worker::Request::Lights(on));
        Ok(())
    }

    /// Tells the worker which keys to look out for.
    fn watch(&self) {
        self.worker.send(worker::Request::Watch(watched(&self.config)));
    }

    fn save(&self) -> Outcome {
        self.config.save(&self.path)
    }

    fn beside(&self, name: &str) -> PathBuf {
        self.path.with_file_name(name)
    }

    fn owner(&self) -> Option<HWND> {
        self.window.as_ref().map(Window::hwnd)
    }
}

fn look(c: &Config) -> crate::lights::Look {
    let p = c.current();
    crate::lights::Look { lighting: p.lighting.clone(), paint: p.paint.clone() }
}

/// Where a key shows up in the keyboard's reports, if that is known.
fn place_of(c: &Config, code: &str) -> Option<watch::Place> {
    watch::known_place(code).or_else(|| c.places.get(code).copied())
}

/// The keys of the profile in use that do something on the PC and can be recognised.
fn watched(c: &Config) -> Vec<Watched> {
    c.current()
        .keys
        .iter()
        .filter_map(|(code, action)| {
            let KeyAction::Pc(a) = action else { return None };
            let place = place_of(c, code)?;
            Some(Watched { place, tap: a.tap.clone(), hold: a.hold.clone(), on_release: a.on_release })
        })
        .collect()
}

/// The next effect for a key that goes through them. Off is left out, because there is a key action
/// for that, and so are single colours, which are dark until some are painted.
fn effect_after(now: Option<Effect>) -> Effect {
    let round: Vec<Effect> =
        Effect::ALL.into_iter().filter(|e| !matches!(e, Effect::Off | Effect::Custom)).collect();
    let at = now.and_then(|now| round.iter().position(|e| *e == now));
    round[at.map_or(0, |n| (n + 1) % round.len())]
}

/// Reads the settings, or explains why it cannot.
pub fn settings() -> Option<(PathBuf, Config)> {
    let path = config::path();
    match Config::load(&path) {
        Ok(c) => Some((path, c)),
        Err(e) => {
            dialogs::problem(None, &format!("The settings file cannot be read, so Cairn stops here.\n\n{e}"));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PcAction;

    #[test]
    fn effects_go_round() {
        assert_eq!(effect_after(None), Effect::Static);
        assert_eq!(effect_after(Some(Effect::Yeti)), Effect::Rainbow);
        assert_eq!(effect_after(Some(Effect::Load)), Effect::Static);
    }

    #[test]
    fn only_keys_that_can_be_recognised_are_watched() {
        let mut c = Config::default();
        let pc = KeyAction::Pc(PcAction { tap: vec![Act::Do(Task::Lock)], ..PcAction::default() });
        for code in ["D1", "KeyA", "KeyB"] {
            c.current_mut().keys.insert(code.into(), pc.clone());
        }
        c.current_mut().keys.insert("D2".into(), KeyAction::Function(195));
        c.places.insert("KeyA".into(), (4, 2));
        let places: Vec<_> = watched(&c).iter().map(|w| w.place).collect();
        assert_eq!(places, [(42, 1), (4, 2)]);
    }
}
