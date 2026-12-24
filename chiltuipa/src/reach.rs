//! Is a track's server answering right now? Asked when a track is played or
//! queued, because Chilpa checks its servers once a minute and so still says
//! "reachable" for a while after a server went away, and "unreachable" for a
//! while after it came back.
//!
//! The question is asked on a thread of its own, so keys stay live. Only the
//! server's display name, the label the user gave it, is ever shown. Its
//! address is used to connect and goes nowhere else.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

/// How long a server gets to accept a connection.
pub const WAIT: Duration = Duration::from_millis(1500);

/// What was asked, and what to do when the answer is yes.
pub struct Pending<A> {
    pub name: String,
    pub then: A,
    answer: Receiver<bool>,
}

/// The provider and instance of a track on a server (`remote:provider/instance/id`).
pub fn provider_of(path: &str) -> Option<(String, String)> {
    let rest = path.strip_prefix("remote:")?;
    let mut parts = rest.splitn(3, '/');
    let provider = parts.next().filter(|p| !p.is_empty())?;
    let instance = parts.next().filter(|p| !p.is_empty())?;
    parts.next().filter(|p| !p.is_empty())?;
    Some((provider.to_string(), instance.to_string()))
}

/// Host and port of a server's address, with the scheme's default port.
pub fn host_port(address: &str) -> Option<(String, u16)> {
    let (scheme, rest) = address.split_once("://").unwrap_or(("http", address));
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit('@').next()?;
    let default = if scheme.eq_ignore_ascii_case("https") { 443 } else { 80 };
    let (host, port) = if let Some(inner) = authority.strip_prefix('[') {
        let (host, tail) = inner.split_once(']')?;
        (host, tail.strip_prefix(':').and_then(|p| p.parse().ok()).unwrap_or(default))
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        (host, port.parse().ok()?)
    } else {
        (authority, default)
    };
    (!host.is_empty()).then(|| (host.to_string(), port))
}

/// True when something accepts a connection at `host:port` within `wait`.
pub fn answers(host: &str, port: u16, wait: Duration) -> bool {
    let Ok(found) = (host, port).to_socket_addrs() else { return false };
    found.into_iter().any(|addr| TcpStream::connect_timeout(&addr, wait).is_ok())
}

/// Starts the question on its own thread. `None` when the address cannot be read.
pub fn ask<A>(name: String, address: &str, then: A) -> Option<Pending<A>> {
    let (host, port) = host_port(address)?;
    let (tell, answer) = channel();
    std::thread::spawn(move || {
        let _ = tell.send(answers(&host, port, WAIT));
    });
    Some(Pending { name, then, answer })
}

impl<A> Pending<A> {
    /// `None` while the answer is not in; `Some(up)` once it is.
    pub fn poll(&self) -> Option<bool> {
        match self.answer.try_recv() {
            Ok(up) => Some(up),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(_) => Some(false),
        }
    }
}

/// What the user reads when the server does not answer.
pub fn down_notice(name: &str) -> String {
    format!("{name} does not answer; nothing was played or added")
}

use crate::app::App;

/// What waits for the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Again {
    Play,
    Queue,
}

impl App {
    /// True when the track may be played or queued now. False when the server
    /// is being asked first: the action then runs from [`App::reach_tick`], or
    /// the user is told the server does not answer.
    pub fn gate(&mut self, paths: &[String], again: Again) -> bool {
        if std::mem::take(&mut self.reached) {
            return true;
        }
        let Some((provider, _)) = paths.iter().find_map(|p| provider_of(p)) else { return true };
        let servers: Vec<_> = self.api.servers().into_iter().filter(|s| s.enabled && s.provider == provider).collect();
        // Two servers of one kind cannot be told apart from the path alone: Chilpa decides then.
        let [server] = servers.as_slice() else { return true };
        let cursor = self.page().cursor;
        match ask(server.name.clone(), &server.address, (again, cursor)) {
            Some(pending) => {
                self.notice = format!("Checking {}…", pending.name);
                self.reach = Some(pending);
                false
            }
            None => true,
        }
    }

    /// Collects the answer. True when something drawn changed.
    pub fn reach_tick(&mut self) -> bool {
        let Some(up) = self.reach.as_ref().and_then(|p| p.poll()) else { return false };
        let Some(pending) = self.reach.take() else { return false };
        if !up {
            self.notice = down_notice(&pending.name);
            return true;
        }
        self.notice.clear();
        let (again, cursor) = pending.then;
        // The user may have moved on while it was asked: then it is not what they meant.
        if self.page().cursor == cursor {
            self.reached = true;
            match again {
                Again::Play => self.list("play"),
                Again::Queue => self.list("queue"),
            }
            self.reached = false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn a_track_path_names_provider_and_instance() {
        assert_eq!(provider_of("remote:subsonic/abc/42"), Some(("subsonic".into(), "abc".into())));
        assert_eq!(provider_of("/music/a.flac"), None);
        assert_eq!(provider_of("remote:subsonic//42"), None);
        assert_eq!(provider_of("remote:subsonic/abc"), None);
    }

    #[test]
    fn an_address_gives_host_and_port() {
        assert_eq!(host_port("http://nas.example:4533/rest"), Some(("nas.example".into(), 4533)));
        assert_eq!(host_port("https://nas.example"), Some(("nas.example".into(), 443)));
        assert_eq!(host_port("http://u:p@nas.example/"), Some(("nas.example".into(), 80)));
        assert_eq!(host_port("http://[::1]:8096/x"), Some(("::1".into(), 8096)));
        assert_eq!(host_port("nas.example:9"), Some(("nas.example".into(), 9)));
        assert_eq!(host_port("http://"), None);
    }

    #[test]
    fn a_listener_answers_and_a_closed_port_does_not() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(answers("127.0.0.1", port, WAIT));
        drop(listener);
        assert!(!answers("127.0.0.1", port, WAIT));
    }

    #[test]
    fn the_answer_arrives_without_blocking() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let pending = ask("Music".into(), &format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port()), ()).unwrap();
        let start = std::time::Instant::now();
        let mut up = None;
        while up.is_none() && start.elapsed() < Duration::from_secs(5) {
            up = pending.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(up, Some(true));
    }

    #[test]
    fn the_message_has_the_name_and_nothing_else() {
        let said = down_notice("Home Navidrome");
        assert!(said.starts_with("Home Navidrome "));
        assert!(!said.contains("://") && !said.contains('/'));
    }
}
