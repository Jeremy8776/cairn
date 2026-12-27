//! Our dashes on the dial: keeps the board that the dial draws them from up to date.
//!
//! The keyboard passes 20 bytes on to the dial, over and over, one byte every 3 ms. So the board goes in
//! small parcels, and there is no answer: a parcel can get lost. That is why all of it is sent again and
//! again, slowly, once it is there. It all stays in the dial's memory, nothing is written to flash.
//! Mountain's own dial program ignores these parcels. See `firmware/README.md`.

mod board;
mod facts;
pub mod film;
mod glass;
pub mod looks;
mod pages;
pub mod parts;
mod shapes;
mod signs;
mod words;

use crate::protocol::{DIAL_PARCEL, Time};
use crate::stats::Sample;
use board::{ASKING, FINISHED, HIDDEN, HISTORY, PAGES, SERIES, STEPS, Value, rounds};
pub use facts::{facts, sample};
use film::Film;
use looks::{Looks, Shown};
use serde::{Serialize, Serializer};
use std::time::{Duration, Instant};

/// Two parcels must not come closer than this, or the dial misses more of them: one takes 81 ms, and now
/// and then up to 150.
const GAP: Duration = Duration::from_millis(120);
/// Bytes of the board in one parcel.
const LOAD: usize = 14;
const MARK: u8 = 0x35;
/// Where the volume and the film are on the board.
const LOUD: usize = 2 * Value::Volume as usize;
const FILM: usize = 2 * Value::Film as usize;
/// A parcel with the film from here on brings the shares and Claude's value along.
const WITH_FILM: usize = FILM + 2 - LOAD;
/// A figure that turns has something new for every parcel. After this many in a row, one of the rest goes if it
/// waits, and after each one while the whole board goes at full speed.
const FILMS: u32 = 3;
/// After all that is new has gone, the whole board goes this many times at full speed before it only gets
/// repaired.
const QUICK_ROUNDS: u32 = 1;
const REPAIR: Duration = Duration::from_secs(1);
/// How long the dial shows the volume after the last turn, in ms.
const HOLD: u16 = 2000;
/// Seconds in one step of the history.
const STEP: u32 = 3;

/// Two digits for each byte, for the window.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The part of the board that changes: the values and the history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now([u8; PAGES]);

impl Serialize for Now {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&hex(&self.0))
    }
}

pub struct Dash {
    board: Vec<u8>,
    /// The board as the dial should have it by now.
    there: Option<Vec<u8>>,
    /// Where the next part of the round starts, and how many rounds are done.
    round: usize,
    rounds: u32,
    phase: bool,
    sent: Option<Instant>,
    repaired: Option<Instant>,
    /// The seconds that make up the next step of the history.
    seconds: u32,
    sums: [u32; SERIES],
    film: Film,
    /// The pages with a film, one bit for each, and which page the dial shows.
    films: u8,
    page: Option<u8>,
    /// Parcels for the film since the last one for something else.
    in_a_row: u32,
}

impl Dash {
    pub fn new() -> Dash {
        let mut dash = Dash {
            board: Looks::default().board().bytes,
            there: None,
            round: 0,
            rounds: 0,
            phase: false,
            sent: None,
            repaired: None,
            seconds: 0,
            sums: [0; SERIES],
            film: Film::default(),
            films: 0,
            page: None,
            in_a_row: 0,
        };
        dash.set(Value::Film, dash.film.value());
        dash.set(Value::Hold, rounds(HOLD));
        dash.around(None, None, None);
        dash
    }

    /// Has other dashes drawn, from a board that [`Looks`] packed. Only what differs is sent, so a small change
    /// is there in less than a second. All of it follows, in case a parcel got lost.
    pub fn show(&mut self, Shown { board, shape }: &Shown) {
        self.films = board::films(board);
        if self.film.shape != *shape {
            self.film.shape = shape;
            self.set(Value::Film, self.film.value());
        }
        if board[PAGES..] != self.board[PAGES..] {
            self.board[PAGES..].copy_from_slice(&board[PAGES..]);
            (self.round, self.rounds) = (PAGES, 0);
        }
    }

    /// Sends everything again.
    pub fn forget(&mut self) {
        (self.there, self.round, self.rounds) = (None, 0, 0);
    }

    pub fn has_film(&self) -> bool {
        self.films != 0
    }

