//! The log is the user's own: a planted link or a fixed place in the
//! temporary folder must not decide where Chilpa's messages are written.
#![cfg(unix)]

use std::io::Write;
use std::os::unix::fs::{symlink, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A folder of its own for one test, removed when the test ends, also by a panic.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("chiltuipa-log-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Scratch(root)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The program with nothing but what a test gives it; TMPDIR is the scratch
/// folder, so anything it wrote "to the temporary folder" is seen there.
fn started(root: &Scratch, args: &[&str], envs: &[(&str, &Path)]) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_chiltuipa"));
    command.args(args).env_clear().env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null").env("CHILPA_DEV", "1").env("TMPDIR", &root.0).current_dir(&root.0);
    for (name, value) in envs {
        command.env(name, value);
    }
    let out = command.output().unwrap();
    (out.status.code(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn refused(root: &Scratch, args: &[&str], envs: &[(&str, &Path)], said: &str) {
    let (code, stderr) = started(root, args, envs);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains(said), "{said:?} not in {stderr:?}");
}

#[test]
fn a_planted_link_is_not_followed_to_the_victims_file() {
    let root = Scratch::new();
    let victim = root.path("victim");
    std::fs::write(&victim, "precious").unwrap();
    let log = root.path("log");
    symlink(&victim, &log).unwrap();
    refused(&root, &["--outputs", "--log", log.to_str().unwrap()], &[], "cannot be written");
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
}

#[test]
fn a_planted_link_in_the_default_place_is_not_followed_either() {
    let root = Scratch::new();
    let state = root.path("state");
    std::fs::create_dir_all(state.join("chiltuipa")).unwrap();
    let victim = root.path("victim");
    std::fs::write(&victim, "precious").unwrap();
    symlink(&victim, state.join("chiltuipa/chiltuipa.log")).unwrap();
    refused(&root, &["--outputs"], &[("XDG_STATE_HOME", &state)], "cannot be written");
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
}

#[test]
fn a_planted_link_in_place_of_the_folder_is_refused() {
    let root = Scratch::new();
    let state = root.path("state");
    let elsewhere = root.path("elsewhere");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    symlink(&elsewhere, state.join("chiltuipa")).unwrap();
    refused(&root, &["--outputs"], &[("XDG_STATE_HOME", &state)], "cannot be written");
    assert!(std::fs::read_dir(&elsewhere).unwrap().next().is_none());
}

#[test]
fn a_planted_pipe_is_refused_and_does_not_hang() {
    let root = Scratch::new();
    let pipe = root.path("pipe");
    let name = std::ffi::CString::new(pipe.to_str().unwrap()).unwrap();
    // SAFETY: a valid NUL-ended path.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    refused(&root, &["--outputs", "--log", pipe.to_str().unwrap()], &[], "cannot be written");
    // With a reader waiting, the pipe is still not taken for a log.
    let _reader = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&pipe).unwrap();
    refused(&root, &["--outputs", "--log", pipe.to_str().unwrap()], &[], "not a regular file");
}

#[test]
fn without_a_place_of_its_own_nothing_is_logged_to_the_temporary_folder() {
    let root = Scratch::new();
    refused(&root, &["--outputs"], &[], "--log FILE");
    // TMPDIR is this folder: nothing was made in it.
    assert!(std::fs::read_dir(&root.0).unwrap().next().is_none());
}

#[test]
fn the_folder_is_private_the_file_is_too_and_the_log_is_appended_to() {
    let root = Scratch::new();
    let log = root.path("state/chiltuipa/chiltuipa.log");
    chiltuipa::log::open(&log, true).unwrap().write_all(b"one\n").unwrap();
    chiltuipa::log::open(&log, true).unwrap().write_all(b"two\n").unwrap();
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "one\ntwo\n");
    assert_eq!(std::fs::metadata(&log).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::metadata(log.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
}

#[test]
fn a_folder_of_the_user_that_others_may_write_to_is_tightened_not_refused() {
    let root = Scratch::new();
    let dir = root.path("chiltuipa");
    std::fs::create_dir(&dir).unwrap();
    // What create_dir_all made under umask 002 in an earlier version.
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o775)).unwrap();
    chiltuipa::log::open(&dir.join("chiltuipa.log"), true).unwrap().write_all(b"x").unwrap();
    assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
}

#[test]
fn a_file_of_somebody_else_is_refused() {
    // Only root can make one; where this is not root, the check itself is
    // shown by the unit test in log.rs (a file seen with another owner).
    // SAFETY: no arguments, cannot fail.
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("skipped: planting a file of another owner needs root; see log.rs's own test of the check");
        return;
    }
    let root = Scratch::new();
    let theirs = root.path("theirs.log");
    std::fs::write(&theirs, "").unwrap();
    std::os::unix::fs::chown(&theirs, Some(65534), None).unwrap();
    assert_ne!(std::fs::metadata(&theirs).unwrap().uid(), 0);
    assert!(chiltuipa::log::open(&theirs, false).unwrap_err().to_string().contains("somebody else"));
}

#[test]
fn control_characters_in_the_path_do_not_reach_the_terminal() {
    let root = Scratch::new();
    let bad = root.path("bad\u{1b}[31mname");
    std::fs::write(&bad, "").unwrap();
    let victim = root.path("victim");
    std::fs::write(&victim, "").unwrap();
    std::fs::remove_file(&bad).unwrap();
    symlink(&victim, &bad).unwrap();
    let (code, stderr) = started(&root, &["--outputs", "--log", bad.to_str().unwrap()], &[]);
    assert_eq!(code, Some(1));
    assert!(!stderr.contains('\u{1b}'), "{stderr:?}");
}
