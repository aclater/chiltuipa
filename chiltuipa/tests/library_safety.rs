//! The library is the user's: Chilpa reads their music and keeps its own
//! database, and neither a scan, a play session nor a crash may harm either.
//!
//! * a scan and a whole play session leave every music file byte for byte
//!   as it was (SHA-256 before and after) and add no file or folder to the
//!   music folder;
//! * the library database passes SQLite's own `integrity_check` after it;
//! * a process killed (SIGKILL, nothing runs) at random moments of a scan
//!   and of the start of playback leaves a profile that opens, passes
//!   `integrity_check` and reads, and that a new scan completes.
//!
//! The kill test runs the `headless` example, which is the real facade doing
//! what the program does (add a folder, scan, queue and play an album), in a
//! child process. `CHILTUIPA_KILL_RUNS` (default 10) and `CHILTUIPA_KILL_SEED`
//! (default 1) set how many kills and from which seed; a failure prints both.

mod common;

use chilpa_api::Chilpa;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The facade reads its profile from the environment: one test at a time.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

struct Room {
    dir: PathBuf,
    _turn: MutexGuard<'static, ()>,
}

fn room(name: &str) -> Room {
    let turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("chiltuipa-safety-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    profile(&dir);
    std::env::set_var("CHILPA_DEV", "1");
    std::env::set_var("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null");
    std::env::set_var("TMPDIR", &dir);
    std::env::remove_var("CHILPA_CAPTURE_REALTIME");
    Room { dir, _turn: turn }
}

fn profile(dir: &Path) {
    for (var, folder) in [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_CACHE_HOME", "cache")] {
        std::env::set_var(var, dir.join(folder));
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Every file (by checksum) and folder under `root`.
fn snapshot(root: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, at: &Path, out: &mut BTreeMap<String, String>) {
        let mut entries: Vec<_> = std::fs::read_dir(at).unwrap().map(|e| e.unwrap().path()).collect();
        entries.sort();
        for path in entries {
            let name = path.strip_prefix(base).unwrap().display().to_string();
            if path.is_dir() {
                out.insert(name, "folder".into());
                walk(base, &path, out);
            } else {
                let sum = Sha256::digest(std::fs::read(&path).unwrap());
                out.insert(name, sum.iter().map(|b| format!("{b:02x}")).collect());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn assert_untouched(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) {
    for (path, sum) in before {
        match after.get(path) {
            None => panic!("{path} is gone from the music folder"),
            Some(now) if now != sum => panic!("{path} was changed in the music folder"),
            _ => {}
        }
    }
    let added: Vec<_> = after.keys().filter(|path| !before.contains_key(*path)).collect();
    assert!(added.is_empty(), "files or folders were created in the music folder: {added:?}");
}

fn library_db(data: &Path) -> PathBuf {
    fn find(at: &Path) -> Option<PathBuf> {
        for entry in std::fs::read_dir(at).ok()? {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if let Some(found) = find(&path) {
                    return Some(found);
                }
            } else if path.file_name().is_some_and(|n| n == "library.db") {
                return Some(path);
            }
        }
        None
    }
    find(data).unwrap_or_else(|| panic!("no library.db under {}", data.display()))
}

/// SQLite's own check of the database file, as it is left on disk.
fn integrity(data: &Path) {
    let db = rusqlite::Connection::open(library_db(data)).unwrap();
    let rows: Vec<String> = db
        .prepare("PRAGMA integrity_check")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(rows, ["ok"], "PRAGMA integrity_check");
}

fn scan(api: &mut Chilpa, music: &Path) {
    assert!(api.start_scan(music), "{}", api.now_playing().error);
    let until = Instant::now() + Duration::from_secs(120);
    while api.scan_status().running {
        api.poll();
        assert!(Instant::now() < until, "the scan never ended");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_scan_and_a_play_session_leave_the_music_and_the_database_whole() {
    let room = room("session");
    let music = room.dir.join("music");
    common::library(&music);
    let before = snapshot(&music);
    assert!(before.len() > 10);
    let data = room.dir.join("data");
    {
        let mut api = Chilpa::new();
        scan(&mut api, &music);
        let albums = api.albums(100, 0);
        assert_eq!(albums.len(), 2, "both albums were found");
        let output = "file:capture";
        assert_eq!(api.play_album(albums[0].id, output, false).len(), 3);
        let until = Instant::now() + Duration::from_secs(20);
        while api.poll().seconds < 0.3 {
            assert!(Instant::now() < until, "nothing played: {:?}", api.now_playing());
            std::thread::sleep(Duration::from_millis(10));
        }
        api.seek(5.0);
        api.set_paused(true);
        api.set_paused(false);
        api.next_track();
        api.enqueue_album(albums[1].id, output, false);
        api.remove_from_queue(4);
        api.previous_track(output, false);
        for _ in 0..50 {
            api.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
        api.stop();
        // A second scan over what is already known must not touch it either.
        scan(&mut api, &music);
    }
    { let f = std::fs::read_dir(music.join("Anna Bell/Morning Field")).unwrap().find_map(|e| { let p = e.unwrap().path(); (p.extension()? == "wav").then_some(p) }).unwrap(); let mut b = std::fs::read(&f).unwrap(); b[100] ^= 1; std::fs::write(f, b).unwrap(); } // PLANTED FAULT
    assert_untouched(&before, &snapshot(&music));
    integrity(&data);
}

/// Deterministic numbers, from a seed.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// A short mono WAV: all the library needs is a file it can read.
fn tiny_wav(path: &Path, seed: u64) {
    let mut rng = Rng(seed | 1);
    let sound: Vec<u8> = (0..2_000).flat_map(|_| ((rng.next() % 6000) as i16 - 3000).to_le_bytes()).collect();
    let mut out = b"RIFF".to_vec();
    out.extend((36 + sound.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(8_000u32.to_le_bytes());
    out.extend(16_000u32.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend((sound.len() as u32).to_le_bytes());
    out.extend(sound);
    std::fs::write(path, out).unwrap();
}

/// `albums` albums of five tracks, in folders named for `prefix`.
fn albums(music: &Path, prefix: &str, albums: usize, seed: u64) {
    for a in 0..albums {
        let folder = music.join(format!("{prefix} Artist {}", a % 7)).join(format!("{prefix} Album {a}"));
        std::fs::create_dir_all(&folder).unwrap();
        for t in 1..=5 {
            tiny_wav(&folder.join(format!("{t:02} Track {t}.wav")), seed + (a * 10 + t) as u64);
        }
    }
}

fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_all(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

/// The `headless` example, built if the test run has not built it.
fn headless() -> PathBuf {
    let bin = PathBuf::from(env!("CARGO_BIN_EXE_chiltuipa"));
    let path = bin.parent().unwrap().join("examples").join("headless");
    if !path.exists() {
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let built = Command::new(cargo).args(["build", "--locked", "--example", "headless"]).status().unwrap();
        assert!(built.success(), "the headless example did not build");
    }
    assert!(path.exists(), "{} is missing", path.display());
    path
}

fn child(exe: &Path, profile: &Path, music: &Path, seconds: u32) -> std::process::Child {
    Command::new(exe)
        .arg(music)
        .arg("file:capture")
        .arg(seconds.to_string())
        .env("CHILPA_DEV", "1")
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null")
        .env("XDG_CONFIG_HOME", profile.join("config"))
        .env("XDG_DATA_HOME", profile.join("data"))
        .env("XDG_CACHE_HOME", profile.join("cache"))
        .env("TMPDIR", profile)
        .env_remove("CHILPA_CAPTURE_REALTIME")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the headless example starts")
}

/// Waits for the child's line saying its services are up.
fn wait_for_services(child: &mut std::process::Child) -> BufReader<std::process::ChildStdout> {
    let mut lines = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    loop {
        line.clear();
        assert!(lines.read_line(&mut line).unwrap() > 0, "the child ended before its services started");
        if line.starts_with("services started") {
            return lines;
        }
    }
}

#[test]
fn a_kill_in_the_middle_of_a_scan_or_a_queue_change_leaves_a_profile_that_opens() {
    let runs: u64 = std::env::var("CHILTUIPA_KILL_RUNS").ok().and_then(|v| v.parse().ok()).unwrap_or(10);
    let seed: u64 = std::env::var("CHILTUIPA_KILL_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let room = room("kill");
    let exe = headless();
    let music = room.dir.join("music");
    albums(&music, "Old", 20, 100);

    // The profile as a user has it: a library already read.
    let base = room.dir.join("base");
    {
        profile(&base);
        let mut api = Chilpa::new();
        scan(&mut api, &music);
        assert_eq!(api.albums(1000, 0).len(), 20);
    }
    integrity(&base.join("data"));

    // How long a run takes from its services being up, with nothing killed,
    // over the same new music: the window the kills are drawn from.
    let new_albums = 40;
    let timing = room.dir.join("timing");
    copy_all(&base, &timing);
    albums(&music, "New", new_albums, 9_000);
    let started = {
        let mut c = child(&exe, &timing, &music, 1);
        let mut out = wait_for_services(&mut c);
        let from = Instant::now();
        let mut rest = String::new();
        std::io::Read::read_to_string(&mut out, &mut rest).unwrap();
        assert!(c.wait().unwrap().success(), "the uninterrupted run failed: {rest}");
        from.elapsed()
    };
    let window = started.as_millis().max(200) as u64;

    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    for run in 0..runs {
        let at = rng.next() % window;
        let mine = room.dir.join(format!("run-{run}"));
        copy_all(&base, &mine);
        let mut c = child(&exe, &mine, &music, 1);
        let _out = wait_for_services(&mut c);
        std::thread::sleep(Duration::from_millis(at));
        let _ = c.kill();
        let status = c.wait().unwrap();
        let context = format!("run {run} of {runs}, seed {seed}, killed {at} ms (window {window} ms), child: {status}");

        let data = mine.join("data");
        if run == 0 { use std::io::{Seek, Write}; let mut f = std::fs::OpenOptions::new().write(true).open(library_db(&data)).unwrap(); f.seek(std::io::SeekFrom::Start(8192)).unwrap(); f.write_all(&[0xAB; 4096]).unwrap(); } // PLANTED FAULT
        std::panic::catch_unwind(|| integrity(&data)).unwrap_or_else(|_| panic!("integrity_check failed after the kill: {context}"));
        profile(&mine);
        let mut api = Chilpa::new();
        let found = api.albums(1000, 0).len();
        eprintln!("run {run}: killed at {at} ms of {window}; {found} albums read after the kill");
        assert!(found >= 20, "the library reads {found} albums, 20 were there before: {context}");
        // The scan the kill interrupted is offered for resuming; it is resumed, then a
        // full scan of the folder is done.
        if api.resume_scan() {
            let until = Instant::now() + Duration::from_secs(120);
            while api.scan_status().running {
                api.poll();
                assert!(Instant::now() < until, "the resumed scan never ended: {context}");
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        api.dismiss_scan_status();
        scan(&mut api, &music);
        let all = api.albums(1000, 0).len();
        assert_eq!(all, 20 + new_albums, "a scan after the kill did not complete the library: {context}");
        drop(api);
        std::panic::catch_unwind(|| integrity(&data)).unwrap_or_else(|_| panic!("integrity_check failed after the rescan: {context}"));
        let _ = std::fs::remove_dir_all(&mine);
    }
}
