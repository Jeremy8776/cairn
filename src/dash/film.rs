//! The spinning figure: how it turns with the sound, and what is in the dial's picture store for it.
//!
//! The dial draws a frame made of letters from the store and needs only a number for it: the frame, and the
//! tone times 256. The frame says how far the figure has turned, the tone how loud it is. `tools/make-shapes.py`
//! makes the store's content and `shapes.rs` says where each figure is in it.

pub use super::shapes::SHAPES;
use super::shapes::{LEVELS, TURN};
use serde::Serialize;
use std::time::Instant;

/// What goes into the dial's flash in the place of its own picture. See "The film" in `firmware/README.md`.
pub static STORE: &[u8] = include_bytes!("../../assets/shapes.bin");
/// The first version of the dial's program that draws from it.
pub const PROGRAM: u8 = 5;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Shape {
    /// What the window calls it, and how the settings know it.
    pub name: &'static str,
    /// Its first tone and its first frame, and how many frames it has.
    pub tone: u8,
    pub frame: u8,
    pub frames: u8,
}

/// The figure of this name, or the first one if it is not there any more.
pub fn shape(name: &str) -> &'static Shape {
    SHAPES.iter().find(|s| s.name == name).unwrap_or(&SHAPES[0])
}

/// Tells one content of the store from another.
pub fn sum() -> u32 {
    STORE.iter().fold(0, |sum: u32, b| sum.wrapping_mul(31).wrapping_add((*b).into()))
}

/// Turns a second in silence, and how many more when it is as loud as it gets.
pub const SLOW: f32 = 0.16;
const FASTER: f32 = 0.17;
/// How much of its height the figure loses in a second after a beat.
const FALL: f32 = 2.5;
/// How fast the loudest and the quietest of the last seconds are forgotten, as a part of the way in a second.
const FORGET: f32 = 0.12;
/// Quieter than this is silence.
const SILENCE: f32 = 0.004;

pub struct Film {
    pub shape: &'static Shape,
    /// How far it has turned, 0 to 1.
    turned: f32,
    /// The loudest sound since the last step.
    heard: f32,
    /// The loudest and the quietest of the last seconds. Music at any volume moves the figure as much.
    high: f32,
    low: f32,
    loud: f32,
    last: Option<Instant>,
}

impl Default for Film {
    fn default() -> Film {
        Film { shape: &SHAPES[0], turned: 0.0, heard: 0.0, high: 0.0, low: 0.0, loud: 0.0, last: None }
    }
}

impl Film {
    /// Takes in how loud the speaker is, 0 to 1. As often as it is known.
    pub fn hear(&mut self, sound: f32) {
        self.heard = self.heard.max(sound);
    }

    /// Goes on to the next picture and gives its number.
    pub fn step(&mut self, now: Instant) -> u16 {
        // After a pause, as when another dash was up, it goes on from where it was.
        let since = self.last.map_or(0.0, |t| now.duration_since(t).as_secs_f32().min(0.5));
        self.last = Some(now);
        let heard = std::mem::take(&mut self.heard);
        self.high = heard.max(self.high - self.high * FORGET * since);
        self.low = heard.min(self.low + (self.high - self.low) * FORGET * since);
        let loud = if heard < SILENCE {
            0.0
        } else {
            // Half is how loud it is, and half how much it stands out, or dense music would never move it.
            let apart = (self.high - self.low).max(self.high / 4.0);
            0.5 * heard / self.high + 0.5 * (heard - self.low) / apart
        };
        self.loud = loud.max(self.loud - FALL * since).clamp(0.0, 1.0);
        self.turned = (self.turned + (SLOW + FASTER * self.loud) * since).fract();
        self.value()
    }

