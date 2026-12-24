//! The program against the terminals it meets: sizes from a screenful to
//! none, no colors, a terminal that is not one, tmux, and what is at the far
//! end of ssh. It starts, draws, takes keys, ends, never panics, leaves the
//! terminal as it found it, and `--probe` names the right way to show
//! pictures for each.
#![cfg(unix)]

mod pty;

use pty::{colored, modes, Profile, Run, Session};
use std::path::Path;
use std::process::{Command, Output};
use std::time::{Duration, Instant};

/// Up to its first frame or its end, then a key, then the key that ends it.
/// A size that is no size may end the window without a frame: that is
/// allowed, a panic is not.
fn try_out(mut session: Session, may_end_early: bool) -> Session {
    let until = Instant::now() + Duration::from_secs(60);
    while !session.log().contains("first frame after") && session.alive() {
        assert!(Instant::now() < until, "no first frame:\n{}\n{}", session.text().escape_debug(), session.log());
        std::thread::sleep(Duration::from_millis(25));
    }
    if session.alive() {
        std::thread::sleep(Duration::from_millis(300));
        session.send(b"?");
        std::thread::sleep(Duration::from_millis(300));
        session.send(b"\x1b");
        std::thread::sleep(Duration::from_millis(300));
        if session.alive() {
            session.send(&[0x11]);
        }
    } else {
        assert!(may_end_early, "it ended without a frame:\n{}\n{}", session.text().escape_debug(), session.log());
    }
    let status = session.wait_exit(30);
    let log = session.log();
    assert!(!log.contains("panicked"), "a panic:\n{log}");
    assert!(status.code().is_some_and(|code| code == 0 || (may_end_early && code == 1)), "{status:?}\n{log}");
    session.assert_restored_if_entered();
    session
}

#[test]
fn eighty_by_twentyfour() {
    let session = try_out(Run::new().window().start(), false);
    assert!(session.text().contains("Nothing playing"), "{}", session.text().escape_debug());
}

#[test]
fn help_opens_at_a_screenful() {
    let mut session = Run::new().window().start();
    session.wait_text("Nothing playing", 60);
    session.send(b"?");
    session.wait_text("Keyboard Shortcuts", 20);
    session.send(b"\x1b");
    std::thread::sleep(Duration::from_millis(300));
    assert!(session.quit().success());
    session.assert_restored();
}

#[test]
fn a_large_terminal() {
    try_out(Run::new().window().size(100, 300).start(), false);
}

#[test]
fn twenty_by_five() {
    let session = try_out(Run::new().window().size(5, 20).start(), false);
    assert!(session.text().contains("needs 20x8"), "{}", session.text().escape_debug());
}

#[test]
fn one_by_one() {
    try_out(Run::new().window().size(1, 1).start(), false);
}

#[test]
fn no_width() {
    try_out(Run::new().window().size(24, 0).start(), true);
}

#[test]
fn no_height() {
    try_out(Run::new().window().size(0, 80).start(), true);
}

#[test]
fn no_size_at_all() {
    try_out(Run::new().window().size(0, 0).start(), true);
}

#[test]
fn resized_through_every_size_while_it_runs() {
    let mut session = Run::new().window().start();
    session.wait_log("first frame after", 60);
    for (rows, cols) in [(5, 20), (1, 1), (24, 0), (0, 0), (50, 200), (24, 80)] {
        session.resize(rows, cols);
        std::thread::sleep(Duration::from_millis(400));
        assert!(session.alive(), "gone at {cols}x{rows}:\n{}", session.log());
    }
    session.wait_text("Nothing playing", 20);
    assert!(session.quit().success(), "{}", session.log());
    assert!(!session.log().contains("panicked"), "{}", session.log());
    session.assert_restored();
}

#[test]
fn no_color_draws_no_color() {
    let session = try_out(Run::new().window().env("NO_COLOR", "1").start(), false);
    assert!(!colored(&session.stream()), "colors with NO_COLOR:\n{}", session.text().escape_debug());
}

