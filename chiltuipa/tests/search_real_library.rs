//! The search page on a real library (#266): 40 well-known songs typed as people type them, against a COPY
//! of a real library given in `CT_REAL_DB` (a Chilpa library file, read here, never written back). Prints
//! only counts and times, no title or name from the library. Ignored: it needs that file.
//!
//! `CT_REAL_DB=/path/library.db cargo test -p chiltuipa --release --test search_real_library -- --ignored --nocapture`

mod common;

use common::{app, settle};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::{Duration, Instant};

const TYPED: [&str; 40] = [
    "mississippi queen", "yesterday", "hotel california", "bohemian rhapsody", "stairway to heaven", "smells like teen spirit", "imagine",
    "hey jude", "purple haze", "comfortably numb", "back in black", "paranoid", "space oddity", "wish you were here",
    "pink floyd wish you were here", "bruce springsteen born to run", "africa toto", "stevie wonder superstition", "bowie heroes",
    "doors riders on the storm", "new order blue monday", "albatross fleetwood mac", "mountain nantucket sleighride", "journey dont stop believin",
    "karma police", "wonderwall", "losing my religion", "under pressure", "brown sugar", "whole lotta love", "blackbird", "time pink floyd",
    "hotel californa", "smels like teen spirit", "bohemian rhapsodie", "queen bohemian rhapsody", "artist:queen", "song yesterday", "led zeppelin black dog", "heart of glass",
];

#[test]
#[ignore = "needs CT_REAL_DB, a copy of a real library"]
fn forty_searches_on_a_real_library_with_the_time_of_their_first_results() {
    let db = std::env::var("CT_REAL_DB").expect("CT_REAL_DB");
    let root = std::env::temp_dir().join(format!("chiltuipa-real-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (name, folder) in [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_CACHE_HOME", "cache")] {
        std::env::set_var(name, root.join(folder));
    }
    std::env::set_var("CHILPA_DEV", "1");
    std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null");
    std::fs::create_dir_all(root.join("data/chilpa")).unwrap();
    let copy = root.join("data/chilpa/library.db");
    std::fs::copy(&db, &copy).unwrap();
    // The copy is the test's own: writable, and the file it came from is never opened for writing.
    let mut mode = std::fs::metadata(&copy).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut mode, 0o644);
    std::fs::set_permissions(&copy, mode).unwrap();
    let mut app = app(false, false);
    let mut times = Vec::new();
    let mut with_rows = 0;
    for text in TYPED {
        for c in format!("/{text}").chars() {
            app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        let started = Instant::now();
        app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        let screen = settle(&mut app, 100, 40);
        times.push(started.elapsed());
        let _ = screen;
        if !app.page().rows.is_empty() { with_rows += 1; }
    }
    times.sort();
    let ms = |d: &Duration| d.as_millis();
    eprintln!("40 searches: {with_rows} with rows; first results median {} ms, slowest {} ms", ms(&times[20]), ms(&times[39]));
    let _ = std::fs::remove_dir_all(&root);
}
