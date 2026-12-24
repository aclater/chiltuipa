//! What the terminal is and what it can show, asked of the terminal.

use crate::art::Kind;
use crate::cells::{Depth, Shapes};
use ratatui_image::picker::{cap_parser::QueryStdioOptions, Picker, ProtocolType};
use std::time::{Duration, Instant};

/// How the listener wants pictures: found out, one way in particular, or none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wanted {
    #[default]
    Auto,
    Kitty,
    Iterm,
    Sixel,
    Cells,
    Off,
}

impl Wanted {
    pub fn named(name: &str) -> Option<Wanted> {
        Some(match name {
            "auto" => Wanted::Auto,
            "kitty" => Wanted::Kitty,
            "iterm" => Wanted::Iterm,
            "sixel" => Wanted::Sixel,
            "cells" => Wanted::Cells,
            "off" => Wanted::Off,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Terminal {
    /// Its name and version as it gives them ("VTE(8401)"), or empty.
    pub name: String,
    pub tmux: bool,
    /// How many colors text may use; none with `NO_COLOR`.
    pub colors: Option<Depth>,
    /// The background, when the terminal says it.
    pub dark: bool,
    pub art: Kind,
}

impl Terminal {
    /// One line for the log and `--probe`.
    pub fn said(&self) -> String {
        let art = match &self.art {
            Kind::Pictures(picker) => format!("{:?} pictures, cell {}x{} px", picker.protocol_type(), picker.font_size().width, picker.font_size().height),
            Kind::Cells { shapes, depth, cell } => format!("characters: {shapes:?} in {depth:?} color, cell {}x{} px", cell.0, cell.1),
            Kind::Off => "no art".into(),
        };
        format!("terminal={:?} tmux={} colors={:?} dark={} art={art}", self.name, self.tmux, self.colors, self.dark)
    }
}

/// Asks the terminal. In raw mode, before anything reads its keys.
pub fn probe(wanted: Wanted) -> Terminal {
    let Answers { mut name, background, cell } = ask();
    let tmux = name.starts_with("tmux") || std::env::var("TERM_PROGRAM").is_ok_and(|v| v == "tmux");
    let mut features = String::new();
    if tmux {
        // tmux answers for itself; what it is shown on, it knows.
        let outer = tmux_says("#{client_termtype}|#{client_termfeatures}");
        let (outer, has) = outer.split_once('|').unwrap_or_default();
        (name, features) = (outer.to_string(), has.to_string());
    }
    let colors = colors(&name, tmux.then_some(features.as_str()), |key| std::env::var(key).unwrap_or_default());
    let art = art(wanted, &name, colors, cell);
    Terminal { name, tmux, colors, dark: background.is_none_or(|[r, g, b]| 2 * r + 3 * g + b < 3 * 255), art }
}

fn art(wanted: Wanted, name: &str, colors: Option<Depth>, cell: Option<(u16, u16)>) -> Kind {
    if wanted == Wanted::Off {
        return Kind::Off;
    }
    // Far away, the bytes of a picture cost more than packing them.
    let options = QueryStdioOptions { timeout_ms: 1000, kitty_compression: std::env::var_os("SSH_CONNECTION").is_some(), ..Default::default() };
    let mut picker = Picker::from_query_stdio_with_options(options).unwrap_or_else(|_| Picker::halfblocks());
    match wanted {
        Wanted::Kitty => picker.set_protocol_type(ProtocolType::Kitty),
        Wanted::Iterm => picker.set_protocol_type(ProtocolType::Iterm2),
        Wanted::Sixel => picker.set_protocol_type(ProtocolType::Sixel),
        Wanted::Cells => picker.set_protocol_type(ProtocolType::Halfblocks),
        Wanted::Auto | Wanted::Off => {}
    }
    if picker.protocol_type() != ProtocolType::Halfblocks {
        return Kind::Pictures(Box::new(picker));
    }
    let Some(depth) = colors else { return Kind::Off };
    Kind::Cells { shapes: shapes(name), depth, cell: cell.unwrap_or((picker.font_size().width, picker.font_size().height)) }
}

/// The finest shapes the terminal is known to draw itself. A font seldom has
/// the octants, and a missing one shows as a box, so only a terminal seen
/// doing it gets them.
pub fn shapes(name: &str) -> Shapes {
    let version = |prefix: &str| name.strip_prefix(prefix).and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next()?.parse::<u32>().ok());
    if version("VTE(").is_some_and(|v| v >= 8400) || version("kitty(").is_some() || version("foot(").is_some() || name.starts_with("ghostty") {
        return Shapes::Octants;
    }
    if name.is_empty() && std::env::var("TERM").is_ok_and(|term| term == "linux") {
        return Shapes::Halves;
    }
    Shapes::Quadrants
}

/// `tmux` is the features of the terminal tmux draws on, inside tmux.
fn colors(name: &str, tmux: Option<&str>, env: impl Fn(&str) -> String) -> Option<Depth> {
    let term = env("TERM");
    if !env("NO_COLOR").is_empty() || term == "dumb" || term.starts_with("vt") || terminfo_has_colors(&term, &env) == Some(false) {
        return None;
    }
    if let Some(features) = tmux {
        // tmux turns 24-bit color into 256 by itself, without dithering.
        return Some(if features.split(',').any(|f| f == "RGB") { Depth::True } else { Depth::Indexed });
    }
    let said = matches!(env("COLORTERM").as_str(), "truecolor" | "24bit") || term.contains("direct");
    // COLORTERM does not travel over ssh; the terminal's name does.
    let known = ["VTE(", "kitty(", "foot(", "ghostty", "WezTerm", "iTerm2", "Konsole", "contour"].iter().any(|k| name.starts_with(k));
    Some(if said || known { Depth::True } else { Depth::Indexed })
}

/// Whether the terminal's entry in the terminfo database says it has colors: `Some(false)` when the entry
/// is there and has no `colors` number below 2, `None` when no entry could be read (then the name is not
/// held against it). Done here, a few lines of the compiled format, because no crate in Chilpa's lock reads it.
fn terminfo_has_colors(term: &str, env: &impl Fn(&str) -> String) -> Option<bool> {
    let first = term.chars().next()?;
    if term.contains('/') || term.contains('.') {
        return None;
    }
    let home = env("HOME");
    let mut folders: Vec<String> = [env("TERMINFO")].into_iter().filter(|f| !f.is_empty()).collect();
    if !home.is_empty() {
        folders.push(format!("{home}/.terminfo"));
    }
    folders.extend(["/etc/terminfo", "/lib/terminfo", "/usr/share/terminfo", "/usr/lib/terminfo"].map(String::from));
    folders.iter().find_map(|folder| {
        let by_letter = std::fs::read(format!("{folder}/{first}/{term}"));
        let by_code = || std::fs::read(format!("{folder}/{:x}/{term}", first as u32));
        parse_colors(&by_letter.or_else(|_| by_code()).ok()?)
    })
}

/// The `colors` number (the 14th) of a compiled terminfo entry: true when it is 2 or more.
fn parse_colors(entry: &[u8]) -> Option<bool> {
    let short = |at: usize| entry.get(at..at + 2).map(|b| i16::from_le_bytes([b[0], b[1]]));
    let width = match short(0)? {
        0x011A => 2,
        0x021E => 4,
        _ => return None,
    };
    let (names, bools, numbers) = (short(2)? as usize, short(4)? as usize, short(6)? as usize);
    let mut at = 12 + names + bools;
    at += at % 2;
    if numbers <= 13 {
        return Some(false);
    }
    let at = at + 13 * width;
    let bytes = entry.get(at..at + width)?;
    let colors = if width == 2 { i32::from(i16::from_le_bytes([bytes[0], bytes[1]])) } else { i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) };
    Some(colors >= 2)
}

fn tmux_says(what: &str) -> String {
    std::process::Command::new("tmux").args(["display-message", "-p", what]).output().map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string()).unwrap_or_default()
}

/// Has tmux draw its client again from what it knows, without a blank.
pub fn refresh_tmux() {
    // Waited for elsewhere: tmux answers when it gets to it.
    std::thread::spawn(|| {
        let _ = std::process::Command::new("tmux").arg("refresh-client").output();
    });
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Answers {
    name: String,
    background: Option<[u32; 3]>,
    /// A cell in pixels.
    cell: Option<(u16, u16)>,
}

/// A cell in pixels as the terminal has it now, for a font that changed.
pub fn cell() -> Option<(u16, u16)> {
    ask().cell
}

/// The terminal's name (XTVERSION), its background (OSC 11), and its size in
/// pixels and in cells: VTE answers those two and not what a cell is, and
/// leaves the pixels out of the pseudo-terminal's own size. The questions end
/// with one every terminal answers, so a silent one costs nothing.
#[cfg(unix)]
fn ask() -> Answers {
    use std::io::Write;
    let mut out = std::io::stdout();
    if out.write_all(b"\x1b[>0q\x1b]11;?\x1b\\\x1b[14t\x1b[18t\x1b[c").and_then(|()| out.flush()).is_err() {
        return Answers::default();
    }
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut said = Vec::new();
    while !answered(&said) {
        let left = deadline.saturating_duration_since(Instant::now()).as_millis() as i32;
        let mut wait = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
        // SAFETY: one pollfd, alive for the call.
        if left == 0 || unsafe { libc::poll(&mut wait, 1, left) } <= 0 {
            break;
        }
        let mut bytes = [0u8; 256];
        // SAFETY: the buffer is as long as it is said to be.
        let read = unsafe { libc::read(0, bytes.as_mut_ptr().cast(), bytes.len()) };
        if read <= 0 {
            break;
        }
        said.extend_from_slice(&bytes[..read as usize]);
    }
    read_answers(&String::from_utf8_lossy(&said))
}

#[cfg(not(unix))]
fn ask() -> Answers {
    Answers::default()
}

/// Whether the reply to the last question, Device Attributes, is whole.
fn answered(said: &[u8]) -> bool {
    let text = String::from_utf8_lossy(said);
    text.rfind("\x1b[?").is_some_and(|at| text[at..].contains('c'))
}

fn read_answers(said: &str) -> Answers {
    let name = said.split_once("\x1bP>|").map(|(_, rest)| rest.split('\x1b').next().unwrap_or_default().to_string()).unwrap_or_default();
    let background = said.split_once("]11;rgb:").and_then(|(_, rest)| {
        let mut parts = rest.split(['/', '\x1b', '\x07']).map(|part| u32::from_str_radix(part.get(..2)?, 16).ok());
        Some([parts.next()??, parts.next()??, parts.next()??])
    });
    // "CSI 4 ; height ; width t" in pixels, "CSI 8 ; rows ; columns t".
    let size = |kind: &str| {
        let (_, rest) = said.split_once(&format!("\x1b[{kind};"))?;
        let (height, width) = rest.split_once('t')?.0.split_once(';')?;
        Some((width.parse::<u16>().ok()?, height.parse::<u16>().ok()?))
    };
    let cell = size("4").zip(size("8")).filter(|(_, (columns, rows))| *columns > 0 && *rows > 0)
        .map(|((width, height), (columns, rows))| (width / columns, height / rows)).filter(|(w, h)| *w > 2 && *h > 4);
    Answers { name, background, cell }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answers_are_read() {
        let said = "\x1bP>|VTE(8401)\x1b\\\x1b]11;rgb:1e1e/1e1e/2020\x1b\\\x1b[4;748;1100t\x1b[8;34;110t\x1b[?61;1;21;22;28c";
        assert!(answered(said.as_bytes()) && !answered(&said.as_bytes()[..said.len() - 4]));
        assert_eq!(read_answers(said), Answers { name: "VTE(8401)".into(), background: Some([0x1e, 0x1e, 0x20]), cell: Some((10, 22)) });
        assert_eq!(read_answers("\x1b[?1;2c"), Answers::default());
    }

    #[test]
    fn terminfo_colors_are_read_from_the_compiled_entry() {
        let mut entry = vec![0x1A, 0x01, 4, 0, 1, 0, 14, 0, 0, 0, 0, 0];
        entry.extend(b"abc\0");
        entry.push(0);
        entry.push(0);
        entry.extend([0xFF, 0xFF].repeat(13));
        assert_eq!(parse_colors(&entry), None, "no byte for the 14th number: entry cut short");
        entry.extend([0xFF, 0xFF]);
        assert_eq!(parse_colors(&entry), Some(false), "colors absent");
        let n = entry.len();
        entry[n - 2] = 8;
        entry[n - 1] = 0;
        assert_eq!(parse_colors(&entry), Some(true), "colors#8");
        assert_eq!(parse_colors(b"nonsense"), None);
    }

    #[test]
    fn colors_follow_the_terminal_and_no_color() {
        let env = |pairs: &'static [(&'static str, &'static str)]| move |key: &str| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string()).unwrap_or_default();
        assert_eq!(colors("", None, env(&[("TERM", "xterm-256color"), ("NO_COLOR", "1")])), None);
        assert_eq!(colors("", None, env(&[("TERM", "xterm-256color")])), Some(Depth::Indexed));
        assert_eq!(colors("VTE(8401)", None, env(&[("TERM", "xterm-256color")])), Some(Depth::True), "over ssh, without COLORTERM");
        assert_eq!(colors("VTE(8401)", Some("bpaste,RGB,title"), env(&[("TERM", "tmux-256color")])), Some(Depth::True));
        assert_eq!(colors("VTE(8401)", Some("bpaste"), env(&[("TERM", "tmux-256color"), ("COLORTERM", "truecolor")])), Some(Depth::Indexed), "tmux cuts it to 256 itself");
    }

    #[test]
    fn only_a_terminal_that_draws_octants_gets_them() {
        assert_eq!(shapes("VTE(8401)"), Shapes::Octants);
        assert_eq!(shapes("VTE(7600)"), Shapes::Quadrants);
        assert_eq!(shapes("XTerm(411)"), Shapes::Quadrants);
    }
}
