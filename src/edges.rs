//! The PC's load on the strips at the two ends of the keyboard: the processor on the left edge and
//! graphics on the right. A bar shows only while its figure stays high, so that the lighting is left
//! alone the rest of the time.
//!
//! shortcut: the right edge is the numpad's, so without the numpad there is no bar for graphics. Draw
//! it on the main block's right strip if someone uses the keyboard that way.

use crate::layout::{HEIGHT, WIDTH};
use crate::live::{SIDES, hue_to_rgb, scale};
use crate::protocol::Frame;

/// Percentages. The gap keeps a bar from coming and going when the figure hovers around one of them.
const BUSY: u16 = 70;
const QUIET: u16 = 60;
/// Readings in a row, one a second, before a bar comes or goes. Opening a program is not a load.
const STEADY: u8 = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Bar {
    on: bool,
    /// Readings in a row that speak for a change.
    against: u8,
}

impl Bar {
    fn read(&mut self, percent: u16) {
        let change = if self.on { percent < QUIET } else { percent >= BUSY };
        self.against = if change { self.against + 1 } else { 0 };
        if self.against >= STEADY {
            *self = Bar { on: !self.on, against: 0 };
        }
    }
}

/// Which bars show. Tell it the figures once a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    cpu: Bar,
    gpu: Bar,
}

impl Edges {
    pub fn read(&mut self, cpu: u16, gpu: u16) {
        self.cpu.read(cpu);
        self.gpu.read(gpu);
    }

    /// The bars to draw, left and right, from the figures as they are now, 0 to 1.
    pub fn levels(&self, cpu: f32, gpu: f32) -> [Option<f32>; 2] {
        [self.cpu.on.then_some(cpu), self.gpu.on.then_some(gpu)]
    }
}

/// Fills each edge from the bottom, green to red. An edge without a bar keeps its lighting.
pub fn draw(f: &mut Frame, levels: [Option<f32>; 2]) {
    /// Lights on each edge.
    const LIGHTS: f32 = 4.0;
    for (level, edge) in levels.into_iter().zip([0.0, WIDTH]) {
        let Some(level) = level else { continue };
        for (light, (_, y)) in SIDES.iter().enumerate().filter(|(_, (x, _))| *x == edge) {
            let up = 1.0 - y / HEIGHT;
            let on = ((level - up) * LIGHTS + 0.5).clamp(0.0, 1.0);
            f.sides[light] = scale(hue_to_rgb(0.36 * (1.0 - up)), on);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(readings: &[u16]) -> Edges {
        let mut e = Edges::default();
        readings.iter().for_each(|cpu| e.read(*cpu, 0));
        e
    }

    #[test]
    fn a_bar_shows_only_while_the_figure_stays_high() {
        let shows = |readings: &[u16]| after(readings).levels(0.5, 0.5)[0].is_some();
        assert!(!shows(&[100, 100]), "a short peak");
        assert!(!shows(&[100, 100, 20, 100, 100]), "two short peaks");
        assert!(shows(&[70, 70, 70]));
        assert!(!shows(&[69; 20]));
        assert!(shows(&[90, 90, 90, 65, 62, 60, 65]), "between the two marks it stays");
        assert!(shows(&[90, 90, 90, 10, 10, 90]), "a short dip");
        assert!(!shows(&[90, 90, 90, 10, 10, 10]));
        assert_eq!(after(&[90, 90, 90]).levels(0.9, 0.9), [Some(0.9), None]);
    }

    #[test]
    fn the_bars_fill_upwards_on_their_own_edge_only() {
        let lit = |levels| {
            let mut f = Frame::default();
            draw(&mut f, levels);
            assert_eq!(f.keys, Frame::default().keys);
            (0..f.sides.len()).filter(|n| f.sides[*n] != [0; 3]).collect::<Vec<_>>()
        };
        // The order from the top is 16 to 19 on the left and 41 to 38 on the right.
        assert_eq!(lit([Some(1.0), None]), [16, 17, 18, 19]);
        assert_eq!(lit([None, Some(0.5)]), [38, 39]);
        assert!(lit([None, None]).is_empty());
    }

    #[test]
    fn an_edge_starts_green_ends_red_and_covers_what_was_there() {
        let blue = [[0, 0, 255]; crate::protocol::SIDE_LIGHTS];
        let mut f = Frame { sides: blue, ..Frame::default() };
        draw(&mut f, [Some(0.75), None]);
        let [r, g, b] = f.sides[19];
        assert!(g > r && b == 0);
        assert_eq!(f.sides[16], [0; 3], "the top is dark until it is reached");
        assert_eq!(f.sides[41], [0, 0, 255]);
        draw(&mut f, [Some(1.0), None]);
        let [r, g, _] = f.sides[16];
        assert!(r > g);
    }
}
