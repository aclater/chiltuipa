//! Spellings compared with case and punctuation ignored, and what a title says about its recording.
use crate::Kind;

/// Letters and digits, lowercased; everything else dropped. Empty means unknown.
pub fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Tags come from files and servers nobody checked. More letters than this in
/// one, or more names than [`MAX_NAMES`] in one field, are not read.
const MAX_CHARS: usize = 256;
pub const MAX_NAMES: usize = 32;

/// The part of a tag that is read.
pub fn clip(s: &str) -> &str {
    s.char_indices().nth(MAX_CHARS).map_or(s, |(i, _)| &s[..i])
}

/// A tag as it may stand in a reason: without what could steer a terminal or turn the text
/// around. A control character becomes a space, a character that draws nothing goes away (the
/// two joiners stay, because scripts and emoji need them).
pub fn plain(s: &str) -> String {
    let kept: String = s
        .chars()
        .filter(|c| !is_hidden(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Format characters: marks and overrides of direction, zero width, tags, annotations.
fn is_hidden(c: char) -> bool {
    matches!(c, '\u{AD}' | '\u{61C}' | '\u{180E}' | '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{2028}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF9}'..='\u{FFFB}' | '\u{E0001}' | '\u{E0020}'..='\u{E007F}')
}

/// Like [`norm`], without a leading "The": "The Clash" and "Clash" are one.
pub fn artist_key(s: &str) -> String {
    let s = s.trim();
    let rest = match s.get(..4) {
        Some(p) if p.eq_ignore_ascii_case("the ") => &s[4..],
        _ => s,
    };
    let key = norm(rest);
    if key.is_empty() {
        norm(s)
    } else {
        key
    }
}

/// The artists of a credit, the first one first: "A feat. B" is A and B.
/// "A & B" stays one: it is as often a name as a list.
pub fn credits(s: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for p in parts(clip(s)) {
        if names.len() < MAX_NAMES && !names.contains(&p) {
            names.push(p);
        }
    }
    names
}

/// The name before "& The Band", "and Friends", ", Somebody" or "Quintet", the
/// shortest first. Where the library also has that name by itself, both are
/// one artist, or one person would fill a list under four spellings.
pub fn leaders(name: &str) -> Vec<String> {
    const JOINS: [&str; 14] = [
        "&",
        "and",
        "with",
        "und",
        "et",
        "y",
        "+",
        "trio",
        "quartet",
        "quintet",
        "sextet",
        "septet",
        "orchestra",
        "band",
    ];
    let words: Vec<&str> = name.split_whitespace().collect();
    (1..words.len())
        .filter(|&i| {
            words[i - 1].ends_with(',') || JOINS.contains(&words[i].to_lowercase().as_str())
        })
        .map(|i| artist_key(&words[..i].join(" ")))
        .filter(|k| !k.is_empty())
        .collect()
}

fn parts(s: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    for word in s
        .replace([';', '(', ')', '[', ']'], " ; ")
        .split_whitespace()
    {
        let bare = word.trim_end_matches('.').to_lowercase();
        if word == ";" || matches!(bare.as_str(), "feat" | "ft" | "featuring") {
            parts.push(String::new());
        } else if let Some(p) = parts.last_mut() {
            p.push(' ');
            p.push_str(word);
        }
    }
    parts
        .into_iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !norm(p).is_empty())
        .collect()
}

const EDITION: [&str; 12] = [
    "remaster",
    "remastered",
    "mono",
    "stereo",
    "live",
    "version",
    "edit",
    "mix",
    "remix",
    "demo",
    "take",
    "bonus",
];

/// The title without what names an edition: "Song (2009 Remaster)" and
/// "Song - Live" are "song". One list wants a song once, whatever the edition.
pub fn song_key(title: &str) -> String {
    let mut t = title.trim();
    loop {
        let open = match t.chars().last() {
            Some(')') => t.rfind('('),
            Some(']') => t.rfind('['),
            _ => None,
        };
        let cut = open.or_else(|| {
            t.rfind(" - ").filter(|&i| {
                t[i..]
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| EDITION.contains(&w.to_lowercase().as_str()))
            })
        });
        match cut {
            Some(i) if !norm(&t[..i]).is_empty() => t = t[..i].trim_end(),
            _ => return norm(t),
        }
    }
}

/// Tags that fill the genre field and say nothing about the music.
pub fn is_no_genre(key: &str) -> bool {
    matches!(
        key,
        "" | "other"
            | "unknown"
            | "unknowngenre"
            | "genreunknown"
            | "misc"
            | "miscellaneous"
            | "none"
            | "various"
            | "undefined"
            | "default"
            | "genreonbekend"
            | "onbekend"
            | "autre"
            | "inconnu"
            | "sonstige"
            | "andere"
            | "otros"
    )
}

/// Music for a few weeks of the year: it fits only a seed that is the same.
pub fn is_seasonal(title: &str, genres: &[String]) -> bool {
    const WORDS: [&str; 12] = [
        "christmas",
        "xmas",
        "santaclaus",
        "jinglebell",
        "silentnight",
        "winterwonderland",
        "weihnacht",
        "kerstmuziek",
        "navidad",
        "natale",
        "noël",
        "feliznavidad",
    ];
    genres
        .iter()
        .map(String::as_str)
        .chain([title])
        .map(norm)
        .any(|k| WORDS.iter().any(|w| k.contains(w)))
}

/// What a track is, as far as its tags and length say. A length of zero means unknown.
pub fn kind_of(title: &str, genres: &[String], duration_ms: u64) -> Kind {
    const SPOKEN: [&str; 9] = [
        "speech",
        "spoken",
        "spokenword",
        "audiobook",
        "audiobooks",
        "podcast",
        "interview",
        "hörbuch",
        "luisterboek",
    ];
    let title = norm(title);
    if genres.iter().any(|g| SPOKEN.contains(&norm(g).as_str())) || title == "interview" {
        Kind::Spoken
    } else if title == "silence" || title == "silent" || title == "blank" {
        Kind::Silent
    } else if duration_ms > 0 && duration_ms < 40_000 {
        Kind::Fragment
    } else {
        Kind::Music
    }
}
