//! Effects that Cairn draws and sends while it runs, and signals laid over any effect.
//!
//! Pure functions from settings, time and readings to a [`Frame`]. Sending is up to the worker.

use crate::edges;
use crate::hints::Hint;
use crate::layout::{self, HEIGHT, KEYS, Key, WIDTH};
use crate::protocol::{Effect, Frame, KEY_LIGHTS, KeyEffects, Lighting, SIDE_LIGHTS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::LazyLock;

type Rgb = [u8; 3];

/// What live effects can show. Every value is 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Readings {
    pub sound: f32,
    pub cpu: f32,
    pub gpu: f32,
    pub ram: f32,
    pub disk: f32,
}

/// Colours set key by key, and what each key does with its colour.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Paint {
    pub keys: BTreeMap<String, Rgb>,
    /// Only for keys that are not steady.
    pub effects: BTreeMap<String, Effect>,
    pub sides: Rgb,
}

/// Effects that a single key can run.
pub const KEY_EFFECTS: [Effect; 4] = [Effect::Static, Effect::Breathing, Effect::Reactive, Effect::Matrix];

impl Paint {
    /// Keeps only keys that exist and effects that single keys can run.
    pub fn tidy(&mut self) {
        self.keys.retain(|code, _| layout::find(code).is_some());
        self.effects.retain(|code, e| layout::find(code).is_some() && KEY_EFFECTS.contains(e));
    }

    pub fn frame(&self, brightness: u8) -> Frame {
        let mut f = Frame { sides: [self.sides; SIDE_LIGHTS], ..Frame::default() };
        for (key, color) in self.keys.iter().filter_map(|(code, c)| Some((layout::find(code)?, c))) {
            f.keys[key.light as usize] = *color;
        }
        dim(&mut f, brightness.into());
        f
    }

    pub fn key_effects(&self) -> KeyEffects {
        let mut out: KeyEffects = [None; KEY_LIGHTS];
        for (key, e) in self.effects.iter().filter_map(|(code, e)| Some((layout::find(code)?, e))) {
            out[key.light as usize] = Some(*e);
        }
        out
    }
}

/// What the number row shows about work that goes on elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bar {
    /// 0 to 1.
    Filled(f32),
    /// Busy, but nobody knows for how long.
    Moving,
    /// `lit` takes turns, which makes it flash.
    Ended { good: bool, lit: bool },
}

const NUMBER_ROW: [&str; 12] = [
    "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0",
    "Minus", "Equal",
];

/// Things worth knowing at a glance, shown on top of whatever the lights are doing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Signals {
    pub caps_lock: bool,
    pub microphone_off: bool,
    /// How much of the timer is left, 0 to 1.
    pub timer: Option<f32>,
    /// Set for a moment when the timer ends. True and false take turns, which makes it flash.
    pub flash: Option<bool>,
    pub bar: Option<Bar>,
    /// How brightly the key for Claude Code glows, 0 to 1, while it waits.
    pub claude: Option<f32>,
    /// How full the bars on the left and the right edge are, 0 to 1, while they show.
    pub load: [Option<f32>; 2],
    /// The keys with a shortcut. It covers the others for as long as Ctrl is held.
    pub hint: Option<Hint>,
}

impl Signals {
    pub fn any(&self) -> bool {
        *self != Signals::default()
    }

