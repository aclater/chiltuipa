//! A settings profile of its own, beside Chilpa's data.
//!
//! Chilpa and this program can run at the same time. They share Chilpa's data
//! folder as it is: the library with its write log (the log lies beside the
//! file it belongs to, so the file is never reached through a link), the
//! plugins, sign-ins, servers and covers. What one program changes the other
//! sees. The queue and the resume places are single files that whoever saves
//! last overwrites.
//!
//! Only the settings are the program's own. The interface keeps tabs and
//! keys in the settings file, and a scan Chilpa schedules or has left
//! interrupted must not start again from this program. So the program works
//! on a configuration folder of its own, in which every folder of Chilpa's is
//! a link and the settings file is Chilpa's except for the keys that are the
//! program's own. Nothing is written into Chilpa's files here.

use std::collections::BTreeMap;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Chilpa's folder name under the data and the config base.
const NAME: &str = "chilpa";

/// Settings that are the program's own: how it looks and what it was asked.
/// The scan settings are here too, so that a scan Chilpa schedules or has
/// left interrupted is not started again from this program.
const OWN_SETTINGS: &[&str] = &["ui.", "layout", "visualizer", "window.", "library.scanPolicies", "library.scanIntent"];

static REAL_CONFIG: OnceLock<PathBuf> = OnceLock::new();
static PROFILE: OnceLock<PathBuf> = OnceLock::new();

/// Where the program's own `chiltuipa/config` lives: the configuration base
/// the user's session has, not the profile made here.
pub fn real_config_base() -> Option<&'static Path> {
    REAL_CONFIG.get().map(PathBuf::as_path)
}

/// Moves the program onto its own configuration for this run. Call it before
/// anything reads `chilpa_api`'s folders and before any thread starts.
pub fn enter() -> io::Result<()> {
    let data = base("XDG_DATA_HOME", ".local/share")?;
    let config = base("XDG_CONFIG_HOME", ".config")?;
    let root = data.join("chiltuipa").join("profile");
    sync(&config.join(NAME), &root.join("config").join(NAME))?;
    let _ = REAL_CONFIG.set(config);
    let _ = PROFILE.set(root.clone());
    std::env::set_var("XDG_CONFIG_HOME", root.join("config"));
    Ok(())
}

/// Holds the profile for this process: a second one on the same profile is
/// told so in its terminal. The lock goes with the process, however it ends.
pub fn only_one() -> Result<std::fs::File, String> {
    lock_at(PROFILE.get().map_or(Path::new("."), PathBuf::as_path))
}

/// The lock on one profile folder: a flock, which needs no session bus and
/// goes with the process, however it ends.
pub fn lock_at(root: &Path) -> Result<std::fs::File, String> {
    std::fs::create_dir_all(root).map_err(|why| format!("chiltuipa: {} cannot be made: {why}", root.display()))?;
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(root.join("running"))
        .map_err(|why| format!("chiltuipa: its lock cannot be opened: {why}"))?;
    use std::os::fd::AsRawFd;
    // SAFETY: flock on a file descriptor this process owns.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("chiltuipa is already running in another terminal.".into());
    }
    Ok(file)
}

fn base(variable: &str, under_home: &str) -> io::Result<PathBuf> {
    match std::env::var_os(variable).map(PathBuf::from).filter(|p| p.is_absolute()) {
        Some(path) => Ok(path),
        None => std::env::var_os("HOME").map(|home| PathBuf::from(home).join(under_home))
            .ok_or_else(|| io::Error::other("neither the XDG folder nor HOME is set")),
    }
}

/// Makes `own` hold a link for each folder of `real` and the settings file.
pub fn sync(real: &Path, own: &Path) -> io::Result<()> {
    std::fs::create_dir_all(own)?;
    if real.is_dir() {
        for entry in std::fs::read_dir(real)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let (target, here) = (entry.path(), own.join(entry.file_name()));
            match std::fs::symlink_metadata(&here) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    if std::fs::read_link(&here)? != target {
                        std::fs::remove_file(&here)?;
                        symlink(&target, &here)?;
                    }
                }
                Ok(_) => eprintln!("chiltuipa: {} exists in both profiles and is not shared", here.display()),
                Err(_) => symlink(&target, &here)?,
            }
        }
    }
    settings(&real.join("settings.conf"), &own.join("settings.conf"))
}

fn key_of(line: &str) -> &str {
    line.split_once('=').map_or(line, |(key, _)| key).trim()
}

fn own_setting(key: &str) -> bool {
    OWN_SETTINGS.iter().any(|own| key == *own || (own.ends_with('.') && key.starts_with(own)))
}

