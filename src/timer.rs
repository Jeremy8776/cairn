//! The countdown that a key or the window can start.

use crate::live::Signals;
use std::time::{Duration, Instant};

/// A countdown shown on the F keys, which flashes the keyboard at the end.
#[derive(Clone, Copy)]
pub struct Timer {
    end: Instant,
    whole: Duration,
}

const FLASHING: Duration = Duration::from_secs(4);

impl Timer {
    pub fn new(minutes: u16, now: Instant) -> Timer {
        let whole = Duration::from_secs(u64::from(minutes) * 60);
        Timer { end: now + whole, whole }
    }

    pub fn left(&self, now: Instant) -> Duration {
        self.end.saturating_duration_since(now)
    }

    /// Whole seconds left and in all, or `None` when it has run out.
    pub fn count(&self, now: Instant) -> Option<(u64, u64)> {
        Some((self.left(now).as_secs(), self.whole.as_secs())).filter(|c| c.0 > 0)
    }

    /// Puts itself into the signals, and says whether it is still going.
    pub fn signal(&self, now: Instant, s: &mut Signals) -> bool {
        let left = self.left(now);
        if !left.is_zero() {
            s.timer = Some(left.as_secs_f32() / self.whole.as_secs_f32());
            return true;
        }
        let over = now.duration_since(self.end);
        s.flash = (over < FLASHING).then_some((over.as_millis() / 300).is_multiple_of(2));
        s.flash.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timer_counts_down_then_flashes_and_ends() {
        let start = Instant::now();
        let t = Timer::new(2, start);
        let at = |seconds| {
            let mut s = Signals::default();
            let going = t.signal(start + Duration::from_secs_f32(seconds), &mut s);
            (going, s.timer, s.flash)
        };
        assert_eq!(at(60.0), (true, Some(0.5), None));
        assert_eq!(at(120.1), (true, None, Some(true)));
        assert_eq!(at(120.4), (true, None, Some(false)));
        assert_eq!(at(125.0), (false, None, None));
        assert_eq!(t.count(start + Duration::from_secs(30)), Some((90, 120)));
        assert_eq!(t.count(start + Duration::from_secs(120)), None);
    }
}