    /// `t` is in seconds and only moves what has to move.
    pub fn draw(&self, f: &mut Frame, t: f32) {
        const RED: Rgb = [255, 0, 0];
        const AMBER: Rgb = [255, 120, 0];
        const GREEN: Rgb = [0, 255, 60];
        const BLUE: Rgb = [0, 110, 255];
        const CLAY: Rgb = [255, 80, 20];
        let mut set = |code: &str, c: Rgb| {
            if let Some(k) = layout::find(code) {
                f.keys[k.light as usize] = c;
            }
        };
        if self.caps_lock {
            for k in KEYS.iter().filter(|k| k.code.starts_with("Key") || k.code == "CapsLock") {
                set(k.code, AMBER);
            }
        }
        if self.microphone_off {
            for code in ["PrintScreen", "ScrollLock", "Pause"] {
                set(code, RED);
            }
        }
        if let Some(left) = self.timer {
            // One F key for each twelfth, going dark from the right.
            for n in 1..=12 {
                let on = (left * 12.0 - (n - 1) as f32).clamp(0.0, 1.0);
                set(&format!("F{n}"), scale([0, 255, 90], on));
            }
        }
        if let Some(bar) = self.bar {
            for (n, code) in NUMBER_ROW.into_iter().enumerate() {
                let n = n as f32;
                let c = match bar {
                    // The first key shows at once that something has begun.
                    Bar::Filled(part) if n == 0.0 => scale(BLUE, (part * 12.0).clamp(0.25, 1.0)),
                    Bar::Filled(part) => scale(BLUE, (part * 12.0 - n).clamp(0.0, 1.0)),
                    Bar::Moving => {
                        // Back and forth, with soft edges.
                        let at = 5.5 - 5.5 * (t * 1.6).cos();
                        scale(BLUE, 1.0 - (n - at).abs() / 2.5)
                    }
                    Bar::Ended { lit: false, .. } => [0; 3],
                    Bar::Ended { good, .. } => {
                        if good {
                            GREEN
                        } else {
                            RED
                        }
                    }
                };
                set(code, c);
            }
        }
        if let Some(on) = self.claude {
            set("Escape", scale(CLAY, on));
        }
        edges::draw(f, self.load);
        if let Some(hint) = self.hint {
            hint.draw(f);
        }
        if let Some(on) = self.flash {
            let c = if on { [255; 3] } else { [0; 3] };
            *f = Frame { keys: [c; KEY_LIGHTS], sides: [c; SIDE_LIGHTS] };
        }
    }
}

/// Lights keys that were just pressed, as the keyboard's own Reactive does. `glow` is 0 to 1 for each
/// light. Without this the effect would stop answering for as long as a signal shows.
pub fn react(f: &mut Frame, l: &Lighting, glow: &[f32; KEY_LIGHTS]) {
    for k in KEYS.iter().filter(|k| glow[k.light as usize] > 0.0) {
        let own = if l.rainbow { hue_to_rgb(k.centre().0 / WIDTH) } else { l.color };
        let c = mix(l.background, own, glow[k.light as usize]);
        f.keys[k.light as usize] = scale(c, f32::from(l.brightness.min(100)) / 100.0);
    }
}

/// One moment of an effect. The keyboard's own effects come out as steady colours, which is what
/// signals are laid over while they show.
pub fn render(l: &Lighting, paint: &Paint, t: f32, now: &Readings) -> Frame {
    if l.effect == Effect::Custom {
        return paint.frame(l.brightness);
    }
    let mut f = Frame::default();
    for k in KEYS.iter() {
        let (x, y) = k.centre();
        f.keys[k.light as usize] = pixel(l, Some(k), k.light, x / WIDTH, y / HEIGHT, t, now);
    }
    for (n, &(x, y)) in SIDES.iter().enumerate() {
        f.sides[n] = pixel(l, None, (KEY_LIGHTS + n) as u8, x / WIDTH, y / HEIGHT, t, now);
    }
    dim(&mut f, l.brightness.into());
    f
}

