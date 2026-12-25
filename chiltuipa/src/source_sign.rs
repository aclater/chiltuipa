//! Which sign says where music comes from (#244), for every page and every terminal. The choice is made in
//! ONE place, [`Signs::of`]: the source's own picture where the terminal draws pictures, and under it, for a
//! terminal that does not or a picture that is broken, an emoji for what everybody knows (library, radio,
//! podcasts) or a badge: a letter
//! on the service's colour (two where a letter is taken). A picture of one colour is drawn in the same colour,
//! so a service looks alike everywhere. A symbol font would be one more case there.
//!
//! Invariants: a sign is exactly two cells; a source keeps its sign as long as the program runs, on every
//! page; no two sources have the same text, so none is told by its colour alone; the letters of a badge have
//! at least the asked contrast to its colour.

use crate::ui::theme::{contrast, luminance};
use std::collections::HashMap;
use unicode_width::UnicodeWidthStr;

type Rgb = [u8; 3];

/// Where something comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The listener's own files.
    Library,
    /// A service, a server, a station list: its name, the id of its plugin or
    /// provider, and the address of its picture or nothing.
    Named { name: String, id: String, icon: String },
}

/// What the terminal can show.
#[derive(Clone, Copy, Debug)]
pub struct Can {
    pub emoji: bool,
    /// Only the 6x6x6 colours of a 256-colour terminal.
    pub cube: bool,
    /// The least contrast of a badge's letters.
    pub contrast: f64,
    /// About what the page's background is.
    pub back: Rgb,
}

/// What is drawn: `text` is two cells wide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sign {
    pub text: String,
    /// The letters' colour and the badge's; none for an emoji.
    pub badge: Option<(Rgb, Rgb)>,
    /// The picture that goes over the text where the terminal draws pictures, or nothing.
    pub picture: String,
    /// What a picture of one colour is drawn in; none for the library, which has the text's.
    pub colour: Option<Rgb>,
}

const LIBRARY: &str = "\u{1F3E0}";
const LIBRARY_PLAIN: &str = "L ";
const RADIO: &str = "\u{1F4FB}";
/// Headphones: the microphone U+1F399 is one cell wide in terminals, this is two.
const PODCASTS: &str = "\u{1F3A7}";

/// Colours for a source nobody listed here; the name decides which.
const TONES: [Rgb; 8] = [[0, 95, 175], [135, 0, 95], [0, 95, 95], [175, 0, 0], [95, 0, 175], [135, 95, 0], [0, 95, 0], [95, 95, 95]];

/// The services people know by a colour: how a plugin names itself (a word of its name or its id), the name
/// its letter is taken from, and the colour.
const SERVICES: [(&str, &str, Rgb); 16] = [
    ("spotify", "Spotify", [30, 215, 96]),
    ("qobuz", "Qobuz", [46, 134, 255]),
    ("qbz", "Qobuz", [46, 134, 255]),
    // White on dark and black on light.
    ("tidal", "Tidal", [255, 255, 255]),
    ("navidrome", "Navidrome", [0, 160, 200]),
    ("subsonic", "Subsonic", [240, 180, 0]),
    ("opensubsonic", "Subsonic", [240, 180, 0]),
    ("jellyfin", "Jellyfin", [170, 92, 195]),
    ("plex", "Plex", [229, 160, 13]),
    ("emby", "Emby", [82, 181, 75]),
    ("deezer", "Deezer", [162, 56, 255]),
    ("soundcloud", "SoundCloud", [255, 85, 0]),
    ("youtube", "YouTube", [255, 0, 0]),
    ("ytmusic", "YouTube", [255, 0, 0]),
    ("bandcamp", "Bandcamp", [29, 160, 195]),
    ("applemusic", "Apple Music", [250, 36, 60]),
];

