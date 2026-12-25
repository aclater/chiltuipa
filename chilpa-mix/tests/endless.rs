//! A list that goes on: 5,000 steps, and the rules hold at each of them.
use chilpa_mix::{Allow, Context, Endless, Everything, Library, Track, ARTIST_GAP, NO_REPEAT};
use std::collections::HashSet;

/// `artists` artists with `each` songs, in six styles.
fn library(artists: i64, each: i64) -> Vec<Track> {
    (0..artists * each)
        .map(|i| {
            let a = i / each;
            Track {
                id: i + 1,
                title: format!("song {i}"),
                artist: format!("artist {a}"),
                album: format!("album {a} {}", i % each / 4),
                genres: vec![["Jazz", "Metal", "Folk", "Techno", "Soul", "Dub"][(a % 6) as usize].into()],
                year: 1950 + (a % 60) as u16,
                ..Track::default()
            }
        })
        .collect()
}

fn artist(tracks: &[Track], id: i64) -> &str {
    &tracks[id as usize - 1].artist
}

#[test]
fn five_thousand_steps_keep_the_rules() {
    let tracks = library(300, 12);
    let lib = Library::new(&tracks);
    let mut on = Endless::new(1, &[1]);
    let mut all = vec![1i64];
    let mut at = 0;
    while all.len() < 5_000 {
        let next = on.next(&lib, &Context::default(), 15, &Everything);
        assert_eq!(next.len(), 15, "after {} songs", all.len());
        for p in next {
            assert!(!p.why.is_empty() && !p.reason.is_empty());
            all.push(p.id);
        }
        // The listener hears most of them and skips every fourth.
        for &id in &all[at..] {
            if id % 4 == 0 { on.skipped(id) } else { on.heard(id) }
        }
        at = all.len();
    }
    for w in all.windows(NO_REPEAT) {
        assert_eq!(w.iter().collect::<HashSet<_>>().len(), w.len(), "a song came twice within {NO_REPEAT}");
    }
    for w in all.windows(ARTIST_GAP) {
        assert_eq!(w.iter().map(|&id| artist(&tracks, id)).collect::<HashSet<_>>().len(), w.len(), "an artist came twice within {ARTIST_GAP}");
    }
    // It stays near where it began while there is something near, and says so when there is not.
    let jazz = all[..100].iter().filter(|&&id| tracks[id as usize - 1].genres[0] == "Jazz").count();
    assert!(jazz >= 90, "{jazz} of the first 100 are of the first song's style");
}

#[test]
fn what_is_like_a_skipped_song_is_held_back() {
    // One style, two halves: the same genre, but another second genre.
    let tracks: Vec<Track> = (0..400i64)
        .map(|i| Track {
            id: i + 1,
            title: format!("t{i}"),
            artist: format!("a{i}"),
            genres: vec!["Jazz".into(), if i % 2 == 0 { "Bop" } else { "Swing" }.into()],
            ..Track::default()
        })
        .collect();
    let swing = |skip: bool| {
        // The seed is of both halves, by being a song of an artist of its own with both.
        let mut mine = tracks.clone();
        mine[0].genres = vec!["Jazz".into(), "Bop".into(), "Swing".into()];
        let lib = Library::new(&mine);
        let mut on = Endless::new(1, &[1]);
        if skip {
            for id in [2, 4, 6] {
                on.skipped(id);
            }
        }
        on.next(&lib, &Context::default(), 40, &Everything).iter().filter(|p| p.id % 2 == 0).count()
    };
    let (before, after) = (swing(false), swing(true));
    assert!(before >= 10, "{before} of 40 without a skip");
    assert!(after * 3 <= before, "{after} of 40 after three skips, {before} before");
}

#[test]
fn a_small_library_goes_on_too() {
    let tracks = library(12, 2);
    let lib = Library::new(&tracks);
    let mut on = Endless::new(1, &[1]);
    let mut all = vec![1i64];
    for _ in 0..300 {
        let next = on.next(&lib, &Context::default(), 5, &Everything);
        assert!(!next.is_empty(), "it stopped after {} songs", all.len());
        all.extend(next.iter().map(|p| p.id));
    }
    // Three quarters of 24 songs.
    for w in all.windows(18) {
        assert_eq!(w.iter().collect::<HashSet<_>>().len(), w.len());
    }
    assert!(all.windows(2).all(|w| artist(&tracks, w[0]) != artist(&tracks, w[1])), "no artist twice in a row");
}

#[test]
fn nothing_that_may_not_be_chosen_ever_comes() {
    struct Not;
    impl Allow for Not {
        fn may_be_chosen(&self, _: i64, artists: &[&str]) -> bool {
            !artists.contains(&"artist 6")
        }
    }
    struct Nobody;
    impl Allow for Nobody {
        fn may_be_chosen(&self, _: i64, _: &[&str]) -> bool {
            false
        }
    }
    let tracks = library(30, 6);
    let lib = Library::new(&tracks);
    let mut on = Endless::new(1, &[1]);
    for _ in 0..100 {
        for p in on.next(&lib, &Context::default(), 10, &Not) {
            assert_ne!(artist(&tracks, p.id), "artist 6");
        }
    }
    assert!(on.next(&lib, &Context::default(), 10, &Nobody).is_empty());
    assert!(Endless::new(1, &[]).next(&Library::new(&[]), &Context::default(), 10, &Everything).is_empty());
}

#[test]
fn a_song_that_left_the_library_does_no_harm() {
    let tracks = library(40, 4);
    let mut on = Endless::new(1, &[1, 2, 3]);
    on.heard(2);
    on.skipped(3);
    let smaller = Library::new(&tracks[80..]);
    assert_eq!(on.next(&smaller, &Context::default(), 10, &Everything).len(), 10);
}
