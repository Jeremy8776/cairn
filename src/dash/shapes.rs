//! Made by tools/make-shapes.py. Do not edit.

use super::film::Shape;

/// Frames in a whole turn. A figure that looks the same from behind has half of them.
pub const TURN: u8 = 46;
/// Steps of loudness, each with a tone of its own.
pub const LEVELS: u8 = 8;
#[rustfmt::skip]
pub const SHAPES: [Shape; 6] = [
    Shape { name: "Smiley", tone: 0, frame: 64, frames: 23 },
    Shape { name: "Rose", tone: 8, frame: 87, frames: 46 },
    Shape { name: "Skull", tone: 16, frame: 133, frames: 46 },
    Shape { name: "Heart", tone: 24, frame: 179, frames: 23 },
    Shape { name: "Alien", tone: 32, frame: 202, frames: 23 },
    Shape { name: "Ghost", tone: 40, frame: 225, frames: 23 },
];
