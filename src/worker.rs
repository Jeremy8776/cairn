//! The background thread. It alone talks to the keyboard: it feeds the dial, draws live lighting,
//! notices keys with a PC action, and carries out what the window and the menu ask for.
//!
//! It writes nothing that lasts unless the user picked something. While Base Camp runs it lets
//! go of the keyboard completely.

mod messages;

use crate::config::Dial;
use crate::dash::film;
use crate::device::{Error, Keyboard, Result};
use crate::edges::Edges;
use crate::feed::Feed;
pub use crate::feed::Figures;
use crate::hints::Hints;
use crate::lights::{Lights, Look};
use crate::live::{Readings, Signals};
use crate::news::News;
use crate::protocol as p;
use crate::timer::Timer;
use crate::watch::Watcher;
use crate::{input, picture, presence, programs};
pub use messages::*;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Shared {
    status: Mutex<Status>,
    figures: Mutex<Figures>,
}

pub struct Worker {
    requests: Sender<Request>,
    pub events: Receiver<Event>,
    shared: Arc<Shared>,
}

impl Worker {
    /// `wake` is called after every event, so that whoever takes them does so at once.
    pub fn start(setup: Setup, wake: impl Fn() + Send + 'static) -> Worker {
        let (requests, rx) = channel();
        let (events_out, events) = channel();
        let shared = Arc::new(Shared::default());
        let to = shared.clone();
        std::thread::spawn(move || Job::new(setup, rx, events_out, Box::new(wake), to).run());
        Worker { requests, events, shared }
    }

    pub fn send(&self, r: Request) {
        // The thread only ends with the program.
        let _ = self.requests.send(r);
    }

    /// Gives the keyboard back its stored lighting before the program ends.
    pub fn stop(&self) {
        let (done, wait) = channel();
        self.send(Request::Stop(done));
        let _ = wait.recv_timeout(Duration::from_secs(4));
    }

    pub fn status(&self) -> Status {
        self.shared.status.lock().unwrap().clone()
    }

    pub fn figures(&self) -> Figures {
        *self.shared.figures.lock().unwrap()
    }
}

/// The thread's side of [`Worker`].
struct Job {
    setup: Setup,
    rx: Receiver<Request>,
    events: Sender<Event>,
    wake: Box<dyn Fn() + Send>,
    shared: Arc<Shared>,
    watcher: Watcher,
    learning: Option<String>,
    timer: Option<Timer>,
    news: News,
    hints: Hints,
    signals: Signals,
    readings: Readings,
    /// What the readings are heading for, so that live bars glide instead of jumping.
    target: Readings,
    edges: Edges,
    /// Switched off by hand, and off because nobody is there.
    lights_out: bool,
    resting: bool,
}

impl Job {
    fn new(
        setup: Setup,
        rx: Receiver<Request>,
        events: Sender<Event>,
        wake: Box<dyn Fn() + Send>,
        shared: Arc<Shared>,
    ) -> Job {
        Job {
            watcher: Watcher::new(setup.watched.clone()),
            news: News::start(setup.habits),
            hints: Hints::default(),
            setup,
            rx,
            events,
            wake,
            shared,
            learning: None,
            timer: None,
            signals: Signals::default(),
            readings: Readings::default(),
            target: Readings::default(),
            edges: Edges::default(),
            lights_out: false,
            resting: false,
        }
    }

    fn run(mut self) {
        let mut feed = Feed::new();
        loop {
            let state = if programs::base_camp_runs() {
                State::StandingBy
            } else {
                match Keyboard::open() {
                    Ok(mut kb) => {
                        // An error means the connection was lost, which the next round sees too.
                        let _ = self.session(&mut kb, &mut feed);
                        *self.shared.figures.lock().unwrap() = Figures::default();
                        // Look again at once: Base Camp may have started, or the cable came out.
                        continue;
                    }
                    Err(e) => State::Unavailable(e.to_string()),
                }
            };
            self.status().state = state;
            if !self.wait_without_keyboard() {
                return;
            }
        }
    }

