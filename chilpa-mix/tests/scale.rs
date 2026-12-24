//! 100,000 tracks. The target is 0.2 s in a release build; the bound here is loose
//! because tests run unoptimised on shared machines.
use chilpa_mix::{mix, Context, Options, Track};
use std::time::Instant;

#[test]
fn a_hundred_thousand_tracks() {
    let genres = ["Jazz", "Rock", "Pop", "Folk", "Metal", "Soul", "Blues", "Classical"];
    let lib: Vec<Track> = (0..100_000i64)
        .map(|i| Track {
            id: i,
            title: format!("song {i}"),
            artist: format!("artist {}", i % 2000),
            album: format!("album {}", i / 10),
            genres: vec![genres[(i % 8) as usize].into()],
            year: 1960 + (i % 60) as u16,
            ..Track::default()
        })
        .collect();
    let start = Instant::now();
    let m = mix(0, &lib, &Context::default(), &Options { len: 100, ..Options::default() }).unwrap();
    let took = start.elapsed();
    eprintln!("100000 tracks: {took:?}");
    assert_eq!(m.picks.len(), 100);
    assert!(took.as_secs_f64() < 10.0, "{took:?}");
}
