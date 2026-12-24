//! The written rules, one by one.
use chilpa_mix::{mix, Context, Kind, MixError, Options, Track};

fn t(id: i64, artist: &str, album: &str, title: &str, genre: &str, year: u16) -> Track {
    Track { id, title: title.into(), artist: artist.into(), album: album.into(), genres: vec![genre.into()], year, ..Track::default() }
}

fn ids(m: &chilpa_mix::Mix) -> Vec<i64> {
    m.picks.iter().map(|p| p.id).collect()
}

#[test]
fn empty_library_and_missing_seed_are_an_error_not_a_panic() {
    assert_eq!(mix(1, &[], &Context::default(), &Options::default()), Err(MixError::SeedNotFound(1)));
    let lib = [t(1, "a", "x", "s", "g", 1990)];
    assert_eq!(mix(2, &lib, &Context::default(), &Options::default()), Err(MixError::SeedNotFound(2)));
}

#[test]
fn a_one_track_library_gives_the_seed_alone() {
    let lib = [t(1, "a", "x", "s", "g", 1990)];
    let m = mix(1, &lib, &Context::default(), &Options::default()).unwrap();
    assert_eq!(ids(&m), vec![1]);
    let m = mix(1, &lib, &Context::default(), &Options { include_seed: false, ..Options::default() }).unwrap();
    assert!(m.picks.is_empty());
}

#[test]
fn caps_per_artist_and_album() {
    let lib: Vec<Track> = (0..10).map(|i| t(i, "same", &format!("alb{}", i / 5), &format!("s{i}"), "g", 1990)).collect();
    // seed 0: artist cap 2 counts the seed, album cap 1 counts the seed's album.
    let m = mix(0, &lib, &Context::default(), &Options { len: 10, ..Options::default() }).unwrap();
    assert_eq!(m.picks.len(), 2);
    let m = mix(0, &lib, &Context::default(), &Options { len: 10, max_per_artist: 0, max_per_album: 0, ..Options::default() }).unwrap();
    assert_eq!(m.picks.len(), 10);
}

#[test]
fn the_same_recording_twice_is_one() {
    let lib = [
        t(1, "Miles Davis", "A", "So What", "Jazz", 1959),
        t(2, "miles davis", "A (Remastered)", "So What!", "Jazz", 1959),
        t(3, "Other", "B", "Song", "Jazz", 1959),
        t(4, "Other", "C", "song", "Jazz", 1959),
    ];
    let m = mix(1, &lib, &Context::default(), &Options { max_per_album: 0, max_per_artist: 0, ..Options::default() }).unwrap();
    assert_eq!(ids(&m), vec![1, 3]);
}

#[test]
fn spoken_silent_and_recently_played_stay_out() {
    let mut lib: Vec<Track> = (0..5).map(|i| t(i, &format!("a{i}"), &format!("b{i}"), &format!("s{i}"), "g", 1990)).collect();
    lib[1].kind = Kind::Spoken;
    lib[2].kind = Kind::Silent;
    lib[3].hours_since_played = Some(2);
    lib[4].hours_since_played = Some(6);
    let m = mix(0, &lib, &Context::default(), &Options::default()).unwrap();
    assert_eq!(ids(&m), vec![0, 4]);
    let m = mix(0, &lib, &Context::default(), &Options { min_hours_since_played: 0, ..Options::default() }).unwrap();
    assert_eq!(ids(&m), vec![0, 3, 4]);
}

#[test]
fn likes_and_ratings_help_only_what_already_fits() {
    let mut lib = vec![t(0, "a", "x", "s0", "Jazz", 1960), t(1, "b", "y", "s1", "Jazz", 1960), t(2, "c", "z", "s2", "Rock", 1990), t(3, "d", "w", "s3", "Jazz", 1960)];
    lib[2].liked = true;
    lib[2].rating = 5;
    lib[3].liked = true;
    let m = mix(0, &lib, &Context::default(), &Options::default()).unwrap();
    assert_eq!(ids(&m), vec![0, 3, 1]);
    assert!(m.picks[1].reason.contains("you liked it"));
}

#[test]
fn skip_and_length() {
    let lib: Vec<Track> = (0..30).map(|i| t(i, &format!("a{i}"), &format!("b{i}"), &format!("s{i}"), "g", 1990)).collect();
    let m = mix(0, &lib, &Context::default(), &Options { len: 5, skip: vec![1, 2], ..Options::default() }).unwrap();
    assert_eq!(ids(&m), vec![0, 3, 4, 5, 6]);
    let m = mix(0, &lib, &Context::default(), &Options { len: 0, ..Options::default() }).unwrap();
    assert!(m.picks.is_empty());
}

#[test]
fn variation_changes_ties_only_and_is_repeatable() {
    let lib: Vec<Track> = (0..40).map(|i| t(i, &format!("a{i}"), &format!("b{i}"), &format!("s{i}"), "g", 1990)).collect();
    let o = |v| Options { len: 10, variation: v, ..Options::default() };
    let a = mix(0, &lib, &Context::default(), &o(0)).unwrap();
    let b = mix(0, &lib, &Context::default(), &o(5)).unwrap();
    let c = mix(0, &lib, &Context::default(), &o(5)).unwrap();
    assert_eq!(b, c);
    assert_ne!(ids(&a), ids(&b));
}
