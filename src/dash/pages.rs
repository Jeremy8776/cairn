//! The dashes that come with Cairn, and the page of the volume. They cannot be changed or deleted in the window, only copied.

use super::looks::Look;
use super::parts::{Figure, Part, Rgb, Series, Share, Size, Stands};

const INK: Rgb = [242, 244, 245];
const QUIET: Rgb = [150, 156, 162];
const VOLUME: Rgb = [47, 107, 255];

/// Processor, graphics and memory keep their colours on every page.
struct Load {
    share: Share,
    figure: Figure,
    series: Series,
    name: &'static str,
    colour: Rgb,
}
const CPU: Load =
    Load { share: Share::Cpu, figure: Figure::Cpu, series: Series::Cpu, name: "CPU", colour: [90, 169, 240] };
const GPU: Load = Load {
    share: Share::Gpu,
    figure: Figure::Gpu,
    series: Series::Gpu,
    name: "GPU",
    colour: [111, 208, 140],
};
const RAM: Load =
    Load { share: Share::Ram, figure: Figure::Ram, series: Series::Ram, name: "RAM", colour: [240, 180, 80] };
const DISK: Load =
    Load { share: Share::Disk, figure: Figure::Disk, series: Series::Disk, name: "DISK", colour: INK };
/// Its number is in MB/s, the others are parts of 100.
const NET: Load = Load {
    share: Share::Network,
    figure: Figure::Network,
    series: Series::Network,
    name: "NET",
    colour: INK,
};

/// The dash with the spinning figure, and the one that stands in for it while the dial cannot show it.
pub const SPINNER: &str = "Spinner";
pub const INSTEAD: &str = "Rings";

/// How many of [`all`] are on the dial until someone chooses others. Load has all of Traffic, and there is no room
/// for both.
pub const FIRST: usize = 4;

/// In the order a press of the dial goes through them, those on the dial first.
pub fn all() -> Vec<Look> {
    [
        ("Overview", overview()),
        ("Load", load()),
        (SPINNER, spinner()),
        ("Processor", processor()),
        (INSTEAD, rings()),
        ("Traffic", traffic()),
        ("Time", time()),
    ]
    .map(|(name, parts)| Look { name: name.into(), parts })
    .into()
}

fn label(text: &str, x: u8, y: u8, colour: Rgb) -> Part {
    Part::Label { x, y, text: text.into(), large: false, colour }
}
fn number(size: Size, stands: Stands, [x, y]: [u8; 2], value: Figure) -> Part {
    Part::Number { x, y, value, size, stands, colour: Some(INK) }
}
fn ring(outer: u8, inner: u8, value: Share, colour: Option<Rgb>) -> Part {
    Part::Ring { x: 120, y: 120, outer, inner, value, colour }
}
fn graph([x, y, wide, high]: [u8; 4], value: Series, colour: Rgb) -> Part {
    Part::Graph { x, y, wide, high, value, colour }
}
fn dot([x, y]: [u8; 2], size: u8, timer: bool) -> Part {
    Part::Block { x, y, wide: size, high: size, colour: INK, timer }
}
fn claude(y: u8) -> Part {
    Part::Claude { x: 91, y }
}

/// What the dial shows while it is turned, whichever dash is up.
pub fn volume() -> Look {
    let parts = vec![
        ring(116, 107, Share::Volume, Some(VOLUME)),
        label("Volume %", 84, 72, QUIET),
        number(Size::Large, Stands::Middle, [54, 92], Figure::Volume),
    ];
    Look { name: "Volume".into(), parts }
}

/// Everything at a glance: the time, whether Claude waits, and the load.
fn overview() -> Vec<Part> {
    let mut parts = vec![claude(40)];
    parts.push(number(Size::Large, Stands::Middle, [24, 62], Figure::Hour));
    parts.push(number(Size::Large, Stands::Middle, [128, 62], Figure::Minute));
    parts.extend([dot([117, 76], 6, false), dot([117, 96], 6, false)]);
    for (x, l) in [46, 100, 154].into_iter().zip([CPU, GPU, RAM]) {
        parts.push(label(l.name, x + 4, 130, QUIET));
        parts.push(number(Size::Small, Stands::Middle, [x, 144], l.figure));
        parts.push(Part::Bar { x, y: 166, wide: 40, high: 4, value: l.share, colour: Some(l.colour) });
    }
    parts
}

/// All five loads in rows, each with its last two minutes.
fn load() -> Vec<Part> {
    let mut parts = vec![claude(20)];
    for (y, l) in (40..).step_by(32).zip([CPU, GPU, RAM, DISK, NET]) {
        parts.push(label(l.name, 38, y + 8, QUIET));
        parts.push(graph([76, y, 88, 24], l.series, l.colour));
        parts.push(number(Size::Small, Stands::Right, [166, y + 4], l.figure));
    }
    parts
}

/// A figure made of letters that turns with the sound.
fn spinner() -> Vec<Part> {
    vec![claude(191), Part::Film]
}

/// Processor, graphics and memory as rings, the first one outside.
fn rings() -> Vec<Part> {
    let mut parts = Vec::new();
    for (n, l) in (0..).zip([CPU, GPU, RAM]) {
        parts.push(ring(106 - 18 * n, 94 - 18 * n, l.share, Some(l.colour)));
        parts.push(label(l.name, 82, 95 + 20 * n, l.colour));
        parts.push(number(Size::Small, Stands::Right, [119, 91 + 20 * n], l.figure));
    }
    parts.push(claude(170));
    parts
}

/// The processor large, the other two below it.
fn processor() -> Vec<Part> {
    let mut parts = vec![ring(112, 102, Share::Cpu, None), claude(178)];
    parts.push(label(CPU.name, 105, 55, QUIET));
    parts.push(number(Size::Large, Stands::Middle, [54, 76], Figure::Cpu));
    parts.extend(pair(GPU, RAM, 146));
    parts
}

/// Two loads side by side.
fn pair(left: Load, right: Load, y: u8) -> [Part; 4] {
    let one = |x, l: Load| {
        [label(l.name, x, y + 4, QUIET), number(Size::Small, Stands::Left, [x + 34, y], l.figure)]
    };
    let ([a, b], [c, d]) = (one(53, left), one(129, right));
    [a, b, c, d]
}

fn traffic() -> Vec<Part> {
    vec![
        label("MB/s", 163, 49, QUIET),
        label("NET", 41, 49, QUIET),
        number(Size::Small, Stands::Right, [121, 45], Figure::Network),
        graph([42, 66, 156, 40], Series::Network, INK),
        label("DISK", 41, 122, QUIET),
        number(Size::Small, Stands::Right, [159, 118], Figure::Disk),
        graph([42, 139, 156, 40], Series::Disk, INK),
        claude(191),
    ]
}

/// The time in the ring of the volume, with Claude above it, and the load and the timer below.
fn time() -> Vec<Part> {
    let mut parts = vec![ring(116, 107, Share::Volume, Some(VOLUME)), claude(56)];
    parts.push(number(Size::Large, Stands::Left, [24, 80], Figure::Hour));
    parts.push(number(Size::Large, Stands::Left, [128, 80], Figure::Minute));
    parts.extend([dot([117, 94], 6, false), dot([117, 114], 6, false)]);
    parts.extend(pair(CPU, GPU, 146));
    parts.push(number(Size::Small, Stands::Right, [76, 172], Figure::TimerMinutes));
    parts.push(number(Size::Small, Stands::Left, [125, 172], Figure::TimerSeconds));
    parts.extend([dot([118, 176], 3, true), dot([118, 182], 3, true)]);
    parts
}
