//! The things a dash is made of, as they are kept in the settings and changed in the window. Everything here
//! turns into items for the board, and what cannot be drawn is refused with a reason in plain words.

use super::board::{self, HEAT, Item, LEFT, MIDDLE, NOUGHTS, RIGHT, STEPS, TRACK, TWICE, Value};
use super::{signs, words::cropped, words::words};
use serde::{Deserialize, Serialize};

pub type Rgb = [u8; 3];

/// Lists of values with what the window calls them.
macro_rules! values {
    ($(#[$note:meta])* $list:ident { $($id:ident $name:literal $value:ident,)+ }) => {
        $(#[$note])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $list { $($id,)+ }

        impl $list {
            pub const ALL: &[($list, &str)] = &[$(($list::$id, $name),)+];
            fn value(self) -> Value {
                match self { $($list::$id => Value::$value,)+ }
            }
            fn name(self) -> &'static str {
                match self { $($list::$id => $name,)+ }
            }
        }
    };
}
values! {
    /// From 0 to 100, for bars and rings.
    Share {
        Cpu "Processor" Cpu, Gpu "Graphics" Gpu, Ram "Memory" Ram, Disk "Disk" Disk,
        Network "Network" NetworkShare, Volume "Volume" Volume, Hour "This hour" HourShare,
        Timer "Timer" TimerShare,
    }
}
values! {
    /// For numbers.
    Figure {
        Cpu "Processor" Cpu, Gpu "Graphics" Gpu, Ram "Memory" Ram, Disk "Disk" Disk,
        Network "Network in MB/s" Network, Volume "Volume" Volume, Hour "Hours" Hour,
        Minute "Minutes" Minute, TimerMinutes "Timer minutes" TimerMinutes,
        TimerSeconds "Timer seconds" TimerSeconds,
    }
}
values! {
    /// What the last two minutes are kept of, for graphs.
    Series {
        Cpu "Processor" Cpu, Gpu "Graphics" Gpu, Ram "Memory" Ram, Disk "Disk" Disk, Network "Network" Network,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Small,
    Medium,
    Large,
}

/// Where a number stands in the room for its three digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stands {
    Left,
    Middle,
    Right,
}

/// One thing on a dash. Without a colour it goes from green to red with its value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Part {
    Bar {
        x: u8,
        y: u8,
        wide: u8,
        high: u8,
        value: Share,
        colour: Option<Rgb>,
    },
    Number {
        x: u8,
        y: u8,
        value: Figure,
        size: Size,
        stands: Stands,
        colour: Option<Rgb>,
    },
    Label {
        x: u8,
        y: u8,
        text: String,
        large: bool,
        colour: Rgb,
    },
    Graph {
        x: u8,
        y: u8,
        wide: u8,
        high: u8,
        value: Series,
        colour: Rgb,
    },
    /// x and y are its middle.
    Ring {
        x: u8,
        y: u8,
        outer: u8,
        inner: u8,
        value: Share,
        colour: Option<Rgb>,
    },
    /// A plain area, for lines and dots.
    Block {
        x: u8,
        y: u8,
        wide: u8,
        high: u8,
        colour: Rgb,
        /// Shown only while the timer runs.
        timer: bool,
    },
    /// Claude's name, shown only while it waits, in a colour that says why.
    Claude {
        x: u8,
        y: u8,
    },
    /// The spinning figure, always in the same place. Which one it is counts for all dashes, see `Looks`.
    Film,
}

fn on_screen(c: Rgb) -> u16 {
    let [r, g, b] = c.map(u16::from);
    // The darkest blue would be taken for "green to red with the value".
    Some(board::rgb(r, g, b)).filter(|c| *c != HEAT).unwrap_or(0)
}

impl Part {
    /// What the window calls it.
    pub fn name(&self) -> String {
        match self {
            Part::Bar { value, .. } => format!("Bar ({})", value.name()),
            Part::Number { value, .. } => format!("Number ({})", value.name()),
            Part::Label { text, .. } => format!("Label ({})", text.trim()),
            Part::Graph { value, .. } => format!("Graph ({})", value.name()),
            Part::Ring { value, .. } => format!("Ring ({})", value.name()),
            Part::Block { .. } => "Block".into(),
            Part::Claude { .. } => "Claude's name".into(),
            Part::Film => "Figure".into(),
        }
    }