#[test]
fn a_dumb_terminal_gets_no_color() {
    let session = try_out(Run::new().window().term("dumb").start(), false);
    assert!(!colored(&session.stream()), "colors on TERM=dumb:\n{}", session.text().escape_debug());
}

#[test]
fn a_monochrome_terminal_gets_no_color() {
    let session = try_out(Run::new().window().term("xterm-mono").start(), false);
    assert!(!colored(&session.stream()), "colors on TERM=xterm-mono:\n{}", session.text().escape_debug());
}

#[test]
fn a_linux_console_starts() {
    try_out(Run::new().window().term("linux").start(), false);
}

#[test]
fn over_ssh_with_no_pictures() {
    let session = try_out(Run::new().window().env("SSH_CONNECTION", "192.0.2.1 50000 192.0.2.2 22").env("SSH_TTY", "/dev/pts/0").start(), false);
    assert!(!session.text().contains("\x1b_Ga=T"), "a picture sent to a terminal that cannot show one");
}

/// What `--probe` says in a terminal, and what it left on the screen.
fn probe(run: Run) -> String {
    let mut session = run.args(&["--probe"]).start();
    let status = session.wait_exit(30);
    assert!(status.success(), "{status:?}\n{}", session.text().escape_debug());
    let said = session.text();
    // Not a mode left on by the question and its answer.
    let state = modes(&session.stream());
    assert!(!state.alternate && !state.paste, "{state:?}");
    assert_eq!(session.termios(), session.before, "raw mode left on by --probe");
    said.lines().find(|line| line.starts_with("terminal=")).unwrap_or_else(|| panic!("no probe line:\n{}", said.escape_debug())).to_string()
}