    /// Whether a figure turns on the dial right now.
    pub fn spins(&self) -> bool {
        self.page.is_some_and(|page| self.films >> page & 1 == 1)
    }

    /// Takes in how loud the speaker is.
    pub fn hear(&mut self, sound: f32) {
        if self.spins() {
            self.film.hear(sound);
        }
    }

    /// Takes in which dash the dial shows. If it is none, it has lost some or all of the board: it was off, or
    /// pulled out and put back, which the keyboard does not say. Goes through the whole board at full speed once more.
    pub fn up(&mut self, page: Option<u8>) {
        self.page = page;
        if page.is_none() && self.rounds >= QUICK_ROUNDS {
            (self.round, self.rounds) = (0, 0);
        }
    }

    fn set(&mut self, value: Value, to: u16) {
        let at = 2 * value as usize;
        self.board[at..at + 2].copy_from_slice(&to.to_le_bytes());
    }

    fn get(&self, value: Value) -> usize {
        let at = 2 * value as usize;
        u16::from_le_bytes([self.board[at], self.board[at + 1]]).into()
    }

    /// Takes the figures in. Once a second.
    pub fn note(&mut self, s: Sample, time: Time, twelve_hour: bool) {
        self.set(Value::Cpu, s.cpu);
        self.set(Value::Gpu, s.gpu);
        self.set(Value::Ram, s.ram);
        self.set(Value::Disk, s.disk);
        self.set(Value::Network, s.network.min(999));
        let hour = if twelve_hour { (time.hour + 11) % 12 + 1 } else { time.hour };
        self.set(Value::Hour, hour.into());
        self.set(Value::Minute, time.minute.into());
        // The curve of the network is squashed: 1, 25 and 100 MB/s are at a tenth, half and all of its height.
        let network = (f32::from(s.network).sqrt() * 10.0).min(100.0) as u16;
        self.set(Value::NetworkShare, network);
        self.set(Value::HourShare, u16::from(time.minute) * 100 / 60);
        for (sum, now) in self.sums.iter_mut().zip([s.cpu, s.gpu, s.ram, s.disk, network]) {
            *sum += u32::from(now.min(100));
        }
        self.seconds += 1;
        if self.seconds == STEP {
            let head = (self.get(Value::Head) + 1) % STEPS;
            for (n, sum) in self.sums.iter().enumerate() {
                self.board[HISTORY + head * SERIES + n] = (sum / STEP) as u8;
            }
            self.set(Value::Head, head as u16);
            (self.seconds, self.sums) = (0, [0; SERIES]);
        }
    }

    /// Takes in what is not a PC figure: the volume, the seconds left on the timer and all of its seconds, and
    /// whether Claude Code waits, `true` when it cannot go on without an answer.
    pub fn around(&mut self, volume: Option<u8>, timer: Option<(u64, u64)>, claude: Option<bool>) {
        let share = timer.map_or(0, |(left, whole)| (left * 100).div_ceil(whole.max(1)).min(100));
        self.set(Value::TimerShare, share as u16);
        let timer = timer.map(|t| t.0);
        self.set(Value::Volume, volume.map_or(0, u16::from));
        self.set(Value::TimerMinutes, timer.map_or(HIDDEN, |s| (s / 60).min(999) as u16));
        self.set(Value::TimerSeconds, timer.map_or(HIDDEN, |s| (s % 60) as u16));
        self.set(Value::TimerRuns, if timer.is_some() { 100 } else { 0 });
        self.set(Value::Claude, claude.map_or(HIDDEN, |asking| if asking { ASKING } else { FINISHED }));
    }

    /// What the dashes say now.
    pub fn now(&self) -> Now {
        Now(std::array::from_fn(|i| self.board[i]))
    }

    /// How long until [`Dash::next`] may have something.
    pub fn patience(&self, now: Instant) -> Duration {
        self.sent.map_or(Duration::ZERO, |t| (t + GAP).saturating_duration_since(now))
    }

    /// The next parcel, if one is due.
    pub fn next(&mut self, now: Instant) -> Option<[u8; DIAL_PARCEL]> {
        if !self.patience(now).is_zero() {
            return None;
        }
        if self.spins() {
            let picture = self.film.step(now);
            self.set(Value::Film, picture);
        }
        let place = self.due(now)?.min(board::SIZE - LOAD);
        self.sent = Some(now);
        self.phase = !self.phase;
        if let Some(there) = &mut self.there {
            let to = place + LOAD;
            there[place..to].copy_from_slice(&self.board[place..to]);
        }
        Some(parcel(&self.board, place, self.phase))
    }

