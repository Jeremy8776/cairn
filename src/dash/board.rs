//! The board: pages of bars, signs, graphs and rings, packed into the bytes that the dial draws from.
//!
//! The dial's own program (`firmware/dash.c`) and the window (`ui/dash.js`) both draw from these bytes, so
//! a new page needs no work on either. The layout here must be the one they read. It is described in
//! `firmware/README.md`. The visible part of the screen is 240 x 204 pixels behind round glass, with the
//! middle of the circle at 120, 120 and a radius of 118.

use super::signs::BITS;

/// The room for everything on the dial, and how much of it dashes can take.
pub const SIZE: usize = 0xDC0;
pub const ROOM: usize = SIZE - ITEMS;
/// Values and history are below this place, the pages from here on.
pub const PAGES: usize = 0x100;
const ITEMS: usize = PAGES + 16;
const ITEM: usize = 12;

/// The numbers that items show, two bytes each from the start of the board.
#[derive(Clone, Copy)]
pub enum Value {
    Cpu,
    Gpu,
    Ram,
    Disk,
    Network,
    /// The newest step of the history.
    Head,
    Hour,
    Minute,
    Volume,
    /// Minutes and seconds left on the timer, and 100 while it runs.
    TimerMinutes,
    TimerSeconds,
    TimerRuns,
    /// Whether Claude Code waits, as a colour: see [`ASKING`] and [`FINISHED`].
    Claude,
    /// Always 0, for items that never change.
    Still,
    /// These are other values as a part of 100, for bars and rings: the network on the scale of its graph, how
    /// much of the hour is over, and how much of the timer is left.
    NetworkShare,
    HourShare,
    TimerShare,
    /// How long the volume's page stays after the last turn, in rounds of the dial's main loop. The dial's own
    /// program reads this one, so its place must stay.
    Hold,
    /// The frame of the spinning figure, and 256 times its tone: see [`super::film`].
    Film,
}

/// From here on a number or a sign is not shown.
pub const HIDDEN: u16 = 1000;
/// The colour of Claude's name: amber when it needs an answer, green when it has finished.
pub const ASKING: u16 = 60;
pub const FINISHED: u16 = 0;

/// The dial's main loop takes about 3 ms.
pub const fn rounds(ms: u16) -> u16 {
    ms / 3
}

/// History: for each step one byte for each of the first five values, 0 to 100.
pub const HISTORY: usize = 38;
pub const SERIES: usize = 5;
pub const STEPS: usize = (PAGES - HISTORY) / SERIES;

/// Most pages on the dial, and most items on one of them.
pub const MOST_PAGES: usize = 5;
pub const MOST_ITEMS: usize = 24;

/// A small picture in [`BITS`], or `count` of them, one after the other, for the digits.
#[derive(Clone, Copy, Debug)]
pub struct Sign {
    pub wide: u8,
    pub high: u8,
    pub count: u8,
    pub at: u16,
}

impl Sign {
    pub fn bits(self) -> &'static [u8] {
        let one = (usize::from(self.wide) * usize::from(self.high)).div_ceil(4);
        &BITS[self.at.into()..][..one * usize::from(self.count)]
    }
}

/// One thing on a page.
#[derive(Clone, Debug)]
pub struct Item {
    pub bytes: [u8; ITEM],
    /// The picture of a sign, two bits for each pixel, and empty for the rest. [`board`] fills in the place.
    pub bits: Vec<u8>,
}

/// A dash as the dial takes it. It starts with [`clear`], as its items are drawn in their order.
pub struct Page {
    pub name: String,
    pub items: Vec<Item>,
}

/// The dial reads this colour of a bar, sign or ring as "from green to red with the value".
pub const HEAT: u16 = 1;
/// The part of a bar or a ring that is not lit.
pub const TRACK: u16 = rgb(36, 40, 44);

/// The screen has 5 bits for red and blue, and 6 for green.
pub const fn rgb(r: u16, g: u16, b: u16) -> u16 {
    (r >> 3) << 11 | (g >> 2) << 5 | b >> 3
}

/// The same colour at about a quarter of its strength.
const fn dim(c: u16) -> u16 {
    c >> 2 & 0x39E7
}

pub const BAR: u8 = 0;
pub const SIGN: u8 = 1;
pub const GRAPH: u8 = 2;
pub const ARC: u8 = 3;
pub const FILM: u8 = 4;
/// Where a number stands in the room for all its digits.
pub const LEFT: u8 = 0;
pub const MIDDLE: u8 = 1 << 5;
pub const RIGHT: u8 = 2 << 5;
pub const NOUGHTS: u8 = 3 << 5;
pub const TWICE: u8 = 0x80;

