//! A folder that holds a record more than once.
//!
//! Chilpa keeps records in different folders apart as editions. Files of
//! several editions in one folder (a CD rip and a 24-bit copy side by side)
//! are one record to its library, and a list of it plays songs twice. They
//! are told apart here by folder and format, as copies when the same disc and
//! track number is in more than one of them, and only when that gives whole
//! runs, 1 to n, for every copy. Parts that share no track with another are
//! the discs of a set and join the copy whose folder name they resemble; the
//! same song twice in one folder and format (a disc image beside its files) is
//! one copy. A box set or a bonus track in another format stays as it is.

use chilpa_api::TrackRow;
use std::collections::BTreeMap;

/// What of a track is needed to tell editions apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    /// The whole folder path: copies are kept apart by it, and a part joins the
    /// copy whose path begins most like its own ("Elephant HD/Disc 2").
    pub folder: String,
    /// "FLAC 24-96": format and depth.
    pub format: String,
    /// What ranks the editions: tier, bits, rate.
    pub rank: (i32, Option<u8>, Option<u32>),
    pub disc: u16,
    pub number: u16,
    pub title: String,
}

impl Song {
    pub fn of(row: &TrackRow) -> Song {
        Song {
            folder: std::path::Path::new(&row.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
            format: row.quality.brief(),
            rank: (row.quality.tier.rank(), row.quality.bits, row.quality.rate_hz),
            disc: row.disc,
            number: row.number,
            title: row.title.clone(),
        }
    }
}

/// The songs of a record, by position, as one list per edition. One list,
/// holding everything, when there is nothing to tell apart.
pub fn split(songs: &[Song]) -> Vec<Vec<usize>> {
    use std::collections::HashSet;
    let whole = || vec![(0..songs.len()).collect::<Vec<usize>>()];
    // A part is the songs of one folder in one format. The same song twice in
    // it (a disc image beside the files made from it) stays in the part: one copy.
    let mut parts: Vec<((&str, &str), Vec<usize>)> = Vec::new();
    let mut index: std::collections::HashMap<(&str, &str), usize> = std::collections::HashMap::new();
    for (at, song) in songs.iter().enumerate() {
        let key = (song.folder.as_str(), song.format.as_str());
        if let Some(&p) = index.get(&key) {
            parts[p].1.push(at);
        } else if parts.len() >= 64 {
            return whole();
        } else {
            index.insert(key, parts.len());
            parts.push((key, vec![at]));
        }
    }
    if parts.len() < 2 {
        return whole();
    }
    // The order the library hands the songs over must not decide anything.
    parts.sort_by(|a, b| a.0.cmp(&b.0));
    let places: Vec<HashSet<(u16, u16)>> = parts.iter().map(|(_, m)| m.iter().filter(|&&i| songs[i].number > 0).map(|&i| (songs[i].disc, songs[i].number)).collect()).collect();
    // Parts that share no disc and track with any other are the discs of a set
    // in folders or rates of their own: they join the copy whose folder name
    // begins most like theirs (the first by folder name on a tie). One that has
    // no beginning in common with any copy stays a line of its own.
    let alone: Vec<bool> = (0..parts.len()).map(|i| (0..parts.len()).all(|j| i == j || places[i].is_disjoint(&places[j]))).collect();
    let mut lists: Vec<Vec<usize>> = Vec::new();
    let mut at_list: Vec<Option<usize>> = vec![None; parts.len()];
    for (i, (_, members)) in parts.iter().enumerate() {
        if !alone[i] {
            at_list[i] = Some(lists.len());
            lists.push(members.clone());
        }
    }
    if lists.len() < 2 {
        // Nothing overlaps anywhere: one copy, or a box set. Not told apart.
        return whole();
    }
    for (i, (key, members)) in parts.iter().enumerate() {
        if !alone[i] {
            continue;
        }
        let common = |j: usize| parts[j].0 .0.chars().zip(key.0.chars()).take_while(|(a, b)| a == b).count();
        let target = (0..parts.len()).filter(|&j| !alone[j]).max_by_key(|&j| (common(j), std::cmp::Reverse(j)));
        match target.filter(|&j| common(j) > 0).and_then(|j| at_list[j]) {
            Some(l) => lists[l].extend(members),
            None => lists.push(members.clone()),
        }
    }
    if !lists.iter().all(|members| complete(songs, members)) {
        return whole();
    }
    // The best quality first, in the order the files came otherwise.
    let best = |members: &Vec<usize>| members.iter().map(|&m| songs[m].rank).max();
    lists.sort_by_key(|members| std::cmp::Reverse(best(members)));
    lists
}


/// Every disc of these songs counts 1, 2, 3 up to its last track.
fn complete(songs: &[Song], members: &[usize]) -> bool {
    let mut discs: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
    for &m in members {
        discs.entry(songs[m].disc).or_default().push(songs[m].number);
    }
    discs.values_mut().all(|numbers| {
        numbers.sort_unstable();
        numbers.dedup();
        numbers.iter().enumerate().all(|(at, &number)| usize::from(number) == at + 1)
    })
}

/// The folder a file is in, by its name.
pub fn folder(path: &str) -> String {
    let parent = std::path::Path::new(path).parent();
    parent.and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The folder as it is shown: its name, with the one above it for "Disc 2" and the like.
fn shown(path: &str) -> String {
    let p = std::path::Path::new(path);
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let lower = name.to_lowercase();
    if lower.starts_with("disc") || lower.starts_with("cd") {
        if let Some(up) = p.parent().and_then(|u| u.file_name()) {
            return format!("{}/{name}", up.to_string_lossy());
        }
    }
    name
}

/// "FLAC 24-192 · 14 songs · folder".
pub fn label(songs: &[Song], members: &[usize]) -> String {
    let first = &songs[members[0]];
    let mut formats: Vec<&str> = Vec::new();
    for &m in members {
        if !formats.contains(&songs[m].format.as_str()) {
            formats.push(songs[m].format.as_str());
        }
    }
    let count = if members.len() == 1 { "1 song".to_string() } else { format!("{} songs", members.len()) };
    [formats.join(" + "), count, shown(&first.folder)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(folder: &str, format: &str, rank: u8, number: u16, disc: u16, title: &str) -> Song {
        Song { folder: folder.into(), format: format.into(), rank: (3, Some(rank), None), disc, number, title: title.into() }
    }

    fn album(n: u16, format: &str, rank: u8) -> Vec<Song> {
        (1..=n).map(|i| song("Elephant", format, rank, i, 1, &format!("Song {i}"))).collect()
    }

    fn alternate(a: Vec<Song>, b: Vec<Song>) -> Vec<Song> {
        a.into_iter().zip(b).flat_map(|(x, y)| [x, y]).collect()
    }

    #[test]
    fn two_editions_in_one_folder_come_apart_best_first() {
        let rows = alternate(album(14, "FLAC 16-44.1", 16), album(14, "FLAC 24-192", 24));
        let parts = split(&rows);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].len(), 14);
        assert!(parts[0].iter().all(|&i| rows[i].format == "FLAC 24-192"), "24-192 first");
        assert!(parts[1].iter().all(|&i| rows[i].format == "FLAC 16-44.1"));
        assert_eq!(label(&rows, &parts[0]), "FLAC 24-192 · 14 songs · Elephant");
        // Each edition keeps the record's order.
        assert!(parts[0].windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn three_editions_two_of_them_in_one_format_come_apart() {
        // The CD and the high rate copy are in one folder; a third copy of the same format is in another.
        let mut rows = album(16, "FLAC 16-44.1", 16);
        rows.extend(alternate(album(16, "FLAC 16-44.1", 16), album(16, "FLAC 24-192", 24)));
        let parts = split(&rows);
        assert_eq!(parts.len(), 2, "{parts:?}");
    }

    #[test]
    fn copies_in_other_folders_in_one_format_come_apart() {
        let mut rows: Vec<Song> = (1..=14).map(|n| song("CD one", "FLAC 16-44.1", 16, n, 1, &format!("Song {n}"))).collect();
        rows.extend((1..=14).map(|n| song("CD two", "FLAC 16-44.1", 16, n, 1, &format!("Song {n}"))));
        assert_eq!(split(&rows).len(), 2);
    }

    #[test]
    fn an_image_and_its_files_are_one_copy_beside_a_cd_in_another_folder() {
        let mut rows: Vec<Song> = (1..=14).map(|n| song("Elephant SACD", "DSD 1-bit", 1, n, 1, &format!("Song {n}"))).collect();
        rows.extend((1..=14).map(|n| song("Elephant SACD", "DSD 1-bit", 1, n, 1, &format!("Song {n}"))));
        rows.extend((1..=14).map(|n| song("Elephant CD", "FLAC 16-44.1", 16, n, 1, &format!("Song {n}"))));
        let parts = split(&rows);
        assert_eq!(parts.iter().map(Vec::len).collect::<Vec<_>>().len(), 2, "{parts:?}");
        assert!(parts.iter().any(|p| p.len() == 28) && parts.iter().any(|p| p.len() == 14));
    }

    #[test]
    fn different_albums_of_one_name_with_other_songs_are_not_told_apart_here() {
        // No song of one is the position of another in two runs: nothing overlapping, no split.
        let mut rows: Vec<Song> = (1..=10).map(|n| song("Live", "FLAC 16-44.1", 16, n, 1, &format!("Live {n}"))).collect();
        rows.extend((11..=20).map(|n| song("Studio", "FLAC 16-44.1", 16, n, 1, &format!("Studio {n}"))));
        assert_eq!(split(&rows).len(), 1);
    }

    #[test]
    fn a_hundred_thousand_songs_in_many_folders_are_not_split_and_not_slow() {
        let rows: Vec<Song> = (0..100_000u32).map(|i| song(&format!("folder {i}"), "FLAC 16-44.1", 16, (i % 60) as u16 + 1, 1, "x")).collect();
        let start = std::time::Instant::now();
        assert_eq!(split(&rows).len(), 1);
        assert!(start.elapsed() < std::time::Duration::from_secs(1));
    }

    #[test]
    fn a_part_with_nothing_in_common_stays_its_own_line_and_the_order_decides_nothing() {
        let mut rows: Vec<Song> = (1..=14).map(|n| song("Elephant CD", "FLAC 16-44.1", 16, n, 1, &format!("Song {n}"))).collect();
        rows.extend((1..=14).map(|n| song("Elephant HD", "FLAC 24-96", 24, n, 1, &format!("Song {n}"))));
        // A disc 2 whose folder is named like the HD copy joins it; one named otherwise is a line of its own.
        let mut with_disc = rows.clone();
        with_disc.extend((1..=5).map(|n| song("Elephant HD disc 2", "FLAC 24-96", 24, n, 2, "x")));
        assert_eq!(split(&with_disc).iter().map(Vec::len).collect::<Vec<_>>(), vec![19, 14]);
        let mut reversed = with_disc.clone();
        reversed.reverse();
        let sizes = |r: &[Song]| { let mut s: Vec<usize> = split(r).iter().map(Vec::len).collect(); s.sort(); s };
        assert_eq!(sizes(&with_disc), sizes(&reversed));
        let mut stray = rows;
        stray.extend((1..=5).map(|n| song("Bonus", "FLAC 24-96", 24, n, 2, "x")));
        assert_eq!(split(&stray).iter().map(Vec::len).collect::<Vec<_>>().len(), 3);
    }

    #[test]
    fn discs_in_folders_named_disc_join_the_copy_above_them() {
        let mut rows: Vec<Song> = (1..=14).map(|n| song("Stripes/Elephant CD", "FLAC 16-44.1", 16, n, 1, &format!("Song {n}"))).collect();
        rows.extend((1..=17).map(|n| song("Stripes/Elephant Japan", "FLAC 16-44.1", 16, n, 1, &format!("Song {n}"))));
        rows.extend((1..=14).map(|n| song("Stripes/Elephant HD/Disc 1", "FLAC 24-192", 24, n, 1, &format!("Song {n}"))));
        rows.extend((1..=27).map(|n| song("Stripes/Elephant HD/Disc 2", "FLAC 24-96", 24, n, 2, &format!("Song {n}"))));
        let mut sizes: Vec<usize> = split(&rows).iter().map(Vec::len).collect();
        sizes.sort();
        assert_eq!(sizes, vec![14, 17, 41]);
    }

    #[test]
    fn the_same_songs_twice_in_one_folder_and_format_are_one_copy() {
        // A disc image beside the files it was made into.
        let rows = alternate(album(14, "DSD", 64), album(14, "DSD", 64));
        assert_eq!(split(&rows), vec![(0..28).collect::<Vec<_>>()]);
    }

    #[test]
    fn two_discs_at_two_rates_in_folders_of_their_own_are_one_copy() {
        let mut rows: Vec<Song> = (1..=14).map(|n| song("Elephant (HD)", "FLAC 24-192", 24, n, 1, &format!("Song {n}"))).collect();
        rows.extend((1..=27).map(|n| song("Elephant (HD) disc 2", "FLAC 24-96", 24, n, 2, &format!("Other {n}"))));
        assert_eq!(split(&rows), vec![(0..41).collect::<Vec<_>>()]);
        let all: Vec<usize> = (0..41).collect();
        assert_eq!(label(&rows, &all), "FLAC 24-192 + FLAC 24-96 · 41 songs · Elephant (HD)");
    }

    #[test]
    fn a_bonus_track_in_another_format_does_not_split_the_record() {
        let mut rows = album(12, "FLAC 16-44.1", 16);
        rows.push(song("Elephant", "MP3", 0, 13, 1, "Bonus"));
        assert_eq!(split(&rows), vec![(0..13).collect::<Vec<_>>()]);
    }

    #[test]
    fn a_box_set_with_discs_in_one_format_stays_whole() {
        let rows: Vec<Song> = (1..=2).flat_map(|d| (1..=5).map(move |i| song("Box", "FLAC 16-44.1", 16, i, d, &format!("Song {d}.{i}")))).collect();
        assert_eq!(split(&rows).len(), 1);
    }

    #[test]
    fn two_formats_that_do_not_run_from_one_stay_whole() {
        let mut rows = album(6, "FLAC 16-44.1", 16);
        rows.extend((7..=12).map(|i| song("Elephant", "MP3", 0, i, 1, &format!("Song {i}"))));
        assert_eq!(split(&rows).len(), 1);
    }

    #[test]
    fn editions_in_folders_of_their_own_are_not_mixed_up() {
        let mut rows = album(3, "FLAC 16-44.1", 16);
        rows.extend((1..=3).map(|i| song("Elephant (2)", "FLAC 16-44.1", 16, i, 1, &format!("Song {i}"))));
        assert_eq!(split(&rows).len(), 2);
    }

    #[test]
    fn one_edition_is_one_list_and_nothing_is_nothing() {
        let rows = album(9, "FLAC 16-44.1", 16);
        assert_eq!(split(&rows), vec![(0..9).collect::<Vec<_>>()]);
        assert_eq!(split(&[]), vec![Vec::<usize>::new()]);
    }
}