    /// Where the next parcel starts, if there is something for it.
    fn due(&mut self, now: Instant) -> Option<usize> {
        let differs =
            |at: usize| self.there.as_ref().is_some_and(|there| there[at..at + 2] != self.board[at..at + 2]);
        let (film, volume) = (differs(FILM), differs(LOUD));
        let most = if self.rounds < QUICK_ROUNDS { 1 } else { FILMS };
        if film && !volume && self.spins() && self.in_a_row < most {
            self.in_a_row += 1;
            return Some(WITH_FILM);
        }
        self.in_a_row = 0;
        let rest = self.changed().or_else(|| self.repair(now));
        rest.or(film.then_some(WITH_FILM))
    }

    /// The first place where the dial has something else, other than the film. The volume goes first, as someone may be turning it
    /// right now. Then the history, so that a graph is drawn with its new step, then the other values, then the
    /// dashes themselves.
    fn changed(&mut self) -> Option<usize> {
        let new = &self.board;
        let there = self.there.get_or_insert_with(|| new.iter().map(|b| !b).collect());
        let differs = |i: &usize| new[*i] != there[*i];
        (LOUD..LOUD + 2).chain(HISTORY..PAGES).chain(0..FILM).chain(PAGES..board::SIZE).find(differs)
    }

    /// The next part of the whole board: all of it at full speed first, then a part each second.
    fn repair(&mut self, now: Instant) -> Option<usize> {
        let wait = self.rounds >= QUICK_ROUNDS;
        if wait && self.repaired.is_some_and(|t| now.duration_since(t) < REPAIR) {
            return None;
        }
        self.repaired = Some(now);
        let place = self.round;
        self.round += LOAD;
        if self.round >= board::SIZE {
            (self.round, self.rounds) = (0, self.rounds + 1);
        }
        Some(place)
    }
}

impl Default for Dash {
    fn default() -> Self {
        Dash::new()
    }
}