fn item(kind: u8, place: [u8; 4], value: Value, on: u16, off: u16, data: u16) -> Item {
    let ([x, y, wide, high], [on, off, data]) = (place, [on, off, data].map(u16::to_le_bytes));
    let bytes = [kind, x, y, wide, high, value as u8, on[0], on[1], off[0], off[1], data[0], data[1]];
    Item { bytes, bits: Vec::new() }
}

/// Filled from the left with the value in percent.
pub fn bar(place: [u8; 4], value: Value, on: u16, off: u16) -> Item {
    item(BAR, place, value, on, off, 0)
}

/// A plain area that never changes.
pub fn area(place: [u8; 4], colour: u16) -> Item {
    item(BAR, place, Value::Still, 0, colour, 0)
}

pub fn clear() -> Item {
    area([0, 0, 240, 204], 0)
}

/// A picture of `wide` by `high` pixels in one colour. `size` is 0 or [`TWICE`].
pub fn label(bits: Vec<u8>, [wide, high]: [u8; 2], size: u8, [x, y]: [u8; 2], colour: u16) -> Item {
    Item { bits, ..item(SIGN | size, [x, y, wide, high], Value::Still, colour, 0, 0) }
}

/// The value in up to `places` digits, on the left, right or middle of the room for all of them.
pub fn number(digits: Sign, places: u8, stands: u8, [x, y]: [u8; 2], value: Value, colour: u16) -> Item {
    let place = [x, y, digits.wide, digits.high];
    Item { bits: digits.bits().into(), ..item(SIGN | places << 3 | stands, place, value, colour, 0, 0) }
}

/// The newest value is on the right, and each step is four pixels wide.
pub fn graph(place: [u8; 4], value: Value, colour: u16) -> Item {
    let from = (HISTORY + value as usize) as u16;
    item(GRAPH, place, Value::Head, colour, dim(colour), from | (SERIES as u16) << 8)
}

/// Three quarters of a ring round x and y, open at the bottom.
pub fn ring([x, y]: [u8; 2], outer: u8, inner: u8, value: Value, colour: u16) -> Item {
    item(ARC, [x, y, outer, inner], value, colour, TRACK, 0)
}

/// The spinning figure. The dial knows only this width, and the frames are made for this place. The last line of
/// letters has nothing in it, so there is room for Claude's name.
pub fn film() -> Item {
    item(FILM, [36, 6, 168, 184], Value::Film, 0, 0, 0)
}

/// Which pages of a board have a film, one bit for each.
pub fn films(board: &[u8]) -> u8 {
    let page = |p: usize| {
        let items = board[PAGES + 8 + p].into()..usize::from(board[PAGES + 9 + p]);
        items.into_iter().any(|n| board[ITEMS + n * ITEM] == FILM)
    };
    (0..board[PAGES + 7].into()).map(|p| u8::from(page(p)) << p).sum()
}

/// What the dial gets.
#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    pub bytes: Vec<u8>,
    /// How much room is left for more.
    pub free: usize,
}

/// The board before the first values: all pages, and only the signs they use. An error says what is too much.
/// `volume` is the page that a turn of the dial shows. It comes after the others and does not count as one of
/// them, so version 2 of the dial's program, which turns from page to page, never sees it.
///
/// The signs are at the end of the dial's memory, the largest last. So they stay where they are when a dash
/// changes, and the change reaches the dial in a few seconds instead of half a minute.
pub fn board(pages: &[Page], volume: Option<&Page>) -> Result<Board, String> {
    if pages.is_empty() || pages.len() > MOST_PAGES {
        return Err(format!("The dial takes 1 to {MOST_PAGES} dashes, not {}.", pages.len()));
    }
    if let Some(p) = pages.iter().find(|p| p.items.is_empty() || p.items.len() > MOST_ITEMS) {
        let (name, n) = (&p.name, p.items.len());
        return Err(format!(
            "{name} has {n} items with its background, and the dial takes 1 to {MOST_ITEMS}."
        ));
    }
    let all_pages = || pages.iter().chain(volume);
    let mut signs: Vec<&[u8]> = all_pages().flat_map(|p| &p.items).map(|i| &i.bits[..]).collect();
    signs.sort_unstable_by_key(|bits| (bits.len(), *bits));
    signs.dedup();
    let all = signs.concat();
    let items = ITEMS + all_pages().map(|p| p.items.len()).sum::<usize>() * ITEM;
    let free = SIZE.checked_sub(items + all.len()).ok_or_else(|| {
        let more = items + all.len() - SIZE;
        format!("Together the dashes need {more} bytes more than the dial has.")
    })?;
    let place = |bits: &[u8]| {
        let before = signs.iter().take_while(|s| **s != bits).map(|s| s.len()).sum::<usize>();
        (SIZE - all.len() + before) as u16
    };

    let mut b = vec![0; ITEMS];
    b[PAGES + 4..PAGES + 6].copy_from_slice(&(SIZE as u16).to_le_bytes());
    (b[PAGES + 6], b[PAGES + 7]) = (STEPS as u8, pages.len() as u8);
    let mut n = 0;
    for (p, page) in all_pages().enumerate() {
        for i in &page.items {
            let mut bytes = i.bytes;
            if !i.bits.is_empty() {
                bytes[10..].copy_from_slice(&place(&i.bits).to_le_bytes());
            }
            b.extend(bytes);
        }
        n += page.items.len();
        b[PAGES + 9 + p] = n as u8;
    }
    b.resize(items + free, 0);
    b.extend(all);
    let sum = sum(&b);
    b[PAGES..PAGES + 4].copy_from_slice(&sum.to_le_bytes());
    Ok(Board { bytes: b, free })
}

