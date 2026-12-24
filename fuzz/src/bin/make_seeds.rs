//! Writes the small seed corpora to corpus/<target>/, from nothing but this
//! file: no private data, nothing downloaded. Run from fuzz/:
//! `cargo run --release --locked --bin make_seeds`.

use std::fs;
use std::io::Cursor;
use std::path::Path;

fn put(target: &str, name: &str, bytes: &[u8]) {
    let dir = Path::new("corpus").join(target);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(name), bytes).unwrap();
}

fn picture(w: u32, h: u32, format: image::ImageFormat) -> Vec<u8> {
    let art = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 255 / w.max(1)) as u8, (y * 255 / h.max(1)) as u8, ((x / 4 + y / 4) % 2 * 200) as u8]));
    let mut out = Cursor::new(Vec::new());
    art.write_to(&mut out, format).unwrap();
    out.into_inner()
}

fn main() {
    for (i, key) in [&[0u8, b'j', 0][..], &[0, b'G', 1], &[4, 0, 0], &[5, 4], &[6, 1], &[3, 5, 0, 0], &[1, 0xc3, 0xb1, 0, 2]].iter().enumerate() {
        put("keys", &format!("key{i}"), &[key, &b"Ctrl + D"[..]].concat());
    }
    put("keys", "shortcut", b"\x00jjCtrl + Shift + Tab");
    for (i, said) in [
        &b"\x1bP>|VTE(8401)\x1b\\\x1b]11;rgb:1e1e/1e1e/2020\x1b\\\x1b[4;748;1100t\x1b[8;34;110t\x1b[?61;1;21;22;28c"[..],
        b"\x1b[?1;2c",
        b"\x1bP>|kitty(0.40.0)\x1b\\\x1b]11;rgb:ffff/ffff/ffff\x07\x1b[?62c",
        b"\x1b[4;0;0t\x1b[8;0;0t",
        b"\x1bP>|",
        b"\x1b]11;rgb:",
    ].iter().enumerate() {
        put("terminal_answers", &format!("answer{i}"), said);
    }
    put("config", "default", b"");
    put("config", "off", b"keyline = off\n");
    put("config", "mixed", b"# a comment\nkeyline=no\nother = 1\n\n=\nkeyline\n");
    put("ui_text", "plain", b"\x14Anna Bell - Morning Field");
    put("ui_text", "escape", b"\x08a\x1b[31mb\x1b]52;c;aGk=\x07");
    put("ui_text", "wide", "\x05夜の庭園の石".as_bytes());
    put("ui_text", "bidi", "\x0aflip \u{202e}gnp.exe\u{202c}".as_bytes());
    put("ui_text", "emoji", "\x03❤\u{fe0f}❤\u{fe0f}👨\u{200d}👩\u{200d}👧".as_bytes());
    put("editions", "two-editions", &[0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 2, 0, 1, 0, 1, 0]);
    put("editions", "noise", &(0..120u8).map(|i| i.wrapping_mul(37).wrapping_add(11)).collect::<Vec<_>>());
    let mut pixels = vec![0u8, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    pixels[0] = 16;
    pixels[1] = 16;
    pixels[2] = 20;
    pixels[3] = 20;
    pixels.extend((0..768).map(|i| (i * 7 % 256) as u8));
    put("picture", "gradient", &pixels);
    pixels[4] = 1;
    pixels[5] = 1;
    put("picture", "gradient-indexed", &pixels);
    let head = [0u8, 0, 10, 20, 40, 20];
    for (name, bytes) in [
        ("png", picture(48, 48, image::ImageFormat::Png)),
        ("png-wide", picture(120, 30, image::ImageFormat::Png)),
        ("jpeg", picture(64, 40, image::ImageFormat::Jpeg)),
        ("not-a-picture", b"RIFF....WAVEfmt ".to_vec()),
        ("empty", Vec::new()),
    ] {
        put("cover", name, &[&head[..], &bytes].concat());
    }
    for (i, line) in ["", "seek 20", "vol 50", "set playback.backButton previous", "q", "keyline off", "help", "search a b", "goto albums", "next", "seek -99999999999999999999", "x \u{202e}"].iter().enumerate() {
        put("command_line", &format!("line{i}"), &[&[(i as u8 % 2) | (i as u8 % 5) << 1][..], line.as_bytes()].concat());
    }
}
