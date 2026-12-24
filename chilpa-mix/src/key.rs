//! Spellings compared with case and punctuation ignored.
use crate::Track;

/// Letters and digits, lowercased; everything else dropped. Empty means unknown.
pub fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// A track's keys, worked out once.
pub struct Prepared {
    /// Artist key (the track artist; the album artist when that is empty).
    pub artist: String,
    /// Every credit key of the track: artist and album artist.
    pub credits: Vec<String>,
    /// Album artist and album, or empty when the album is not tagged.
    pub album_key: String,
    pub genres: Vec<(String, String)>,
    /// Artist and title: one recording, whatever album it is on. Empty when untitled.
    pub recording: String,
}

impl Prepared {
    pub fn new(t: &Track) -> Self {
        let a = norm(&t.artist);
        let aa = norm(&t.album_artist);
        let mut credits: Vec<String> = [a.clone(), aa.clone()].into_iter().filter(|s| !s.is_empty()).collect();
        credits.dedup();
        let artist = if a.is_empty() { aa.clone() } else { a.clone() };
        let album = norm(&t.album);
        let album_key = if album.is_empty() { String::new() } else { format!("{}/{}", if aa.is_empty() { &artist } else { &aa }, album) };
        let title = norm(&t.title);
        let recording = if title.is_empty() { String::new() } else { format!("{artist}/{title}") };
        let mut genres: Vec<(String, String)> =
            t.genres.iter().map(|g| (norm(g), g.trim().to_string())).filter(|(k, _)| !k.is_empty()).collect();
        genres.sort();
        genres.dedup_by(|a, b| a.0 == b.0);
        Prepared { artist, credits, album_key, genres, recording }
    }
}
