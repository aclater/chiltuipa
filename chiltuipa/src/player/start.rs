//! Starting and stopping the player from a window. No terminal code here, so that it can be tested
//! with real processes: [`start`] connects, or starts `chiltuipa player` and connects to it;
//! [`stop`] ends it.

use super::client::{RemotePlayer, Why};
use chilpa_remote::unix::{connect, Policy, SocketPaths, TransportError};
use chilpa_remote::RefuseReason;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The limits of a start; [`Limits::DEFAULT`] is what the program uses.
#[derive(Clone, Copy)]
pub struct Limits {
    /// All the retries together.
    pub total: Duration,
    /// How long a held profile may stay held, with nobody answering, before it is a one-process window.
    pub held: Duration,
    /// Called once the player has welcomed this window, before any thread of the window's own runs (see
    /// [`RemotePlayer::connect_with`]); the window makes its own profile there.
    pub before_threads: fn() -> Result<(), String>,
    /// The version of Chilpa's library this window works with; a player that says another one, or none, is left alone
    /// (`Outcome::Library`) and the window's library is not opened. `None`: no check (the player's own start).
    pub library: Option<u32>,
}

fn nothing() -> Result<(), String> {
    Ok(())
}

impl Limits {
    pub const DEFAULT: Limits = Limits { total: Duration::from_secs(15), held: Duration::from_secs(6), before_threads: nothing, library: None };
}

/// How a start ended.
pub enum Outcome {
    /// Connected to a player, ours or one that was already there.
    Player(RemotePlayer),
    /// The profile is held, but nobody answers: a window of one process (or a hung player).
    Held,
    /// The player's own words (the library gate), to be shown as they are.
    Text(String),
    /// A player of another protocol version holds the socket.
    Refused(Refusal),
    /// A player that works with another version of the library holds the socket, or one that does not say.
    Library(OtherLibrary),
    /// Anything else, as a sentence.
    Failed(String),
}

/// What a player of another major version said when it turned this window away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub reason: RefuseReason,
    /// The protocol version the player speaks.
    pub protocol: chilpa_remote::Version,
    /// The build of the player.
    pub build: String,
}

/// A player that works with another library version than this window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherLibrary {
    /// The library version the player said; `None`: it said none (a player from before it was said).
    pub player: Option<u32>,
    pub build: String,
}

/// The most of a child's words that are kept.
const TEXT_MAX: u64 = 4096;
/// One attempt to connect: short, so that a child that ended is noticed.
const ATTEMPT: Duration = Duration::from_millis(300);

