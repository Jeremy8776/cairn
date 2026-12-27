//! What an item covers on the screen: whether all of it is behind the round glass, and whether two items lie
//! over each other. Worked out pixel by pixel, the way `firmware/dash.c` draws them.

use super::board::{ARC, FILM, Item, SIGN};

/// The screen, and the circle of the glass in front of it.
const WIDE: i32 = 240;
const HIGH: i32 = 204;
const MIDDLE: i32 = 120;
const RADIUS: i32 = 118;

/// The rectangle an item is drawn in: left, top, right and bottom. Of a ring, the square round it.
pub fn room(i: &Item) -> [i32; 4] {
    let [x, y, wide, high] = [1, 2, 3, 4].map(|n| i32::from(i.bytes[n]));
    match i.bytes[0] & 7 {
        SIGN => {
            let (twice, places) = (i.bytes[0] >> 7, i32::from(i.bytes[0] >> 3 & 3).max(1));
            [x, y, x + (wide << twice) * places, y + (high << twice)]
        }
        ARC => [x - wide, y - wide, x + wide, y + wide],
        _ => [x, y, x + wide, y + high],
    }
}

/// How far the middle of a pixel is from a point, in halves of a pixel, and squared.
fn far(x: i32, y: i32, [to_x, to_y]: [i32; 2]) -> i32 {
    (2 * (x - to_x) + 1).pow(2) + (2 * (y - to_y) + 1).pow(2)
}

fn in_glass(x: i32, y: i32) -> bool {
    y < HIGH && far(x, y, [MIDDLE, MIDDLE]) <= 4 * RADIUS * RADIUS
}

/// The pixels that an item draws. The corners of a film are always empty, tools/make-shapes.py makes sure of it.
fn pixels(i: &Item) -> impl Iterator<Item = (i32, i32)> {
    let [left, top, right, bottom] = room(i);
    let (ring, film) = (i.bytes[0] & 7 == ARC, i.bytes[0] & 7 == FILM);
    let ([x, y], [outer, inner]) = ([1, 2].map(|n| i.bytes[n].into()), [3, 4].map(|n| i32::from(i.bytes[n])));
    let lit = move |at: &(i32, i32)| {
        if film {
            return in_glass(at.0, at.1);
        }
        let far = far(at.0, at.1, [x, y]);
        let (across, down) = ((2 * (at.0 - x) + 1).abs(), 2 * (at.1 - y) + 1);
        !ring || far <= 4 * outer * outer && far >= 4 * inner * inner && across > down
    };
    (top..bottom).flat_map(move |y| (left..right).map(move |x| (x, y))).filter(lit)
}

/// Whether a part of the item cannot be seen.
pub fn hidden(i: &Item) -> bool {
    pixels(i).any(|(x, y)| !in_glass(x, y))
}

/// The first two items that lie over each other. The dial draws an item again when its value changes, and
/// then it covers the other one.
pub fn crossing(items: &[Item]) -> Option<(usize, usize)> {
    let mut owners = vec![None; (WIDE * HIGH) as usize];
    for (n, i) in items.iter().enumerate() {
        for (x, y) in pixels(i).filter(|(x, y)| (0..WIDE).contains(x) && (0..HIGH).contains(y)) {
            match &mut owners[(y * WIDE + x) as usize] {
                Some(other) if *other != n => return Some((*other, n)),
                owner => *owner = Some(n),
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dash::board::{HEAT, LEFT, TWICE, Value, area, number, ring};
    use crate::dash::signs;

    #[test]
    fn the_glass_is_round_and_its_lowest_part_has_no_screen() {
        assert!(!hidden(&area([40, 40, 160, 160], 0)));
        assert!(hidden(&area([10, 10, 20, 20], 0)));
        assert!(!hidden(&area([90, 194, 60, 10], 0)) && hidden(&area([90, 195, 60, 10], 0)));
        assert!(hidden(&area([200, 100, 80, 10], 0)), "past the edge of the screen");
        // The digits count with all the room they may take.
        let digits = |x| number(signs::LARGE, 3, LEFT | TWICE, [x, 90], Value::Cpu, HEAT);
        assert!(!hidden(&digits(54)) && hidden(&digits(120)));
    }

    #[test]
    fn a_ring_is_open_at_the_bottom_and_in_the_middle() {
        let full = |x| ring([x, 120], 118, 100, Value::Cpu, HEAT);
        assert!(!hidden(&full(120)) && hidden(&full(124)));
        assert!(hidden(&ring([60, 60], 60, 40, Value::Cpu, HEAT)));
        let middle = area([80, 80, 80, 80], 0);
        let gap = area([95, 175, 50, 20], 0);
        assert_eq!(crossing(&[full(120), middle.clone(), gap]), None);
        assert_eq!(crossing(&[middle, full(120), area([110, 5, 20, 10], 0)]), Some((1, 2)));
    }
}
