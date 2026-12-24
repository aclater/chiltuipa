//! A profile of its own that shares what is safe to share with Chilpa.
//!
//! Chilpa and this program can run at the same time. Chilpa keeps its queue,
//! resume places and scrobbling state in single files that whoever writes
//! last overwrites, and settings the interface keeps (tabs, keys) next to
//! the ones that matter to both. So the program does not use Chilpa's folders
//! directly. It makes its own, in which every shared folder (the library and
//! its files, plugins, sign-ins, servers, covers) is a link to Chilpa's, and
//! the state that belongs to one program is its own file. Nothing is written
//! into Chilpa's files here, and nothing of Chilpa's is moved or removed.
//!
//! A file that is saved by writing a new one and renaming it would replace a
//! link with a copy of its own, and the two programs would drift apart. So
//! only folders and the library file are linked; any other file is copied once
//! and is the program's own from then on.

use std::collections::BTreeMap;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Chilpa's folder name under the data and the config base.
const NAME: &str = "chilpa";

/// What belongs to one program: its queue and resume places, the counter of
/// failed starts, what plugins were told is playing, scrobbling (one program
/// should send a listen, not two) and what only a window starts.
const OWN_DATA: &[&str] = &[
    "listenlist.json", "listenlist.tmp", "queue.json", "positions.json", "startup_probe",
    "native-playback-events.json", "renderer_attempt", "gpu_attempt",
    "listenbrainz", "lastfm", "koito", "librefm",
];

/// The files linked, not copied: SQLite finds the log of a database beside
/// the file the link points to, so Chilpa and this program share one.
const LINKED_FILES: &[&str] = &["library.db", "library.db.upgrade-lock", "loudness.db"];

/// Settings that are the program's own: how it looks and what it was asked.
/// The scan settings are here too, so that a scan Chilpa schedules or has
/// left interrupted is not started again from this program.
const OWN_SETTINGS: &[&str] = &["ui.", "layout", "visualizer", "window.", "library.scanPolicies", "library.scanIntent"];

static REAL_CONFIG: OnceLock<PathBuf> = OnceLock::new();

/// Where the program's own `chiltuipa/config` lives: the configuration base
/// the user's session has, not the profile made here.
pub fn real_config_base() -> Option<&'static Path> {
    REAL_CONFIG.get().map(PathBuf::as_path)
}

/// Moves the program onto its own profile for this run. Call it before
/// anything reads `chilpa_api`'s folders and before any thread starts.
pub fn enter() -> io::Result<()> {
    let data = base("XDG_DATA_HOME", ".local/share")?;
    let config = base("XDG_CONFIG_HOME", ".config")?;
    let root = data.join("chiltuipa").join("profile");
    let (own_data, own_config) = (root.join("data"), root.join("config"));
    sync(&data.join(NAME), &own_data.join(NAME), Kind::Data)?;
    sync(&config.join(NAME), &own_config.join(NAME), Kind::Config)?;
    let _ = REAL_CONFIG.set(config);
    std::env::set_var("XDG_DATA_HOME", &own_data);
    std::env::set_var("XDG_CONFIG_HOME", &own_config);
    Ok(())
}

/// Holds the profile for this process: a second one on the same profile is
/// told so in its terminal. The lock goes with the process, however it ends.
pub fn only_one() -> Result<std::fs::File, String> {
    let root = std::path::PathBuf::from(std::env::var_os("XDG_DATA_HOME").unwrap_or_default()).parent().map(Path::to_path_buf).unwrap_or_default();
    std::fs::create_dir_all(&root).map_err(|why| format!("chiltuipa: {} cannot be made: {why}", root.display()))?;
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

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Data,
    Config,
}

/// Makes `own` hold a link for each shared entry of `real`, and a copy of
/// each file that is the program's own.
pub fn sync(real: &Path, own: &Path, kind: Kind) -> io::Result<()> {
    std::fs::create_dir_all(own)?;
    // What this program made in its own folder while Chilpa had no such
    // entry (a first start, or a plugin installed from here) moves to
    // Chilpa's folder and is linked, so that Chilpa sees it too.
    if real.is_dir() || kind == Kind::Data {
        std::fs::create_dir_all(real)?;
    }
    for entry in std::fs::read_dir(own)? {
        let entry = entry?;
        let (name, path) = (entry.file_name(), entry.path());
        let name = name.to_string_lossy().into_owned();
        let meta = std::fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() || !shared(&name, meta.is_dir(), kind) || real.join(&name).exists() {
            continue;
        }
        std::fs::rename(&path, real.join(&name))?;
        symlink(real.join(&name), &path)?;
    }
    if !real.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(real)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let target = entry.path();
        let here = own.join(&name);
        let is_dir = entry.file_type()?.is_dir();
        if !shared(&name, is_dir, kind) {
            // Its own: copied once, never overwritten, never written back.
            if !is_dir && kind == Kind::Data && !here.exists() {
                std::fs::copy(&target, &here)?;
            }
            continue;
        }
        match std::fs::symlink_metadata(&here) {
            Ok(meta) if meta.file_type().is_symlink() => {
                if std::fs::read_link(&here)? != target {
                    std::fs::remove_file(&here)?;
                    symlink(&target, &here)?;
                }
            }
            // A folder or file of its own under a name Chilpa has too: left
            // as it is, and not shared.
            Ok(_) => eprintln!("chiltuipa: {} exists in both profiles and is not shared", here.display()),
            Err(_) => symlink(&target, &here)?,
        }
    }
    if kind == Kind::Config {
        settings(&real.join("settings.conf"), &own.join("settings.conf"))?;
    }
    Ok(())
}

