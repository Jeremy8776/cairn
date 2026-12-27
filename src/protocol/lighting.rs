//! Lighting: the keyboard's own effects, a colour for each key, and frames drawn by the PC.

use super::{Report, packet};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    Static,
    Wave,
    Tornado,
    Breathing,
    Reactive,
    Matrix,
    Yeti,
    Off,
    /// A colour for each key, stored in the keyboard.
    Custom,
    // From here on Cairn draws the effect and sends it while it runs. See `crate::live`.
    Rainbow,
    Aurora,
    Fire,
    Rain,
    Stars,
    Sound,
    Load,
}

/// The keyboard's place for the colours of single keys, and its effect number.
const CUSTOM_SLOT: u8 = 6;
const CUSTOM_ID: u8 = 10;

impl Effect {
    pub const ALL: [Effect; 16] = [
        Effect::Static,
        Effect::Wave,
        Effect::Tornado,
        Effect::Breathing,
        Effect::Reactive,
        Effect::Matrix,
        Effect::Yeti,
        Effect::Off,
        Effect::Custom,
        Effect::Rainbow,
        Effect::Aurora,
        Effect::Fire,
        Effect::Rain,
        Effect::Stars,
        Effect::Sound,
        Effect::Load,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Effect::Static => "Static",
            Effect::Wave => "Wave",
            Effect::Tornado => "Tornado",
            Effect::Breathing => "Breathing",
            Effect::Reactive => "Reactive",
            Effect::Matrix => "Matrix",
            Effect::Yeti => "Yeti",
            Effect::Off => "Off",
            Effect::Custom => "Your own colours",
            Effect::Rainbow => "Rainbow",
            Effect::Aurora => "Aurora",
            Effect::Fire => "Fire",
            Effect::Rain => "Rain",
            Effect::Stars => "Stars",
            Effect::Sound => "Sound",
            Effect::Load => "PC load",
        }
    }

    /// Drawn by Cairn, so it only runs while Cairn does.
    pub fn live(self) -> bool {
        self.id().is_none()
    }

    /// The keyboard's number for its own effects.
    fn id(self) -> Option<u8> {
        Some(match self {
            Effect::Static => 0,
            Effect::Breathing => 1,
            Effect::Reactive => 3,
            Effect::Wave => 4,
            Effect::Yeti => 6,
            Effect::Tornado => 7,
            Effect::Matrix => 9,
            Effect::Custom => CUSTOM_ID,
            Effect::Off => 12,
            _ => return None,
        })
    }

    /// Where the profile stores this effect. Live ones borrow the place for single colours, which
    /// stays as it was because nothing of theirs is saved.
    fn slot(self) -> u8 {
        match self {
            Effect::Static => 0,
            Effect::Wave => 1,
            Effect::Tornado => 2,
            Effect::Breathing => 3,
            Effect::Reactive => 4,
            Effect::Matrix => 5,
            Effect::Yeti => 7,
            Effect::Off => 8,
            _ => CUSTOM_SLOT,
        }
    }

    /// The firmware has five speeds per effect. This maps 0 to 100 onto them, slowest first.
    fn speed_code(self, speed: u8) -> u8 {
        let step = match speed {
            0..=12 => 0,
            13..=37 => 1,
            38..=62 => 2,
            63..=87 => 3,
            _ => 4,
        };
        match self {
            Effect::Wave | Effect::Tornado => [10, 9, 8, 7, 6][step],
            Effect::Breathing | Effect::Reactive => [5, 4, 3, 1, 0][step],
            Effect::Matrix => [20, 15, 10, 5, 0][step],
            Effect::Yeti => [10, 7, 5, 3, 0][step],
            _ => 0xFF,
        }
    }
}

/// Where Wave moves to. Tornado turns one way for the first two and the other way for the rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Right,
    Down,
    Left,
    Up,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lighting {
    pub effect: Effect,
    pub color: [u8; 3],
    /// A second colour, for Wave, Breathing and most live effects.
    pub color2: Option<[u8; 3]>,
    pub rainbow: bool,
    pub direction: Direction,
    /// Behind the moving colour, for Reactive, Matrix and Yeti.
    pub background: [u8; 3],
    pub speed: u8,
    pub brightness: u8,
}

impl Default for Lighting {
    fn default() -> Self {
        Lighting {
            effect: Effect::Reactive,
            color: [0, 68, 255],
            color2: None,
            rainbow: false,
            direction: Direction::Right,
            background: [0; 3],
            speed: 50,
            brightness: 100,
        }
    }
}

/// The colour of every light: one for each place in the key matrix, and the strips on the sides.
pub const KEY_LIGHTS: usize = 126;
pub const SIDE_LIGHTS: usize = 45;

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub keys: [[u8; 3]; KEY_LIGHTS],
    pub sides: [[u8; 3]; SIDE_LIGHTS],
}