/// Connects to the player of `paths`; nobody there: starts `exe player` and connects to it.
pub fn start(paths: &SocketPaths, exe: &Path, env: &[(&str, &Path)], build: &str, limits: Limits) -> Outcome {
    let begun = Instant::now();
    let mut child: Option<Child> = None;
    let mut held_since: Option<Instant> = None;
    loop {
        match RemotePlayer::connect_checked(paths, build, ATTEMPT.max(Duration::from_secs(2)), limits.before_threads, limits.library) {
            Ok(player) => {
                reap(child);
                return Outcome::Player(player);
            }
            Err(Why::Refused { reason, protocol, build }) => return finish(child, Outcome::Refused(Refusal { reason, protocol, build })),
            Err(Why::Library { player, build }) => return finish(child, Outcome::Library(OtherLibrary { player, build })),
            // Nobody yet, a slow start, or an old player that is just ending: go on.
            Err(Why::NoPlayer | Why::Slow | Why::Closed | Why::Shutdown { .. }) => {}
            Err(other) => return finish(child, Outcome::Failed(other.text())),
        }
        if begun.elapsed() >= limits.total {
            return finish(child, Outcome::Failed("The player did not start in time".into()));
        }
        match child.as_mut().map(Child::try_wait) {
            None => match spawn(exe, env) {
                Ok(c) => child = Some(c),
                Err(why) => return Outcome::Failed(format!("The player could not be started: {why}")),
            },
            Some(Ok(None)) => std::thread::sleep(Duration::from_millis(50)),
            Some(Ok(Some(status))) => {
                let done = child.take();
                match status.code() {
                    // Somebody holds the profile. A player answers at the top of the loop; an old one
                    // that is just ending frees it soon; one that does not is a window of one process.
                    Some(super::process::EXIT_HELD) => {
                        if held_since.get_or_insert_with(Instant::now).elapsed() >= limits.held {
                            return Outcome::Held;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    Some(1) => return Outcome::Text(words(done)),
                    _ => return Outcome::Failed(format!("The player ended at once ({status})")),
                }
            }
            Some(Err(why)) => return finish(child, Outcome::Failed(why.to_string())),
        }
    }
}

fn spawn(exe: &Path, env: &[(&str, &Path)]) -> std::io::Result<Child> {
    let mut command = Command::new(exe);
    command.arg("player").stdin(Stdio::null()).stderr(Stdio::null()).stdout(Stdio::piped());
    for (key, value) in env {
        command.env(key, value);
    }
    // A window has settings of its own in XDG_CONFIG_HOME; the player takes the real ones.
    if let Some(real) = crate::overlay::real_config_base() {
        command.env("XDG_CONFIG_HOME", real);
    }
    command.spawn()
}

/// What a child that ended said, bounded and without control characters (but newlines).
fn words(child: Option<Child>) -> String {
    let mut text = String::new();
    if let Some(mut out) = child.and_then(|mut c| c.stdout.take()) {
        let mut bytes = Vec::new();
        let _ = out.by_ref().take(TEXT_MAX).read_to_end(&mut bytes);
        text = String::from_utf8_lossy(&bytes).chars().filter(|c| *c == '\n' || !c.is_control()).collect();
    }
    text.trim_end().to_string()
}

fn finish(child: Option<Child>, outcome: Outcome) -> Outcome {
    reap(child);
    outcome
}

/// A child still running is waited for by a thread of its own, so that it never stays a zombie.
fn reap(child: Option<Child>) {
    if let Some(mut c) = child {
        if !matches!(c.try_wait(), Ok(Some(_))) {
            std::thread::spawn(move || {
                let _ = c.wait();
            });
        }
    }
}

/// What `stop` did.
#[derive(Debug, PartialEq, Eq)]
pub enum Stopped {
    /// There was no player.
    Nobody,
    /// It saved and is gone.
    Gone,
    /// It was asked to and is still there after the time given.
    Still,
    /// It did not answer `Shutdown` in half of the time and was ended by SIGTERM to the process that holds its socket.
    Terminated,
    /// The socket is somebody else's or no process could be found.
    Failed(String),
}

/// The process on the other end of the socket (SO_PEERCRED), after the uid check. Linux only: the
/// other systems have other calls for it (and no `ucred`), so there it is an error and `stop` has
/// only the socket to go by.
#[cfg(target_os = "linux")]
pub fn peer_pid(paths: &SocketPaths) -> Result<i32, String> {
    let stream = connect(paths, Policy::current()).map_err(|e| format!("{e:?}"))?;
    if chilpa_remote::unix::peer_uid(&stream).map_err(|e| e.to_string())? != unsafe { libc::geteuid() } {
        return Err("the socket belongs to another user".into());
    }
    use std::os::fd::AsRawFd;
    let mut cred = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: a valid socket and a buffer of the size given.
    let r = unsafe { libc::getsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&mut cred as *mut libc::ucred).cast(), &mut len) };
    if r != 0 || cred.pid <= 0 {
        return Err("the process behind the socket is not known".into());
    }
    Ok(cred.pid)
}

/// The process behind the socket is not known on this system.
#[cfg(not(target_os = "linux"))]
pub fn peer_pid(_paths: &SocketPaths) -> Result<i32, String> {
    Err("the process behind the socket cannot be found on this system".into())
}

