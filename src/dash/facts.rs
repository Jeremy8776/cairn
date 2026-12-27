//! What the window is told once about dashes, and the figures of a made-up PC to draw them with.

use super::board::{self, STEPS, Value};
use super::looks::{self, Looks};
use super::{Dash, HOLD, Now, film, parts, shapes, words};
use crate::picture::base64;
use crate::protocol::Time;
use crate::stats::Sample;

/// What the window needs to know once about dashes: the values there are, the most of everything, figures to
/// draw with while there are no real ones, and which values are asleep most of the time. Those come in pairs:
/// the first one tells whether the second one is asleep.
pub fn facts() -> serde_json::Value {
    let asleep = [
        (Value::Claude, Value::Claude),
        (Value::TimerMinutes, Value::TimerRuns),
        (Value::TimerMinutes, Value::TimerShare),
        (Value::TimerMinutes, Value::TimerSeconds),
        (Value::TimerMinutes, Value::TimerMinutes),
    ];
    serde_json::json!({
        "shares": parts::Share::ALL,
        "figures": parts::Figure::ALL,
        "series": parts::Series::ALL,
        "sample": sample(),
        "volume": Looks::volume(),
        "hold": HOLD,
        "asleep": asleep.map(|(tells, id)| [tells as u8, id as u8]),
        "parts": looks::MOST_PARTS,
        "own": looks::MOST_OWN,
        "pages": board::MOST_PAGES,
        "name": looks::LONGEST_NAME,
        "text": words::LONGEST,
        "steps": STEPS,
        "film": {
            "store": base64(film::STORE),
            "shapes": film::SHAPES,
            "turn": shapes::TURN,
            "slow": film::SLOW,
        },
    })
}

/// A made-up PC that gets busy, with a timer running and Claude waiting.
pub fn sample() -> Now {
    let mut dash = Dash::new();
    for n in 0..150u16 {
        let wave = |low: u16, high: u16, every: u16| low + n % every * (high - low) / every;
        let s = Sample {
            cpu: wave(20, 56, 31),
            gpu: wave(40, 87, 47),
            ram: 50 + n / 12,
            disk: wave(0, 60, 23),
            network: wave(0, 40, 17),
        };
        dash.note(s, Time { month: 12, day: 26, hour: 14, minute: 25, second: 0 }, false);
    }
    dash.around(Some(54), Some((760, 1500)), Some(true));
    dash.now()
}
