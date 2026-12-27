//! What goes to the worker's thread and what comes back from it.

use crate::actions::Act;
use crate::config::{Dial, Habits};
use crate::dash::looks::Shown;
use crate::lights::Look;
use crate::protocol::{ClockFace, Dock, GameMode, Place, Playback, Step};
use crate::watch::Watched;
use image::RgbImage;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

/// Something for the thread to do. Keys go by the keyboard's own numbers.
#[derive(Debug)]
pub enum Request {
    /// Show a look and keep it in the keyboard.
    Look(Look),
    Profile {
        profile: u8,
        look: Look,
    },
    /// Jobs for keys of the profile in use.
    Keys(Vec<(u8, KeyJob)>),
    /// `copy` is where the window's copy goes once the keyboard has the picture.
    Picture {
        place: Place,
        image: RgbImage,
        copy: PathBuf,
    },
    /// The figures for the spinning dash, in the place of the dial's picture.
    Shapes,
    Face(ClockFace),
    Dock(Dock),
    Game(GameMode),
    Indicators(bool),
    /// Lights on or off by hand.
    Lights(bool),

    // From here on nothing is written to the keyboard.
    /// The look of the profile that the keyboard changed to by itself.
    Adopt {
        profile: u8,
        look: Look,
    },
    Dial(Dial),
    /// Other dashes on the dial, or another figure.
    Dashes(Shown),
    Habits(Habits),
    CapsLock(bool),
    Watch(Vec<Watched>),
    /// Report where this key shows up the next time a single key goes down.
    Learn(Option<String>),
    /// Minutes, or `None` to stop.
    Timer(Option<u16>),
    /// Show every status light once.
    Demo,
    /// Leave the keyboard with its stored lighting. The sender hears when that is done.
    Stop(Sender<()>),
}

/// What a key does by itself, in the keyboard's own terms.
#[derive(Clone, Debug, PartialEq)]
pub enum KeyJob {
    Function(u16),
    Shortcut { press: u8, modifiers: u8 },
    Macro { playback: Playback, steps: Vec<Step> },
}

/// Something that happened at the keyboard.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Profile(u8),
    Pressed(Vec<Act>),
    Learnt {
        code: String,
        place: (u8, u8),
    },
    /// The dial has all of the figures.
    Shapes,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Starting,
    Connected,
    /// Base Camp has the keyboard.
    StandingBy,
    Unavailable(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub state: State,
    /// Counts up with every finished request, so the menu can tell results apart.
    pub finished: u64,
    pub error: Option<String>,
    /// How far a picture has got, in percent, while one is being sent.
    pub progress: Option<u8>,
    /// The profile the keyboard is known to use.
    pub profile: Option<u8>,
    /// As read from the keyboard.
    pub dock: Option<Dock>,
    pub face: ClockFace,
}

/// Everything the thread needs to know from the settings.
#[derive(Clone, Debug)]
pub struct Setup {
    pub profile: u8,
    pub look: Look,
    pub dial: Dial,
    /// Our dashes on the dial.
    pub dashes: Shown,
    pub habits: Habits,
    pub watched: Vec<Watched>,
}