#[test]
fn probe_in_kitty() {
    let said = probe(Run::new().profile(Profile::KITTY));
    assert!(said.contains(r#"terminal="kitty(0.40.1)""#) && said.contains("Kitty pictures") && said.contains("every_key=true"), "{said}");
}

#[test]
fn probe_in_xterm_with_sixel() {
    let said = probe(Run::new().profile(Profile::XTERM_SIXEL));
    assert!(said.contains(r#"terminal="XTerm(390)""#) && said.contains("Sixel pictures"), "{said}");
}

#[test]
fn probe_in_foot() {
    let said = probe(Run::new().profile(Profile::FOOT));
    assert!(said.contains(r#"terminal="foot(1.20.2)""#) && said.contains("Sixel pictures") && said.contains("every_key=true"), "{said}");
}

#[test]
fn probe_in_vte() {
    let said = probe(Run::new().profile(Profile::VTE));
    assert!(said.contains(r#"terminal="VTE(8401)""#) && said.contains("characters: Octants in True color") && !said.contains("pictures"), "{said}");
}

#[test]
fn probe_over_ssh_with_nothing_to_show_pictures() {
    let said = probe(Run::new().env("SSH_CONNECTION", "192.0.2.1 50000 192.0.2.2 22"));
    assert!(said.contains("characters: Quadrants in Indexed color") && !said.contains("pictures"), "{said}");
}

#[test]
fn probe_with_no_color_shows_no_art() {
    let said = probe(Run::new().profile(Profile::KITTY).env("NO_COLOR", "1").args(&["--art", "cells"]));
    assert!(said.contains("colors=None") && said.contains("no art"), "{said}");
}

#[test]
fn probe_on_a_dumb_terminal_shows_no_art() {
    let said = probe(Run::new().term("dumb"));
    assert!(said.contains("colors=None") && said.contains("no art"), "{said}");
}

#[test]
fn probe_follows_what_was_asked_for() {
    for (art, shown) in [("kitty", "Kitty pictures"), ("sixel", "Sixel pictures"), ("iterm", "Iterm2 pictures"), ("cells", "characters:"), ("off", "no art")] {
        let said = probe(Run::new().profile(Profile::XTERM_SIXEL).args(&["--art", art]));
        assert!(said.contains(shown), "--art {art}: {said}");
    }
}

#[test]
fn a_wrong_option_is_said_and_leaves() {
    let out = Command::new(env!("CARGO_BIN_EXE_chiltuipa")).args(["--art", "ascii"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--art takes"));
}

#[test]
fn without_a_terminal_it_says_so() {
    let root = std::env::temp_dir().join(format!("chiltuipa-none-{}", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_chiltuipa")).env("HOME", &root).env("XDG_STATE_HOME", &root).env("CHILPA_DEV", "1").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("needs a terminal"));
    let _ = std::fs::remove_dir_all(&root);
}

/// tmux is a terminal with a terminal inside: the pseudo-terminal of a pane.
struct Pane<'a> {
    socket: &'a Path,
}

impl Pane<'_> {
    fn tmux(&self, args: &[&str]) -> Output {
        Command::new("tmux").arg("-S").arg(self.socket).args(args).output().expect("tmux is needed for this test")
    }

    fn screen(&self) -> String {
        String::from_utf8_lossy(&self.tmux(&["capture-pane", "-p", "-t", "chilpa"]).stdout).into_owned()
    }

    fn wait(&self, word: &str) -> String {
        let until = Instant::now() + Duration::from_secs(40);
        loop {
            let screen = self.screen();
            if screen.contains(word) {
                return screen;
            }
            assert!(Instant::now() < until, "{word:?} never came:\n{screen}");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

impl Drop for Pane<'_> {
    fn drop(&mut self) {
        self.tmux(&["kill-server"]);
    }
}

#[test]
fn inside_tmux() {
    let root = std::env::temp_dir().join(format!("chiltuipa-tmux-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let socket = root.join("tmux");
    let pane = Pane { socket: &socket };
    let bin = env!("CARGO_BIN_EXE_chiltuipa");
    let command = format!(
        "env -u DISPLAY -u WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS=unix:path=/dev/null CHILPA_DEV=1 XDG_CONFIG_HOME={0}/config XDG_DATA_HOME={0}/data XDG_CACHE_HOME={0}/cache {1} --probe > {0}/probe; \
         env -u DISPLAY -u WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS=unix:path=/dev/null CHILPA_DEV=1 XDG_CONFIG_HOME={0}/config XDG_DATA_HOME={0}/data XDG_CACHE_HOME={0}/cache {1} --output file:capture --log {0}/log; echo left with $?; sleep 60",
        root.display(), bin
    );
    let started = pane.tmux(&["-f", "/dev/null", "new-session", "-d", "-s", "chilpa", "-x", "80", "-y", "24", &command]);
    assert!(started.status.success(), "{}", String::from_utf8_lossy(&started.stderr));
    pane.wait("Nothing playing");
    // tmux answers for itself and says what it is drawn on.
    let probed = std::fs::read_to_string(root.join("probe")).unwrap();
    assert!(probed.contains("tmux=true"), "{probed}");
    let inside = pane.tmux(&["display-message", "-p", "-t", "chilpa", "#{alternate_on}|#{cursor_flag}|#{mouse_any_flag}|#{bracket_paste_flag}"]);
    assert!(String::from_utf8_lossy(&inside.stdout).starts_with("1|1|0|1"), "{}", String::from_utf8_lossy(&inside.stdout));
    assert!(pane.tmux(&["send-keys", "-t", "chilpa", "C-q"]).status.success());
    pane.wait("left with 0");
    let left = pane.tmux(&["display-message", "-p", "-t", "chilpa", "#{alternate_on}|#{cursor_flag}|#{mouse_any_flag}|#{bracket_paste_flag}"]);
    assert!(String::from_utf8_lossy(&left.stdout).starts_with("0|1|0|0"), "the pane was not put back: {}", String::from_utf8_lossy(&left.stdout));
    drop(pane);
    let _ = std::fs::remove_dir_all(&root);
}
