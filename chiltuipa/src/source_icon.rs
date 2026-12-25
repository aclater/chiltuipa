//! The sign in front of a search row that says where it comes from (#244): the service's own icon in a
//! terminal that draws pictures, otherwise one or two letters. Icons come from plugins and are untrusted
//! input: a file is read only up to a size, drawn only up to a number of pixels, and anything broken
//! gives no icon, which means the letters.
//!
//! Invariants: an icon is made once for a cell size and colour and sent to the terminal once (the same
//! picture is placed in every row that has it); no text, raster image or file is read from inside an svg.

use crate::art::Kind;
use image::{DynamicImage, RgbaImage};
use ratatui::{buffer::Buffer, layout::{Rect, Size}, widgets::Widget};
use ratatui_image::{picker::ProtocolType, protocol::Protocol, Image, Resize};
use std::collections::HashMap;
use std::path::PathBuf;
use unicode_width::UnicodeWidthChar;

/// Most bytes of an icon file that are read.
pub const MOST_BYTES: u64 = 256 * 1024;
/// Most pixels along a side of a png that are decoded, and of an svg's own size.
pub const MOST_SIDE: u32 = 4096;

/// Our own plain sign of the library: a house, drawn here, nobody's logo.
const HOUSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 3 2 12h3v9h5v-6h4v6h5v-9h3z" fill="#000"/></svg>"##;

/// What one icon is made from.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    from: String,
    cell: (u16, u16),
    colour: [u8; 3],
}

#[derive(Default)]
pub struct Icons {
    made: HashMap<Key, Option<Protocol>>,
    /// How many pictures were made (each is sent to the terminal once).
    pub uploads: usize,
}

/// The library's sign as an address `Icons::get` understands.
pub const LIBRARY: &str = "library:house";

impl Icons {
    /// Whether this terminal can show an icon in two cells: kitty's protocol (through tmux too).
    pub fn can(kind: &Kind) -> bool {
        matches!(kind, Kind::Pictures(picker) if picker.protocol_type() == ProtocolType::Kitty)
    }

    /// Draws the icon at `url` in the two cells at `at`; false where there is none (the letters go there).
    /// `colour` is what a one-colour icon is drawn in.
    pub fn draw(&mut self, kind: &Kind, url: &str, colour: [u8; 3], at: Rect, buffer: &mut Buffer) -> bool {
        if url.is_empty() || !Self::can(kind) {
            return false;
        }
        let key = Key { from: url.to_string(), cell: kind.cell(), colour };
        if !self.made.contains_key(&key) {
            let protocol = make(kind, &key);
            self.uploads += usize::from(protocol.is_some());
            self.made.insert(key.clone(), protocol);
        }
        match self.made.get(&key) {
            Some(Some(protocol)) => {
                Image::new(protocol).render(Rect::new(at.x, at.y, 2, 1), buffer);
                true
            }
            _ => false,
        }
    }
}

fn make(kind: &Kind, key: &Key) -> Option<Protocol> {
    let Kind::Pictures(picker) = kind else { return None };
    let (cw, ch) = (u32::from(key.cell.0.max(1)), u32::from(key.cell.1.max(1)));
    let canvas = (2 * cw, ch);
    let (bytes, svg, mono) = if key.from == LIBRARY { (HOUSE.as_bytes().to_vec(), true, true) } else { read(&key.from)? };
    // The icon is square in the middle of the two cells, a pixel of air above and below.
    let side = canvas.0.min(canvas.1.saturating_sub(2)).max(4);
    let mut icon = if svg { from_svg(&bytes, side)? } else { from_png(&bytes, side)? };
    if mono {
        for p in icon.pixels_mut() {
            p.0 = [key.colour[0], key.colour[1], key.colour[2], p.0[3]];
        }
    }
    let mut on = RgbaImage::new(canvas.0, canvas.1);
    image::imageops::overlay(&mut on, &icon, i64::from((canvas.0 - icon.width()) / 2), i64::from((canvas.1 - icon.height()) / 2));
    picker.new_protocol(DynamicImage::ImageRgba8(on), Size::new(2, 1), Resize::Fit(None)).ok()
}

/// The file of an icon address: its bytes, whether it is an svg, whether it is to be drawn in one colour.
fn read(address: &str) -> Option<(Vec<u8>, bool, bool)> {
    let url = url::Url::parse(address).ok().filter(|u| u.scheme() == "file")?;
    let path: PathBuf = url.to_file_path().ok()?;
    let svg = match path.extension()?.to_str()? {
        "svg" => true,
        "png" => false,
        _ => return None,
    };
    let meta = std::fs::metadata(&path).ok().filter(|m| m.is_file() && m.len() <= MOST_BYTES)?;
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    std::io::Read::read_to_end(&mut std::io::Read::take(std::fs::File::open(&path).ok()?, MOST_BYTES), &mut bytes).ok()?;
    let mono = url.query_pairs().any(|(k, v)| k == "monochrome" && v == "1");
    Some((bytes, svg, mono))
}

