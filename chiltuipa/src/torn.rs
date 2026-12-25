//! A compilation a music server tore into one album for each track artist, found
//! again from the albums and their songs. The rule that decides what is one
//! compilation is `chilpa_copies::compilations`; this file reads the library's
//! rows for it within limits, and joins lists and search results by what it finds.

use chilpa_api::{Album, TrackRow};
use std::collections::{HashMap, HashSet};

/// What an entry that is a whole compilation says as its artist.
pub const VARIOUS_ARTISTS: &str = "Various Artists";

/// No compilation has more parts than this.
pub const MOST_PARTS: usize = 200;

/// The most songs (as the albums count them) whose rows are read, in all, to find the compilations
/// of a library. A group that would pass it is skipped; groups are met in the order of their names,
/// so a library over the limit never finds the compilations that come last in that order.
pub const MOST_SONGS: usize = 3000;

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
    let mut songs_read = 0;
    for group in by_name.into_values().filter(|g| g.len() <= MOST_PARTS && distinct(g) >= chilpa_copies::LEAST_PARTS) {
        // What the albums say they hold, at least one song each.
        let cost: usize = group.iter().map(|a| a.track_count.max(1)).sum();
        if songs_read + cost > budget {
            continue;
        }
        songs_read += cost;
        for album in group {
            let songs = rows(album.id).iter().map(|r| chilpa_copies::Place { disc: r.disc, number: r.number, path: r.path.clone() }).collect();
            parts.push(chilpa_copies::Part { id: album.id, title: album.title.clone(), year: album.year, album_artist: album.artist.clone(), songs });
        }
    }
    chilpa_copies::compilations(&parts)
}

/// Whether a list of `albums` albums could hold a whole group.
pub fn could_hold_group(albums: usize) -> bool {
    albums >= chilpa_copies::LEAST_PARTS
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

    fn row(id: i64, number: u16, path: &str) -> TrackRow {
        TrackRow { id, path: path.into(), title: format!("Song {number}"), artist: String::new(), album: String::new(), album_id: 0, disc: 1, number, duration_ms: 0, plays: 0, quality: Default::default(), bit_depth: None, artwork_path: String::new(), available: true, composer: String::new(), disc_subtitle: String::new(), work: String::new(), composer_target: String::new(), groups: None, explicit: None, ai_generated: None, credits: None, position: String::new(), root_work_id: 0, section: String::new() }
    }
    #[test]
    fn a_torn_compilation_is_one_entry_named_various_artists_and_other_albums_keep_theirs() {
        let mut albums: Vec<Album> = (1..=14).map(|n| Album { year: Some(2003), track_count: 1, ..album(n, &format!("Artist {n}"), "Now Music") }).collect();
        albums.push(Album { year: Some(1999), ..album(20, "Solo", "Other") });
        let groups = compilation_parts(&albums, |id| vec![row(id * 10, id as u16, "/m/Now/x.flac")], MOST_SONGS);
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
        let groups = compilation_parts(&albums, |_| panic!("no songs are read for two albums"), MOST_SONGS);
        assert!(groups.is_empty());
    }

    #[test]
    fn five_albums_of_one_artist_and_name_ask_for_no_songs() {
        let albums: Vec<Album> = (1..=5).map(|n| album(n, "Band", "Greatest Hits")).collect();
        assert!(compilation_parts(&albums, |_| panic!("no songs are read for one artist"), MOST_SONGS).is_empty());
    }

    fn songs(count: usize) -> Vec<Album> {
        (1..=count as i64).map(|n| Album { year: Some(2003), track_count: 1, ..album(n, &format!("Artist {n}"), "Now Music") }).collect()
    }

    #[test]
    fn a_list_shorter_than_a_group_is_not_asked_for_groups() {
        assert!(!could_hold_group(0) && !could_hold_group(2) && could_hold_group(3));
    }

    #[test]
    fn a_search_shows_a_whole_group_as_one_album_and_keeps_the_others_in_place() {
        let mut found = songs(14);
        found.insert(3, album(50, "Solo", "Other"));
        found.push(album(51, "Solo", "Another"));
        let groups = vec![(1..=14).collect::<Vec<i64>>()];
        let (albums, various) = join_albums(found, &groups);
        let ids: Vec<i64> = albums.iter().map(|a| a.id).collect();
        assert_eq!(ids, vec![1, 50, 51], "one entry where the first part met the list, the others where they were");
        let entry = albums.iter().find(|a| a.id == 1).unwrap();
        assert_eq!((entry.artist.as_str(), entry.track_count), (VARIOUS_ARTISTS, 14));
        assert_eq!(various, HashMap::from([(1, 14)]));
    }

    #[test]
    fn a_list_with_one_album_of_a_compilation_leaves_it_as_it_is() {
        // The albums of one artist, or a filter: only one part is there.
        let groups = vec![(1..=14).collect::<Vec<i64>>()];
        let present: HashSet<i64> = HashSet::from([7, 50]);
        let whole = whole_groups(&groups, &present);
        assert!(whole.is_empty());
        let (listed, various) = join_compilations(&[7, 50], &whole, &songs(14));
        assert_eq!(listed, vec![7, 50]);
        assert!(various.is_empty());
    }

    #[test]
    fn two_discs_are_in_the_order_of_the_record_and_a_number_missing_counts_as_disc_one() {
        let at = |disc: u16, number: u16, path: &str| TrackRow { disc, ..row(0, number, path) };
        let mut rows = vec![at(2, 2, "/m/d2-2"), at(2, 1, "/m/d2-1"), at(0, 2, "/m/d1-2"), at(1, 1, "/m/d1-1")];
        in_record_order(&mut rows);
        let order: Vec<&str> = rows.iter().map(|r| r.path.as_str()).collect();
        assert_eq!(order, ["/m/d1-1", "/m/d1-2", "/m/d2-1", "/m/d2-2"]);
    }

    #[test]
    fn a_library_over_the_limit_never_finds_the_groups_that_come_last_in_name_order() {
        // Two compilations of 14 songs, a limit for one of them: "Alpha" is read, "Zulu" is not.
        let mut albums = Vec::new();
        for (name, first) in [("Alpha", 0i64), ("Zulu", 100)] {
            albums.extend((1..=14).map(|n| Album { year: Some(2003), track_count: 1, ..album(first + n, &format!("Artist {n}"), name) }));
        }
        let found = compilation_parts(&albums, |id| vec![row(id * 10, (id % 100) as u16, "/m/x/x.flac")], 14);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0][0], 1);
    }
}
