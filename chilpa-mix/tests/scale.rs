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
