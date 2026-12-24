//! A library of many thousand tracks, made by `synth`: how long the scan
//! takes, how soon the first screen is there, how long a search takes, how
//! long it takes to page through every row, and how much memory the program
//! holds at its peak. Each number has a limit in
//! `.github/limits/large-library.toml`; the numbers are written to the job
//! summary whether or not they pass.
//!
//! Ignored by default; the workflow `large-library` runs it:
//! `LARGE_LIBRARY_TRACKS=100000 cargo test --release --test large_library -- --ignored --nocapture`
//! `LARGE_LIBRARY_DIR` keeps the made music between runs (the CI caches it),
//! `LARGE_LIBRARY_MEASURE_ONLY=1` measures and does not judge.

mod common;
mod pane;
mod synth;

use chilpa_api::Chilpa;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::io::Write;
use std::time::{Duration, Instant};

fn press(app: &mut chiltuipa::app::App, keys: &str) {
    for c in keys.chars() {
        let code = match c { '\n' => KeyCode::Enter, '\u{1b}' => KeyCode::Esc, c => KeyCode::Char(c) };
        app.key(KeyEvent::new(code, KeyModifiers::NONE));
    }
}

/// One step of the window's loop: collect, draw, and give the screen as text.
fn frame(app: &mut chiltuipa::app::App, screen: &mut ratatui::Terminal<ratatui::backend::TestBackend>) -> String {
    app.tick();
    screen.draw(|f| chiltuipa::ui::draw(f, app)).unwrap();
    common::text(screen.backend())
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

struct Results(Vec<(&'static str, f64, &'static str)>);

impl Results {
    fn add(&mut self, name: &'static str, value: f64, unit: &'static str) {
        println!("large-library: {name} = {value:.2} {unit}");
        self.0.push((name, value, unit));
    }
}

#[test]
#[ignore = "a large library; run by the workflow large-library"]
fn a_large_library_scans_starts_searches_scrolls_and_stays_small() {
    let tracks: usize = std::env::var("LARGE_LIBRARY_TRACKS").ok().and_then(|t| t.parse().ok()).unwrap_or(1000);
    let kept = std::env::var_os("LARGE_LIBRARY_DIR").map(std::path::PathBuf::from);
    let root = std::env::temp_dir().join(format!("chiltuipa-large-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let music = kept.map(|k| k.join(tracks.to_string())).unwrap_or_else(|| root.join("music"));
    let mut results = Results(Vec::new());

    let from = Instant::now();
    let made = synth::make(&music, synth::Spec { tracks, seed: 1, seconds: 0 });
    results.add("generate_seconds", from.elapsed().as_secs_f64(), "s");
    println!("large-library: {made:?}");
    assert_eq!(made.tracks, tracks);

    for (name, folder) in [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_CACHE_HOME", "cache")] {
        std::env::set_var(name, root.join(folder));
    }
    std::env::set_var("CHILPA_DEV", "1");
    std::env::set_var("CHILPA_CAPTURE_REALTIME", "1");
    std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null");

    // The scan.
    let first_album = {
        let mut api = Chilpa::new();
        let from = Instant::now();
        assert!(api.start_scan(&music), "{}", api.now_playing().error);
        while api.scan_status().running {
            api.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        results.add("scan_seconds", from.elapsed().as_secs_f64(), "s");
        let status = api.scan_status();
        println!("large-library: scan {:?}", status.summary);
        assert!(status.error.is_empty(), "{}", status.error);
        let albums = api.albums(1, 0);
        // Two editions of a record are one record in the list.
        assert!(!albums.is_empty(), "no albums after the scan");
        albums[0].title.clone()
    };

    // The program itself, from the start to the first list on the screen, and
    // then used the way a listener uses it, with its memory read on the way.
    {
        let pane = pane::start(&root, "", "--output file:capture", 160, 40);
        let pid = pane::pid(&root);
        let from = Instant::now();
        let shown = pane.wait_for(&first_album, Duration::from_secs(120), Duration::from_millis(10));
        match shown {
            Ok(took) => results.add("first_screen_seconds", took.as_secs_f64(), "s"),
            Err(why) => panic!("{why}"),
        }
        let _ = from;
        let log = std::fs::read_to_string(root.join("log")).unwrap_or_default();
        if let Some(ms) = log.lines().find_map(|l| l.split("first frame after ").nth(1)?.split(' ').next()?.parse::<f64>().ok()) {
            results.add("first_frame_ms", ms, "ms");
        }
        results.add("start_rss_mb", pane::status_kb(pid, "VmRSS").unwrap() as f64 / 1024.0, "MB");
        // To the tracks, down the whole list, and to a search.
        pane.keys(&["g", "t", "g", "t"]);
        pane.wait_still(Duration::from_millis(500), Duration::from_secs(30));
        let pages = tracks / 20 + 20;
        for _ in 0..pages / 1000 + 1 {
            pane.repeat(pages.min(1000), "PageDown");
        }
        pane.wait_still(Duration::from_secs(2), Duration::from_secs(120));
        pane.keys(&["Home"]);
        pane.wait_still(Duration::from_millis(500), Duration::from_secs(30));
        pane.keys(&["/"]);
        for word in ["Harbor", "Enter"] {
            pane.keys(&[word]);
        }
        pane.wait_still(Duration::from_secs(1), Duration::from_secs(60));
        results.add("peak_rss_mb", pane::status_kb(pid, "VmHWM").unwrap() as f64 / 1024.0, "MB");
        results.add("end_rss_mb", pane::status_kb(pid, "VmRSS").unwrap() as f64 / 1024.0, "MB");
        pane.tmux(&["kill-server"]);
        let _ = pane;
    }

    // Search and scrolling, with the time the window's loop takes for each step.
    {
        let mut app = common::app(true, false);
        let mut screen = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
        frame(&mut app, &mut screen);
        for (name, query, word) in [
            ("search_rare_ms", synth::RARE_WORD, synth::RARE_WORD),
            ("search_common_ms", synth::COMMON_WORD, synth::COMMON_WORD),
            ("search_unicode_ms", "Zażółć", "Zażółć"),
        ] {
            press(&mut app, "/");
            for c in query.chars() {
                app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
            }
            let from = Instant::now();
            app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
            // The typed line shows the word too; the results are there when the
            // line is closed and the page has rows.
            let found = loop {
                let shown = frame(&mut app, &mut screen);
                if app.command.is_none() && !app.busy() && !app.page().rows.is_empty() && shown.contains(word) {
                    break from.elapsed();
                }
                if from.elapsed() > Duration::from_secs(60) {
                    break from.elapsed();
                }
                std::thread::sleep(Duration::from_millis(1));
            };
            results.add(name, found.as_secs_f64() * 1000.0, "ms");
            press(&mut app, "\u{1b}");
            frame(&mut app, &mut screen);
        }

        // Albums, then tracks: page down to the last row.
        for (name, tabs) in [("albums", ""), ("tracks", "gtgt")] {
            press(&mut app, tabs);
            common::settle(&mut app, 120, 40);
            app.key(KeyEvent::new(KeyCode::Home, KeyModifiers::NONE));
            let mut steps = Vec::new();
            let started = Instant::now();
            loop {
                let before = app.page().cursor;
                let from = Instant::now();
                app.key(KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE));
                frame(&mut app, &mut screen);
                steps.push(from.elapsed().as_secs_f64() * 1000.0);
                if app.page().cursor == before {
                    break;
                }
            }
            let total = started.elapsed().as_secs_f64();
            let rows = app.page().rows.len();
            steps.sort_by(f64::total_cmp);
            println!("large-library: {name}: {rows} rows in {} steps", steps.len());
            results.add(if name == "albums" { "scroll_albums_seconds" } else { "scroll_tracks_seconds" }, total, "s");
            results.add(if name == "albums" { "scroll_albums_step_p99_ms" } else { "scroll_tracks_step_p99_ms" }, percentile(&steps, 0.99), "ms");
            results.add(if name == "albums" { "scroll_albums_step_max_ms" } else { "scroll_tracks_step_max_ms" }, *steps.last().unwrap(), "ms");
            assert!(rows >= made.albums.min(tracks) / 2, "{name}: only {rows} rows");
        }
        results.add("test_process_peak_rss_mb", pane::status_kb(std::process::id(), "VmHWM").unwrap() as f64 / 1024.0, "MB");
    }

    // The limits judge, and the summary is written either way.
    let section = format!("tracks_{tracks}");
    let limits = pane::Limits::load("large-library.toml", &section);
    let mut failed = Vec::new();
    let mut table = format!("### Large library, {tracks} tracks ({} records, {} artists)\n\n| measure | measured | limit |\n|---|---:|---:|\n", made.albums, made.artists);
    for (name, value, unit) in &results.0 {
        let limit = limits.as_ref().and_then(|l| l.get(name));
        match limit {
            Some(max) if *value > max => failed.push(format!("{name}: {value:.2} {unit} is over the limit of {max} {unit}")),
            _ => {}
        }
        table.push_str(&format!("| {name} | {value:.2} {unit} | {} |\n", limit.map_or("none".into(), |l| format!("{l} {unit}"))));
    }
    if let Some(path) = std::env::var_os("GITHUB_STEP_SUMMARY") {
        if let Ok(mut file) = std::fs::OpenOptions::new().append(true).create(true).open(path) {
            let _ = writeln!(file, "{table}");
        }
    }
    println!("{table}");
    let _ = std::fs::remove_dir_all(&root);
    if std::env::var("LARGE_LIBRARY_MEASURE_ONLY").map_or(true, |v| v != "1") {
        assert!(limits.is_some(), "no limits written for [{section}] in .github/limits/large-library.toml");
        assert!(failed.is_empty(), "over the limits:\n{}", failed.join("\n"));
    }
}
