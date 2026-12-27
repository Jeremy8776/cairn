//! Pictures for the display keys and the dial, sent as RGB565 little-endian, with a PNG copy kept
//! so that the window can show what is where (the keyboard cannot be asked).

use crate::protocol::Place;
use image::imageops::FilterType;
use image::{DynamicImage, Rgb, RgbImage, Rgba, RgbaImage};
use std::path::{Path, PathBuf};

/// Reads a picture from a file and crops it to a size.
pub fn load(path: &Path, size: (u32, u32)) -> Result<RgbImage, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    decode(&bytes, size)
}

/// Reads a picture that the window drew, as a `data:` address.
pub fn from_page(address: &str, size: (u32, u32)) -> Result<RgbImage, String> {
    let coded = address.strip_prefix("data:image/png;base64,").ok_or("That is not a picture.")?;
    decode(&unbase64(coded).ok_or("The picture arrived damaged.")?, size)
}

fn decode(bytes: &[u8], size: (u32, u32)) -> Result<RgbImage, String> {
    let read = image::load_from_memory(bytes).map_err(|e| format!("That picture cannot be read: {e}"))?;
    Ok(fit(&read, size))
}

fn fit(img: &DynamicImage, (w, h): (u32, u32)) -> RgbImage {
    let fitted = img.resize_to_fill(w, h, FilterType::Lanczos3);
    // Transparent icons go on black, which looks unlit on the key.
    let mut canvas = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 255]));
    image::imageops::overlay(&mut canvas, &fitted.to_rgba8(), 0, 0);
    DynamicImage::ImageRgba8(canvas).to_rgb8()
}

pub fn to_rgb565(img: &RgbImage) -> Vec<u8> {
    img.pixels()
        .flat_map(|Rgb(c)| {
            let [r, g, b] = c.map(u16::from);
            ((r >> 3) << 11 | (g >> 2) << 5 | b >> 3).to_le_bytes()
        })
        .collect()
}

/// Where the copy is kept. Profile 1 has the short names it had before there were others.
pub fn file(folder: &Path, place: Place) -> PathBuf {
    folder.join(match place {
        Place::Key { profile: 1, key } => format!("d{}.png", key + 1),
        Place::Key { profile, key } => format!("p{profile}-d{}.png", key + 1),
        Place::Dial => "dial.png".into(),
    })
}

pub fn keep(img: &RgbImage, file: &Path) -> Result<(), String> {
    std::fs::create_dir_all(file.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
    img.save(file).map_err(|e| e.to_string())
}

/// The kept copy as a `data:` address, or `None` if the picture there is not known.
pub fn kept(file: &Path) -> Option<String> {
    std::fs::read(file).ok().map(|bytes| address(&bytes))
}

/// A picture as a `data:` address for the window.
pub fn to_page(img: &RgbImage) -> Result<String, String> {
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(address(png.get_ref()))
}

fn address(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64(png))
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = u32::from_be_bytes([0, c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)]);
        for i in 0..4 {
            let letter = LETTERS[(n >> (18 - 6 * i)) as usize & 63] as char;
            out.push(if i <= c.len() { letter } else { '=' });
        }
    }
    out
}

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    for part in text.trim_end_matches('=').as_bytes().chunks(4) {
        let mut n = 0u32;
        for i in 0..4 {
            let v = part.get(i).map_or(Some(0), |c| LETTERS.iter().position(|l| l == c))?;
            n = n << 6 | v as u32;
        }
        // Two letters make one byte, three make two and four make three.
        out.extend(&n.to_be_bytes()[1..part.len()]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: (u32, u32) = (72, 72);

    #[test]
    fn colours_and_size() {
        let red = DynamicImage::ImageRgba8(RgbaImage::from_pixel(200, 100, Rgba([255, 0, 0, 255])));
        let px = to_rgb565(&fit(&red, KEY));
        assert_eq!(px.len(), 72 * 72 * 2);
        assert_eq!(&px[..2], &0xF800u16.to_le_bytes());
    }

    #[test]
    fn transparent_becomes_black() {
        let clear = DynamicImage::ImageRgba8(RgbaImage::from_pixel(72, 72, Rgba([255, 255, 255, 0])));
        assert!(to_rgb565(&fit(&clear, KEY)).iter().all(|&b| b == 0));
    }

    #[test]
    fn base64_matches_the_standard_examples() {
        for (plain, coded) in
            [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")]
        {
            assert_eq!(base64(plain.as_bytes()), coded);
            assert_eq!(unbase64(coded).unwrap(), plain.as_bytes());
        }
    }

    #[test]
    fn a_kept_picture_comes_back_and_a_missing_one_is_none() {
        let folder = std::env::temp_dir().join(format!("cairn-pictures-{}", std::process::id()));
        let of = |profile| file(&folder, Place::Key { profile, key: 2 });
        assert!(of(1).ends_with("d3.png") && of(4).ends_with("p4-d3.png"));
        keep(&RgbImage::new(72, 72), &of(1)).unwrap();
        assert!(kept(&of(1)).unwrap().starts_with("data:image/png;base64,iVBOR"));
        assert!(kept(&of(4)).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_picture_goes_to_the_window_and_back() {
        let img = RgbImage::from_fn(240, 204, |x, y| Rgb([x as u8, y as u8, 7]));
        let there = to_page(&img).unwrap();
        assert_eq!(from_page(&there, Place::Dial.size()).unwrap(), img);
        assert!(from_page("data:text/html,x", KEY).is_err());
        assert!(from_page("data:image/png;base64,?!", KEY).is_err());
    }
}
