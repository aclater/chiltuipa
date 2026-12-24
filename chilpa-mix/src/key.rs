//! Spellings compared with case and punctuation ignored, and what a title says about its recording.
use crate::Kind;

/// Letters and digits, lowercased; everything else dropped. Empty means unknown.
pub fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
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
    let mut keys: Vec<String> = Vec::new();
    for k in parts.iter().map(|p| artist_key(p)) {
        if !k.is_empty() && !keys.contains(&k) {
            keys.push(k);
        }
    }
    keys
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
pub fn is_seasonal(key: &str) -> bool {
    [
        "christmas",
        "xmas",
        "weihnacht",
        "kerstmuziek",
        "navidad",
        "navideña",
        "natale",
        "noël",
    ]
    .iter()
    .any(|s| key.contains(s))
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
