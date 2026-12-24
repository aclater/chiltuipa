//! The copies of a record that the library keeps as rows of their own, one
//! for each folder: a CD, a Japanese CD, a download, an SACD and its image all
//! say "Elephant" by the same artist. The list shows one entry for them, and
//! the page of that entry shows what each is (see `editions`), so different
//! records of one name stay apart there, by their songs.

use chilpa_api::Album;
use std::collections::{HashMap, HashSet};

/// What names a record: its artist and title, in lower case, with punctuation as
/// a space. A bracket is dropped only when it says what edition or copy this is
/// ("[24-96]", "(Deluxe Edition)", "[SACD]"); "(Disc 2)", "(1)" and "(Live)" are
/// part of the name. Empty when either is empty: such a record is never joined.
pub fn key(artist: &str, title: &str) -> String {
    const EDITION: [&str; 22] = [
        "deluxe", "edition", "remaster", "remastered", "expanded", "anniversary", "bonus", "track", "tracks", "version", "sacd", "cd", "hd", "dsd", "hires", "hi", "res", "flac", "mono", "stereo", "reissue", "japan",
    ];
    let edition = |inside: &str| {
        let words: Vec<String> = inside.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
        !words.is_empty() && words.iter().all(|w| EDITION.contains(&w.as_str()) || w.chars().all(|c| c.is_ascii_digit()) && w.len() > 1 || w.ends_with("bit") || w.ends_with("khz") || w.ends_with("hz"))
    };
    let plain = |text: &str| {
        let mut out = String::new();
        let mut rest = text;
        while let Some(open) = rest.find(['(', '[', '{']) {
            let (before, after) = rest.split_at(open);
            out.push_str(before);
            match after.find([')', ']', '}']) {
                Some(close) if edition(&after[1..close]) => rest = &after[close + 1..],
                _ => {
                    out.push(' ');
                    rest = &after[1..];
                }
            }
        }
        out.push_str(rest);
        let spaced: String = out.chars().map(|c| if c.is_alphanumeric() { c.to_lowercase().next().unwrap_or(c) } else { ' ' }).collect();
        spaced.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let (artist, title) = (plain(artist), plain(title));
    if artist.is_empty() || title.is_empty() {
        return String::new();
    }
    format!("{artist}\u{1f}{title}")
}


/// The albums with one entry for each record, in the order of the first copy.
pub fn collapse(albums: Vec<Album>) -> Vec<Album> {
    let mut seen: HashSet<String> = HashSet::new();
    albums
        .into_iter()
        .filter(|album| {
            let key = key(&album.artist, &album.title);
            key.is_empty() || seen.insert(key)
        })
        .collect()
}

/// The ids with one entry for each record, in the order of `ids`, and for each
/// kept id how many rows it stands for (only when more than one). An id the
/// library did not return is kept as it is: a failed read must not empty a grid.
pub fn join_ids(ids: &[i64], albums: &[Album]) -> (Vec<i64>, HashMap<i64, usize>) {
    let by_id: HashMap<i64, &Album> = albums.iter().map(|album| (album.id, album)).collect();
    let (mut kept, mut leader): (Vec<i64>, HashMap<String, i64>) = (Vec::new(), HashMap::new());
    let mut counts: HashMap<i64, usize> = HashMap::new();
    for &id in ids {
        let key = by_id.get(&id).map(|album| key(&album.artist, &album.title)).unwrap_or_default();
        match (key.is_empty(), leader.get(&key)) {
            (false, Some(&first)) => *counts.entry(first).or_insert(1) += 1,
            (false, None) => {
                leader.insert(key, id);
                kept.push(id);
            }
            (true, _) => kept.push(id),
        }
    }
    (kept, counts)
}


/// The one file that holds the whole disc: a track as long as all the others
/// together (within 3 % or 30 s) and more than twice as long as any of them, when
/// there are at least six others. It is left out of the play-through of its copy
/// and shown as a line of its own.
pub fn whole_disc_file(lengths_ms: &[u64]) -> Option<usize> {
    let (at, longest) = lengths_ms.iter().copied().enumerate().max_by_key(|&(_, ms)| ms)?;
    // At least six others, so that a long track on a short record is a track.
    lengths_ms.len().checked_sub(1).filter(|&n| n >= 6)?;
    let sum = lengths_ms.iter().enumerate().filter(|&(i, _)| i != at).fold(0u64, |sum, (_, &ms)| sum.saturating_add(ms));
    let second = lengths_ms.iter().enumerate().filter(|&(i, _)| i != at).map(|(_, &ms)| ms).max()?;
    // As long as the others together, and much longer than any one of them.
    (longest > second.saturating_mul(2) && longest.abs_diff(sum) <= (sum / 33).max(30_000)).then_some(at)
}


#[cfg(test)]
mod tests {
    use super::*;

    fn album(id: i64, artist: &str, title: &str) -> Album {
        Album { id, title: title.into(), artist: artist.into(), year: None, track_count: 0, artwork_path: String::new(), play_count: 0, explicit: None, ai_generated: None }
    }

    #[test]
    fn different_records_of_one_name_do_not_share_a_key() {
        assert_ne!(key("A", "Untitled (1)"), key("A", "Untitled (2)"));
        assert_ne!(key("A", "Live"), key("A", "Live (Disc 2)"));
        assert_ne!(key("AC/DC", "Live"), key("ACDC", "Live"));
        assert_eq!(key("A", "Elephant [SACD]"), key("A", "Elephant (Deluxe Edition) [24-96]"));
    }

    #[test]
    fn missing_ids_are_kept_and_the_order_of_the_ids_decides_the_leader() {
        let albums = vec![album(3, "W", "Elephant"), album(1, "W", "Elephant [CD]"), album(2, "X", "Other")];
        let (kept, counts) = join_ids(&[1, 9, 2, 3], &albums);
        assert_eq!(kept, vec![1, 9, 2]);
        assert_eq!(counts.get(&1), Some(&2));
    }

    #[test]
    fn spelling_brackets_and_case_do_not_tell_records_apart() {
        assert_eq!(key("The White Stripes", "Elephant"), key("the white stripes", "Elephant [24-96]"));
        assert_eq!(key("A", "Elephant (Deluxe Edition)"), key("A", "ELEPHANT"));
        assert_ne!(key("A", "Elephant"), key("B", "Elephant"));
        assert_ne!(key("A", "Elephant"), key("A", "Elephant II"));
        assert_eq!(key("", "Elephant"), "");
    }

    #[test]
    fn five_rows_of_one_record_are_one_entry_and_the_rest_keep_their_place() {
        let rows = vec![album(1, "W", "Elephant"), album(2, "X", "Other"), album(3, "W", "Elephant [SACD]"), album(4, "", ""), album(5, "", "")];
        let ids: Vec<i64> = collapse(rows).iter().map(|a| a.id).collect();
        assert_eq!(ids, vec![1, 2, 4, 5], "records without an artist or a title are never joined");
    }

    #[test]
    fn seven_thousand_rows_are_grouped_fast() {
        let rows: Vec<Album> = (0..7000).map(|i| album(i, &format!("Artist {}", i % 1000), &format!("Title {}", i % 1000))).collect();
        let start = std::time::Instant::now();
        let kept = collapse(rows);
        let took = start.elapsed();
        assert!(kept.len() < 7000);
        assert!(took < std::time::Duration::from_millis(500), "{took:?}");
    }

    #[test]
    fn a_library_shaped_like_the_owners_is_counted() {
        // 6,726 rows; 608 names with 1,709 rows between them (up to 20 for one name); the rest alone.
        let mut rows: Vec<Album> = Vec::new();
        let mut id = 0;
        // 20 + 475 x 3 + 132 x 2 = 1,709
        for name in 0..608usize {
            let count = match name { 0 => 20, 1..=475 => 3, _ => 2 };
            for _ in 0..count {
                rows.push(album(id, "Artist", &format!("Name {name}")));
                id += 1;
            }
        }
        assert_eq!(rows.len(), 1_709);
        for i in 0..(6_726 - 1_709) {
            rows.push(album(id, &format!("Solo {i}"), &format!("Alone {i}")));
            id += 1;
        }
        assert_eq!(rows.len(), 6_726);
        let start = std::time::Instant::now();
        let kept = collapse(rows);
        let took = start.elapsed();
        assert_eq!(kept.len(), 6_726 - 1_709 + 608, "entries left");
        assert!(took < std::time::Duration::from_millis(500), "{took:?}");
    }

    #[test]
    fn the_file_with_the_whole_disc_is_found_and_a_long_track_is_not() {
        let mut songs: Vec<u64> = vec![240_000; 16];
        assert_eq!(whole_disc_file(&[u64::MAX; 8]), None);
        songs.push(240_000 * 16 + 3_000);
        assert_eq!(whole_disc_file(&songs), Some(16));
        let long: Vec<u64> = vec![240_000, 250_000, 230_000, 1_200_000];
        // Six real tracks and one long one that is not their sum stay as they are.
        assert_eq!(whole_disc_file(&[240_000, 250_000, 230_000, 200_000, 260_000, 210_000, 900_000]), None);
        assert_eq!(whole_disc_file(&long), None);
        assert_eq!(whole_disc_file(&[600_000, 600_000]), None);
    }
}
