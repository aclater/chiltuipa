//! The program itself, in a tmux pane, used for hours: keys, searches, pages,
//! resizes and playback to the file output, with its memory, threads, file
//! descriptors and processor time read from /proc at a fixed interval. A leak,
//! a thread or descriptor that is never given back, a crash, an error in the
//! log or a program that is busy while nobody does anything fails it.
//!
//! Ignored by default; the workflow `soak` runs it. The limits are in
//! `.github/limits/soak.toml` ([long] for a run of an hour or more, [short]
//! for the proof of the harness).
//!
//! `SOAK_SECONDS` how long to use it (default 300), `SOAK_SAMPLE_SECONDS`
//! between readings (default 30), `SOAK_IDLE_SECONDS` how long to leave it
//! alone at the end (default 60), `SOAK_TRACKS` the size of the library
//! (default 3000), `SOAK_LIBRARY_DIR` a folder to keep the music in, and
//! `SOAK_OUT` a folder for the readings and the log.

mod common;
mod pane;
mod synth;

use std::io::Write;
use std::time::{Duration, Instant};

fn number(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[derive(Clone, Copy)]
struct Reading {
    seconds: f64,
    rss_mb: f64,
    fds: usize,
    threads: usize,
    ticks: u64,
}

/// Least-squares slope of y over x.
fn slope(points: &[(f64, f64)]) -> f64 {
    let n = points.len() as f64;
    let (sx, sy) = points.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
    let (sxx, sxy) = points.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x * x, b + x * y));
    let d = n * sxx - sx * sx;
    if d == 0.0 { 0.0 } else { (n * sxy - sx * sy) / d }
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn typed(pane: &pane::Pane, word: &str) {
    pane.keys(&["/"]);
    pane.keys(&[word]);
    pane.keys(&["Enter"]);
}

/// What a listener does in about twenty seconds, then again.
fn act(pane: &pane::Pane, step: usize) {
    let words = ["Harbor", "Silver", "Zażółć", "Xylograph", "Morning"];
    let nap = |ms| std::thread::sleep(Duration::from_millis(ms));
    match step % 12 {
        0 => {
            pane.keys(&["Escape", "Escape", "Escape"]);
            pane.keys(&["Home"]);
        }
        1 => pane.keys(&["g", "t"]),
        2 => {
            pane.repeat(8, "PageDown");
            pane.repeat(3, "Down");
        }
        3 => {
            // Open a record, play it.
            pane.keys(&["Enter"]);
            nap(500);
            pane.keys(&["Enter"]);
        }
        4 => {
            pane.keys(&["Space"]);
            nap(300);
            pane.keys(&["Space"]);
        }
        5 => {
            typed(pane, words[(step / 12) % words.len()]);
            nap(500);
            pane.repeat(2, "Down");
        }
        6 => pane.keys(&["Escape", "Escape"]),
        7 => {
            for (w, h) in [(40, 12), (120, 40), (80, 24)] {
                pane.resize(w, h);
                nap(400);
            }
        }
        8 => {
            pane.keys(&["?"]);
            nap(400);
            pane.keys(&["Escape"]);
        }
        9 => {
            pane.keys(&["C-S-Right", "C-S-Right"]);
            pane.keys(&[":", "next", "Enter"]);
        }
        10 => {
            pane.keys(&["g", "T"]);
            pane.repeat(5, "Down");
        }
        _ => {
            pane.keys(&["Escape", "Escape"]);
            pane.keys(&["End"]);
            nap(300);
            pane.keys(&["Home"]);
        }
    }
}

