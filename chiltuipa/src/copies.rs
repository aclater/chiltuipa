//! The copies of a record that the library keeps as rows of their own, one
//! for each folder: a CD, a Japanese CD, a download, an SACD and its image all
//! say "Elephant" by the same artist. The list shows one entry for them, and
//! the page of that entry shows what each is (see `editions`), so different
//! records of one name stay apart there, by their songs.

use chilpa_api::Album;
use std::collections::HashSet;

/// What names a record: its artist and title, in lower case, without what is in
/// brackets ("[24-96]", "(Deluxe Edition)") and without punctuation. Empty when
/// either is empty: such a record is never joined to another.
pub fn key(artist: &str, title: &str) -> String {
    let plain = |text: &str| {
        let (mut out, mut depth) = (String::new(), 0u32);
        for c in text.chars() {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.saturating_sub(1),
                c if depth == 0 && c.is_alphanumeric() => out.extend(c.to_lowercase()),
                _ => {}
            }
        }
        out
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

/// The one file that holds the whole disc: a track as long as all the others
/// together (within 3 % or 30 s), when there are at least three others.
pub fn whole_disc_file(lengths_ms: &[u64]) -> Option<usize> {
    let (at, longest) = lengths_ms.iter().copied().enumerate().max_by_key(|&(_, ms)| ms)?;
    lengths_ms.len().checked_sub(1).filter(|&n| n >= 3)?;
    let sum: u64 = lengths_ms.iter().sum::<u64>() - longest;
    let second = lengths_ms.iter().enumerate().filter(|&(i, _)| i != at).map(|(_, &ms)| ms).max()?;
    // As long as the others together, and much longer than any one of them.
    (longest > second * 2 && longest.abs_diff(sum) <= (sum / 33).max(30_000)).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn album(id: i64, artist: &str, title: &str) -> Album {
        Album { id, title: title.into(), artist: artist.into(), year: None, track_count: 0, artwork_path: String::new(), play_count: 0, explicit: None, ai_generated: None }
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
        assert!(took < std::time::Duration::from_millis(50), "{took:?}");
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
        assert!(took < std::time::Duration::from_millis(50), "{took:?}");
    }

    #[test]
    fn the_file_with_the_whole_disc_is_found_and_a_long_track_is_not() {
        let mut songs: Vec<u64> = vec![240_000; 16];
        songs.push(240_000 * 16 + 3_000);
        assert_eq!(whole_disc_file(&songs), Some(16));
        let long: Vec<u64> = vec![240_000, 250_000, 230_000, 1_200_000];
        assert_eq!(whole_disc_file(&long), None);
        assert_eq!(whole_disc_file(&[600_000, 600_000]), None);
    }
}
