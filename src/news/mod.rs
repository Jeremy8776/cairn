//! News from other programs, shown on the keys: how far a render or a build is, and whether Claude
//! Code is waiting for an answer.
//!
//! Each source runs on its own thread and only writes to one shared [`Board`]. The worker reads it
//! for every frame, so a slow or missing program never holds up the keyboard.

mod builds;
pub mod claude;
mod comfy;
pub mod pipe;

use crate::config::Habits;
use crate::live::{Bar, Signals};
use claude::Waiting;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Where a bar can come from. The first one with something to show wins.
#[derive(Clone, Copy, PartialEq)]
enum Source {
    /// Told with `cairn.exe --status`.
    Told,
    Comfy,
    Build,
}

/// How far something is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Busy {
    Unknown,
    /// 0 to 1.
    Known(f32),
    /// A part of `share` that began at `since` and took `expected` the last time, after `done`.
    Guess {
        done: f32,
        share: f32,
        since: Instant,
        expected: Duration,
    },
}

/// How long the number row flashes at the end.
const ENDING: Duration = Duration::from_secs(4);
/// A script that told how far it was and then went silent is taken to have died.
const SILENCE: Duration = Duration::from_secs(30 * 60);

#[derive(Default)]
struct Board {
    on: Habits,
    busy: [Option<Busy>; 3],
    told: Option<Instant>,
    /// Whether the last thing that ended went well, and when.
    ended: Option<(bool, Instant)>,
    waiting: Waiting,
    demo: Option<Instant>,
}

impl Board {
    fn wants(&self, s: Source) -> bool {
        match s {
            Source::Told => true,
            Source::Comfy => self.on.show_comfy,
            Source::Build => self.on.show_builds,
        }
    }

    fn show(&mut self, s: Source, busy: Option<Busy>) {
        self.busy[s as usize] = busy;
    }

    fn end(&mut self, s: Source, good: bool, now: Instant) {
        self.show(s, None);
        if self.wants(s) {
            self.ended = Some((good, now));
        }
    }

    fn signal(&mut self, now: Instant, s: &mut Signals) {
        (s.bar, s.claude) = (None, None);
        if let Some(start) = self.demo {
            if demo(now.duration_since(start), s) {
                return;
            }
            self.demo = None;
        }
        if self.told.is_some_and(|t| now.duration_since(t) > SILENCE) {
            (self.told, self.busy[Source::Told as usize]) = (None, None);
        }
        s.claude = self.waiting.pulse(now);
        s.bar = match self.ended {
            Some((good, at)) if now.duration_since(at) < ENDING => Some(ending(good, now.duration_since(at))),
            _ => {
                let mut all = [Source::Told, Source::Comfy, Source::Build].into_iter();
                all.find_map(|s| self.busy[s as usize].filter(|_| self.wants(s))).map(|b| bar(b, now))
            }
        };
    }
}

fn ending(good: bool, since: Duration) -> Bar {
    Bar::Ended { good, lit: (since.as_millis() / 300).is_multiple_of(2) }
}

fn bar(b: Busy, now: Instant) -> Bar {
    match b {
        Busy::Unknown => Bar::Moving,
        Busy::Known(f) => Bar::Filled(f),
        Busy::Guess { done, share, since, expected } => {
            let t = now.duration_since(since).as_secs_f32() / expected.as_secs_f32().max(0.1);
            // Past nine tenths it slows down, so that a guess that was too short never looks finished.
            let t = if t < 0.9 { t } else { 1.0 - 0.1 * (-(t - 0.9) * 2.0).exp() };
            Bar::Filled(done + share * t)
        }
    }
}

/// Fourteen seconds that show every light once. Returns false when it is over.
fn demo(since: Duration, s: &mut Signals) -> bool {
    let t = since.as_secs_f32();
    let from = |start: f32| Duration::from_secs_f32(t - start);
    match t {
        t if t < 3.0 => s.bar = Some(Bar::Filled(t / 3.0)),
        t if t < 5.0 => s.bar = Some(ending(true, from(3.0))),
        t if t < 7.0 => s.bar = Some(ending(false, from(5.0))),
        t if t < 11.0 => s.claude = Some(claude::glow(t, true)),
        t if t < 14.0 => s.load = [Some((t - 11.0) / 2.5); 2],
        _ => return false,
    }
    true
}

#[derive(Clone)]
struct Shared(Arc<Mutex<Board>>);

impl Shared {
    fn board(&self) -> MutexGuard<'_, Board> {
        self.0.lock().unwrap()
    }
}

/// The worker's end of it.
pub struct News(Shared);

impl News {
    pub fn start(on: Habits) -> News {
        let shared = Shared(Arc::new(Mutex::new(Board { on, ..Board::default() })));
        for run in [pipe::listen as fn(Shared), comfy::watch, builds::watch] {
            let to = shared.clone();
            std::thread::spawn(move || run(to));
        }
        News(shared)
    }

    pub fn set(&self, on: Habits) {
        self.0.board().on = on;
    }

    pub fn demo(&self) {
        self.0.board().demo = Some(Instant::now());
    }

    /// Whether Claude Code waits, and if so whether it needs an answer.
    pub fn claude(&self) -> Option<bool> {
        self.0.board().waiting.asking(Instant::now())
    }

    /// Puts what there is to show into the signals.
    pub fn signal(&self, s: &mut Signals) {
        self.0.board().signal(Instant::now(), s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(b: &mut Board, at: Instant) -> Option<Bar> {
        let mut s = Signals::default();
        b.signal(at, &mut s);
        s.bar
    }

    #[test]
    fn the_first_source_wins_and_an_end_flashes_over_the_rest() {
        let now = Instant::now();
        let mut b = Board::default();
        b.show(Source::Build, Some(Busy::Unknown));
        b.show(Source::Comfy, Some(Busy::Known(0.5)));
        assert_eq!(shown(&mut b, now), Some(Bar::Filled(0.5)));
        b.end(Source::Comfy, false, now);
        assert_eq!(shown(&mut b, now), Some(Bar::Ended { good: false, lit: true }));
        assert_eq!(shown(&mut b, now + ENDING), Some(Bar::Moving));
        b.on.show_builds = false;
        assert_eq!(shown(&mut b, now + ENDING), None);
        b.end(Source::Build, true, now);
        assert_eq!(shown(&mut b, now + ENDING), None, "switched off means no flash either");
    }

    #[test]
    fn a_guess_grows_but_never_looks_finished() {
        let now = Instant::now();
        let guess = Busy::Guess { done: 0.5, share: 0.5, since: now, expected: Duration::from_secs(10) };
        let at = |s| match bar(guess, now + Duration::from_secs(s)) {
            Bar::Filled(f) => f,
            _ => panic!(),
        };
        assert!((at(5) - 0.75).abs() < 0.001);
        assert!(at(9) < at(12) && at(60) < 1.0);
    }

    #[test]
    fn silence_and_the_demo_end() {
        let now = Instant::now();
        let mut b = Board { told: Some(now), demo: Some(now), ..Board::default() };
        b.show(Source::Told, Some(Busy::Known(0.2)));
        assert_eq!(shown(&mut b, now + Duration::from_secs(4)), Some(Bar::Ended { good: true, lit: false }));
        let mut s = Signals::default();
        b.signal(now + Duration::from_secs(13), &mut s);
        assert_eq!(s.load, [Some(0.8); 2]);
        assert_eq!(shown(&mut b, now + Duration::from_secs(15)), Some(Bar::Filled(0.2)));
        assert_eq!(shown(&mut b, now + SILENCE + ENDING), None);
    }
}
