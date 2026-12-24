//! The files of a folder, grouped into editions: every track once.
#![no_main]

use chiltuipa::editions::{folder, label, split, Song};
use libfuzzer_sys::{arbitrary::Unstructured, fuzz_target};

fn song(u: &mut Unstructured) -> Option<Song> {
    // Small numbers, so that tracks of one number meet.
    let pick = |u: &mut Unstructured, of: &[&str]| -> Option<String> { Some(of[usize::from(u.arbitrary::<u8>().ok()?) % of.len()].to_string()) };
    Some(Song {
        folder: pick(u, &["Elephant", "Elephant (2)", "", "Box"])?,
        format: pick(u, &["FLAC 16-44.1", "FLAC 24-96", "MP3", ""])?,
        rank: (i32::from(u.arbitrary::<i8>().ok()?), u.arbitrary().ok()?, u.arbitrary().ok()?),
        disc: u16::from(u.arbitrary::<u8>().ok()? % 3),
        number: if u.arbitrary::<u8>().ok()? % 16 == 0 { u.arbitrary().ok()? } else { u16::from(u.arbitrary::<u8>().ok()? % 8) },
        title: pick(u, &["Song 1", "song 1", "Song 2", "", "Bonus", "SONG 3"])?,
        ms: u64::from(u.arbitrary::<u16>().ok()?),
    })
}

fuzz_target!(|data: &[u8]| {
    let mut u = Unstructured::new(data);
    let mut songs = Vec::new();
    while songs.len() < 60 {
        match song(&mut u) {
            Some(s) => songs.push(s),
            None => break,
        }
    }
    let lists = split(&songs);
    let mut seen: Vec<usize> = lists.iter().flatten().copied().collect();
    seen.sort_unstable();
    assert_eq!(seen, (0..songs.len()).collect::<Vec<_>>());
    for list in lists.iter().filter(|l| !l.is_empty()) {
        let _ = label(&songs, list);
    }
    let _ = folder(&String::from_utf8_lossy(data));
});