/// The service behind a plugin or server, by a word of its name or its id: people call it "Qobuz", "qbz" or
/// "com.example.myqobuz".
pub fn service(name: &str, id: &str) -> Option<(&'static str, Rgb)> {
    [name, id].into_iter().find_map(|said| {
        let said = said.to_lowercase();
        said.split(|c: char| !c.is_alphanumeric()).find_map(|word| {
            SERVICES.iter().find(|(key, ..)| word == *key || (key.len() > 4 && (word.starts_with(key) || word.ends_with(key)))).map(|(_, name, colour)| (*name, *colour))
        })
    })
}

/// `colour` made darker or lighter until it stands out from `back` by `need`; a grey is black or white.
pub fn against(colour: Rgb, back: Rgb, need: f64) -> Rgb {
    let to: Rgb = if luminance(back) > 0.18 { [0, 0, 0] } else { [255, 255, 255] };
    let grey = colour.iter().max().unwrap_or(&0) - colour.iter().min().unwrap_or(&0) < 26;
    if grey { return to; }
    let mixed = |part: u32| -> Rgb { std::array::from_fn(|i| ((u32::from(colour[i]) * (100 - part) + u32::from(to[i]) * part) / 100) as u8) };
    (0..=100).step_by(5).map(mixed).find(|c| contrast(*c, back) >= need).unwrap_or(to)
}

#[derive(Default)]
pub struct Signs {
    /// The text each source was given: a plugin by its id, a server by the name the listener gave it.
    given: HashMap<String, String>,
    /// The colour of each picture, once it was looked at.
    tones: HashMap<String, Option<Rgb>>,
}

impl Signs {
    /// The one place that chooses a sign.
    pub fn of(&mut self, from: &Origin, can: Can) -> Sign {
        let (name, id, icon) = match from {
            Origin::Library => {
                let picture = crate::source_icon::LIBRARY.to_string();
                let (text, badge) = if can.emoji { (LIBRARY, None) } else { (LIBRARY_PLAIN, Some(badge([95, 95, 95], can))) };
                return Sign { text: text.into(), badge, picture, colour: None };
            }
            Origin::Named { name, id, icon } => (name, id, icon),
        };
        let text = self.text(name, id, can.emoji);
        // The service's colour, else that of its picture, else one the name decides.
        let colour = service(name, id).map(|(_, colour)| colour)
            .or_else(|| *self.tones.entry(icon.clone()).or_insert_with(|| crate::source_icon::tone(icon)))
            .unwrap_or_else(|| TONES[name.bytes().fold(7usize, |sum, b| sum.wrapping_mul(31).wrapping_add(b.into())) % TONES.len()]);
        let badge = (text != RADIO && text != PODCASTS).then(|| badge(against(colour, can.back, 1.5), can));
        // An emoji hangs low or is cut in some terminals; where pictures can be drawn, ours stands for it.
        let own = if !icon.is_empty() { None } else if text == RADIO { Some(crate::source_icon::RADIO) } else if text == PODCASTS { Some(crate::source_icon::PODCASTS) } else { None };
        Sign { text, badge, picture: own.map_or_else(|| icon.clone(), String::from), colour: own.is_none().then_some(colour) }
    }

    /// Names that are known beforehand (the installed sources), so that what they get does not hang on which
    /// of them a search happens to find first.
    pub fn know(&mut self, mut sources: Vec<(String, String)>, can: Can) {
        // The services everybody knows choose first.
        sources.sort_by_key(|(name, id)| (service(name, id).is_none(), name.clone()));
        for (name, id) in sources { self.text(&name, &id, can.emoji); }
    }