/// Where the lights of the side strips sit, in key units. The order comes from `everest-mac`.
pub(crate) static SIDES: LazyLock<[(f32, f32); SIDE_LIGHTS]> = LazyLock::new(|| {
    let mut at = [(0.0, 0.0); SIDE_LIGHTS];
    let mut line = |lights: &[usize], from: (f32, f32), to: (f32, f32)| {
        for (n, light) in lights.iter().enumerate() {
            let s = (n as f32 + 0.5) / lights.len() as f32;
            at[*light] = (from.0 + (to.0 - from.0) * s, from.1 + (to.1 - from.1) * s);
        }
    };
    let (main, pad) = (18.25, 18.5);
    line(&[13, 14, 15, 7, 6, 5, 4, 3, 2, 1, 0], (0.0, 0.0), (main, 0.0));
    line(&[20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 12], (0.0, HEIGHT), (main, HEIGHT));
    line(&[16, 17, 18, 19], (0.0, 0.0), (0.0, HEIGHT));
    line(&[9, 8, 10, 11], (main, 0.0), (main, HEIGHT));
    line(&[44, 43, 42], (pad, 0.0), (WIDTH, 0.0));
    line(&[35, 36, 37], (pad, HEIGHT), (WIDTH, HEIGHT));
    line(&[31, 32, 33, 34], (pad, 0.0), (pad, HEIGHT));
    line(&[41, 40, 39, 38], (WIDTH, 0.0), (WIDTH, HEIGHT));
    at
});

fn pixel(l: &Lighting, key: Option<&Key>, light: u8, x: f32, y: f32, t: f32, now: &Readings) -> Rgb {
    let pace = 0.25 + f32::from(l.speed) / 50.0;
    let second = l.color2.unwrap_or(l.background);
    let own = |hue: f32| if l.rainbow { hue_to_rgb(hue) } else { l.color };
    match l.effect {
        Effect::Rainbow => hue_to_rgb(x * 0.8 + y * 0.15 - t * pace * 0.15),
        Effect::Aurora => {
            // Two slow waves that never quite line up, brightest along the top.
            let drift = (x * 5.0 + t * pace * 0.5).sin() + (x * 9.0 - t * pace * 0.31 + y * 2.0).sin();
            let glow = 0.3 + 0.7 * wave(x * 4.0 + y * 2.5 + t * pace * 0.6) * (1.0 - y * 0.4);
            let base = if l.rainbow {
                hue_to_rgb(0.4 + 0.2 * drift)
            } else {
                mix(l.color, l.color2.unwrap_or([0, 255, 130]), 0.5 + 0.25 * drift)
            };
            scale(base, glow)
        }
        Effect::Fire => {
            let flicker = noise(light, (t * pace * 7.0) as u32);
            let tongue = wave(x * 17.0 + t * pace * 3.0) * wave(x * 6.0 - t * pace * 2.0);
            heat(y * 0.9 + 0.35 * tongue + 0.25 * flicker - 0.15)
        }
        Effect::Rain => {
            let column = (x * WIDTH) as u8;
            let fall = 0.6 + noise(column, 1) * 0.8;
            let head = (t * pace * 0.4 * fall + noise(column, 2)).fract() * 1.6 - 0.2;
            let behind = head - y;
            let on = if (0.0..0.5).contains(&behind) { (1.0 - behind * 2.0).powi(2) } else { 0.0 };
            mix(l.background, own(x), on)
        }
        Effect::Stars => {
            let turn = t * pace * (0.2 + 0.3 * noise(light, 3)) + noise(light, 4) * 7.0;
            let on = (turn * std::f32::consts::TAU).sin().max(0.0).powi(10);
            mix(l.background, own(noise(light, 5)), on)
        }
        Effect::Sound => {
            // A bar that grows from the middle to both ends.
            let reach = (x - 0.5).abs() * 2.0;
            let on = ((now.sound * 1.15 - reach) * 8.0).clamp(0.0, 1.0);
            let tone = if l.rainbow { hue_to_rgb(0.35 - reach * 0.35) } else { mix(l.color, second, reach) };
            scale(tone, on)
        }
        Effect::Load => load(l, key, x, second, now),
        // The keyboard's own effects, held still.
        Effect::Off => [0; 3],
        Effect::Reactive | Effect::Matrix | Effect::Yeti => l.background,
        _ => own(x),
    }
}

