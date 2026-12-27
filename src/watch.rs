//! Reading the keyboard's key reports: which key with a PC action went down, whether it was held,
//! where a key shows up in the reports, and how many keys are pressed a minute.
//!
//! A report is one bit for each key. Nothing here keeps or passes on which keys were pressed,
//! other than the ones the user gave a PC action.

use crate::actions::Act;
use crate::protocol::Report;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Byte and bit in a report.
pub type Place = (u8, u8);

/// How long a key is down before it counts as held.
const HOLD: Duration = Duration::from_millis(400);

/// The display keys are always in the same place. Others have to be learnt.
pub fn known_place(code: &str) -> Option<Place> {
    crate::layout::screen(code).map(|n| (42, n as u8 + 1))
}

/// A key with a PC action.
#[derive(Clone, Debug, PartialEq)]
pub struct Watched {
    pub place: Place,
    pub tap: Vec<Act>,
    pub hold: Vec<Act>,
    pub on_release: bool,
}

pub struct Watcher {
    last: Report,
    pub keys: Vec<Watched>,
    /// Keys that are down and have not done anything yet.
    waiting: Vec<(usize, Instant)>,
    times: VecDeque<Instant>,
}

impl Watcher {
    pub fn new(keys: Vec<Watched>) -> Watcher {
        Watcher { last: [0; 64], keys, waiting: Vec::new(), times: VecDeque::new() }
    }

    pub fn set_keys(&mut self, keys: Vec<Watched>) {
        self.keys = keys;
        self.waiting.clear();
    }

    /// Takes in a report. Returns what to do, and the place of the key if exactly one went down.
    pub fn report(&mut self, r: &Report, now: Instant) -> (Vec<Vec<Act>>, Option<Place>) {
        let before = std::mem::replace(&mut self.last, *r);
        let changed = |new: &Report, old: &Report| -> Vec<Place> {
            (1..64u8)
                .flat_map(|byte| (0..8u8).map(move |bit| (byte, bit)))
                .filter(|&(byte, bit)| new[byte as usize] & !old[byte as usize] & 1 << bit != 0)
                .collect()
        };
        let (down, up) = (changed(r, &before), changed(&before, r));
        self.times.extend(down.iter().map(|_| now));
        let mut out = Vec::new();
        for (n, k) in self.keys.iter().enumerate() {
            if down.contains(&k.place) {
                if k.on_release || !k.hold.is_empty() {
                    self.waiting.push((n, now));
                } else {
                    out.push(k.tap.clone());
                }
            }
            if up.contains(&k.place) {
                let was_waiting = self.waiting.iter().any(|w| w.0 == n);
                self.waiting.retain(|w| w.0 != n);
                if was_waiting && !k.tap.is_empty() {
                    out.push(k.tap.clone());
                }
            }
        }
        (out, if let [one] = down[..] { Some(one) } else { None })
    }

    /// What to do for keys that have been down long enough to count as held.
    pub fn held(&mut self, now: Instant) -> Vec<Vec<Act>> {
        let keys = &self.keys;
        let mut out = Vec::new();
        self.waiting.retain(|&(n, since)| {
            let held = !keys[n].hold.is_empty() && now.duration_since(since) >= HOLD;
            if held {
                out.push(keys[n].hold.clone());
            }
            !held
        });
        out
    }

    /// Whether a key is down that may count as held soon.
    pub fn waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    pub fn presses_a_minute(&mut self, now: Instant) -> u16 {
        while self.times.front().is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60)) {
            self.times.pop_front();
        }
        self.times.len().min(999) as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(bits: &[Place]) -> Report {
        let mut r = [0u8; 64];
        r[0] = 1;
        for (byte, bit) in bits {
            r[*byte as usize] |= 1 << bit;
        }
        r
    }

    const TAP: Act = Act::Wait(1);
    const LONG: Act = Act::Wait(2);
    const D1: Place = (42, 1);

    fn key(hold: Vec<Act>, on_release: bool) -> Watcher {
        Watcher::new(vec![Watched { place: D1, tap: vec![TAP], hold, on_release }])
    }

    #[test]
    fn presses_count_once_and_expire() {
        let start = Instant::now();
        let mut w = Watcher::new(vec![]);
        w.report(&report(&[(5, 0), (5, 1)]), start);
        w.report(&report(&[(5, 0), (5, 1)]), start); // still down
        w.report(&report(&[(5, 1)]), start); // one released
        w.report(&report(&[(5, 0), (5, 1)]), start + Duration::from_secs(30));
        assert_eq!(w.presses_a_minute(start + Duration::from_secs(31)), 3);
        assert_eq!(w.presses_a_minute(start + Duration::from_secs(61)), 1);
        assert_eq!(w.presses_a_minute(start + Duration::from_secs(91)), 0);
    }

    #[test]
    fn a_plain_key_acts_on_the_way_down_and_once() {
        let now = Instant::now();
        let mut w = key(vec![], false);
        assert_eq!(w.report(&report(&[D1]), now), (vec![vec![TAP]], Some(D1)));
        assert_eq!(w.report(&report(&[D1, (9, 3)]), now), (vec![], Some((9, 3))));
        assert_eq!(w.report(&report(&[]), now), (vec![], None));
        assert!(!w.waiting());
    }

    #[test]
    fn a_short_press_taps_and_a_long_one_holds() {
        let now = Instant::now();
        let mut w = key(vec![LONG], false);
        assert!(w.report(&report(&[D1]), now).0.is_empty());
        assert!(w.held(now + Duration::from_millis(100)).is_empty());
        assert_eq!(w.report(&report(&[]), now + Duration::from_millis(150)).0, vec![vec![TAP]]);
        w.report(&report(&[D1]), now);
        assert_eq!(w.held(now + HOLD), vec![vec![LONG]]);
        assert!(w.held(now + HOLD * 2).is_empty(), "holding acts once");
        assert!(w.report(&report(&[]), now + HOLD * 3).0.is_empty(), "and letting go does nothing more");
    }

    #[test]
    fn on_release_waits_however_long() {
        let now = Instant::now();
        let mut w = key(vec![], true);
        assert!(w.report(&report(&[D1]), now).0.is_empty());
        assert!(w.held(now + HOLD * 5).is_empty());
        assert_eq!(w.report(&report(&[]), now + HOLD * 6).0, vec![vec![TAP]]);
    }

    #[test]
    fn several_keys_at_once_have_no_single_place() {
        let mut w = Watcher::new(vec![]);
        assert_eq!(w.report(&report(&[(3, 1), (4, 1)]), Instant::now()).1, None);
        assert_eq!((known_place("D4"), known_place("KeyA")), (Some((42, 4)), None));
    }
}
