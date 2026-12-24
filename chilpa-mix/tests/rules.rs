//! The written rules, one by one.
use chilpa_mix::{kind_of, mix, Context, Kind, MixError, Options, Track};

fn t(id: i64, artist: &str, album: &str, title: &str, genre: &str, year: u16) -> Track {
    Track {
        id,
        title: title.into(),
        artist: artist.into(),
        album: album.into(),
        genres: vec![genre.into()],
        year,
        ..Track::default()
    }
}

fn ids(m: &chilpa_mix::Mix) -> Vec<i64> {
    m.picks.iter().map(|p| p.id).collect()
}

#[test]
fn empty_library_and_missing_seed_are_an_error_not_a_panic() {
    assert_eq!(
        mix(1, &[], &Context::default(), &Options::default()),
        Err(MixError::SeedNotFound(1))
    );
    let lib = [t(1, "a", "x", "s", "g", 1990)];
    assert_eq!(
        mix(2, &lib, &Context::default(), &Options::default()),
        Err(MixError::SeedNotFound(2))
    );
}

#[test]
fn a_one_track_library_gives_the_seed_alone() {
    let lib = [t(1, "a", "x", "s", "g", 1990)];
    let m = mix(1, &lib, &Context::default(), &Options::default()).unwrap();
    assert_eq!(ids(&m), vec![1]);
    let m = mix(
        1,
        &lib,
        &Context::default(),
        &Options {
            include_seed: false,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(m.picks.is_empty());
}

#[test]
fn caps_per_artist_and_album() {
    let lib: Vec<Track> = (0..10)
        .map(|i| {
            t(
                i,
                "same",
                &format!("alb{}", i / 5),
                &format!("s{i}"),
                "g",
                1990,
            )
        })
        .collect();
    // seed 0: artist cap 2 counts the seed, album cap 1 counts the seed's album.
    let m = mix(
        0,
        &lib,
        &Context::default(),
        &Options {
            len: 10,
            loosen: false,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(m.picks.len(), 2);
    // Nothing else fits: up to three times the limits rather than a short list.
    let m = mix(
        0,
        &lib,
        &Context::default(),
        &Options {
            len: 10,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(m.picks.len(), 6);
    let m = mix(
        0,
        &lib,
        &Context::default(),
        &Options {
            len: 10,
            max_per_artist: 0,
            max_per_album: 0,
            ..Options::default()
        },
    )
    .unwrap();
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
    let m = mix(
        1,
        &lib,
        &Context::default(),
        &Options {
            max_per_album: 0,
            max_per_artist: 0,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(m.picks.len(), 2);
    assert!(!ids(&m).contains(&2));
}

#[test]
fn spoken_silent_and_recently_played_stay_out() {
    let mut lib: Vec<Track> = (0..5)
        .map(|i| {
            t(
                i,
                &format!("a{i}"),
                &format!("b{i}"),
                &format!("s{i}"),
                "g",
                1990,
            )
        })
        .collect();
    lib[1].kind = Kind::Spoken;
    lib[2].kind = Kind::Silent;
    lib[3].hours_since_played = Some(2);
    lib[4].hours_since_played = Some(6);
    let m = mix(0, &lib, &Context::default(), &Options::default()).unwrap();
    assert_eq!(ids(&m), vec![0, 4]);
    let m = mix(
        0,
        &lib,
        &Context::default(),
        &Options {
            min_hours_since_played: 0,
            ..Options::default()
        },
    )
    .unwrap();
    let mut got = ids(&m);
    got.sort_unstable();
    assert_eq!(got, vec![0, 3, 4]);
}

#[test]
fn likes_and_ratings_help_only_what_already_fits() {
    let mut lib = vec![
        t(0, "a", "x", "s0", "Jazz", 1960),
        t(1, "b", "y", "s1", "Jazz", 1960),
        t(2, "c", "z", "s2", "Rock", 1990),
        t(3, "d", "w", "s3", "Jazz", 1960),
    ];
    lib[2].liked = true;
    lib[2].rating = 5;
    lib[3].liked = true;
    let m = mix(0, &lib, &Context::default(), &Options::default()).unwrap();
    assert_eq!(ids(&m), vec![0, 3, 1]);
    assert!(m.picks[1].reason.contains("you liked it"));
}

#[test]
fn skip_and_length() {
    let lib: Vec<Track> = (0..30)
        .map(|i| {
            t(
                i,
                &format!("a{i}"),
                &format!("b{i}"),
                &format!("s{i}"),
                "g",
                1990,
            )
        })
        .collect();
    let m = mix(
        0,
        &lib,
        &Context::default(),
        &Options {
            len: 5,
            skip: vec![1, 2],
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(m.picks.len(), 5);
    assert!(!ids(&m).contains(&1) && !ids(&m).contains(&2));
    let m = mix(
        0,
        &lib,
        &Context::default(),
        &Options {
            len: 0,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(m.picks.is_empty());
}

#[test]
fn variation_gives_another_list_and_is_repeatable() {
    let lib: Vec<Track> = (0..40)
        .map(|i| {
            t(
                i,
                &format!("a{i}"),
                &format!("b{i}"),
                &format!("s{i}"),
                "g",
                1990,
            )
        })
        .collect();
    let o = |v| Options {
        len: 10,
        variation: v,
        ..Options::default()
    };
    let a = mix(0, &lib, &Context::default(), &o(0)).unwrap();
    let b = mix(0, &lib, &Context::default(), &o(5)).unwrap();
    let c = mix(0, &lib, &Context::default(), &o(5)).unwrap();
    assert_eq!(b, c);
    assert_ne!(ids(&a), ids(&b));
}

#[test]
fn an_edition_is_not_another_song_and_the_is_not_another_artist() {
    let lib = [
        t(1, "The Band", "A", "Song", "Rock", 1970),
        t(2, "Band", "B", "Song (2009 Remaster)", "Rock", 1970),
        t(
            3,
            "The Band feat. Somebody",
            "C",
            "Song - Live at the Hall",
            "Rock",
            1970,
        ),
        t(4, "The Band", "D", "Song - Another One", "Rock", 1970),
    ];
    let m = mix(
        1,
        &lib,
        &Context::default(),
        &Options {
            max_per_album: 0,
            max_per_artist: 0,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(ids(&m), vec![1, 4]);
}

#[test]
fn various_artists_is_not_an_artist() {
    let mut lib = vec![
        t(1, "a", "x", "s1", "Jazz", 1960),
        t(2, "b", "y", "s2", "Polka", 2010),
    ];
    lib.iter_mut()
        .for_each(|t| t.album_artist = "Various Artists".into());
    let m = mix(1, &lib, &Context::default(), &Options::default()).unwrap();
    assert_eq!(ids(&m), vec![1]);
}

#[test]
fn songs_for_christmas_stay_among_themselves() {
    let mut lib: Vec<Track> = (0..6)
        .map(|i| {
            t(
                i,
                &format!("a{i}"),
                &format!("b{i}"),
                &format!("s{i}"),
                "Pop",
                1990,
            )
        })
        .collect();
    lib[1].genres.push("Christmas".into());
    lib[2].genres.push("Christmas Music".into());
    let m = mix(0, &lib, &Context::default(), &Options::default()).unwrap();
    assert!(!ids(&m).contains(&1) && !ids(&m).contains(&2));
    let m = mix(1, &lib, &Context::default(), &Options::default()).unwrap();
    assert_eq!(ids(&m), vec![1, 2]);
}

#[test]
fn every_reason_is_true_and_short() {
    let mut lib = vec![
        t(0, "Seed", "x", "s0", "Punk", 1977),
        t(1, "Comp", "Sampler", "s1", "", 0),
        t(2, "Seed", "Sampler", "s2", "Punk", 1978),
        t(3, "Both", "q", "s3", "Punk", 1980),
        t(4, "Both", "r", "s4", "Ska", 1980),
        t(5, "Quiet", "u", "s5", "", 1977),
        t(6, "Writer", "v", "s6", "", 1950),
    ];
    lib[1].album_artist = "Various".into();
    lib[2].album_artist = "Various".into();
    lib[0].composers = vec!["C. Omposer".into()];
    lib[6].composers = vec!["c omposer".into()];
    let m = mix(
        0,
        &lib,
        &Context::default(),
        &Options {
            max_per_album: 0,
            ..Options::default()
        },
    )
    .unwrap();
    let why = |id: i64| {
        m.picks
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.reason.as_str())
            .unwrap_or("not in the list")
    };
    assert_eq!(why(1), "Artists share an album (Sampler)");
    assert_eq!(why(2), "Same genre (Punk), same artist");
    assert_eq!(why(3), "Same genre (Punk), from 1980");
    assert_eq!(why(4), "Related genre (Ska), from 1980");
    assert_eq!(why(5), "Same year (1977)");
    assert_eq!(why(6), "Same composer (C. Omposer)");
}

#[test]
fn what_a_track_is() {
    let g = |s: &str| vec![s.to_string()];
    assert_eq!(kind_of("Chapter 1", &g("Audiobook"), 900_000), Kind::Spoken);
    assert_eq!(kind_of("[Silence]", &g("Rock"), 60_000), Kind::Silent);
    assert_eq!(kind_of("Skit", &g("Rap"), 12_000), Kind::Fragment);
    assert_eq!(
        kind_of("Silence Is Golden", &g("Pop"), 180_000),
        Kind::Music
    );
    assert_eq!(kind_of("No length", &[], 0), Kind::Music);
}

#[test]
fn one_person_under_many_spellings_is_one_artist() {
    let names = [
        "Joe Doe",
        "Joe Doe & The Doers",
        "JOE DOE AND THE DOERS",
        "Joe Doe Quintet",
        "Joe Doe, Ann Other",
        "Joe Doerr",
        "Ann & Bert",
    ];
    let lib: Vec<Track> = (0i64..)
        .zip(names)
        .map(|(i, n)| t(i, n, &format!("b{i}"), &format!("s{i}"), "Jazz", 1960))
        .collect();
    let m = mix(
        0,
        &lib,
        &Context::default(),
        &Options {
            loosen: false,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(
        m.picks.len(),
        4,
        "the seed, one more of Joe Doe, and the two others"
    );
    assert!(ids(&m).contains(&5) && ids(&m).contains(&6));
}

#[test]
fn a_song_for_christmas_is_known_by_its_title_too() {
    let lib = [
        t(0, "a", "x", "s", "Punk", 1980),
        t(1, "b", "y", "Merry Christmas Baby", "Punk", 1980),
    ];
    assert_eq!(
        ids(&mix(0, &lib, &Context::default(), &Options::default()).unwrap()),
        vec![0]
    );
}

#[test]
fn the_same_year_alone_comes_last_and_not_where_the_genres_disagree() {
    let lib = [
        t(0, "a", "x", "s0", "Reggae", 1988),
        t(1, "b", "y", "s1", "Metal", 1988),
        t(2, "c", "z", "s2", "", 1988),
        t(3, "d", "u", "s3", "Reggae", 1950),
        t(4, "d", "v", "s4", "Reggae", 1950),
        t(5, "d", "w", "s5", "Reggae", 1950),
    ];
    let m = mix(0, &lib, &Context::default(), &Options::default()).unwrap();
    assert_eq!(m.picks.len(), 5);
    assert!(!ids(&m).contains(&1));
    let m = mix(
        0,
        &lib,
        &Context::default(),
        &Options {
            len: 4,
            ..Options::default()
        },
    )
    .unwrap();
    assert!(
        !ids(&m).contains(&2),
        "a third song of a fitting artist comes before one that only has the year"
    );
}

#[test]
fn a_year_taken_from_the_artist_is_not_called_the_same_year() {
    let lib = [
        t(0, "a", "x", "s0", "", 0),
        t(1, "a", "y", "s1", "", 1977),
        t(2, "b", "z", "s2", "", 1977),
    ];
    let m = mix(0, &lib, &Context::default(), &Options::default()).unwrap();
    assert_eq!(
        m.picks.iter().find(|p| p.id == 2).unwrap().reason,
        "From 1977"
    );
}

#[test]
fn a_variation_does_not_show_in_the_points() {
    let lib: Vec<Track> = (0..9)
        .map(|i| {
            t(
                i,
                &format!("a{i}"),
                &format!("b{i}"),
                &format!("s{i}"),
                "g",
                1990,
            )
        })
        .collect();
    let points = |variation| {
        let m = mix(
            0,
            &lib,
            &Context::default(),
            &Options {
                variation,
                ..Options::default()
            },
        )
        .unwrap();
        m.picks
            .iter()
            .skip(1)
            .map(|p| p.score)
            .collect::<Vec<u32>>()
    };
    assert_eq!(points(0), points(7));
}
