//! Scaling and cell pictures for any size of picture and any numbers in it.
#![no_main]

use chiltuipa::cells::{self, Depth, Shapes};
use chiltuipa::scale::{self, Linear};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((head, rest)) = data.split_at_checked(10) else { return };
    let (w, h) = (u32::from(head[0] % 49), u32::from(head[1] % 49));
    let (tw, th) = (u32::from(head[2]) * 3, u32::from(head[3]) * 3);
    let shapes = [Shapes::Octants, Shapes::Quadrants, Shapes::Halves][usize::from(head[4]) % 3];
    let depth = if head[5] % 2 == 0 { Depth::True } else { Depth::Indexed };
    let big = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    // Any picture size and room, in numbers.
    let (fw, fh) = chiltuipa::art::fitted((big(6), big(2)), (big(4), big(6)));
    assert!(fw >= 1 && fh >= 1);

    let mut bytes = rest.iter().copied().cycle();
    if rest.is_empty() {
        return;
    }
    let art = image::RgbImage::from_fn(w, h, |_, _| image::Rgb([bytes.next().unwrap(), bytes.next().unwrap(), bytes.next().unwrap()]));
    let light = scale::resize(&art, tw, th);
    let _ = scale::finished(&light);
    let _ = cells::picture(&light, shapes, depth);

    // Numbers of any kind in a picture of light, NaN and infinity too.
    let mut floats = rest.chunks(4).map(|c| f32::from_le_bytes([c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0), *c.get(3).unwrap_or(&0)])).cycle();
    let mut raw = Linear::new(w.min(24), h.min(24));
    for pixel in raw.pixels_mut() {
        pixel.0 = [floats.next().unwrap(), floats.next().unwrap(), floats.next().unwrap()];
    }
    let _ = cells::picture(&raw, shapes, depth);
});