    /// Answers requests for two quiet seconds. Returns false when the program has ended.
    fn wait_without_keyboard(&mut self) -> bool {
        loop {
            match self.rx.recv_timeout(Duration::from_secs(2)) {
                Ok(r) => {
                    if let Some(r) = self.settle(r) {
                        // A profile or look still counts for when the keyboard is back.
                        match r {
                            Request::Look(look) => self.setup.look = look,
                            Request::Profile { profile, look } => {
                                (self.setup.profile, self.setup.look) = (profile, look);
                            }
                            _ => {}
                        }
                        self.finish(Err(Error::NotFound));
                    }
                }
                Err(RecvTimeoutError::Timeout) => return true,
                Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
    }

    fn status(&self) -> MutexGuard<'_, Status> {
        self.shared.status.lock().unwrap()
    }

    fn tell(&self, e: Event) {
        // The app only stops listening when the program ends.
        let _ = self.events.send(e);
        (self.wake)();
    }

    fn finish(&self, result: Result<()>) {
        let mut s = self.status();
        s.finished += 1;
        s.progress = None;
        s.error = result.err().map(|e| e.to_string());
    }

    /// Deals with requests that need no keyboard, and hands back the ones that do.
    fn settle(&mut self, r: Request) -> Option<Request> {
        match r {
            Request::Dial(d) => self.setup.dial = d,
            Request::Dashes(dashes) => self.setup.dashes = dashes,
            Request::Habits(h) => {
                self.setup.habits = h;
                self.news.set(h);
            }
            Request::Demo => self.news.demo(),
            Request::CapsLock(on) => self.signals.caps_lock = on,
            Request::Watch(keys) => self.watcher.set_keys(keys),
            Request::Learn(code) => self.learning = code,
            Request::Timer(minutes) => self.timer = minutes.map(|m| Timer::new(m, Instant::now())),
            Request::Stop(done) => drop(done.send(())),
            r => return Some(r),
        }
        None
    }

    /// Runs until the connection is lost or Base Camp starts.
    fn session(&mut self, kb: &mut Keyboard, feed: &mut Feed) -> Result<()> {
        let mut lights = Lights::new(self.setup.profile, self.setup.look.clone());
        let (dock, face) = (kb.dock().ok(), kb.clock_face().unwrap_or_default());
        {
            let mut s = self.status();
            (s.state, s.dock, s.face, s.profile) = (State::Connected, dock, face, None);
        }
        let mut next_tick = Instant::now();
        let (mut misses, mut ticks) = (0, 0u32);
        let mut loudness = None;
        self.watcher = Watcher::new(std::mem::take(&mut self.watcher.keys));
        feed.show(&self.setup.dashes);
        feed.forget();
        loop {
            self.keys(kb, lights.patience().min(feed.patience(self.setup.dial)))?;
            while let Ok(r) = self.rx.try_recv() {
                self.request(kb, &mut lights, feed, r)?;
            }
            let claude = self.news.claude();
            let mut result =
                feed.volume(kb, self.setup.dial).and_then(|()| feed.dashes(kb, self.setup.dial, claude));
            if Instant::now() >= next_tick {
                next_tick = Instant::now() + Duration::from_secs(1);
                ticks += 1;
                // Looking through all programs is the dearest step here, so not every second.
                if ticks.is_multiple_of(5) && programs::base_camp_runs() {
                    return Ok(());
                }
                result = result.and_then(|()| feed.look(kb, self.setup.dial, ticks));
                loudness = feed.sound.loudness();
                result = result.and_then(|()| self.tick(kb, &mut lights, feed));
            }
            if let Some(v) = loudness.as_ref().and_then(|l| l.now()) {
                // Up at once, down slowly, as level meters do.
                self.target.sound = v;
                feed.hear(v);
                self.readings.sound = v.max(self.readings.sound - 0.06);
            }
            result = result.and_then(|()| self.draw(kb, &mut lights));
            feed.count(self.timer.and_then(|t| t.count(Instant::now())));
            *self.shared.figures.lock().unwrap() = feed.sent;
            match result {
                Ok(()) => misses = 0,
                Err(e @ Error::Io(_)) => return Err(e),
                Err(e) if misses >= 5 => return Err(e),
                Err(_) => misses += 1,
            }
        }
    }

    /// Waits for a key report, but not for longer than `wait`.
    fn keys(&mut self, kb: &mut Keyboard, mut wait: Duration) -> Result<()> {
        let hints = self.setup.habits.show_hints && self.hints.waiting(Instant::now());
        if self.watcher.waiting() || hints {
            wait = wait.min(Duration::from_millis(50));
        }
        let mut due = self.watcher.held(Instant::now());
        // Reports can queue up while a command waits for its reply, so take all of them.
        while let Some(r) = kb.next_event(wait)? {
            self.hints.stir(Instant::now());
            let (acts, single) = self.watcher.report(&r, Instant::now());
            match (self.learning.take(), single) {
                (Some(code), Some(place)) => self.tell(Event::Learnt { code, place }),
                (learning, _) => {
                    self.learning = learning;
                    due.extend(acts);
                }
            }
            wait = Duration::ZERO;
        }
        for acts in due {
            self.tell(Event::Pressed(acts));
        }
        Ok(())
    }

    /// Carries out one request. Only a lost connection is an error here; the rest is shown.
    fn request(&mut self, kb: &mut Keyboard, lights: &mut Lights, feed: &mut Feed, r: Request) -> Result<()> {
        if let Request::Stop(done) = r {
            // The program is ending: leave the keyboard as it would be without Cairn.
            let result = lights.set_off(kb, false).and_then(|()| lights.show(kb));
            let _ = done.send(());
            return result.map(|()| std::thread::sleep(Duration::from_secs(5)));
        }
        let dial_before = self.setup.dial;
        let Some(r) = self.settle(r) else {
            if self.setup.dial != dial_before {
                feed.forget();
            }
            feed.show(&self.setup.dashes);
            return Ok(());
        };
        // Only pictures take long enough to be worth showing.
        if matches!(r, Request::Picture { .. } | Request::Shapes) {
            self.status().progress = Some(0);
        }
        let result = self.carry_out(kb, lights, feed, r);
        let lost = matches!(result, Err(Error::Io(_)));
        self.finish(result.clone());
        if lost { result } else { Ok(()) }
    }

    fn carry_out(
        &mut self,
        kb: &mut Keyboard,
        lights: &mut Lights,
        feed: &mut Feed,
        r: Request,
    ) -> Result<()> {
        match r {
            Request::Look(look) => {
                self.setup.look = look.clone();
                lights.store(kb, look)
            }
            Request::Profile { profile, look } => {
                (self.setup.profile, self.setup.look) = (profile, look.clone());
                lights.switch(kb, profile, look)?;
                self.status().profile = Some(profile);
                Ok(())
            }
            Request::Adopt { profile, look } => {
                (self.setup.profile, self.setup.look) = (profile, look.clone());
                lights.adopt(profile, look);
                Ok(())
            }
            Request::Keys(jobs) => {
                // Keys always go to the profile in use, which the dial may have changed just now.
                if kb.profile().is_ok_and(|(now, _)| now != self.setup.profile) {
                    let why = "The keyboard has just changed to another profile, so no key was changed.";
                    return Err(Error::Refused(why.into()));
                }
                jobs.into_iter().try_for_each(|(id, job)| match job {
                    KeyJob::Function(f) => kb.command(&p::set_key_function(id, f)).map(drop),
                    KeyJob::Shortcut { press, modifiers } => {
                        kb.command(&p::set_key_shortcut(id, press, modifiers)).map(drop)
                    }
                    KeyJob::Macro { playback, steps } => kb.commands(&p::set_macro(id, playback, &steps)),
                })
            }
            Request::Picture { place, image, copy } => {
                kb.set_picture(place, &picture::to_rgb565(&image), &mut |percent| {
                    self.status().progress = Some(percent);
                })?;
                // The keyboard already has the picture, so a failed copy only costs the drawing.
                let _ = picture::keep(&image, &copy);
                Ok(())
            }
            Request::Shapes => {
                kb.set_picture(p::Place::Dial, film::STORE, &mut |percent| {
                    self.status().progress = Some(percent);
                })?;
                self.tell(Event::Shapes);
                Ok(())
            }
            Request::Face(face) => {
                self.status().face = face;
                feed.forget();
                // Sent even when Cairn does not keep the clock right, because it was asked for.
                feed.clock(kb, Dial { clock: true, ..self.setup.dial }, face)
            }
            Request::Dock(dock) => {
                kb.set_dock(&dock)?;
                let now = kb.dock()?;
                self.status().dock = Some(now);
                Ok(())
            }
            Request::Game(g) => kb.commands(&p::set_game_mode(g)),
            Request::Indicators(on) => kb.command(&p::set_indicators(on)).map(drop),
            Request::Lights(on) => {
                self.lights_out = !on;
                lights.set_off(kb, !on)
            }
            // `settle` has dealt with these.
            Request::Dial(_)
            | Request::Dashes(_)
            | Request::Habits(_)
            | Request::CapsLock(_)
            | Request::Watch(_)
            | Request::Learn(_)
            | Request::Timer(_)
            | Request::Demo
            | Request::Stop(_) => Ok(()),
        }
    }

    /// Everything that happens once a second.
    fn tick(&mut self, kb: &mut Keyboard, lights: &mut Lights, feed: &mut Feed) -> Result<()> {
        let habits = self.setup.habits;
        let resting = habits.off_when_locked && presence::locked()
            || habits.off_after > 0 && presence::idle_minutes() >= habits.off_after.into();
        if resting != self.resting {
            lights.set_off(kb, resting || self.lights_out)?;
            self.resting = resting;
        }
        self.signals.microphone_off = habits.show_microphone && feed.sound.microphone_off() == Some(true);
        match kb.profile() {
            Ok((profile, _)) => {
                self.status().profile = Some(profile);
                if profile != self.setup.profile {
                    // Changed with the dial or a key. The app answers with the look of that profile.
                    self.setup.profile = profile;
                    lights.adopt(profile, Look::default());
                    self.tell(Event::Profile(profile));
                }
            }
            Err(e @ Error::Io(_)) => return Err(e),
            // Without an answer the profile is taken to be the same, and the dial goes on.
            _ => {}
        }
        let face = self.status().face;
        feed.clock(kb, self.setup.dial, face)?;
        let s = feed.figures(kb, self.setup.dial, face, self.watcher.presses_a_minute(Instant::now()))?;
        self.edges.read(s.cpu, s.gpu);
        let part = |percent: u16| f32::from(percent) / 100.0;
        self.target = Readings {
            cpu: part(s.cpu),
            gpu: part(s.gpu),
            ram: part(s.ram),
            disk: part(s.disk),
            ..self.target
        };
        Ok(())
    }

    fn draw(&mut self, kb: &mut Keyboard, lights: &mut Lights) -> Result<()> {
        let mut signals = self.signals.clone();
        signals.caps_lock &= self.setup.habits.show_caps_lock;
        if self.timer.is_some_and(|t| !t.signal(Instant::now(), &mut signals)) {
            self.timer = None;
        }
        if self.setup.habits.show_load {
            signals.load = self.edges.levels(self.readings.cpu, self.readings.gpu);
        }
        self.news.signal(&mut signals);
        if self.setup.habits.show_hints {
            signals.hint = self.hints.next(input::held(), Instant::now(), presence::program_in_front);
        }
        let glide = |now: &mut f32, to: f32| *now += (to - *now) * 0.12;
        let (now, to) = (&mut self.readings, self.target);
        glide(&mut now.cpu, to.cpu);
        glide(&mut now.gpu, to.gpu);
        glide(&mut now.ram, to.ram);
        glide(&mut now.disk, to.disk);
        lights.draw(kb, &signals, now)
    }
}