fn from_png(bytes: &[u8], side: u32) -> Option<RgbaImage> {
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MOST_SIDE);
    limits.max_image_height = Some(MOST_SIDE);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let png = reader.decode().ok()?.into_rgba8();
    let (w, h) = crate::art::fitted(png.dimensions(), (side, side));
    Some(image::imageops::resize(&png, w, h, image::imageops::FilterType::Lanczos3))
}

fn from_svg(bytes: &[u8], side: u32) -> Option<RgbaImage> {
    use resvg::{tiny_skia, usvg};
    let options = usvg::Options::default();
    // Nothing is fetched from inside an icon: no file, no data picture.
    let resolvers = usvg::Resolvers { image_href: usvg::ImageHrefResolver { resolve_data: Box::new(|_, _, _, _| None), resolve_string: Box::new(|_, _, _| None) } };
    let tree = usvg::Tree::from_data(bytes, &options, &resolvers).ok()?;
    let size = tree.size();
    if !(size.width() > 0.0 && size.height() > 0.0) || size.width() > MOST_SIDE as f32 || size.height() > MOST_SIDE as f32 {
        return None;
    }
    // Where the picture is drawn at its own size and shape.
    let scale = (side as f32 / size.width()).min(side as f32 / size.height());
    let (w, h) = (((size.width() * scale).round() as u32).clamp(1, side), ((size.height() * scale).round() as u32).clamp(1, side));
    let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut pixmap.as_mut());
    // tiny-skia keeps colours premultiplied.
    let mut out = RgbaImage::new(w, h);
    for (to, from) in out.pixels_mut().zip(pixmap.pixels()) {
        let c = from.demultiply();
        to.0 = [c.red(), c.green(), c.blue(), c.alpha()];
    }
    Some(out)
}

/// The letters for each name, two cells wide, no two names alike. The first letter or digit of a name
/// (capital); where two names start alike, the first two characters; where that is alike too, a number.
/// A wide character (Japanese) stays one character because it fills the two cells itself.
pub fn letters(names: &[String]) -> Vec<String> {
    let first = |name: &str, n: usize| -> String {
        let mut out = String::new();
        let mut width = 0;
        for c in name.chars().filter(|c| c.is_alphanumeric()).take(n) {
            let w = c.width().unwrap_or(0);
            if width + w > 2 { break; }
            out.extend(c.to_uppercase());
            width += w;
        }
        if out.is_empty() { "?".into() } else { out }
    };
    let mut distinct: Vec<&String> = Vec::new();
    for n in names {
        if !distinct.contains(&n) { distinct.push(n); }
    }
    let mut chosen: Vec<(String, String)> = Vec::new();
    for name in &distinct {
        let mut word = first(name, 1);
        for candidate in [first(name, 1), first(name, 2)] {
            word = candidate;
            if !chosen.iter().any(|(_, w)| *w == word) { break; }
        }
        let mut digit = 1;
        while chosen.iter().any(|(_, w)| *w == word) {
            word = format!("{}{digit}", first(name, 1).chars().take(1).collect::<String>());
            digit += 1;
        }
        chosen.push(((*name).clone(), word));
    }
    names.iter().map(|n| chosen.iter().find(|(c, _)| c == n).map(|(_, w)| w.clone()).unwrap_or_default()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(n: &[&str]) -> Vec<String> { n.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn letters_are_short_and_never_alike() {
        let l = letters(&names(&["Qobuz", "Spotify", "Tidal", "Navidrome", "Navidrome home", "Navidrome"]));
        assert_eq!(l[0], "Q");
        assert_eq!(l[3], l[5]);
        assert_ne!(l[3], l[4]);
        let all: std::collections::HashSet<_> = l.iter().collect();
        assert_eq!(all.len(), 5, "{l:?}");
        assert!(letters(&names(&["日本語ソース", "🎵 Radio"])).iter().all(|w| unicode_width::UnicodeWidthStr::width(w.as_str()) <= 2));
    }

    #[test]
    fn many_sources_that_start_alike_still_differ() {
        let l = letters(&names(&["Alpha", "Alps", "Alto", "Alma"]));
        let all: std::collections::HashSet<_> = l.iter().collect();
        assert_eq!(all.len(), 4, "{l:?}");
    }
}