    fn text(&mut self, name: &str, id: &str, emoji: bool) -> String {
        let key = if id.contains('.') { id } else { name };
        if let Some(given) = self.given.get(key) { return given.clone(); }
        let free = |text: &String| text != LIBRARY_PLAIN && !self.given.values().any(|t| t == text);
        let lower = name.to_lowercase();
        let known = [("radio", RADIO), ("podcast", PODCASTS)].into_iter().filter(|(word, _)| emoji && lower.contains(word)).map(|(_, sign)| sign.to_string());
        let called = service(name, id).map_or(name, |(called, _)| called);
        let text = known.chain(monograms(called, emoji)).find(free).unwrap_or_else(|| "??".into());
        // Before the plugins are read a source is only an id: its letter waits for the name.
        if name != id || service(name, id).is_some() { self.given.insert(key.to_string(), text.clone()); }
        text
    }
}

/// The two-cell texts a name may have, best first: its first letter, the first with each later one, the
/// first with a digit, any two digits. One letter is written in its wide form (U+FF21), which stands in the
/// middle of the two cells, where the terminal can be expected to have it. A Japanese character is wide itself.
fn monograms(name: &str, wide_letters: bool) -> impl Iterator<Item = String> {
    let letters: Vec<char> = name.chars().filter(|c| c.is_alphanumeric()).take(40).collect();
    let first = letters.first().map(|c| c.to_uppercase().collect::<String>()).filter(|c| c.width() <= 2 && c.width() > 0).unwrap_or_else(|| "?".into());
    let wide = first.width() == 2;
    let alone = if wide { Some(first.clone()) } else { None };
    let single = (!wide).then(|| match first.chars().next() {
        Some(c @ '0'..='Z') if wide_letters && c.is_ascii_alphanumeric() => char::from_u32(c as u32 + 0xFEE0).map(String::from).unwrap_or_default(),
        _ => format!("{first} "),
    });
    let pairs: Vec<String> = letters.iter().skip(1).flat_map(|c| c.to_lowercase()).map(|c| format!("{first}{c}")).collect();
    let numbered: Vec<String> = (1..10).map(|n| format!("{first}{n}")).collect();
    alone.into_iter().chain(single).chain(pairs).chain(numbered).chain((10..100).map(|n| n.to_string())).filter(|text| text.width() == 2)
}

