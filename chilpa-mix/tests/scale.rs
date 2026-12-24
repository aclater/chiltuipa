//! 100,000 tracks. The targets are for a release build; the bounds here are
//! loose because tests run unoptimised on shared machines.
use chilpa_mix::{Context, Library, Options, Track};
use std::time::Instant;

#[test]
fn a_hundred_thousand_tracks() {
    let lib: Vec<Track> = (0..100_000i64)
        .map(|i| Track {
            id: i,
            title: format!("song {i}"),
            artist: format!("artist {}", i / 25),
            album: format!("album {}", i / 10),
            genres: vec![
                format!("genre {}", i / 25 % 400),
                format!("genre {}", i / 10 % 7),
            ],
            year: 1960 + (i / 10 % 60) as u16,
            ..Track::default()
        })
        .collect();
    let start = Instant::now();
    let ready = Library::new(&lib);
    let read = start.elapsed();
    for len in [25usize, 50] {
        let m = ready.mix(0, &Context::default(), &Options { len, ..Options::default() }).unwrap();
        assert_eq!(m.picks.len(), len);
    }
    let start = Instant::now();
    let m = ready
        .mix(
            0,
            &Context::default(),
            &Options {
                len: 100,
                ..Options::default()
            },
        )
        .unwrap();
    let took = start.elapsed();
    eprintln!("100000 tracks: read once {read:?}, one list {took:?}");
    assert_eq!(m.picks.len(), 100);
    assert!(
        read.as_secs_f64() < 20.0 && took.as_secs_f64() < 5.0,
        "{read:?}, {took:?}"
    );
}

#[test]
fn hostile_tags_do_not_make_it_slow() {
    let words = "a & ".repeat(250_000);
    let many = |s: &str| {
        (0..100_000)
            .map(|i| format!("{s}{i}"))
            .collect::<Vec<String>>()
    };
    let mut lib = vec![
        Track {
            id: 0,
            title: words.clone(),
            artist: words.clone(),
            album: words.clone(),
            genres: many("g"),
            composers: many("c"),
            ..Track::default()
        },
        Track {
            id: 1,
            title: "(".repeat(1_000_000),
            artist: "a feat. ".repeat(125_000),
            genres: many("g"),
            composers: many("c"),
            ..Track::default()
        },
        Track {
            id: 2,
            title: "x - live".repeat(100_000),
            artist: "é, ".repeat(300_000),
            label: words,
            ..Track::default()
        },
    ];
    // One artist with a hundred thousand genres, spread over its songs.
    lib.extend((0..3_000i64).map(|i| Track {
        id: 10 + i,
        title: format!("t{i}"),
        artist: "Same".into(),
        genres: (0..32).map(|g| format!("own {}", i * 32 + g)).collect(),
        ..Track::default()
    }));
    let ctx = Context {
        similar_artists: many("s"),
        ..Context::default()
    };
    let start = Instant::now();
    let ready = Library::new(&lib);
    for seed in [0, 1, 2, 10] {
        ready.mix(seed, &ctx, &Options::default()).unwrap();
    }
    let took = start.elapsed();
    eprintln!("hostile tags: {took:?}");
    assert!(took.as_secs_f64() < 20.0, "{took:?}");
}
