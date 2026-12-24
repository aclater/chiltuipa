//! Writes the synthetic library of the large-library and soak tests:
//! `synth FOLDER TRACKS [SECONDS_PER_TRACK] [SEED]`.

#[path = "../tests/synth/mod.rs"]
mod synth;

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = args.next().expect("synth FOLDER TRACKS");
    let tracks = args.next().and_then(|a| a.parse().ok()).expect("synth FOLDER TRACKS");
    let seconds = args.next().and_then(|a| a.parse().ok()).unwrap_or(0);
    let seed = args.next().and_then(|a| a.parse().ok()).unwrap_or(1);
    let made = synth::make(std::path::Path::new(&folder), synth::Spec { tracks, seed, seconds });
    println!("{} tracks, {} records ({} with a second edition), {} artists", made.tracks, made.albums, made.twice, made.artists);
}
