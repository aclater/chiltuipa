//! The log is the user's own: a planted link or a fixed place in the
//! temporary folder must not decide where Chilpa's messages are written.
#![cfg(unix)]

use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::PathBuf;
use std::process::Command;

fn folder(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("chiltuipa-log-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn started(root: &std::path::Path, args: &[&str], envs: &[(&str, &std::path::Path)]) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_chiltuipa"));
    command.args(args).env_clear().env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null").env("CHILPA_DEV", "1").current_dir(root);
    for (name, value) in envs {
        command.env(name, value);
    }
    command.output().unwrap()
}

#[test]
fn a_planted_link_is_not_followed_to_the_victims_file() {
    let root = folder("link");
    let victim = root.join("victim");
    std::fs::write(&victim, "precious").unwrap();
    let log = root.join("log");
    symlink(&victim, &log).unwrap();
    let out = started(&root, &["--outputs", "--log", log.to_str().unwrap()], &[]);
    assert_eq!(out.status.code(), Some(1), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_planted_link_in_the_default_place_is_not_followed_either() {
    let root = folder("default");
    let state = root.join("state");
    std::fs::create_dir_all(state.join("chiltuipa")).unwrap();
    let victim = root.join("victim");
    std::fs::write(&victim, "precious").unwrap();
    symlink(&victim, state.join("chiltuipa/chiltuipa.log")).unwrap();
    let out = started(&root, &["--outputs"], &[("XDG_STATE_HOME", &state)]);
    assert_eq!(out.status.code(), Some(1), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_planted_link_in_place_of_the_folder_is_refused() {
    let root = folder("folder");
    let state = root.join("state");
    let elsewhere = root.join("elsewhere");
    std::fs::create_dir_all(&state).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    symlink(&elsewhere, state.join("chiltuipa")).unwrap();
    let out = started(&root, &["--outputs"], &[("XDG_STATE_HOME", &state)]);
    assert_eq!(out.status.code(), Some(1), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(std::fs::read_dir(&elsewhere).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn without_a_place_of_its_own_nothing_is_logged_to_the_temporary_folder() {
    let root = folder("none");
    let out = started(&root, &["--outputs"], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--log"), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(std::fs::read_dir(&root).unwrap().next().is_none());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_folder_is_private_the_file_is_too_and_the_log_is_appended_to() {
    let root = folder("private");
    let log = root.join("state/chiltuipa/chiltuipa.log");
    use std::io::Write;
    chiltuipa::log::open(&log, true).unwrap().write_all(b"one\n").unwrap();
    chiltuipa::log::open(&log, true).unwrap().write_all(b"two\n").unwrap();
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "one\ntwo\n");
    assert_eq!(std::fs::metadata(&log).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(std::fs::metadata(log.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_folder_that_others_may_write_to_is_not_used_as_its_own() {
    let root = folder("open");
    let dir = root.join("chiltuipa");
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
    assert!(chiltuipa::log::open(&dir.join("chiltuipa.log"), true).is_err());
    assert!(!dir.join("chiltuipa.log").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_file_of_somebody_else_is_not_written() {
    // Root's file, where one is readable: /etc/hostname or /etc/passwd.
    let theirs = ["/etc/hostname", "/etc/passwd"].into_iter().find(|path| std::fs::metadata(path).is_ok_and(|meta| meta.uid() != unsafe { libc::geteuid() }));
    let Some(theirs) = theirs else { return };
    let denied = chiltuipa::log::open(std::path::Path::new(theirs), false);
    assert!(denied.is_err(), "opened {theirs} for appending");
}
