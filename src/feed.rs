//! Keeping the dial up to date: clock, volume, PC figures and our own dashes.

use crate::audio::Sound;
use crate::clock::{self, Moment};
use crate::config::Dial;
use crate::dash::looks::Shown;
use crate::dash::{self, Dash};
use crate::device::{Keyboard, Result};
use crate::protocol::{self as p, ClockFace, Gauge};
use crate::stats::{Sample, Stats};
use serde::Serialize;
use std::time::{Duration, Instant};

/// While a figure turns with the sound, it is heard this often. Less often would miss many beats.
const EAR: Duration = Duration::from_millis(40);

/// What the dial was last sent, for the window to show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Figures {
    #[serde(flatten)]
    pub sample: Option<Sample>,
    pub volume: Option<u8>,
    pub actions: Option<u16>,
    /// Seconds left on the timer.
    pub timer: Option<u64>,
    /// What our dashes say, while the dial is sent them.
    pub dash: Option<dash::Now>,
}

/// Remembers what has been sent, so that unchanged values are not sent again.
pub struct Feed {
    stats: Stats,
    pub sound: Sound,
    clock_sent: Option<clock::Sent>,
    /// When the clock was last looked at.
    clock_seen: Option<Moment>,
    pub sent: Figures,
    /// The volume as it is, sent or not.
    loud: Option<u8>,
    /// The timer: seconds left, and all of them.
    timer: Option<(u64, u64)>,
    dash: Dash,
}

impl Feed {
    /// Must be used only on the thread that created it.
    pub fn new() -> Feed {
        Feed {
            stats: Stats::new(),
            sound: Sound::new(),
            clock_sent: None,
            clock_seen: None,
            sent: Figures::default(),
            loud: None,
            timer: None,
            dash: Dash::new(),
        }
    }

    /// Sends everything again next time.
    pub fn forget(&mut self) {
        self.clock_sent = None;
        self.sent = Figures::default();
        self.dash.forget();
    }

    /// Has other dashes on the dial, see [`Dash::show`].
    pub fn show(&mut self, dashes: &Shown) {
        self.dash.show(dashes);
    }

    /// Takes in how loud the speaker is, 0 to 1, for the spinning figure.
    pub fn hear(&mut self, sound: f32) {
        self.dash.hear(sound);
    }

    /// Takes in the seconds left on the timer, and all of them.
    pub fn count(&mut self, timer: Option<(u64, u64)>) {
        self.timer = timer;
        self.sent.timer = timer.map(|t| t.0);
    }

    pub fn volume(&mut self, kb: &mut Keyboard, dial: Dial) -> Result<()> {
        if !dial.volume && !dial.dashes {
            return Ok(());
        }
        let now = self.sound.volume();
        self.loud = now;
        if let Some(v) = now.filter(|_| dial.volume && now != self.sent.volume) {
            kb.command(&p::set_volume(v))?;
            self.sent.volume = now;
        }
        Ok(())
    }

    /// Sets the clock when it is due. Never more often: see [`clock::due`].
    pub fn clock(&mut self, kb: &mut Keyboard, dial: Dial, face: ClockFace) -> Result<()> {
        let (at, time) = clock::now();
        let seen = self.clock_seen.replace(at);
        if !dial.clock || !clock::due(self.clock_sent, seen, at) {
            return Ok(());
        }
        let result = kb.command(&p::set_clock(time, face)).map(drop);
        self.clock_sent = Some(clock::Sent { at, taken: result.is_ok() });
        result
    }

    /// Takes the PC figures and sends them if the dial should have them.
    pub fn figures(
        &mut self,
        kb: &mut Keyboard,
        dial: Dial,
        face: ClockFace,
        actions: u16,
    ) -> Result<Sample> {
        let s = self.stats.sample();
        self.dash.note(s, clock::now().1, face.twelve_hour);
        if dial.gauges {
            for (gauge, value) in [
                (Gauge::Cpu, s.cpu),
                (Gauge::Gpu, s.gpu),
                (Gauge::Disk, s.disk),
                (Gauge::Network, s.network),
                (Gauge::Ram, s.ram),
                (Gauge::Actions, actions),
            ] {
                kb.command(&p::set_gauge(gauge, value))?;
            }
            self.sent.sample = Some(s);
            self.sent.actions = Some(actions);
        }
        Ok(s)
    }

    /// Sends the next part of our dashes when it is due. `claude` says whether Claude Code waits, see
    /// [`Dash::around`].
    pub fn dashes(&mut self, kb: &mut Keyboard, dial: Dial, claude: Option<bool>) -> Result<()> {
        if !dial.dashes {
            self.sent.dash = None;
            return Ok(());
        }
        self.dash.around(self.loud, self.timer, claude);
        let next = self.dash.next(Instant::now());
        self.sent.dash = Some(self.dash.now());
        next.map_or(Ok(()), |parcel| kb.command(&p::dial_parcel(&parcel)).map(drop))
    }

    /// Asks which dash is up, and fills the dial again soon if there is none. `second` counts the seconds: a
    /// figure should begin to turn soon after its dash comes up, else every few seconds is enough.
    pub fn look(&mut self, kb: &mut Keyboard, dial: Dial, second: u32) -> Result<()> {
        if dial.dashes && (self.dash.has_film() || second.is_multiple_of(5)) {
            let up = kb.dash_up()?;
            self.dash.up(up);
        }
        Ok(())
    }

    /// How long until [`Feed::dashes`] may have something to send.
    pub fn patience(&self, dial: Dial) -> Duration {
        if !dial.dashes {
            return Duration::MAX;
        }
        let wait = self.dash.patience(Instant::now());
        if self.dash.spins() { wait.min(EAR) } else { wait }
    }
}

impl Default for Feed {
    fn default() -> Self {
        Feed::new()
    }
}