/// Fourteen bytes of the board as the dial takes them. The top bit of every byte is the same and turns
/// over with each parcel, because the dial may see one that is half new.
fn parcel(board: &[u8], place: usize, phase: bool) -> [u8; DIAL_PARCEL] {
    let mut low = [0u8; DIAL_PARCEL];
    (low[0], low[1], low[2]) = (MARK, place as u8 & 0x7F, (place >> 7) as u8);
    let bits = board[place..place + LOAD].iter().rev().fold(0u128, |bits, b| bits << 8 | u128::from(*b));
    for (i, b) in low[4..].iter_mut().enumerate() {
        *b = (bits >> (7 * i)) as u8 & 0x7F;
    }
    let sum = low.iter().zip(1u32..).map(|(b, n)| u32::from(*b) * n).sum::<u32>();
    low[3] = sum as u8 & 0x7F;
    low.map(|b| b | u8::from(phase) << 7)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOON: Time = Time { month: 12, day: 26, hour: 12, minute: 34, second: 0 };

    /// What the dial does with a parcel, see `take` in firmware/dash.c.
    fn take(p: [u8; DIAL_PARCEL], board: &mut [u8]) -> usize {
        assert!(p.iter().all(|b| b >> 7 == p[0] >> 7));
        let low = p.map(|b| u32::from(b & 0x7F));
        assert_eq!(low[0], u32::from(MARK));
        let sum = (0..DIAL_PARCEL).filter(|i| *i != 3).map(|i| low[i] * (i as u32 + 1)).sum::<u32>();
        assert_eq!(low[3], sum & 0x7F);
        let place = (low[1] | low[2] << 7) as usize;
        for i in 0..LOAD * 8 {
            let bit = (low[4 + i / 7] >> (i % 7) & 1) as u8;
            let to = &mut board[place + i / 8];
            *to = *to & !(1 << (i % 8)) | bit << (i % 8);
        }
        place
    }

    /// Runs for some seconds, a look every 50 ms. Gives the board on the dial and how many parcels it took.
    fn run(dash: &mut Dash, now: &mut Instant, seconds: u32, board: &mut [u8]) -> u32 {
        let mut count = 0;
        for _ in 0..seconds * 20 {
            *now += Duration::from_millis(50);
            if let Some(p) = dash.next(*now) {
                take(p, board);
                count += 1;
            }
        }
        count
    }

    #[test]
    fn the_whole_board_arrives_and_then_it_gets_quiet() {
        let (mut dash, mut now, mut dial) = (Dash::new(), Instant::now(), vec![0xEE; board::SIZE]);
        dash.note(Sample { cpu: 12, gpu: 34, ram: 56, disk: 7, network: 345 }, NOON, false);
        run(&mut dash, &mut now, 45, &mut dial);
        assert_eq!(dial, dash.board);
        run(&mut dash, &mut now, 40, &mut dial);
        assert!((9..=11).contains(&run(&mut dash, &mut now, 10, &mut dial)));
        dial[board::PAGES + 20] ^= 1; // a parcel that got lost
        run(&mut dash, &mut now, 260, &mut dial);
        assert_eq!(dial, dash.board);
    }

    #[test]
    fn a_dial_that_was_pulled_out_is_full_again_in_half_a_minute() {
        let (mut dash, mut now, mut dial) = (Dash::new(), Instant::now(), vec![0; board::SIZE]);
        run(&mut dash, &mut now, 90, &mut dial);
        dial.fill(0);
        for _ in 0..8 {
            dash.up(None); // the worker asks every five seconds, and that must not start the round afresh
            run(&mut dash, &mut now, 5, &mut dial);
        }
        assert_eq!(dial, dash.board);
    }

    #[test]
    fn a_new_value_goes_at_once_and_the_top_bit_turns_over() {
        let (mut dash, mut now, mut dial) = (Dash::new(), Instant::now(), vec![0; board::SIZE]);
        run(&mut dash, &mut now, 80, &mut dial);
        dash.note(Sample { cpu: 99, ..Sample::default() }, NOON, false);
        now += GAP;
        let first = dash.next(now).unwrap();
        assert_eq!(take(first, &mut dial), 0);
        assert_eq!((dial[0], dash.next(now)), (99, None));
        now += REPAIR;
        assert_ne!(dash.next(now).unwrap()[0] >> 7, first[0] >> 7);
    }

    #[test]
    fn the_volume_goes_before_everything_else() {
        let (mut dash, mut now, mut dial) = (Dash::new(), Instant::now(), vec![0; board::SIZE]);
        run(&mut dash, &mut now, 80, &mut dial);
        for n in 0..STEP as u16 {
            dash.note(Sample { cpu: 90 + n, ..Sample::default() }, NOON, false);
        }
        dash.around(Some(56), None, None);
        now += GAP;
        assert_eq!(take(dash.next(now).unwrap(), &mut dial), LOUD);
        assert_eq!(dial[LOUD..LOUD + 2], [56, 0]);
        let hold = 2 * Value::Hold as usize;
        assert_eq!(u16::from_le_bytes([dial[hold], dial[hold + 1]]), 666);
    }

    #[test]
    fn a_changed_dash_goes_in_a_few_parcels() {
        let (mut dash, mut now, mut dial) = (Dash::new(), Instant::now(), vec![0; board::SIZE]);
        run(&mut dash, &mut now, 80, &mut dial);
        let there = |dial: &[u8], board: &[u8]| dial[PAGES..] == board[PAGES..];
        let mut looks = Looks::default();
        looks.shown.swap(0, 3);
        let other = looks.to_show();
        dash.show(&other);
        run(&mut dash, &mut now, 7, &mut dial);
        assert!(there(&dial, &other.board), "another order");
        // One part a little further to the right: its item, and the sum.
        let mut copy = looks::Look { name: "Mine".into(), ..pages::all().remove(1) };
        let mut mine = |by| {
            let Some(parts::Part::Claude { x, .. }) = copy.parts.first_mut() else { panic!() };
            *x += by;
            Looks { own: vec![copy.clone()], shown: vec!["Mine".into()], ..Looks::default() }.to_show()
        };
        dash.show(&mine(0));
        run(&mut dash, &mut now, 80, &mut dial);
        let moved = mine(1);
        dash.show(&moved);
        assert!(!there(&dial, &moved.board));
        run(&mut dash, &mut now, 1, &mut dial);
        assert!(there(&dial, &moved.board), "one part");
    }

    #[test]
    fn a_figure_turns_only_while_it_is_up_and_leaves_room_for_the_rest() {
        let (mut dash, mut now, mut dial) = (Dash::new(), Instant::now(), vec![0; board::SIZE]);
        let looks = Looks { films: true, shape: "Skull".into(), ..Looks::default() };
        dash.show(&looks.to_show());
        run(&mut dash, &mut now, 80, &mut dial);
        assert_eq!(dial, dash.board);
        let film = |dial: &[u8]| [dial[FILM], dial[FILM + 1]];
        assert_eq!(film(&dial), [looks.to_show().shape.frame, looks.to_show().shape.tone]);

        // Another dash is up: it stays as it is, and what is heard counts for nothing.
        let mut seconds = |dash: &mut Dash, count: u32, dial: &mut [u8]| {
            let mut seen = Vec::new();
            for n in 0..count * 25 {
                now += Duration::from_millis(40);
                if n % 25 == 0 {
                    let s = Sample { cpu: (n % 90) as u16, network: (n % 77) as u16, ..Sample::default() };
                    dash.note(s, NOON, false);
                }
                dash.hear(if n % 15 == 0 { 0.8 } else { 0.2 });
                let place = dash.next(now).map(|p| take(p, dial));
                if place == Some(WITH_FILM) && seen.last() != Some(&film(dial)) {
                    seen.push(film(dial));
                }
            }
            seen
        };
        dash.up(Some(1));
        assert!(!dash.spins() && seconds(&mut dash, 10, &mut dial).len() <= 1);
        dash.up(Some(2));
        let seen = seconds(&mut dash, 20, &mut dial);
        assert!(seen.len() >= 110, "only {} pictures in 20 seconds", seen.len());
        assert!(seen.iter().any(|v| v[1] == 23) && seen.iter().any(|v| v[1] < 19), "it does not hear");
        // The figures got through all the same, and so does a part that was lost.
        assert_eq!(dial[..HISTORY - 2], dash.board[..HISTORY - 2]);
        dial[PAGES + 40] ^= 1;
        seconds(&mut dash, 700, &mut dial);
        assert_eq!(dial[PAGES..], dash.board[PAGES..]);
        dash.up(None);
        assert!(!dash.spins());
    }

    #[test]
    fn history_is_the_mean_of_three_seconds() {
        let mut dash = Dash::new();
        for cpu in [10, 20, 60] {
            assert_eq!(dash.get(Value::Head), 0);
            dash.note(Sample { cpu, network: 25, ..Sample::default() }, NOON, false);
        }
        assert_eq!(dash.get(Value::Head), 1);
        assert_eq!(dash.board[HISTORY + SERIES..HISTORY + 2 * SERIES], [30, 0, 0, 0, 50]);
        for _ in 0..3 * STEPS {
            dash.note(Sample { cpu: 100, network: 5000, ..Sample::default() }, NOON, false);
        }
        assert_eq!((dash.get(Value::Head), dash.get(Value::Network)), (1, 999));
        assert!(dash.board[HISTORY..PAGES].chunks(SERIES).take(STEPS).all(|s| s == [100, 0, 0, 0, 100]));
    }

    #[test]
    fn volume_timer_and_claude() {
        let mut dash = Dash::new();
        let shown = |d: &Dash| {
            [Value::Volume, Value::TimerMinutes, Value::TimerSeconds, Value::TimerRuns, Value::Claude]
                .map(|v| d.get(v) as u16)
        };
        assert_eq!(shown(&dash), [0, HIDDEN, HIDDEN, 0, HIDDEN]);
        dash.around(Some(54), Some((760, 1520)), Some(true));
        assert_eq!(dash.get(Value::TimerShare), 50);
        assert_eq!(shown(&dash), [54, 12, 40, 100, ASKING]);
        dash.around(Some(100), Some((36_000, 36_000)), Some(false));
        assert_eq!(shown(&dash), [100, 600, 0, 100, FINISHED]);
        // The dial takes the last digit for the picture, and there is only one.
        assert!(ASKING.is_multiple_of(10) && FINISHED.is_multiple_of(10));
    }

    #[test]
    fn twelve_hours() {
        let mut dash = Dash::new();
        for (hour, shown) in [(0, 12), (1, 1), (12, 12), (13, 1), (23, 11)] {
            dash.note(Sample::default(), Time { hour, ..NOON }, true);
            assert_eq!(dash.get(Value::Hour), shown);
        }
    }
}
