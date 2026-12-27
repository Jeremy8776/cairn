//! Words for labels, put together from letters that `firmware/font.py` made beforehand.
//!
//! The dial gets each label as a picture, so the letters stay in Cairn and any word works without a change
//! to the dial's program. A label takes about 25 bytes for each letter.

use super::board::{Item, Sign, TWICE, label};
use super::signs::{self, LETTER_HIGH, LETTERS};

/// More than fits on the glass anyway.
pub const LONGEST: usize = 24;
/// The lines above the ones for tails, as in g and y.
const HIGH: usize = 10;
/// These were made whole, with finer steps between their letters.
const WHOLE: [(&str, Sign); 6] = [
    ("CPU", signs::CPU),
    ("GPU", signs::GPU),
    ("RAM", signs::RAM),
    ("DISK", signs::DISK),
    ("NET", signs::NET),
    ("MB/s", signs::MBS),
];

/// The label for a text. An error says what is wrong with the text.
pub fn words(text: &str, large: bool, place: [u8; 2], colour: u16) -> Result<Item, String> {
    if text.trim().is_empty() {
        return Err("A label has no text yet.".into());
    }
    if text.chars().count() > LONGEST {
        return Err(format!("A label can have {LONGEST} letters at most."));
    }
    let whole = WHOLE.iter().find(|(name, _)| *name == text && !large);
    if let Some((_, s)) = whole {
        return Ok(cropped(label(s.bits().into(), [s.wide, s.high], 0, place, colour)));
    }
    let letters = text.chars().map(|c| {
        let found = LETTERS.iter().find(|(l, _, _)| *l == c);
        found.ok_or_else(|| format!("Cairn has no letter {c} for labels."))
    });
    let letters = letters.collect::<Result<Vec<_>, _>>()?;
    let high = usize::from(LETTER_HIGH);
    // The levels of all pixels, line by line, with an empty column at both ends.
    let mut lines = vec![vec![0u8]; high];
    for (_, wide, at) in letters {
        let wide = usize::from(*wide);
        for (y, line) in lines.iter_mut().enumerate() {
            line.extend(
                (y * wide..(y + 1) * wide).map(|i| signs::BITS[usize::from(*at) + i / 4] >> (i % 4 * 2) & 3),
            );
        }
    }
    lines.iter_mut().for_each(|l| l.push(0));
    if lines[HIGH..].iter().flatten().all(|p| *p == 0) {
        lines.truncate(HIGH);
    }
    let wide = lines[0].len();
    if large {
        // The dial smooths these with the pixels beside them, so they need an empty edge all round.
        lines.insert(0, vec![0; wide]);
        lines.push(vec![0; wide]);
    }
    let size = u8::try_from(wide).ok().filter(|w| u32::from(*w) << u32::from(large) <= 236);
    let size = size.ok_or("A label is wider than the dial.")?;
    let pixels: Vec<u8> = lines.concat();
    let item =
        label(packed(&pixels), [size, lines.len() as u8], if large { TWICE } else { 0 }, place, colour);
    Ok(if large { item } else { cropped(item) })
}

/// Four pixels in a byte, the first one lowest.
fn packed(pixels: &[u8]) -> Vec<u8> {
    pixels.chunks(4).map(|four| four.iter().rev().fold(0, |b, p| b << 2 | p)).collect()
}

/// The same picture without its empty edges, as the dial has little room. Only for one that is not drawn at
/// twice its size, which needs them.
pub fn cropped(mut item: Item) -> Item {
    let [x, y, wide, high] = [1, 2, 3, 4].map(|n| usize::from(item.bytes[n]));
    let level = |x: usize, y: usize| item.bits[(y * wide + x) / 4] >> ((y * wide + x) % 4 * 2) & 3;
    let lit_columns: Vec<_> = (0..wide).filter(|x| (0..high).any(|y| level(*x, y) > 0)).collect();
    let lit_lines: Vec<_> = (0..high).filter(|y| (0..wide).any(|x| level(x, *y) > 0)).collect();
    let (&[left, .., right], &[top, .., bottom]) = (&lit_columns[..], &lit_lines[..]) else { return item };
    let pixels: Vec<u8> =
        (top..=bottom).flat_map(|y| (left..=right).map(move |x| (x, y))).map(|(x, y)| level(x, y)).collect();
    // Past the right end of a byte there is no glass, so it is refused there all the same.
    let place = [x + left, y + top, right - left + 1, bottom - top + 1];
    item.bytes[1..5].copy_from_slice(&place.map(|n| n.min(255) as u8));
    item.bits = packed(&pixels);
    item
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much of the label is lit in each line.
    fn lines(i: &Item) -> Vec<u32> {
        let (wide, high) = (usize::from(i.bytes[3]), usize::from(i.bytes[4]));
        let level = |at: usize| u32::from(i.bits[at / 4] >> (at % 4 * 2) & 3);
        (0..high).map(|y| (0..wide).map(|x| level(y * wide + x)).sum()).collect()
    }

    #[test]
    fn letters_become_one_picture() {
        let up = words("HOME", false, [60, 90], 0xFFFF).unwrap();
        // The letters are 41 wide in all, and nothing empty is left at the edges.
        let [x, y, wide, high] = up.bytes[1..5] else { unreachable!() };
        assert!((61..64).contains(&x) && (37..41).contains(&wide) && x + wide <= 60 + 42, "{:?}", up.bytes);
        assert_eq!((y, high, up.bits.len()), (90, 10, (usize::from(wide) * 10).div_ceil(4)));
        let lit = lines(&up);
        assert!(lit.iter().all(|l| *l > 0), "{lit:?}");
        // Tails need more lines, and a large one an empty edge.
        assert!(words("Play", false, [0, 0], 0).unwrap().bytes[4] > 11);
        let large = words("HOME", true, [0, 0], 0).unwrap();
        assert_eq!((large.bytes[0] & TWICE, large.bytes[4]), (TWICE, 12));
        let lit = lines(&large);
        assert_eq!((lit[0], lit[11]), (0, 0));
    }

    #[test]
    fn all_letters_are_there_and_others_are_refused() {
        for c in (' '..='~').chain("£°".chars()) {
            assert!(words(&format!("a{c}"), false, [0, 0], 0).is_ok(), "{c}");
        }
        for bad in ["", "  ", "日本", "WWWWWWWWWWWWWWWWWWWW", "aaaaaaaaaaaaaaaaaaaaaaaaaaa"] {
            assert!(words(bad, false, [0, 0], 0).is_err(), "{bad}");
        }
        assert!(words("WWWWWWWWWW", true, [0, 0], 0).is_err());
    }
}