/// Ends the player and waits for it up to `wait`. It is sent `Shutdown` as the first message of a
/// connection, with no `Hello`: every version of the protocol takes that, so any version of this
/// window can end any version of the player, and the player always saves. If the socket is still
/// there after half of `wait`, the process behind it gets SIGTERM, which it also answers by saving.
pub fn stop(paths: &SocketPaths, _build: &str, wait: Duration) -> Stopped {
    let mut stream = match connect(paths, Policy::current()) {
        Ok(stream) => stream,
        Err(TransportError::NoPlayer) => return Stopped::Nobody,
        Err(other) => return Stopped::Failed(format!("{other:?}")),
    };
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let sent = chilpa_remote::write_frame(&mut stream, &chilpa_remote::Message::Shutdown { save: true }).is_ok();
    drop(stream);
    let half = wait / 2;
    if sent && wait_gone(paths, half) {
        return Stopped::Gone;
    }
    match peer_pid(paths) {
        Ok(pid) => {
            // SAFETY: a plain signal to the process that the kernel says holds the socket.
            if unsafe { libc::kill(pid, libc::SIGTERM) } != 0 {
                return Stopped::Failed("it could not be ended".into());
            }
            if wait_gone(paths, wait.saturating_sub(half)) { Stopped::Terminated } else { Stopped::Still }
        }
        // Gone while we looked: it was just slow.
        Err(_) if !player_runs(paths) => Stopped::Gone,
        Err(why) => if sent { Stopped::Still } else { Stopped::Failed(why) },
    }
}

