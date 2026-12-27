//! Pictures for the display keys and the dial. These go out as feature reports, not as commands.

use super::{Report, packet};

/// Where a picture goes, and how big it is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A display key, 0 to 3, in a profile, 1 to 5.
    Key { profile: u8, key: u8 },
    /// The dial's picture, seen when its screensaver is set to Picture.
    Dial,
}

impl Place {
    pub fn size(self) -> (u32, u32) {
        match self {
            Place::Key { .. } => (72, 72),
            Place::Dial => (240, 204),
        }
    }

    pub fn bytes(self) -> usize {
        let (w, h) = self.size();
        (w * h * 2) as usize
    }
}

/// Starts a transfer to the part that owns the screen: the numpad or the dock.
pub fn picture_target(place: Place) -> Report {
    packet(&[0xAA, 0x55, 0x21, if place == Place::Dial { 3 } else { 4 }], &[])
}

/// Describes the picture that follows.
pub fn picture_header(size: u32, sum: u16, place: Place) -> Report {
    let s = size.to_le_bytes();
    let c = sum.to_le_bytes();
    let (bank, number) = match place {
        Place::Key { profile, key } => (profile, key),
        Place::Dial => (1, 0),
    };
    packet(&[0xAA, 0x55, 0x10, s[0], s[1], s[2], c[0], c[1], 0, 0, 2, bank, number], &[])
}

pub fn picture_abort() -> Report {
    packet(&[0x1D, 0x00], &[])
}

pub fn picture_sum(data: &[u8]) -> u16 {
    data.iter().fold(0u16, |s, &b| s.wrapping_add(b.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picture_header_and_sum() {
        let key = Place::Key { profile: 1, key: 3 };
        assert_eq!(
            &picture_header(10368, 0x1234, key)[2..13],
            &[0x10, 0x80, 0x28, 0, 0x34, 0x12, 0, 0, 2, 1, 3]
        );
        assert_eq!(key.bytes(), 10368);
        assert_eq!(&picture_header(97920, 1, Place::Dial)[3..13], &[0x80, 0x7E, 1, 1, 0, 0, 0, 2, 1, 0]);
        assert_eq!((picture_target(key)[3], picture_target(Place::Dial)[3]), (4, 3));
        assert_eq!(picture_sum(&[0xFF, 0xFF, 2]), 0x200);
    }
}
