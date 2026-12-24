//! The program in a tmux pane, and what /proc says of it. Shared by the
//! large-library and soak tests.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

/// A tmux server of its own, killed when this is dropped.
pub struct Pane {
    pub socket: PathBuf,
}

impl Pane {
    pub fn tmux(&self, args: &[&str]) -> Output {
        Command::new("tmux").arg("-S").arg(&self.socket).args(args).output().expect("tmux is needed for this test")
    }

    /// Keys one after the other. Escape has a pause after it: with a key in the
    /// same read, a terminal program takes the two for Alt and that key.
    pub fn keys(&self, keys: &[&str]) {
        for key in keys {
            assert!(self.tmux(&["send-keys", "-t", "chilpa", key]).status.success());
            if *key == "Escape" {
                std::thread::sleep(Duration::from_millis(150));
            }
        }
    }

    /// The same key `times` times, in one command.
    pub fn repeat(&self, times: usize, key: &str) {
        let times = times.to_string();
        assert!(self.tmux(&["send-keys", "-t", "chilpa", "-N", &times, key]).status.success());
    }

    pub fn screen(&self) -> String {
        String::from_utf8_lossy(&self.tmux(&["capture-pane", "-p", "-t", "chilpa"]).stdout).into_owned()
    }

    pub fn resize(&self, width: u32, height: u32) {
        assert!(self.tmux(&["resize-window", "-t", "chilpa", "-x", &width.to_string(), "-y", &height.to_string()]).status.success());
    }

    /// Waits for `word` on the screen; how long it took, or the screen that never had it.
    pub fn wait_for(&self, word: &str, limit: Duration, poll: Duration) -> Result<Duration, String> {
        let from = Instant::now();
        loop {
            let screen = self.screen();
            if screen.contains(word) {
                return Ok(from.elapsed());
            }
            if from.elapsed() > limit {
                return Err(format!("{word:?} never came:\n{screen}"));
            }
            std::thread::sleep(poll);
        }
    }

    /// Waits until the screen has not changed for `quiet`.
    pub fn wait_still(&self, quiet: Duration, limit: Duration) {
        let from = Instant::now();
        let (mut last, mut since) = (self.screen(), Instant::now());
        while since.elapsed() < quiet && from.elapsed() < limit {
            std::thread::sleep(Duration::from_millis(100));
            let now = self.screen();
            if now != last {
                (last, since) = (now, Instant::now());
            }
        }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        self.tmux(&["kill-server"]);
    }
}

/// The program built for these tests, or the one in `CHILTUIPA_BIN` (a test
/// built in a container and run outside it).
fn binary() -> String {
    std::env::var("CHILTUIPA_BIN").unwrap_or_else(|_| env!("CARGO_BIN_EXE_chiltuipa").to_string())
}

/// The program's command line in the pane: the process takes the shell's
/// place (`exec`) so that the pid written first is its own.
pub fn command(root: &Path, extra_env: &str, arguments: &str) -> String {
    format!(
        "echo $$ > {0}/pid; exec env -u DISPLAY -u WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS=unix:path=/dev/null CHILPA_DEV=1 CHILPA_CAPTURE_REALTIME=1 XDG_CONFIG_HOME={0}/config XDG_DATA_HOME={0}/data XDG_CACHE_HOME={0}/cache TMPDIR={0} {2} {1} {3} --log {0}/log",
        root.display(), binary(), extra_env, arguments
    )
}

pub fn start(root: &Path, extra_env: &str, arguments: &str, width: u32, height: u32) -> Pane {
    let pane = Pane { socket: root.join("tmux") };
    let started = pane.tmux(&["-f", "/dev/null", "new-session", "-d", "-s", "chilpa", "-x", &width.to_string(), "-y", &height.to_string(), &command(root, extra_env, arguments)]);
    assert!(started.status.success(), "{}", String::from_utf8_lossy(&started.stderr));
    pane
}

pub fn pid(root: &Path) -> u32 {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(pid) = std::fs::read_to_string(root.join("pid")).ok().and_then(|t| t.trim().parse().ok()) {
            return pid;
        }
        assert!(Instant::now() < until, "no pid");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A line of /proc/PID/status in kilobytes, such as "VmRSS" or "VmHWM".
pub fn status_kb(pid: u32, field: &str) -> Option<u64> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    text.lines().find_map(|l| l.strip_prefix(field)?.strip_prefix(':')?.split_whitespace().next()?.parse().ok())
}

pub fn fds(pid: u32) -> Option<usize> {
    Some(std::fs::read_dir(format!("/proc/{pid}/fd")).ok()?.count())
}

/// The time the process has used, in clock ticks.
pub fn cpu_ticks(pid: u32) -> Option<u64> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The command name may hold spaces; the fields count from after its bracket.
    let after = &text[text.rfind(')')? + 2..];
    let f: Vec<&str> = after.split_whitespace().collect();
    Some(f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?)
}

pub fn ticks_per_second() -> f64 {
    // SAFETY: sysconf has no preconditions.
    f64::from(unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as i32).max(1.0)
}

/// Whether the process still runs (a process waiting to be collected has no command line).
pub fn alive(pid: u32) -> bool {
    std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|line| !line.is_empty())
}

/// Limits from a file of `[section]` headings and `name = number` lines.
pub struct Limits(Vec<(String, f64)>);

impl Limits {
    pub fn load(file: &str, section: &str) -> Option<Limits> {
        let path = std::env::var_os("LIMITS_FILE").map(PathBuf::from).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/limits").join(file));
        let text = std::fs::read_to_string(path).ok()?;
        let mut inside = false;
        let mut found = Vec::new();
        for line in text.lines() {
            let line = line.split('#').next().unwrap().trim();
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                inside = name == section;
            } else if inside {
                if let Some((key, value)) = line.split_once('=') {
                    found.push((key.trim().to_string(), value.trim().parse().expect("a number")));
                }
            }
        }
        (!found.is_empty()).then_some(Limits(found))
    }

    pub fn get(&self, name: &str) -> Option<f64> {
        self.0.iter().find(|(k, _)| k == name).map(|(_, v)| *v)
    }
}
