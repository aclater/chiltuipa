//! Files, folders and links given to the program: a wrong word is refused on the plain screen,
//! a folder opens as media that is never written to, and `:open` does the same from the window.

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_chiltuipa");

fn files(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root).unwrap().flatten() {
        if entry.file_type().unwrap().is_dir() {
            found.extend(files(&entry.path()));
        } else {
            found.push((entry.path(), std::fs::read(entry.path()).unwrap()));
        }
    }
    found.sort();
    found
}

struct Session {
    root: PathBuf,
    socket: PathBuf,
}

impl Session {
    fn new(name: &str) -> Session {
        let root = std::env::temp_dir().join(format!("chiltuipa-open-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        common::library(&root.join("music"));
        Session { socket: root.join("tmux"), root }
    }

    fn tmux(&self, args: &[&str]) -> Output {
        Command::new("tmux").arg("-S").arg(&self.socket).args(args).output().expect("tmux is needed for this test")
    }

    fn start(&self, words: &str) {
        let command = format!(
            "env -u DISPLAY -u WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS=unix:path=/dev/null CHILPA_DEV=1 XDG_CONFIG_HOME={0}/config XDG_DATA_HOME={0}/data XDG_CACHE_HOME={0}/cache TMPDIR={0} {1} {2} --output file:capture --log {0}/log; echo left with $?; sleep 60",
            self.root.display(), BIN, words
        );
        let started = self.tmux(&["-f", "/dev/null", "new-session", "-d", "-s", "chilpa", "-x", "80", "-y", "24", &command]);
        assert!(started.status.success(), "{}", String::from_utf8_lossy(&started.stderr));
    }

    fn keys(&self, keys: &[&str]) {
        let mut args = vec!["send-keys", "-t", "chilpa"];
        args.extend(keys);
        assert!(self.tmux(&args).status.success());
    }

    fn wait(&self, word: &str) -> String {
        let until = Instant::now() + Duration::from_secs(40);
        loop {
            let screen = String::from_utf8_lossy(&self.tmux(&["capture-pane", "-p", "-t", "chilpa"]).stdout).into_owned();
            if screen.contains(word) {
                return screen;
            }
            assert!(Instant::now() < until, "{word:?} never came:\n{screen}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.tmux(&["kill-server"]);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn a_wrong_word_is_refused_before_the_terminal_changes() {
    for (word, said) in [("/nowhere/at/all", "not there"), ("http://example.org/a", "HTTPS"), ("https://user:pw@example.org/", "cannot read this link")] {
        let out = Command::new(BIN).arg(word).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{word}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(said) && !err.contains("pw@"), "{word}: {err}");
    }
}

#[test]
fn a_folder_given_on_the_command_line_opens_and_is_not_changed() {
    let session = Session::new("folder");
    let before = files(&session.root.join("music"));
    session.start(&format!("'{}/music/Anna Bell/Morning Field'", session.root.display()));
    let screen = session.wait("Dew");
    assert!(screen.contains("Gate") && screen.contains("Lark"), "{screen}");
    session.keys(&["Enter"]);
    session.keys(&["C-q"]);
    session.wait("left with 0");
    assert_eq!(files(&session.root.join("music")), before, "the music was changed");
}

#[test]
fn the_open_command_opens_a_folder_and_says_what_is_wrong() {
    let session = Session::new("command");
    session.start("");
    session.wait("Albums");
    session.keys(&[":", "open /nowhere/at/all", "Enter"]);
    session.wait("not there");
    session.keys(&["Escape", ":", &format!("open {}/music/夜の庭園/Stones", session.root.display()), "Enter"]);
    let screen = session.wait("Lantern");
    assert!(screen.contains("Moss") && screen.contains("Rain"), "{screen}");
    session.keys(&["C-q"]);
    session.wait("left with 0");
}