/// Whether an entry is shared by a link.
fn shared(name: &str, is_dir: bool, kind: Kind) -> bool {
    match kind {
        Kind::Data => if is_dir { !OWN_DATA.contains(&name) } else { LINKED_FILES.contains(&name) },
        Kind::Config => is_dir,
    }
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

    fn tree(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("chiltuipa-overlay-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (real, own) = (root.join("real/chilpa"), root.join("own/chilpa"));
        std::fs::create_dir_all(real.join("plugins/com.test")).unwrap();
        std::fs::write(real.join("plugins/com.test/credential.sealed"), "secret").unwrap();
        std::fs::write(real.join("library.db"), "db").unwrap();
        std::fs::write(real.join("listenlist.json"), "{\"queue\":1}").unwrap();
        std::fs::write(real.join("custom_theme.json"), "{}").unwrap();
        (root, real, own)
    }

    #[test]
    fn folders_and_the_library_are_linked_and_the_rest_is_its_own() {
        let (_root, real, own) = tree("kinds");
        sync(&real, &own, Kind::Data).unwrap();
        assert!(std::fs::symlink_metadata(own.join("plugins")).unwrap().file_type().is_symlink());
        assert!(std::fs::symlink_metadata(own.join("library.db")).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(own.join("plugins/com.test/credential.sealed")).unwrap(), "secret");
        // The queue is copied once, and is a file of its own.
        assert!(!std::fs::symlink_metadata(own.join("listenlist.json")).unwrap().file_type().is_symlink());
        assert!(!std::fs::symlink_metadata(own.join("custom_theme.json")).unwrap().file_type().is_symlink());
        std::fs::write(own.join("listenlist.json"), "{\"queue\":2}").unwrap();
        sync(&real, &own, Kind::Data).unwrap();
        assert_eq!(std::fs::read_to_string(own.join("listenlist.json")).unwrap(), "{\"queue\":2}", "not overwritten");
        assert_eq!(std::fs::read_to_string(real.join("listenlist.json")).unwrap(), "{\"queue\":1}", "nothing written back");
    }

    #[test]
    fn a_file_saved_by_renaming_in_a_shared_folder_stays_shared() {
        let (_root, real, own) = tree("rename");
        sync(&real, &own, Kind::Data).unwrap();
        // A program saves a sign-in by writing a new file and renaming it,
        // seen through the link.
        let dir = own.join("plugins/com.test");
        std::fs::write(dir.join("credential.sealed.new"), "renewed").unwrap();
        std::fs::rename(dir.join("credential.sealed.new"), dir.join("credential.sealed")).unwrap();
        assert_eq!(std::fs::read_to_string(real.join("plugins/com.test/credential.sealed")).unwrap(), "renewed");
        assert!(std::fs::symlink_metadata(own.join("plugins")).unwrap().file_type().is_symlink());
    }

    #[test]
    fn what_this_program_made_first_is_moved_to_chilpas_folder_and_linked() {
        let (_root, real, own) = tree("first");
        std::fs::create_dir_all(own.join("servers")).unwrap();
        std::fs::write(own.join("servers/a"), "x").unwrap();
        sync(&real, &own, Kind::Data).unwrap();
        assert_eq!(std::fs::read_to_string(real.join("servers/a")).unwrap(), "x");
        assert!(std::fs::symlink_metadata(own.join("servers")).unwrap().file_type().is_symlink());
    }

    #[test]
    fn a_new_start_with_no_chilpa_folder_makes_one_to_share() {
        let root = std::env::temp_dir().join(format!("chiltuipa-overlay-{}-none", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (real, own) = (root.join("real/chilpa"), root.join("own/chilpa"));
        sync(&real, &own, Kind::Data).unwrap();
        assert!(real.is_dir() && own.is_dir());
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
