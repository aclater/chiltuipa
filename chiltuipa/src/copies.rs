//! The copies of a record that the library keeps as rows of their own, one
//! for each folder: a CD, a Japanese CD, a download, an SACD and its image all
//! say "Elephant" by the same artist. The list shows one entry for them, and
//! the page of that entry shows what each is (see `editions`), so different
//! records of one name stay apart there, by their songs.

use chilpa_api::{Album, TrackRow};
use std::collections::{HashMap, HashSet};

/// What names a record: its artist and title, in lower case, with punctuation as
/// a space. A bracket is dropped only when it says what edition or copy this is
/// (`[24-96]`, "(Deluxe Edition)", `[SACD]`); "(Disc 2)", "(1)" and "(Live)" are
/// part of the name. Empty when either is empty: such a record is never joined.
pub fn key(artist: &str, title: &str) -> String {
    const EDITION: [&str; 22] = [
        "deluxe", "edition", "remaster", "remastered", "expanded", "anniversary", "bonus", "track", "tracks", "version", "sacd", "cd", "hd", "dsd", "hires", "hi", "res", "flac", "mono", "stereo", "reissue", "japan",
    ];
    let edition = |inside: &str| {
        let words: Vec<String> = inside.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
        // A number is a rate or a depth only beside its unit ("24 bit", "96 kHz") or as a pair
        // ("24-96", "16/44.1"); a lone number is a year or a part of the name: "(2001)", "(10)".
        // Exact unit words, alone or after a number ("24bit", "96khz"): not "Rabbit" or "Orbit".
        let unit = |w: &str| {
            let rest = w.trim_start_matches(|c: char| c.is_ascii_digit());
            matches!(rest, "bit" | "bits" | "khz" | "hz")
        };
        let number = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_digit());
        // A depth first (16, 20, 24, 32), then a rate: "24-96", "16/44.1"; not "1990-2000" or "1/2".
        let parts: Vec<&str> = inside.trim().split(['-', '/']).collect();
        let pair = parts.len() == 2 && ["16", "20", "24", "32"].contains(&parts[0]) && !parts[1].is_empty() && parts[1].chars().all(|c| c.is_ascii_digit() || c == '.');
        let has_unit = words.iter().any(|w| unit(w));
        !words.is_empty() && (pair || words.iter().all(|w| EDITION.contains(&w.as_str()) || unit(w) || (number(w) && has_unit)))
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
    // Names are never read past 256 characters: a name that long is not a record's.
    let short = |text: &str| text.chars().take(256).collect::<String>();
    let (artist, title) = (plain(&short(artist)), plain(&short(title)));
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

/// The artist line of an entry that stands for several folders: "Band · 2 folders".
pub fn with_count(artist: &str, rows: usize) -> String {
    format!("{artist} · {rows} folders")
}

/// The albums of `ids`, read in chunks of at most `CHUNK` so no query is
/// asked for thousands of ids at once.
pub const CHUNK: usize = 500;

pub fn read_in_chunks(ids: &[i64], read: impl FnMut(&[i64]) -> Vec<Album>) -> Vec<Album> {
    ids.chunks(CHUNK).flat_map(read).collect()
}

/// No record is in more than this many folders; more is a name, not a record.
pub const MOST_FOLDERS: usize = 32;

/// The ids of a record's rows: the first ones, then the others that are not among
/// them, at most `MOST_FOLDERS` in all.
pub fn siblings(first: Vec<i64>, others: impl IntoIterator<Item = i64>) -> (Vec<i64>, usize) {
    let mut have: HashSet<i64> = first.iter().copied().collect();
    let mut all = first;
    let mut dropped = 0;
    for id in others {
        if have.insert(id) {
            if all.len() >= MOST_FOLDERS {
                dropped += 1;
            } else {
                all.push(id);
            }
        }
    }
    let beyond = all.len().saturating_sub(MOST_FOLDERS);
    all.truncate(MOST_FOLDERS);
    (all, dropped + beyond)
}

/// What the page says when copies were left out.
pub fn more_note(dropped: usize) -> Option<String> {
    (dropped > 0).then(|| format!("{dropped} more folders not shown"))
}

/// The ids of the albums that are the record named by `key`, in whatever way the
/// artist and the title are spelled.
pub fn same_record(albums: &[Album], key: &str) -> Vec<i64> {
    albums.iter().filter(|album| self::key(&album.artist, &album.title) == key).map(|album| album.id).collect()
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

/// What an entry that is a whole compilation says as its artist.
pub const VARIOUS_ARTISTS: &str = "Various Artists";

/// No compilation has more parts than this.
pub const MOST_PARTS: usize = 200;

/// The most songs read, in all, to find the compilations of a library.
pub const MOST_READS: usize = 600;

/// The albums that a server tore from one compilation (one album for each track
/// artist), as lists of ids; see `chilpa_copies::compilations` for the rule.
/// Songs are read only for a group of at least three albums by three different
/// artists that share a title and a year, of at most `MOST_PARTS` albums (a name
/// shared by hundreds is a name), and at most `budget` songs in all: a group
/// that would pass it is not read. The groups are met in the order of their
/// names, so the same library gives the same answer.
pub fn compilation_parts(albums: &[Album], mut rows: impl FnMut(i64) -> Vec<TrackRow>, budget: usize) -> Vec<Vec<i64>> {
    let mut by_name: std::collections::BTreeMap<(String, Option<i32>), Vec<&Album>> = std::collections::BTreeMap::new();
    for album in albums {
        let title = chilpa_copies::title_key(&album.title);
        if !title.is_empty() && !album.artist.trim().is_empty() {
            by_name.entry((title, album.year)).or_default().push(album);
        }
    }
    let distinct = |g: &Vec<&Album>| g.iter().map(|a| chilpa_copies::credit_key(&a.artist)).collect::<HashSet<_>>().len();
    let mut parts: Vec<chilpa_copies::Part> = Vec::new();
    let mut reads = 0;
    for group in by_name.into_values().filter(|g| g.len() <= MOST_PARTS && distinct(g) >= chilpa_copies::LEAST_PARTS) {
        // One read for each part, counted before any is made.
        if reads + group.len() > budget {
            continue;
        }
        reads += group.len();
        for album in group {
            let songs = rows(album.id).iter().map(|r| chilpa_copies::Place { disc: r.disc, number: r.number, path: r.path.clone() }).collect();
            parts.push(chilpa_copies::Part { id: album.id, title: album.title.clone(), year: album.year, album_artist: album.artist.clone(), songs });
        }
    }
    chilpa_copies::compilations(&parts)
}

/// The groups of which every part is in `present`: a list that lacks a part
/// does not show the group as one entry.
pub fn whole_groups(groups: &[Vec<i64>], present: &HashSet<i64>) -> Vec<Vec<i64>> {
    groups.iter().filter(|g| g.iter().all(|id| present.contains(id))).cloned().collect()
}

/// The ids with the parts of each group left as its first id, and for those
/// first ids the songs their parts have together. The artist of such an entry
/// is "Various Artists".
pub fn join_compilations(ids: &[i64], groups: &[Vec<i64>], albums: &[Album]) -> (Vec<i64>, HashMap<i64, usize>) {
    let songs: HashMap<i64, usize> = albums.iter().map(|a| (a.id, a.track_count)).collect();
    let mut leader: HashMap<i64, i64> = HashMap::new();
    for group in groups {
        if let Some(&first) = group.first() {
            leader.extend(group.iter().map(|&id| (id, first)));
        }
    }
    let mut seen: HashSet<i64> = HashSet::new();
    let mut kept = Vec::new();
    let mut joined: HashMap<i64, usize> = HashMap::new();
    for &id in ids {
        match leader.get(&id) {
            None => kept.push(id),
            Some(&first) => {
                *joined.entry(first).or_insert(0) += songs.get(&id).copied().unwrap_or(0);
                // One entry, where the first of its parts met the list, named by the id of the first part.
                if seen.insert(first) {
                    kept.push(first);
                }
            }
        }
    }
    (kept, joined)
}

/// The albums found by a search with the parts of each group shown as one album: the
/// first part met, named by the first id of its group, by "Various Artists", with the songs
/// of the parts. Also which albums those are.
pub fn join_albums(found: Vec<Album>, groups: &[Vec<i64>]) -> (Vec<Album>, HashMap<i64, usize>) {
    let ids: Vec<i64> = found.iter().map(|a| a.id).collect();
    let (_, songs) = join_compilations(&ids, groups, &found);
    let leader = |id: i64| groups.iter().find(|g| g.contains(&id)).and_then(|g| g.first().copied());
    let mut seen: HashSet<i64> = HashSet::new();
    let mut out = Vec::new();
    for mut album in found {
        match leader(album.id) {
            None => out.push(album),
            Some(first) if seen.insert(first) => {
                album.id = first;
                album.artist = VARIOUS_ARTISTS.to_string();
                album.track_count = songs.get(&first).copied().unwrap_or(album.track_count);
                out.push(album);
            }
            Some(_) => {}
        }
    }
    (out, songs)
}

/// Every part of the group that holds `id`, or nothing when it holds none.
pub fn parts_with(groups: &[Vec<i64>], id: i64) -> Vec<i64> {
    groups.iter().find(|g| g.contains(&id)).cloned().unwrap_or_default()
}

/// The songs in the order of the record: by disc, then by number, the path as the last tie.
pub fn in_record_order(rows: &mut [TrackRow]) {
    rows.sort_by(|a, b| (a.disc.max(1), a.number, &a.path).cmp(&(b.disc.max(1), b.number, &b.path)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn album(id: i64, artist: &str, title: &str) -> Album {
        Album { id, title: title.into(), artist: artist.into(), year: None, track_count: 0, artwork_path: String::new(), play_count: 0, explicit: None, ai_generated: None }
    }

    #[test]
    fn an_artist_spelled_two_ways_is_one_record_on_the_page_as_in_the_list() {
        let albums = vec![album(1, "A.B", "Duet"), album(2, "A B", "Duet [24-96]"), album(3, "A.B", "Solo")];
        assert_eq!(same_record(&albums, &key("A.B", "Duet")), vec![1, 2]);
    }

    #[test]
    fn words_that_end_like_a_unit_and_ranges_are_names() {
        assert_ne!(key("A", "Rabbit"), key("A", "Rabbit [x]"));
        for name in ["Rabbit (Rabbit)", "Orbit (Orbit)", "Exhibit (Exhibit)"] {
            assert_ne!(key("A", name), key("A", name.split(' ').next().unwrap_or("")), "{name}");
        }
        assert_ne!(key("A", "Hits (1990-2000)"), key("A", "Hits"));
        assert_ne!(key("A", "Hits [1/2]"), key("A", "Hits"));
        assert_eq!(key("A", "Hits [24bit]"), key("A", "Hits"));
        assert_eq!(key("A", "Hits (192 kHz)"), key("A", "Hits"));
    }

    #[test]
    fn a_long_name_with_many_brackets_is_read_in_short_time() {
        let name = "(".repeat(100_000);
        let start = std::time::Instant::now();
        let _ = key("A", &name);
        assert!(start.elapsed() < std::time::Duration::from_secs(10));
    }

    #[test]
    fn years_and_numbers_are_part_of_a_name_but_rates_are_not() {
        assert_ne!(key("A", "Greatest Hits (2001)"), key("A", "Greatest Hits (2019)"));
        assert_ne!(key("A", "Untitled (10)"), key("A", "Untitled (11)"));
        for rate in ["[24-96]", "[16-44.1]", "(24/96)", "[24 bit]", "(96 kHz)", "[24bit 96kHz]"] {
            assert_eq!(key("A", &format!("Elephant {rate}")), key("A", "Elephant"), "{rate}");
        }
    }

    #[test]
    fn an_entry_for_several_folders_says_so() {
        assert_eq!(with_count("Band", 2), "Band · 2 folders");
        let albums = vec![album(1, "Band", "Live"), album(2, "Band", "Live [HD]")];
        let (kept, counts) = join_ids(&[1, 2], &albums);
        assert_eq!(kept, vec![1]);
        assert_eq!(with_count("Band", counts[&1]), "Band · 2 folders");
    }

    #[test]
    fn the_rows_of_a_record_are_capped_and_read_in_chunks() {
        let (all, dropped) = siblings(vec![1], 2..200);
        assert_eq!(all.len(), MOST_FOLDERS);
        assert_eq!(dropped, 199 - MOST_FOLDERS);
        assert_eq!(more_note(dropped), Some("167 more folders not shown".to_string()));
        assert_eq!(more_note(0), None);
        assert_eq!(siblings(vec![1, 2], [2, 3, 3]), (vec![1, 2, 3], 0));
        let ids: Vec<i64> = (0..1200).collect();
        let mut calls = Vec::new();
        let read = read_in_chunks(&ids, |chunk| {
            calls.push(chunk.len());
            Vec::new()
        });
        assert!(read.is_empty());
        assert_eq!(calls, vec![500, 500, 200]);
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
        assert!(took < std::time::Duration::from_secs(10), "{took:?}");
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
        assert!(took < std::time::Duration::from_secs(10), "{took:?}");
    }

    fn row(id: i64, number: u16, path: &str) -> TrackRow {
        TrackRow { id, path: path.into(), title: format!("Song {number}"), artist: String::new(), album: String::new(), album_id: 0, disc: 1, number, duration_ms: 0, plays: 0, quality: Default::default(), bit_depth: None, artwork_path: String::new(), available: true, composer: String::new(), disc_subtitle: String::new(), work: String::new(), composer_target: String::new(), groups: None, explicit: None, ai_generated: None, credits: None }
    }
    #[test]
    fn a_torn_compilation_is_one_entry_named_various_artists_and_other_albums_keep_theirs() {
        let mut albums: Vec<Album> = (1..=14).map(|n| Album { year: Some(2003), track_count: 1, ..album(n, &format!("Artist {n}"), "Now Music") }).collect();
        albums.push(Album { year: Some(1999), ..album(20, "Solo", "Other") });
        let groups = compilation_parts(&albums, |id| vec![row(id * 10, id as u16, "/m/Now/x.flac")], MOST_READS);
        assert_eq!(groups, vec![(1..=14).collect::<Vec<i64>>()]);
        let ids: Vec<i64> = vec![5, 20, 3, 14, 1, 2, 4, 6, 7, 8, 9, 10, 11, 12, 13];
        let present: HashSet<i64> = ids.iter().copied().collect();
        let whole = whole_groups(&groups, &present);
        let (listed, various) = join_compilations(&ids, &whole, &albums);
        assert_eq!(listed, vec![1, 20]);
        assert_eq!(various, HashMap::from([(1, 14)]), "the songs of all parts");
        assert_eq!(parts_with(&groups, 9).len(), 14);
        assert!(parts_with(&groups, 20).is_empty());
        // A list with two of the parts, or thirteen, shows them apart.
        for few in [vec![1, 2], (1..=13).collect::<Vec<i64>>()] {
            let present: HashSet<i64> = few.iter().copied().collect();
            assert!(whole_groups(&groups, &present).is_empty());
        }
    }

    #[test]
    fn the_songs_read_to_find_compilations_are_limited_in_all() {
        let albums: Vec<Album> = (1..=14).map(|n| Album { year: Some(2003), ..album(n, &format!("Artist {n}"), "Now Music") }).collect();
        let mut read = 0;
        let groups = compilation_parts(&albums, |id| { read += 1; vec![row(id * 10, id as u16, "/m/Now/x.flac")] }, 13);
        assert!(groups.is_empty());
        assert_eq!(read, 0, "a group that would pass the limit is not read");
    }

    #[test]
    fn two_albums_of_one_name_ask_for_no_songs() {
        let albums: Vec<Album> = (1..=2).map(|n| album(n, &format!("A{n}"), "Greatest Hits")).collect();
        let groups = compilation_parts(&albums, |_| panic!("no songs are read for two albums"), MOST_READS);
        assert!(groups.is_empty());
    }

    #[test]
    fn five_albums_of_one_artist_and_name_ask_for_no_songs() {
        let albums: Vec<Album> = (1..=5).map(|n| album(n, "Band", "Greatest Hits")).collect();
        assert!(compilation_parts(&albums, |_| panic!("no songs are read for one artist"), MOST_READS).is_empty());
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