/// Four bars on the four rows of letters and numbers: processor, graphics, memory and disk.
fn load(l: &Lighting, key: Option<&Key>, x: f32, second: Rgb, now: &Readings) -> Rgb {
    let bar = match key.map(|k| k.y) {
        Some(1.25) => now.cpu,
        Some(2.25) => now.gpu,
        Some(3.25) => now.ram,
        Some(4.25) => now.disk,
        _ => return scale(l.color, 0.15),
    };
    // The bars use the main block, which is 15 of the board's 22.5 units wide.
    let along = x * WIDTH / 15.0;
    if along > 1.0 {
        return scale(l.color, 0.15);
    }
    let full =
        if l.color2.is_some() { mix(l.color, second, along) } else { hue_to_rgb(0.36 * (1.0 - along)) };
    scale(full, ((bar - along) * 15.0 + 1.0).clamp(0.06, 1.0))
}

fn wave(v: f32) -> f32 {
    0.5 + 0.5 * v.sin()
}

/// The same "random" number, 0 to 1, for the same light and step.
fn noise(light: u8, step: u32) -> f32 {
    let mut h = (u32::from(light) + 1).wrapping_mul(0x9E37_79B1) ^ step.wrapping_mul(0x85EB_CA77);
    h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    ((h ^ h >> 15) & 0xFFFF) as f32 / 65535.0
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8)
}

pub(crate) fn scale(c: Rgb, by: f32) -> Rgb {
    mix([0; 3], c, by)
}