#[test]
#[ignore = "hours long; run by the workflow soak"]
fn it_runs_for_hours_without_a_leak_a_crash_or_an_idle_cost() {
    let total = number("SOAK_SECONDS", 300);
    let every = number("SOAK_SAMPLE_SECONDS", 30);
    let idle = number("SOAK_IDLE_SECONDS", 60);
    let tracks = number("SOAK_TRACKS", 3000) as usize;
    let root = std::env::temp_dir().join(format!("chiltuipa-soak-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let music = std::env::var_os("SOAK_LIBRARY_DIR").map(|d| std::path::PathBuf::from(d).join(format!("soak-{tracks}"))).unwrap_or_else(|| root.join("music"));
    // Six seconds a track: the player changes track every few seconds.
    let made = synth::make(&music, synth::Spec { tracks, seed: 2, seconds: 6 });
    println!("soak: {made:?}");

    let fault = std::env::var("SOAK_FAULT").map(|f| format!("CHILTUIPA_SOAK_FAULT={f}")).unwrap_or_default();
    let pane = pane::start(&root, &fault, &format!("--add {} --output file:capture", music.display()), 80, 24);
    let pid = pane::pid(&root);
    pane.wait_for("Albums", Duration::from_secs(120), Duration::from_millis(100)).unwrap_or_else(|why| panic!("{why}"));

    let ticks = pane::ticks_per_second();
    let read = |at: f64| Reading {
        seconds: at,
        rss_mb: pane::status_kb(pid, "VmRSS").unwrap_or(0) as f64 / 1024.0,
        fds: pane::fds(pid).unwrap_or(0),
        threads: pane::status_kb(pid, "Threads").unwrap_or(0) as usize,
        ticks: pane::cpu_ticks(pid).unwrap_or(0),
    };
    let mut readings = Vec::new();
    let mut crashed = None;
    let started = Instant::now();
    let mut next = 0.0;
    let mut step = 0;
    while started.elapsed().as_secs() < total {
        let at = started.elapsed().as_secs_f64();
        if at >= next {
            next += every as f64;
            if !pane::alive(pid) {
                crashed = Some(format!("the program was gone after {at:.0} s:\n{}", pane.screen()));
                break;
            }
            readings.push(read(at));
        }
        act(&pane, step);
        step += 1;
        std::thread::sleep(Duration::from_millis(500));
    }
    if crashed.is_none() && !pane::alive(pid) {
        crashed = Some(format!("the program was gone at the end:\n{}", pane.screen()));
    }
    let used = started.elapsed().as_secs_f64();

    // Nobody does anything, and nothing plays.
    let mut idle_cpu = f64::NAN;
    let mut idle_playing = None;
    if crashed.is_none() {
        pane.keys(&["Escape", "Escape", "Escape", ":", "queue clear", "Enter"]);
        std::thread::sleep(Duration::from_secs(10));
        let screen = pane.screen();
        if !screen.contains("Nothing playing") {
            idle_playing = Some(screen.clone());
        }
        let (a, from) = (pane::cpu_ticks(pid).unwrap_or(0), Instant::now());
        std::thread::sleep(Duration::from_secs(idle));
        let b = pane::cpu_ticks(pid).unwrap_or(0);
        idle_cpu = (b - a) as f64 / ticks / from.elapsed().as_secs_f64() * 100.0;
        println!("soak: idle screen:\n{screen}");
    }
    let log = std::fs::read_to_string(root.join("log")).unwrap_or_default();
    pane.keys(&["Escape", "C-q"]);
    std::thread::sleep(Duration::from_secs(2));
    let left_alive = pane::alive(pid);

    // The numbers.
    let half = used / 2.0;
    let second: Vec<&Reading> = readings.iter().filter(|r| r.seconds >= half).collect();
    let warm: Vec<f64> = readings.iter().filter(|r| r.seconds >= used / 4.0 && r.seconds < used / 4.0 + used / 10.0).map(|r| r.rss_mb).collect();
    let hours = |r: &Reading| r.seconds / 3600.0;
    let mut results: Vec<(&str, f64, &str)> = Vec::new();
    if second.len() >= 3 && !warm.is_empty() {
        let line: Vec<(f64, f64)> = second.iter().map(|r| (hours(r), r.rss_mb)).collect();
        let threads: Vec<f64> = second.iter().map(|r| r.threads as f64).collect();
        let fds: Vec<f64> = second.iter().map(|r| r.fds as f64).collect();
        let peak = second.iter().map(|r| r.rss_mb).fold(0.0, f64::max);
        results.push(("rss_slope_mb_per_hour", slope(&line), "MB/h"));
        results.push(("rss_growth_mb", peak - median(warm), "MB"));
        results.push(("rss_peak_mb", readings.iter().map(|r| r.rss_mb).fold(0.0, f64::max), "MB"));
        results.push(("fd_spread", fds.iter().copied().fold(0.0, f64::max) - fds.iter().copied().fold(f64::MAX, f64::min), "fds"));
        results.push(("thread_spread", threads.iter().copied().fold(0.0, f64::max) - threads.iter().copied().fold(f64::MAX, f64::min), "threads"));
    }
    if let (Some(first), Some(last)) = (readings.first(), readings.last()) {
        if last.seconds > first.seconds {
            results.push(("busy_cpu_percent", (last.ticks - first.ticks) as f64 / ticks / (last.seconds - first.seconds) * 100.0, "%"));
        }
    }
    results.push(("idle_cpu_percent", idle_cpu, "%"));
    // The tests start the program without a session bus on purpose (the path is
    // /dev/null), so the keyring and MPRIS cannot be reached; what the facade says
    // of that is not an error of the program.
    let bad: Vec<&str> = log.lines().filter(|l| {
        let l = l.to_lowercase();
        (l.contains("error") || l.contains("panic") || l.contains("fatal")) && ![ "unix:path=/dev/null", "secure storage failure" ].iter().any(|ignored| l.contains(ignored))
    }).collect();
    results.push(("log_error_lines", bad.len() as f64, "lines"));

    if let Some(out) = std::env::var_os("SOAK_OUT").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&out).unwrap();
        let mut csv = String::from("seconds,rss_mb,fds,threads,cpu_ticks\n");
        for r in &readings {
            csv.push_str(&format!("{:.0},{:.2},{},{},{}\n", r.seconds, r.rss_mb, r.fds, r.threads, r.ticks));
        }
        std::fs::write(out.join("readings.csv"), csv).unwrap();
        std::fs::write(out.join("log"), &log).unwrap();
    }

    let profile = if used >= 3600.0 { "long" } else { "short" };
    let limits = pane::Limits::load("soak.toml", profile);
    let mut failed = Vec::new();
    if let Some(why) = &crashed {
        failed.push(why.clone());
    }
    if let Some(screen) = idle_playing {
        failed.push(format!("the queue could not be cleared, so the idle reading is not of an idle program:\n{screen}"));
    }
    if left_alive {
        failed.push("the program did not leave on Ctrl+Q".to_string());
    }
    if second.len() < 3 {
        failed.push(format!("only {} readings in the second half", second.len()));
    }
    let mut table = format!(
        "### Soak, {used:.0} s of use, {} readings, {} tracks ({profile} limits)\n\n| measure | measured | limit |\n|---|---:|---:|\n", readings.len(), made.tracks
    );
    for (name, value, unit) in &results {
        let limit = limits.as_ref().and_then(|l| l.get(name));
        if limit.is_some_and(|max| value.is_nan() || *value > max) {
            failed.push(format!("{name}: {value:.2} {unit} is over the limit of {} {unit}", limit.unwrap()));
        }
        table.push_str(&format!("| {name} | {value:.2} {unit} | {} |\n", limit.map_or("none".into(), |l| format!("{l} {unit}"))));
    }
    if !bad.is_empty() {
        failed.push(format!("error lines in the log:\n{}", bad.iter().take(10).copied().collect::<Vec<_>>().join("\n")));
    }
    if let Some(path) = std::env::var_os("GITHUB_STEP_SUMMARY") {
        if let Ok(mut file) = std::fs::OpenOptions::new().append(true).create(true).open(path) {
            let _ = writeln!(file, "{table}");
        }
    }
    println!("{table}");
    for r in readings.iter().step_by((readings.len() / 20).max(1)) {
        println!("soak: {:6.0} s  rss {:7.1} MB  fds {:3}  threads {:3}", r.seconds, r.rss_mb, r.fds, r.threads);
    }
    drop(pane);
    let _ = std::fs::remove_dir_all(&root);
    if std::env::var("SOAK_MEASURE_ONLY").map_or(true, |v| v != "1") {
        assert!(limits.is_some(), "no limits written for [{profile}] in .github/limits/soak.toml");
        assert!(failed.is_empty(), "the soak failed:\n{}", failed.join("\n"));
    }
}