impl Default for Frame {
    fn default() -> Self {
        Frame { keys: [[0; 3]; KEY_LIGHTS], sides: [[0; 3]; SIDE_LIGHTS] }
    }
}

/// Which effect each key runs when the colours are set key by key. Zero is a steady colour.
pub type KeyEffects = [Option<Effect>; KEY_LIGHTS];

/// The packets that switch a profile to one of the keyboard's own effects.
pub fn show_lighting(profile: u8, l: &Lighting) -> [Report; 2] {
    [select_slot(profile, l.effect), effect_packet(l, false)]
}

/// Keeps the current effect in the keyboard. Without this it is gone after a replug.
pub fn save_lighting(effect: Effect) -> Report {
    packet(&[0x13, 0x55, 0, 0, effect.slot()], &[])
}

/// Changes the profile in use, and the effect it shows.
pub fn select_slot(profile: u8, effect: Effect) -> Report {
    select_place(profile, effect.slot())
}

/// The same for an effect that is only known by the place the keyboard gave for it.
pub fn select_place(profile: u8, place: u8) -> Report {
    packet(&[0x14, 0x00, 0, 0, profile.clamp(1, 5), place.min(8)], &[])
}

/// Opens single-key colours. Brightness is worked into the colours, because this byte is only
/// known to work at full strength.
pub fn open_frames() -> Report {
    packet(&[0x14, 0x2C, CUSTOM_ID, 0, 0xFF, 100], &[])
}

/// The colours of a frame, always in the same order so that unchanged packets can be skipped.
pub fn frame_packets(f: &Frame) -> Vec<Report> {
    let part = |head: [u8; 7], c: &[[u8; 3]]| packet(&head, c.as_flattened());
    let keys = f.keys.chunks(19).enumerate().map(|(n, c)| part([0x14, 0x2C, 0, 1, n as u8, 0x4B, 0], c));
    let sides =
        f.sides.chunks(19).enumerate().map(|(n, c)| part([0x14, 0x2D, CUSTOM_ID, 0, n as u8, 0xFF, 0], c));
    keys.chain(sides).collect()
}

/// Tells every key what to do with its colour. Effects other than a steady colour are set up
/// first, each with its own packet.
pub fn key_effect_packets(l: &Lighting, effects: &KeyEffects) -> Vec<Report> {
    let mut used: Vec<Effect> = effects.iter().flatten().copied().filter(|e| *e != Effect::Static).collect();
    used.sort();
    used.dedup();
    let mut out: Vec<Report> =
        used.iter().map(|&effect| effect_packet(&Lighting { effect, ..l.clone() }, true)).collect();
    let ids = effects.map(|e| e.and_then(Effect::id).unwrap_or(0));
    out.extend(ids.chunks(60).enumerate().map(|(n, c)| packet(&[0x14, 0xA0, n as u8, 1], c)));
    out
}

/// `shared` is set when only some of the keys run this effect.
fn effect_packet(l: &Lighting, shared: bool) -> Report {
    let e = l.effect;
    let mut d = [0u8; 62];
    d[0] = e.id().unwrap_or(0);
    d[1] = shared.into();
    d[2] = e.speed_code(l.speed);
    d[3] = l.brightness.min(100);
    if matches!(e, Effect::Wave | Effect::Tornado) {
        block_colours(l, &mut d);
        return packet(&[0x14, 0x2C], &d);
    }
    d[5] = 0xFF;
    d[6] = 0xFF;
    match e {
        Effect::Off => d[4] = 0xFF,
        Effect::Static | Effect::Breathing | Effect::Reactive | Effect::Matrix if l.rainbow => d[4] = 2,
        _ => {
            d[7..10].copy_from_slice(&l.color);
            if let (Effect::Breathing, Some(second)) = (e, l.color2) {
                d[4] = 16;
                d[10..13].copy_from_slice(&second);
            }
        }
    }
    if matches!(e, Effect::Reactive | Effect::Matrix | Effect::Yeti) {
        d[16..19].copy_from_slice(&l.background);
    }
    packet(&[0x14, 0x2C], &d)
}