    pub fn item(&self) -> Result<Item, String> {
        let heat = |c: Option<Rgb>| c.map_or(HEAT, on_screen);
        let some = |wide: u8, high: u8| {
            if wide == 0 || high == 0 { Err(format!("{} has no size.", self.name())) } else { Ok(()) }
        };
        Ok(match *self {
            Part::Bar { x, y, wide, high, value, colour } => {
                some(wide, high)?;
                board::bar([x, y, wide, high], value.value(), heat(colour), TRACK)
            }
            Part::Number { x, y, value, size, stands, colour } => {
                // The small digits come without the empty line above them, see firmware/font.py.
                let (digits, twice, y) = match size {
                    Size::Small => (signs::SMALL, 0, y.saturating_add(1)),
                    Size::Medium => (signs::LARGE, 0, y),
                    Size::Large => (signs::LARGE, TWICE, y),
                };
                let (places, stands) = match (value, stands) {
                    (Figure::Hour | Figure::Minute | Figure::TimerSeconds, _) => (2, NOUGHTS),
                    (_, Stands::Left) => (3, LEFT),
                    (_, Stands::Middle) => (3, MIDDLE),
                    (_, Stands::Right) => (3, RIGHT),
                };
                board::number(digits, places, stands | twice, [x, y], value.value(), heat(colour))
            }
            Part::Label { x, y, ref text, large, colour } => words(text, large, [x, y], on_screen(colour))?,
            Part::Graph { x, y, wide, high, value, colour } => {
                some(wide, high)?;
                // Four pixels for each step, and one step more than fits is needed at the left end.
                if wide % 4 != 0 || usize::from(wide / 4) >= STEPS {
                    let most = (STEPS - 1) * 4;
                    return Err(format!("A graph can be up to {most} wide, in steps of 4."));
                }
                board::graph([x, y, wide, high], value.value(), on_screen(colour))
            }
            Part::Ring { x, y, outer, inner, value, colour } => {
                if inner == 0 || inner >= outer || outer > 118 {
                    return Err(format!("{} has a size that cannot be drawn.", self.name()));
                }
                board::ring([x, y], outer, inner, value.value(), heat(colour))
            }
            Part::Block { x, y, wide, high, colour, timer } => {
                some(wide, high)?;
                let (place, colour) = ([x, y, wide, high], on_screen(colour));
                if timer {
                    board::bar(place, Value::TimerRuns, colour, 0)
                } else {
                    board::area(place, colour)
                }
            }
            // A number of one digit: tens have a nought at the end, which is the name, so the value is free to
            // choose the colour, and to hide it.
            Part::Claude { x, y } => {
                cropped(board::number(signs::CLAUDE, 1, LEFT, [x, y], Value::Claude, HEAT))
            }
            Part::Film => board::film(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = [255, 0, 0];

    #[test]
    fn the_darkest_blue_stays_a_colour() {
        assert_eq!(on_screen([0, 0, 8]), 0);
        assert_eq!((on_screen(RED), on_screen([0, 0, 16])), (0xF800, 2));
        let bar = |colour| Part::Bar { x: 1, y: 2, wide: 3, high: 4, value: Share::Timer, colour };
        assert_eq!(bar(None).item().unwrap().bytes[6..8], [1, 0]);
        assert_eq!(bar(Some([0, 0, 8])).item().unwrap().bytes[6..8], [0, 0]);
    }

    #[test]
    fn what_cannot_be_drawn_is_refused() {
        let graph = |wide| Part::Graph { x: 0, y: 0, wide, high: 9, value: Series::Cpu, colour: RED };
        assert!(graph(168).item().is_ok());
        assert!(graph(0).item().is_err() && graph(90).item().is_err() && graph(172).item().is_err());
        let ring = |outer, inner| Part::Ring { x: 1, y: 1, outer, inner, value: Share::Cpu, colour: None };
        assert!(ring(118, 1).item().is_ok());
        assert!(ring(50, 50).item().is_err() && ring(50, 0).item().is_err() && ring(119, 50).item().is_err());
        let block = Part::Block { x: 0, y: 0, wide: 3, high: 0, colour: RED, timer: false };
        assert_eq!(block.item().unwrap_err(), "Block has no size.");
    }

    #[test]
    fn they_are_read_as_the_window_writes_them() {
        let read = |text| serde_json::from_str::<Part>(text);
        let number = r#"{"kind":"number","x":9,"y":8,"value":"timer-minutes","size":"large","stands":"left","colour":null}"#;
        let is = Part::Number {
            x: 9,
            y: 8,
            value: Figure::TimerMinutes,
            size: Size::Large,
            stands: Stands::Left,
            colour: None,
        };
        assert_eq!(read(number).unwrap(), is);
        assert_eq!(is.name(), "Number (Timer minutes)");
        assert_eq!(read(r#"{"kind":"film"}"#).unwrap(), Part::Film);
        assert!(read(r#"{"kind":"claude","x":300,"y":8}"#).is_err());
        assert!(
            read(r#"{"kind":"graph","x":3,"y":8,"wide":8,"high":8,"value":"volume","colour":[1,2,3]}"#)
                .is_err()
        );
    }
}
