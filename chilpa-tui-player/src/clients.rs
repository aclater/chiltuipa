//! The windows connected to the player: the list, the rate limit and the reader thread.
//!
//! Each client has one reader thread (it only reads frames and hands them to the command loop
//! through a bounded channel, so a client that floods slows nobody but itself) and, once it has
//! said `Hello` in a version that works, one [`ClientWriter`] thread. The command loop owns the
//! list and is the only one that changes it.

use std::collections::HashMap;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::SyncSender;
use std::time::{Duration, Instant};

use chilpa_remote::writer::{ClientWriter, Closed};
use chilpa_remote::{read_frame, Message};

/// How long a connection may stay silent before it says `Hello`.
pub const HELLO_TIMEOUT: Duration = Duration::from_secs(5);

/// Why a client's reader ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gone {
    /// The client closed the connection.
    Closed,
    /// It sent something that is not a message, or something other than `Hello` first, or was
    /// silent too long before `Hello`.
    Rubbish,
}

/// What reaches the command loop.
pub(crate) enum Event {
    Accepted(UnixStream),
    Frame(u64, Box<Message>),
    Gone(u64, Gone),
    Stop { save: bool },
}

/// A token bucket: `per_second` commands a second, and a burst of as many. Whole numbers only
/// (thousandths of a token), so there is nothing to round.
#[derive(Clone, Copy, Debug)]
pub struct RateLimit {
    per_second: u64,
    milli_tokens: u64,
    last: Instant,
}

impl RateLimit {
    pub fn new(per_second: u32, now: Instant) -> RateLimit {
        let per_second = u64::from(per_second);
        RateLimit { per_second, milli_tokens: per_second * 1000, last: now }
    }

    /// Whether one more command is allowed at `now`.
    pub fn allow(&mut self, now: Instant) -> bool {
        let ms = u64::try_from(now.saturating_duration_since(self.last).as_millis()).unwrap_or(u64::MAX);
        self.last = self.last.max(now);
        self.milli_tokens = self.milli_tokens.saturating_add(ms.saturating_mul(self.per_second)).min(self.per_second * 1000);
        if self.milli_tokens >= 1000 {
            self.milli_tokens -= 1000;
            true
        } else {
            false
        }
    }
}

/// Where a client is in its life.
pub(crate) enum Phase {
    /// Connected, `Hello` not answered yet.
    Pending,
    Welcomed { writer: ClientWriter, subscribed: bool },
}

pub(crate) struct Client {
    pub phase: Phase,
    /// The loop's own handle on the connection, to close it.
    pub stream: UnixStream,
    pub limit: RateLimit,
}

impl Client {
    /// Queues a message for a welcomed client. `Err` means it is gone.
    pub fn send(&self, msg: Message) -> Result<(), Closed> {
        match &self.phase {
            Phase::Welcomed { writer, .. } => writer.send(msg).map(|_| ()),
            Phase::Pending => Ok(()),
        }
    }

    pub fn subscribed(&self) -> bool {
        matches!(self.phase, Phase::Welcomed { subscribed: true, .. })
    }
}

/// The connected clients, at most `max`.
pub(crate) struct Clients {
    map: HashMap<u64, Client>,
    next_id: u64,
    max: usize,
}

impl Clients {
    pub fn new(max: usize) -> Clients {
        Clients { map: HashMap::new(), next_id: 1, max }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Client> {
        self.map.get_mut(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&u64, &Client)> {
        self.map.iter()
    }

    /// Takes a new connection in, or gives it back when the limit is reached. The reader thread
    /// is started; it ends by itself when the connection is closed.
    pub fn add(&mut self, stream: UnixStream, per_second: u32, hello_within: Duration, tx: SyncSender<Event>) -> Result<u64, UnixStream> {
        if self.map.len() >= self.max {
            return Err(stream);
        }
        let Ok(read_half) = stream.try_clone() else { return Err(stream) };
        let id = self.next_id;
        self.next_id += 1;
        let spawned = std::thread::Builder::new().name("player-reader".into()).spawn(move || read_loop(id, read_half, hello_within, &tx));
        if spawned.is_err() {
            return Err(stream);
        }
        self.map.insert(id, Client { phase: Phase::Pending, stream, limit: RateLimit::new(per_second, Instant::now()) });
        Ok(id)
    }

    /// Drops a client: its writer thread ends and the connection is shut.
    pub fn remove(&mut self, id: u64) {
        if let Some(c) = self.map.remove(&id) {
            let _ = c.stream.shutdown(std::net::Shutdown::Both);
        }
    }

    /// Takes every client out, for the end of the host.
    pub fn drain(&mut self) -> Vec<Client> {
        self.map.drain().map(|(_, c)| c).collect()
    }
}

/// Reads with one deadline for everything, so a peer that sends a byte now and then does not
/// hold a place for ever.
struct Until<'a> {
    stream: &'a UnixStream,
    by: Instant,
}

impl std::io::Read for Until<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.by.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        (&mut &*self.stream).read(buf)
    }
}

/// Reads frames and passes them on. The first must be `Hello` (or `Shutdown`, which ends the player from any version) and come within [`HELLO_TIMEOUT`] (or the host's own limit).
fn read_loop(id: u64, mut stream: UnixStream, hello_within: Duration, tx: &SyncSender<Event>) {
    let by = Instant::now() + hello_within;
    let mut greeted = false;
    let end = loop {
        let read = if greeted { read_frame(&mut stream) } else { read_frame(&mut Until { stream: &stream, by }) };
        match read {
            Ok(Some(msg)) => {
                if !greeted {
                    if !matches!(msg, Message::Hello { .. } | Message::Shutdown { .. }) {
                        break Gone::Rubbish;
                    }
                    greeted = true;
                    let _ = stream.set_read_timeout(None);
                }
                if tx.send(Event::Frame(id, Box::new(msg))).is_err() {
                    return;
                }
            }
            Ok(None) => break Gone::Closed,
            Err(_) => break Gone::Rubbish,
        }
    };
    let _ = tx.send(Event::Gone(id, end));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_allows_a_burst_then_the_rate() {
        let t = Instant::now();
        let mut r = RateLimit::new(200, t);
        let burst = (0..400).filter(|_| r.allow(t)).count();
        assert_eq!(burst, 200);
        // 100 ms later 20 more tokens have come.
        let later = t + Duration::from_millis(100);
        assert_eq!((0..400).filter(|_| r.allow(later)).count(), 20);
        // A long pause does not store more than a burst.
        let much_later = t + Duration::from_secs(60);
        assert_eq!((0..400).filter(|_| r.allow(much_later)).count(), 200);
    }

    #[test]
    fn a_clock_that_goes_back_gives_nothing_new() {
        let t = Instant::now() + Duration::from_secs(10);
        let mut r = RateLimit::new(10, t);
        assert_eq!((0..20).filter(|_| r.allow(t)).count(), 10);
        assert!(!r.allow(t - Duration::from_secs(5)));
    }
}