    /// The number of the picture as it is now.
    pub fn value(&self) -> u16 {
        let level = (self.loud * f32::from(LEVELS - 1)).round() as u8;
        let frame = (self.turned * f32::from(TURN)) as u8 % self.shape.frames;
        u16::from_le_bytes([self.shape.frame + frame, self.shape.tone + level])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Place;
    use std::time::Duration;

    /// Runs for some seconds, a step every 120 ms. Gives the tones and how far it turned.
    fn run(film: &mut Film, seconds: f32, sound: impl Fn(f32) -> f32) -> (Vec<u8>, f32) {
        let start = film.last.unwrap_or_else(Instant::now);
        let (mut tones, mut turned) = (Vec::new(), 0.0);
        for n in 1..=(seconds / 0.12) as u32 {
            let (t, before) = (n as f32 * 0.12, film.turned);
            film.hear(sound(t));
            let [_, tone] = film.step(start + Duration::from_millis(120) * n).to_le_bytes();
            tones.push(tone - film.shape.tone);
            turned += (film.turned - before).rem_euclid(1.0);
        }
        (tones, turned)
    }

    #[test]
    fn the_store_is_whole_and_every_figure_is_in_it() {
        assert_eq!(STORE.len(), Place::Dial.bytes());
        let mut end = SHAPES.len() * usize::from(LEVELS) * 512;
        for (n, s) in SHAPES.iter().enumerate() {
            assert_eq!(usize::from(s.tone), n * usize::from(LEVELS));
            assert!(usize::from(s.frame) * 384 >= end, "{} lies over what is before it", s.name);
            assert!(s.frames == TURN || s.frames * 2 == TURN);
            end = (usize::from(s.frame) + usize::from(s.frames)) * 384;
            // A frame has letters, the first letter of a tone is empty, and the loudest tone has the brightest.
            assert!(STORE[usize::from(s.frame) * 384..][..384].iter().any(|b| *b != 0));
            let tone = |level: u8| &STORE[usize::from(s.tone + level) * 512..][..512];
            assert!((0..8).all(|line| tone(0)[line * 64..][..4] == [0; 4]));
            let red = |level| tone(level)[4 * 8 + 1] >> 3;
            assert!(red(LEVELS - 1) > red(0));
        }
        assert!(end <= STORE.len());
    }

    #[test]
    fn silence_turns_it_slowly_and_dark() {
        let mut f = Film::default();
        let (tones, turned) = run(&mut f, 10.0, |_| 0.0);
        assert!(tones.iter().all(|t| *t == 0));
        assert!((1.55..1.65).contains(&turned), "{turned}");
    }

    #[test]
    fn a_beat_lights_it_at_any_volume() {
        for volume in [1.0, 0.05] {
            let mut f = Film::default();
            let beat = |t: f32| volume * if t % 0.6 < 0.13 { 1.0 } else { 0.3 };
            run(&mut f, 6.0, beat);
            let (tones, turned) = run(&mut f, 6.0, beat);
            let (low, high) = (tones.iter().min().unwrap(), tones.iter().max().unwrap());
            assert!(*high == LEVELS - 1 && *low <= 2, "{volume}: {tones:?}");
            assert!(turned > 0.8, "{turned}");
        }
    }

    #[test]
    fn dense_music_moves_it_too_and_an_even_tone_leaves_it_in_between() {
        let mut f = Film::default();
        let dense = |t: f32| if t % 0.6 < 0.13 { 1.0 } else { 0.8 };
        run(&mut f, 20.0, dense);
        let (tones, _) = run(&mut f, 6.0, dense);
        assert!(tones.iter().max().unwrap() - tones.iter().min().unwrap() >= 3, "{tones:?}");
        run(&mut f, 60.0, |_| 0.5);
        let (tones, _) = run(&mut f, 3.0, |_| 0.5);
        assert!(tones.iter().all(|t| (2..6).contains(t)), "{tones:?}");
    }

    #[test]
    fn each_figure_stays_in_its_own_frames_and_a_pause_does_not_count() {
        for s in &SHAPES {
            let mut f = Film { shape: s, ..Film::default() };
            let start = Instant::now();
            for n in 0..400 {
                f.hear((n % 7) as f32 / 7.0);
                let [frame, tone] = f.step(start + Duration::from_millis(120) * n).to_le_bytes();
                assert!((s.frame..s.frame + s.frames).contains(&frame));
                assert!((s.tone..s.tone + LEVELS).contains(&tone));
            }
            let before = f.turned;
            f.step(start + Duration::from_secs(900));
            assert!((f.turned - before).rem_euclid(1.0) < 0.2);
        }
        assert_eq!((shape("Rose").name, shape("Gone").name), ("Rose", "Smiley"));
    }
}