pub(crate) fn hue_to_rgb(hue: f32) -> Rgb {
    let h = hue.rem_euclid(1.0) * 6.0;
    let part = |shift: f32| ((((h + shift) % 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0) * 255.0) as u8;
    [part(0.0), part(4.0), part(2.0)]
}

fn heat(v: f32) -> Rgb {
    let v = v.clamp(0.0, 1.0);
    if v < 0.4 {
        mix([0; 3], [190, 12, 0], v / 0.4)
    } else if v < 0.75 {
        mix([190, 12, 0], [255, 110, 0], (v - 0.4) / 0.35)
    } else {
        mix([255, 110, 0], [255, 225, 110], (v - 0.75) / 0.25)
    }
}

fn dim(f: &mut Frame, percent: u16) {
    let percent = percent.min(100);
    for v in f.keys.as_flattened_mut().iter_mut().chain(f.sides.as_flattened_mut()) {
        *v = (u16::from(*v) * percent / 100) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(effect: Effect) -> Lighting {
        Lighting { effect, ..Lighting::default() }
    }

    fn light(code: &str) -> usize {
        layout::find(code).unwrap().light as usize
    }

    #[test]
    fn hues_start_at_red_and_go_round() {
        assert_eq!(hue_to_rgb(0.0), [255, 0, 0]);
        assert_eq!(hue_to_rgb(1.0 / 3.0), [0, 255, 0]);
        assert_eq!(hue_to_rgb(2.0 / 3.0), [0, 0, 255]);
        assert_eq!(hue_to_rgb(-1.0), [255, 0, 0]);
    }

    #[test]
    fn moving_effects_move_and_brightness_dims_them() {
        for e in [Effect::Rainbow, Effect::Aurora, Effect::Fire, Effect::Rain, Effect::Stars] {
            let at = |t| render(&look(e), &Paint::default(), t, &Readings::default());
            assert_ne!(at(1.0), at(3.0), "{e:?}");
            let dark =
                render(&Lighting { brightness: 0, ..look(e) }, &Paint::default(), 1.0, &Readings::default());
            assert_eq!(dark, Frame::default(), "{e:?}");
        }
    }

    #[test]
    fn effects_of_the_keyboard_hold_still_as_they_mostly_look() {
        let at = |effect| {
            let l = Lighting { background: [9, 8, 7], ..look(effect) };
            render(&l, &Paint::default(), 1.0, &Readings::default()).keys[light("KeyA")]
        };
        assert_eq!(
            (at(Effect::Static), at(Effect::Reactive), at(Effect::Off)),
            ([0, 68, 255], [9, 8, 7], [0; 3])
        );
    }

    #[test]
    fn sound_grows_from_the_middle() {
        let at = |sound| {
            render(&look(Effect::Sound), &Paint::default(), 0.0, &Readings { sound, ..Default::default() })
        };
        assert_eq!(at(0.0).keys[light("Escape")], [0; 3]);
        assert_ne!(at(0.4).keys[light("BracketLeft")], [0; 3]);
        assert_eq!(at(0.4).keys[light("Escape")], [0; 3]);
        assert_ne!(at(1.0).keys[light("Escape")], [0; 3]);
    }

    #[test]
    fn load_has_one_bar_for_each_row() {
        let now = Readings { cpu: 1.0, ..Default::default() };
        let f = render(&look(Effect::Load), &Paint::default(), 0.0, &now);
        let total = |code| f.keys[light(code)].iter().map(|v| u32::from(*v)).sum::<u32>();
        assert!(total("Equal") > 200, "the processor's bar is full");
        assert!(total("BracketRight") < 60, "the graphics bar is empty");
    }

    #[test]
    fn paint_reaches_the_right_light_and_drops_what_it_does_not_know() {
        let mut p = Paint { sides: [10, 20, 30], ..Paint::default() };
        p.keys.insert("KeyA".into(), [100, 50, 0]);
        p.keys.insert("Nonsense".into(), [1, 1, 1]);
        p.effects.insert("KeyA".into(), Effect::Breathing);
        p.effects.insert("KeyB".into(), Effect::Fire);
        p.tidy();
        assert_eq!((p.keys.len(), p.effects.len()), (1, 1));
        let f = render(&Lighting { brightness: 50, ..look(Effect::Custom) }, &p, 0.0, &Readings::default());
        assert_eq!(f.keys[light("KeyA")], [50, 25, 0]);
        assert_eq!(f.sides[0], [5, 10, 15]);
        assert_eq!(p.key_effects()[light("KeyA")], Some(Effect::Breathing));
    }

    #[test]
    fn signals_cover_only_their_own_keys() {
        let mut f = Frame::default();
        let s = Signals { timer: Some(0.5), microphone_off: true, ..Signals::default() };
        assert!(s.any() && !Signals::default().any());
        s.draw(&mut f, 0.0);
        assert_eq!(f.keys[light("F6")], [0, 255, 90]);
        assert_eq!(f.keys[light("F7")], [0; 3]);
        assert_eq!(f.keys[light("Pause")], [255, 0, 0]);
        assert_eq!(f.keys[light("KeyA")], [0; 3]);
        Signals { flash: Some(true), ..s }.draw(&mut f, 0.0);
        assert_eq!(f.keys[light("KeyA")], [255; 3]);
    }

    #[test]
    fn the_number_row_fills_moves_and_flashes() {
        let at = |bar, t| {
            let mut f = Frame::default();
            Signals { bar: Some(bar), claude: Some(1.0), ..Signals::default() }.draw(&mut f, t);
            f
        };
        let half = at(Bar::Filled(0.5), 0.0);
        assert_eq!((half.keys[light("Digit6")], half.keys[light("Digit7")]), ([0, 110, 255], [0; 3]));
        assert_ne!(half.keys[light("Escape")], [0; 3]);
        assert_ne!(at(Bar::Filled(0.0), 0.0).keys[light("Digit1")], [0; 3]);
        assert_ne!(at(Bar::Moving, 0.0), at(Bar::Moving, 1.0));
        assert_eq!(at(Bar::Ended { good: false, lit: true }, 0.0).keys[light("Equal")], [255, 0, 0]);
    }

    #[test]
    fn pressed_keys_answer_under_signals() {
        let l = Lighting { background: [0; 3], color: [200, 0, 0], brightness: 50, ..look(Effect::Reactive) };
        let (mut f, mut glow) = (Frame::default(), [0.0; KEY_LIGHTS]);
        glow[light("KeyA")] = 1.0;
        react(&mut f, &l, &glow);
        assert_eq!((f.keys[light("KeyA")], f.keys[light("KeyB")]), ([100, 0, 0], [0; 3]));
    }

    #[test]
    fn every_side_light_has_its_own_place() {
        for (n, a) in SIDES.iter().enumerate() {
            assert!(SIDES[n + 1..].iter().all(|b| a != b), "light {n}");
        }
    }
}