/// Waits until nobody answers on the socket; false when the player is still there after `wait`.
pub fn wait_gone(paths: &SocketPaths, wait: Duration) -> bool {
    let until = Instant::now() + wait;
    while Instant::now() < until {
        if connect(paths, Policy::current()).is_err() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// Whether a player answers on the socket (it is not asked anything).
pub fn player_runs(paths: &SocketPaths) -> bool {
    connect(paths, Policy::current()).is_ok()
}

/// The profile of the player of this program.
pub fn paths() -> Result<SocketPaths, String> {
    SocketPaths::from_env(super::process::PROFILE).map_err(|why| chilpa_i18n::t_args("chiltuipa: no socket: {}", &[&why.to_string()]))
}

/// [`start`] with this program, as the window asks for it: the answer is a player or one sentence.
pub fn again() -> Result<RemotePlayer, String> {
    let exe = std::env::current_exe().map_err(|why| chilpa_i18n::t_args("chiltuipa: {}", &[&why.to_string()]))?;
    match start(&paths()?, &exe, &[], &super::identity().0, Limits::DEFAULT) {
        Outcome::Player(p) => Ok(p),
        other => Err(sentence(other)),
    }
}

/// `:restart`: saves and ends the player that runs, starts this program's own. The new one has the queue and the place; whether it plays is the window's to say.
pub fn restart() -> Result<RemotePlayer, String> {
    let exe = std::env::current_exe().map_err(|why| chilpa_i18n::t_args("chiltuipa: {}", &[&why.to_string()]))?;
    match replace(&paths()?, &exe, &[], &super::identity().0, Limits::DEFAULT) {
        Outcome::Player(p) => Ok(p),
        other => Err(sentence(other)),
    }
}

/// The text of an outcome that is not a player.
pub fn sentence(outcome: Outcome) -> String {
    match outcome {
        Outcome::Player(_) => String::new(),
        Outcome::Held => crate::overlay::already_running(),
        Outcome::Text(text) => text,
        // Full is no fault of a version: the player is fine and says so.
        Outcome::Refused(Refusal { reason: RefuseReason::Busy, .. }) => chilpa_i18n::t("The player has no place for another window now; close one or try again in a moment"),
        Outcome::Refused(_) => refused(),
        Outcome::Library(_) => chilpa_i18n::t("A player that works with another version of Chilpa's library is running. chiltuipa player --stop ends it."),
        Outcome::Failed(why) => chilpa_i18n::t_args("chiltuipa: {}", &[&why.to_string()]),
    }
}

/// A player of another version holds the socket.
pub fn refused() -> String {
    chilpa_i18n::t("A player of another version of chiltuipa is running. chiltuipa player --stop ends it.")
}
/// After the window has gone and music plays on.
pub fn plays_on() -> String {
    chilpa_i18n::t("The music plays on. chiltuipa opens the window again, chiltuipa player --stop ends it.")
}
/// The same when nothing plays at that moment.
pub fn stays() -> String {
    chilpa_i18n::t("The queue waits in the background. chiltuipa opens the window again, chiltuipa player --stop ends it.")
}
/// A window of the player does not choose the output at its start.
pub fn no_output() -> String {
    chilpa_i18n::t("chiltuipa: --output cannot be used with music that plays in the background: the player has its own output.")
}
/// The first words of a window of the player.
pub fn connected() -> String {
    chilpa_i18n::t("Connected to the player in the background; :q leaves it running, :qa ends it")
}
pub fn nothing_playing() -> String {
    chilpa_i18n::t("Nothing is playing in the background.")
}

/// What the plain terminal says before it asks about a player of another major version.
pub fn refusal_words(refusal: &Refusal, ours: &(String, chilpa_remote::Version)) -> String {
    format!(
        "A player of another version of chiltuipa is running: version {} (protocol {}.{}); this program is version {} (protocol {}.{}).\n\
         They cannot talk to each other. Ending the player saves its queue and its place; the music stops, and the new player has them when you start it.\n\
         End it and start this one? [y/N] ",
        refusal.build, refusal.protocol.major, refusal.protocol.minor, ours.0, ours.1.major, ours.1.minor
    )
}

/// What the plain terminal says before it asks about a player that works with another version of the library.
pub fn library_words(other: &OtherLibrary, own: u32) -> String {
    let theirs = match other.player {
        Some(number) => chilpa_i18n::t_args("works with version {} of Chilpa's library", &[&number.to_string()]),
        None => chilpa_i18n::t("does not say which version of Chilpa's library it works with"),
    };
    chilpa_i18n::t_args(
        "A player of build {} is running; it {}. This program works with version {}. Two programs of different library versions must not use one library, so the library is left alone while that player runs.\nEnding the player saves its queue and its place; the music stops, and the new player has them when you start it.\nEnd it and go on? [y/N] ",
        &[&other.build, &theirs, &own.to_string()],
    )
}

/// What `chiltuipa --upgrade-library` says when a player runs: the library is not upgraded under it.
pub fn upgrade_words() -> String {
    chilpa_i18n::t("A player is running in the background and has the library open. The library is not upgraded beside it.\nEnding the player saves its queue and its place; the music stops.\nEnd it and go on? [y/N] ")
}

/// Reads the answer: only a line that begins with y or Y is yes. Nothing, an error or end of input is no.
pub fn confirm(input: &mut impl std::io::BufRead) -> bool {
    let mut line = String::new();
    input.read_line(&mut line).is_ok() && matches!(line.trim_start().chars().next(), Some('y' | 'Y'))
}

/// The answer was yes: the old player is ended (it saves) and this program's own is started.
pub fn replace(paths: &SocketPaths, exe: &Path, env: &[(&str, &Path)], build: &str, limits: Limits) -> Outcome {
    match stop(paths, build, Duration::from_secs(8)) {
        Stopped::Nobody | Stopped::Gone | Stopped::Terminated => start(paths, exe, env, build, limits),
        Stopped::Still => Outcome::Failed("The player of the other version did not end in time".into()),
        Stopped::Failed(why) => Outcome::Failed(why),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_that_is_full_says_so_and_does_not_blame_a_version() {
        let refusal = |reason| Outcome::Refused(Refusal { reason, protocol: chilpa_remote::CURRENT, build: "x".into() });
        let full = sentence(refusal(RefuseReason::Busy));
        assert!(full.contains("no place") && !full.contains("--stop") && !full.contains("another version"), "{full}");
        assert_eq!(sentence(refusal(RefuseReason::Protocol)), refused(), "a version that does not fit still says that");
    }

    #[test]
    fn only_a_line_that_begins_with_y_is_yes() {
        for (text, yes) in [("y\n", true), ("Y\n", true), ("  yes\n", true), ("\n", false), ("n\n", false), ("no\n", false), ("", false), ("maybe\n", false)] {
            assert_eq!(confirm(&mut text.as_bytes()), yes, "{text:?}");
        }
        struct Broken;
        impl std::io::Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("no"))
            }
        }
        assert!(!confirm(&mut std::io::BufReader::new(Broken)), "an error is no");
    }

    #[test]
    fn the_question_names_both_versions_and_has_no_control_characters() {
        let refusal = Refusal { reason: RefuseReason::Protocol, protocol: chilpa_remote::Version { major: 2, minor: 1 }, build: "9.0.0".into() };
        let words = refusal_words(&refusal, &("1.0.0".to_string(), chilpa_remote::Version { major: 1, minor: 0 }));
        for part in ["9.0.0", "2.1", "1.0.0", "1.0", "[y/N]"] {
            assert!(words.contains(part), "{part} in {words}");
        }
        assert!(words.chars().all(|c| c == '\n' || !c.is_control()));
    }
}