/// Over everything from the end's place on. Without the right one the dial draws nothing.
fn sum(board: &[u8]) -> u32 {
    board[PAGES + 4..].iter().fold(SIZE as u32, |sum, b| sum.wrapping_mul(31).wrapping_add((*b).into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dash::looks::Looks;
    use crate::dash::signs;

    #[test]
    fn ours_fit_on_the_dial() {
        let Board { bytes: b, free } = Looks::default().check().unwrap();
        assert_eq!((b.len(), free), (SIZE, 117));
        // The large digits have no empty line after the last one, as the dial takes the end of its memory for one.
        assert!(b.ends_with(super::super::signs::LARGE.bits()));
        assert_eq!(b[PAGES + 7], 4, "the page of the volume is not one of them");
        let starts = &b[PAGES + 8..PAGES + 14];
        assert!(starts.windows(2).all(|w| w[0] < w[1] && w[1] - w[0] <= 24), "{starts:?}");
        assert_eq!(u32::from_le_bytes(b[PAGES..PAGES + 4].try_into().unwrap()), sum(&b));
        assert!(HISTORY > 2 * Value::Film as usize + 1);
        assert_eq!(Value::Hold as u8, 17, "the dial reads it at this place, see firmware/dash.c");
    }

    #[test]
    fn the_spinner_takes_less_room_than_the_rings() {
        let looks = Looks { films: true, ..Looks::default() };
        let Board { bytes: b, free } = looks.check().unwrap();
        assert_eq!((free, films(&b)), (213, 0b0100));
        assert_eq!(films(&Looks::default().check().unwrap().bytes), 0);
        // The last one of its page, as it changes all the time and the dial draws the first one that changed.
        let last = usize::from(b[PAGES + 8 + 3]) - 1;
        assert_eq!(b[ITEMS + last * ITEM..][..6], [FILM, 36, 6, 168, 184, 18]);
    }

    #[test]
    fn signs_are_there_only_once() {
        let own = |items| Page { name: "Own".into(), items };
        let disk = signs::DISK;
        let small = vec![
            clear(),
            label(disk.bits().into(), [disk.wide, disk.high], 0, [60, 90], 0xFFFF),
            number(signs::SMALL, 3, LEFT, [100, 88], Value::Disk, HEAT),
            bar([60, 110, 90, 6], Value::Disk, HEAT, 0),
        ];
        let Board { bytes: b, free } = board(&[own(small.clone())], Some(&own(small))).unwrap();
        let signs = disk.bits().len() + signs::SMALL.bits().len();
        assert_eq!(free, ROOM - 8 * ITEM - signs);
        let place =
            |n: usize| usize::from(u16::from_le_bytes([b[ITEMS + n * ITEM + 10], b[ITEMS + n * ITEM + 11]]));
        assert_eq!((place(1), place(2)), (place(5), place(6)));
        assert_eq!(b[place(2)..], *signs::SMALL.bits());
        assert_eq!(b[place(1)..place(2)], *disk.bits());
    }

    #[test]
    fn what_the_dial_does_not_take_is_refused() {
        let own = |items| Page { name: "Own".into(), items };
        assert!(board(&[], None).is_err() && board(&[own(vec![])], None).is_err());
        assert!(board(&[own(vec![clear(); MOST_ITEMS + 1])], None).is_err());
        assert!(board(&[0; MOST_PAGES + 1].map(|_| own(vec![clear()])), None).is_err());
        let big = |n: u8| label(vec![n; 1000], [200, 20], 0, [20, 20], 0xFFFF);
        assert!(board(&[own(vec![clear(), big(1), big(1), big(1), big(1)])], None).is_ok());
        let much = board(&[own(vec![clear(), big(1), big(2), big(3), big(4)])], None);
        assert!(much.unwrap_err().contains("bytes more"));
    }
}