/// The letters' colour and the badge's for a source of the colour `tone`: a bright one keeps its colour under
/// dark letters, any other is darkened until white letters stand out.
fn badge(tone: Rgb, can: Can) -> (Rgb, Rgb) {
    let shown = |c: Rgb| if can.cube { c.map(|v| [0, 95, 135, 175, 215, 255][usize::from(crate::ui::cube(v))]) } else { c };
    let bright = shown(tone);
    if luminance(bright) > 0.4 && contrast([0, 0, 0], bright) >= can.contrast { return ([0, 0, 0], bright); }
    let mut part = 100u32;
    loop {
        let back = shown(tone.map(|v| (u32::from(v) * part / 100) as u8));
        if contrast([255, 255, 255], back) >= can.contrast || part == 0 { return ([255, 255, 255], back); }
        part -= 5;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAN: Can = Can { emoji: true, cube: false, contrast: 4.5, back: [0, 0, 0] };

    fn named(name: &str) -> Origin { Origin::Named { name: name.into(), id: String::new(), icon: String::new() } }

    #[test]
    fn signs_are_two_cells_never_alike_and_stay() {
        for emoji in [true, false] {
            let can = Can { emoji, ..CAN };
            let mut signs = Signs::default();
            let mut names: Vec<String> = ["Qobuz", "Quiver", "Q", "Qo", "QBZ (Qobuz client)", "Spotify", "Spot", "Library", "L", "Internet Radio", "Radio Two", "Podcasts", "日本語ソース", "日本", "🎵", "...", "ßa", ""].iter().map(|s| s.to_string()).collect();
            names.extend((0..60).map(|n| format!("Alpha {n}")));
            let first: Vec<Sign> = names.iter().map(|n| signs.of(&named(n), can)).collect();
            let mut texts: Vec<String> = first.iter().map(|s| s.text.clone()).collect();
            texts.push(signs.of(&Origin::Library, can).text);
            assert!(texts.iter().all(|t| t.width() == 2), "{texts:?}");
            let distinct: std::collections::HashSet<_> = texts.iter().collect();
            assert_eq!(distinct.len(), texts.len(), "{texts:?}");
            for (name, sign) in names.iter().rev().zip(first.iter().rev()) { assert_eq!(signs.of(&named(name), can), *sign); }
        }
    }

    #[test]
    fn what_is_installed_decides_and_not_what_was_found_first() {
        let (mut a, mut b) = (Signs::default(), Signs::default());
        for signs in [&mut a, &mut b] { signs.know(vec![("Spot".into(), String::new()), ("Spotify".into(), String::new())], CAN); }
        assert_eq!(a.of(&named("Spotify"), CAN).text, "\u{FF33}", "the service everybody knows has the letter");
        assert_eq!(a.of(&named("Spotify"), CAN), { b.of(&named("Spot"), CAN); b.of(&named("Spotify"), CAN) });
    }

    #[test]
    fn letters_stand_out_on_every_colour() {
        for cube in [false, true] {
            for need in [4.5, 7.0] {
                for r in (0..=255).step_by(51) { for g in (0..=255).step_by(51) { for b in (0..=255).step_by(51) {
                    let (ink, back) = badge([r as u8, g as u8, b as u8], Can { emoji: true, cube, contrast: need, back: [0, 0, 0] });
                    assert!(contrast(ink, back) >= need, "{r} {g} {b}: {ink:?} on {back:?}");
                }}}
            }
        }
    }

    #[test]
    fn a_service_is_known_by_what_people_call_its_plugin() {
        for (name, id) in [("Qobuz", ""), ("QBZ (Qobuz client)", "io.example.qbz"), ("Hi-res", "com.example.myqobuz"), ("qbz", "")] {
            assert_eq!(service(name, id).map(|s| s.0), Some("Qobuz"), "{name} {id}");
        }
        assert_eq!(service("Spotify", "").map(|s| s.1), Some([30, 215, 96]));
        assert_eq!(service("At home", "navidrome").map(|s| s.0), Some("Navidrome"));
        for other in ["Complexity", "Tide", "Embyo", "", "Quiver"] { assert_eq!(service(other, "com.example.x"), None, "{other}"); }
    }

    #[test]
    fn a_colour_stands_out_on_dark_and_light_and_stays_what_it_is_where_it_can() {
        for (_, _, colour) in SERVICES {
            for back in [[0, 0, 0], [30, 30, 30], [255, 255, 255], [224, 224, 224], [95, 175, 255], [0, 95, 175], [255, 255, 0]] {
                assert!(contrast(against(colour, back, 3.0), back) >= 3.0, "{colour:?} on {back:?}");
            }
        }
        assert_eq!(against([30, 215, 96], [0, 0, 0], 3.0), [30, 215, 96]);
        assert_eq!(against([255, 255, 255], [255, 255, 255], 3.0), [0, 0, 0], "Tidal is black on light");
    }

    #[test]
    fn a_plugin_has_one_sign_before_and_after_its_name_is_known() {
        let mut signs = Signs::default();
        let one = |name: &str, id: &str| Origin::Named { name: name.into(), id: id.into(), icon: String::new() };
        let early = signs.of(&one("com.example.navidrome", "com.example.navidrome"), CAN).text;
        assert_eq!(early, signs.of(&one("Navidrome", "com.example.navidrome"), CAN).text);
        signs.of(&one("com.example.wave", "com.example.wave"), CAN);
        assert_eq!(signs.of(&one("Wave", "com.example.wave"), CAN).text, "\u{FF37}", "the letter of its name and not of its id");
        // Two servers of one kind are two sources.
        assert_ne!(signs.of(&one("Home", "navidrome"), CAN).text, signs.of(&one("Holiday", "navidrome"), CAN).text);
    }
}