/// Wave and Tornado hold a list of colour blocks: how many, then level and colour for each.
fn block_colours(l: &Lighting, d: &mut [u8; 62]) {
    let forward = matches!(l.direction, Direction::Right | Direction::Down);
    d[5] = match (l.effect, l.direction) {
        (Effect::Tornado, _) => 9 + u8::from(forward),
        (_, Direction::Right) => 0,
        (_, Direction::Down) => 2,
        (_, Direction::Left) => 4,
        (_, Direction::Up) => 6,
    };
    let blocks: &[(u8, [u8; 3])] = match l.color2 {
        _ if l.rainbow => {
            d[4] = 2;
            d[6] = 2;
            d[8] = 0xFF;
            d[12] = 0xFF;
            return;
        }
        Some(second) if l.effect == Effect::Wave => {
            d[6] = 2;
            &[(25, l.color), (50, second), (75, l.color), (100, second)]
        }
        _ => {
            d[12] = 0xFF;
            &[(100, l.color)]
        }
    };
    d[7] = blocks.len() as u8;
    for (place, (level, color)) in d[8..].chunks_mut(4).zip(blocks) {
        place[0] = *level;
        place[1..].copy_from_slice(color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reactive_matches_the_vendor_layout() {
        let l = Lighting { speed: 100, background: [9, 8, 7], ..Lighting::default() };
        let [slot, effect] = show_lighting(1, &l);
        assert_eq!(&slot[..6], &[0x14, 0, 0, 0, 1, 4]);
        assert_eq!(&effect[..12], &[0x14, 0x2C, 3, 0, 0, 100, 0, 0xFF, 0xFF, 0, 68, 255]);
        assert_eq!(&effect[18..21], &[9, 8, 7]);
        assert_eq!(&save_lighting(l.effect)[..5], &[0x13, 0x55, 0, 0, 4]);
        assert_eq!(select_slot(9, Effect::Static)[4], 5);
        assert_eq!(select_place(2, 7)[4..6], [2, 7]);
    }

    #[test]
    fn wave_uses_a_colour_block_and_off_has_no_colour() {
        let l = Lighting { effect: Effect::Wave, brightness: 75, speed: 100, ..Lighting::default() };
        let wave = effect_packet(&l, false);
        assert_eq!(&wave[..15], &[0x14, 0x2C, 4, 0, 6, 75, 0, 0, 0, 1, 100, 0, 68, 255, 0xFF]);
        let off = effect_packet(&Lighting { effect: Effect::Off, ..Lighting::default() }, false);
        assert_eq!(&off[2..12], &[12, 0, 255, 100, 255, 255, 255, 0, 0, 0]);
    }

    #[test]
    fn two_colours_rainbow_and_direction() {
        let two = Lighting { color2: Some([7, 8, 9]), speed: 0, ..Lighting::default() };
        let wave = Lighting { effect: Effect::Wave, direction: Direction::Left, ..two.clone() };
        assert_eq!(
            &effect_packet(&wave, false)[6..26],
            &[0, 4, 2, 4, 25, 0, 68, 255, 50, 7, 8, 9, 75, 0, 68, 255, 100, 7, 8, 9]
        );
        let breathing = effect_packet(&Lighting { effect: Effect::Breathing, ..two }, false);
        assert_eq!((breathing[6], &breathing[9..15]), (16, &[0, 68, 255, 7, 8, 9][..]));
        let rainbow = Lighting { effect: Effect::Tornado, rainbow: true, ..Lighting::default() };
        assert_eq!(&effect_packet(&rainbow, false)[6..15], &[2, 10, 2, 0, 0xFF, 0, 0, 0, 0xFF]);
        // Yeti has no rainbow, so the colour has to stay.
        let yeti = Lighting { effect: Effect::Yeti, rainbow: true, ..Lighting::default() };
        assert_eq!(&effect_packet(&yeti, false)[6..12], &[0, 0xFF, 0xFF, 0, 68, 255]);
    }

    #[test]
    fn a_frame_fills_seven_key_packets_and_three_for_the_sides() {
        let mut f = Frame::default();
        f.keys[19] = [1, 2, 3];
        f.sides[44] = [4, 5, 6];
        let p = frame_packets(&f);
        assert_eq!(p.len(), 10);
        assert_eq!(&p[1][..10], &[0x14, 0x2C, 0, 1, 1, 0x4B, 0, 1, 2, 3]);
        assert_eq!(&p[9][..7], &[0x14, 0x2D, 10, 0, 2, 0xFF, 0]);
        assert_eq!(&p[9][25..28], &[4, 5, 6]);
    }

    #[test]
    fn keys_can_run_different_effects() {
        let mut effects: KeyEffects = [None; KEY_LIGHTS];
        effects[0] = Some(Effect::Static);
        effects[61] = Some(Effect::Reactive);
        effects[62] = Some(Effect::Reactive);
        let p = key_effect_packets(&Lighting::default(), &effects);
        assert_eq!(p.len(), 4);
        assert_eq!(&p[0][..4], &[0x14, 0x2C, 3, 1]);
        assert_eq!(&p[1][..5], &[0x14, 0xA0, 0, 1, 0]);
        assert_eq!(&p[2][..7], &[0x14, 0xA0, 1, 1, 0, 3, 3]);
    }

    #[test]
    fn live_effects_have_no_number_of_their_own() {
        let live: Vec<_> = Effect::ALL.into_iter().filter(|e| e.live()).collect();
        assert_eq!(live.len(), 7);
        assert!(live.iter().all(|e| e.slot() == CUSTOM_SLOT));
    }
}