/// The program's settings file: Chilpa's, except the settings that are the
/// program's own, which keep their last value here.
fn settings(real: &Path, own: &Path) -> io::Result<()> {
    let read = |path: &Path| std::fs::read_to_string(path).unwrap_or_default();
    let (theirs, ours) = (read(real), read(own));
    let mut lines: BTreeMap<String, String> = BTreeMap::new();
    for line in theirs.lines().filter(|l| l.contains('=')) {
        if !own_setting(key_of(line)) {
            lines.insert(key_of(line).to_string(), line.to_string());
        }
    }
    for line in ours.lines().filter(|l| l.contains('=')) {
        if own_setting(key_of(line)) {
            lines.insert(key_of(line).to_string(), line.to_string());
        }
    }
    let text: String = lines.values().map(|l| format!("{l}\n")).collect();
    if text != ours {
        // Written through a new file, as Chilpa writes its own.
        let new = own.with_extension("conf.new");
        std::fs::write(&new, text)?;
        std::fs::rename(new, own)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_are_linked_and_the_library_is_never_reached_through_a_link() {
        let root = std::env::temp_dir().join(format!("chiltuipa-overlay-{}-kinds", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (real, own) = (root.join("real/chilpa"), root.join("own/chilpa"));
        std::fs::create_dir_all(real.join("plugins/com.test")).unwrap();
        std::fs::write(real.join("plugins/com.test/credential.sealed"), "secret").unwrap();
        std::fs::write(real.join("library.db"), "db").unwrap();
        std::fs::write(real.join("settings.conf"), "language = en\n").unwrap();
        sync(&real, &own).unwrap();
        assert!(std::fs::symlink_metadata(own.join("plugins")).unwrap().file_type().is_symlink());
        assert!(!own.join("library.db").exists(), "no file of the data is made here");
        // A sign-in saved by writing a new file and renaming it, seen through the link.
        let dir = own.join("plugins/com.test");
        std::fs::write(dir.join("credential.sealed.new"), "renewed").unwrap();
        std::fs::rename(dir.join("credential.sealed.new"), dir.join("credential.sealed")).unwrap();
        assert_eq!(std::fs::read_to_string(real.join("plugins/com.test/credential.sealed")).unwrap(), "renewed");
        assert!(std::fs::symlink_metadata(own.join("plugins")).unwrap().file_type().is_symlink());
        // A second start leaves the links as they are.
        sync(&real, &own).unwrap();
        assert!(std::fs::read_to_string(own.join("settings.conf")).unwrap().contains("language = en"));
    }

    #[test]
    fn a_start_with_no_chilpa_folder_makes_a_config_of_its_own() {
        let root = std::env::temp_dir().join(format!("chiltuipa-overlay-{}-none", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        sync(&root.join("real/chilpa"), &root.join("own/chilpa")).unwrap();
        assert!(root.join("own/chilpa").is_dir());
    }

    #[test]
    fn settings_are_chilpas_except_the_ones_that_are_its_own() {
        let root = std::env::temp_dir().join(format!("chiltuipa-overlay-{}-settings", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let (real, own) = (root.join("real.conf"), root.join("own.conf"));
        std::fs::write(&real, "language = en\nui.tabs = [desktop]\nlibrary.scanPolicies = {\"/m\":\"startup\"}\nplayback.gapless = true\n").unwrap();
        std::fs::write(&own, "ui.tabs = [mine]\nlanguage = old\n").unwrap();
        settings(&real, &own).unwrap();
        let text = std::fs::read_to_string(&own).unwrap();
        assert!(text.contains("language = en") && text.contains("playback.gapless = true"), "{text}");
        assert!(text.contains("ui.tabs = [mine]") && !text.contains("desktop"), "{text}");
        assert!(!text.contains("scanPolicies"), "a scan is not scheduled from here: {text}");
        // Chilpa's file is not touched.
        assert!(std::fs::read_to_string(&real).unwrap().contains("ui.tabs = [desktop]"));
    }
}

/// The schema of Chilpa that this program is built for (the pin).
pub const SCHEMA_WE_NEED: u32 = 60;

/// The schema number stored in a library file, read without opening it with
/// SQLite (so nothing is migrated): the header of the file, then the write
/// log beside it, whose last committed copy of the first page is the newer one.
pub fn stored_schema(library: &Path) -> Option<u32> {
    use std::io::Read;
    let library = &std::fs::canonicalize(library).ok()?;
    let mut head = [0u8; 100];
    std::fs::File::open(library).ok()?.read_exact(&mut head).ok()?;
    if &head[..15] != b"SQLite format 3" {
        return None;
    }
    let version_of = |page: &[u8]| u32::from_be_bytes([page[60], page[61], page[62], page[63]]);
    let mut found = version_of(&head);
    let page_size = match u16::from_be_bytes([head[16], head[17]]) {
        1 => 65_536usize,
        n => usize::from(n),
    };
    let mut wal = String::from(library.to_string_lossy());
    wal.push_str("-wal");
    if let Ok(log) = std::fs::read(&wal) {
        let be = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        if log.len() >= 32 && matches!(be(&log[..4]), 0x377f_0682 | 0x377f_0683) {
            let salts = (be(&log[16..20]), be(&log[20..24]));
            let (mut at, mut pending) = (32usize, None);
            while at + 24 + page_size <= log.len() {
                let frame = &log[at..at + 24];
                if (be(&frame[8..12]), be(&frame[12..16])) != salts {
                    break;
                }
                if be(&frame[..4]) == 1 {
                    pending = Some(version_of(&log[at + 24..at + 24 + page_size]));
                }
                if be(&frame[4..8]) != 0 {
                    // A commit: what came before it holds.
                    if let Some(v) = pending.take() {
                        found = v;
                    }
                }
                at += 24 + page_size;
            }
        }
    }
    Some(found)
}

/// Chilpa's library file, when one exists in the data folder already.
pub fn existing_library() -> Option<PathBuf> {
    let file = base("XDG_DATA_HOME", ".local/share").ok()?.join(NAME).join("library.db");
    file.is_file().then_some(file)
}

/// A copy of the library file (and its log) to go back to, beside the original.
pub fn backup_library(library: &Path) -> io::Result<PathBuf> {
    let library = &std::fs::canonicalize(library)?;
    let target = library.with_file_name("library.db.before-chiltuipa-upgrade");
    std::fs::copy(library, &target)?;
    let mut wal = String::from(library.to_string_lossy());
    wal.push_str("-wal");
    if Path::new(&wal).exists() {
        std::fs::copy(&wal, format!("{}-wal", target.display()))?;
    }
    Ok(target)
}

#[cfg(test)]
mod schema_tests {
    use super::*;

    fn library_with(version: u32) -> Vec<u8> {
        let mut page = vec![0u8; 4096];
        page[..16].copy_from_slice(b"SQLite format 3\0");
        page[16..18].copy_from_slice(&4096u16.to_be_bytes());
        page[60..64].copy_from_slice(&version.to_be_bytes());
        page
    }

    fn log_with(version: u32, commit: bool) -> Vec<u8> {
        let mut log = vec![0u8; 32];
        log[..4].copy_from_slice(&0x377f_0682u32.to_be_bytes());
        log[16..24].copy_from_slice(&[0, 0, 0, 7, 0, 0, 0, 9]);
        let mut frame = vec![0u8; 24];
        frame[..4].copy_from_slice(&1u32.to_be_bytes());
        frame[4..8].copy_from_slice(&u32::from(commit).to_be_bytes());
        frame[8..16].copy_from_slice(&[0, 0, 0, 7, 0, 0, 0, 9]);
        log.extend(frame);
        log.extend(library_with(version));
        log
    }

    #[test]
    fn the_number_is_read_from_the_file_and_from_a_committed_log_but_not_from_a_cut_one() {
        let dir = std::env::temp_dir().join(format!("chiltuipa-schema-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("library.db");
        std::fs::write(&file, library_with(57)).unwrap();
        assert_eq!(stored_schema(&file), Some(57));
        std::fs::write(dir.join("library.db-wal"), log_with(60, true)).unwrap();
        assert_eq!(stored_schema(&file), Some(60));
        std::fs::write(dir.join("library.db-wal"), log_with(60, false)).unwrap();
        assert_eq!(stored_schema(&file), Some(57), "a migration that was cut short does not count");
        std::fs::write(&file, b"not a library").unwrap();
        assert_eq!(stored_schema(&file), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod lock_tests {
    use super::*;

    #[test]
    fn a_second_holder_is_refused_and_a_killed_holder_lets_go_without_any_session_bus() {
        // The child holds the lock and waits; it is this same test program.
        if let Some(root) = std::env::var_os("CHILTUIPA_HOLD_LOCK") {
            let _lock = lock_at(Path::new(&root)).unwrap();
            println!("held");
            std::thread::sleep(std::time::Duration::from_secs(60));
            return;
        }
        let root = std::env::temp_dir().join(format!("chiltuipa-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "overlay::lock_tests::a_second_holder_is_refused_and_a_killed_holder_lets_go_without_any_session_bus", "--nocapture"])
            .env("CHILTUIPA_HOLD_LOCK", &root)
            .env_remove("DBUS_SESSION_BUS_ADDRESS")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut out = std::io::BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        loop {
            line.clear();
            std::io::BufRead::read_line(&mut out, &mut line).unwrap();
            assert!(!line.is_empty(), "the holder ended before it held the lock");
            if line.trim() == "held" {
                break;
            }
        }
        assert!(lock_at(&root).is_err(), "a second holder got the lock");
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(lock_at(&root).is_ok(), "a killed holder kept the lock");
        let _ = std::fs::remove_dir_all(&root);
    }
}
