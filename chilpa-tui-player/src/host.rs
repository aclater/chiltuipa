//! The player host: one process that owns sound and queue, with windows as clients on the Unix
//! socket of `chilpa-remote`.
//!
//! # One loop
//!
//! A single command loop thread owns the engine and the state model. Windows' frames reach it
//! through one bounded channel (one reader thread per client puts them there), so commands are
//! taken in the order they arrive. For each command the loop
//!
//! 1. asks the engine how it looks now and tells the windows the difference (the engine moves on
//!    by itself, so the model may be a moment old),
//! 2. checks the ids the command names against the model: an entry that is gone, or a `Next` for
//!    an entry that is no longer current, answers `Stale` and does nothing. Two windows that both
//!    press Next on the same entry move on once, because the second finds the entry no longer current,
//! 3. calls the engine, observes again, and sends the changes to every subscribed client, and then
//!    the answer to the one who asked, so its own copy has the changes when `Done` arrives.
//!
//! # Sleeping
//!
//! The loop waits on the channel with a timeout and never polls: the engine is asked every
//! 250 ms while something plays and at most once a second otherwise, and the quiet-period timer
//! (`idle`) tells how long it may sleep at most. Accepting connections is a thread of its own
//! that waits in `poll` on the socket and a wake pipe; at the end the loop saves first and then writes to the pipe, so a socket path that is gone (a logout clears the runtime directory) cannot hold the end up. An accept error never ends the host: it is logged once and tried again after a growing pause (100 ms to 5 s).
//!
//! # Limits
//!
//! 16 clients (a 17th is told `Refused` and closed), 200 commands a second for each client
//! (`RateLimited` beyond), and a client that sends something that is not a message is closed
//! while the host goes on. A client that does not read is the writer's problem (`chilpa-remote`'s
//! `writer`): it gets a fresh snapshot or is cut off, and never slows another.
//!
//! # Not yet
//!
//! `Query`, `Cover`, `AddLocal` and `SetOutput` answer `unsupported`. Topics are accepted and
//! ignored: a subscribed client gets everything.

use std::io;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use chilpa_remote::convert::{self, SnapshotMessages};
use chilpa_remote::state::{ItemId, Mode, Model, Op, Snapshot, State, MAX_ENQUEUE};
use chilpa_remote::unix::{Listener, TransportError};
use chilpa_remote::writer::{ClientWriter, SnapshotFn};
use chilpa_remote::{write_frame, Cmd, CmdResult, Code, Message, RefuseReason, CURRENT};

use crate::clients::{Client, Clients, Event, Gone, Phase};
use crate::engine::{Engine, EngineError, EnqueueAt, PlayerCmd, QueueCmd};
use crate::idle::Quiet;

/// Most windows at once.
pub const MAX_CLIENTS: usize = 16;
/// Most commands a second from one window.
pub const COMMANDS_PER_SECOND: u32 = 200;
/// How often the engine is asked while something plays.
pub const POLL_PLAYING: Duration = Duration::from_millis(250);
/// How often the engine is asked at most otherwise.
pub const POLL_IDLE: Duration = Duration::from_secs(1);
/// Frames waiting for the command loop.
const INBOX: usize = 1024;

/// How the host is set up.
#[derive(Clone, Debug)]
pub struct Config {
    /// The version of the program, for `Welcome` and `Refused`.
    pub build: String,
    /// A number that is different for each run of the player (`Welcome.player_run`).
    pub player_run: u64,
    /// The host ends after this long with no window and nothing playing; zero is never.
    pub quiet: Duration,
    pub max_clients: usize,
    pub commands_per_second: u32,
    pub poll_playing: Duration,
    pub poll_idle: Duration,
}

impl Config {
    pub fn new(build: impl Into<String>, player_run: u64) -> Config {
        Config {
            build: build.into(),
            player_run,
            quiet: Duration::ZERO,
            max_clients: MAX_CLIENTS,
            commands_per_second: COMMANDS_PER_SECOND,
            poll_playing: POLL_PLAYING,
            poll_idle: POLL_IDLE,
        }
    }
}

/// Why the host ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    /// A window sent `Shutdown`, or [`HostHandle::shutdown`] was called.
    Requested,
    /// The quiet period ran out.
    Quiet,
    /// The loop thread died by a panic (a bug); nothing was saved.
    LoopFailed,
}

/// How it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostEnd {
    pub reason: EndReason,
    /// The engine was asked to save and said it could not.
    pub save_failed: bool,
}

/// Why the host could not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostError {
    /// A thread could not be started (the error kind only).
    Thread(io::ErrorKind),
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HostError::Thread(k) => write!(f, "could not start a thread: {k}"),
        }
    }
}

impl std::error::Error for HostError {}

type Published = Arc<Mutex<Arc<Snapshot>>>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// A running host.
pub struct Host {
    handle: HostHandle,
    thread: JoinHandle<HostEnd>,
}

/// A way to ask the host something from another thread; cheap to clone.
#[derive(Clone)]
pub struct HostHandle {
    tx: SyncSender<Event>,
    published: Published,
}

impl HostHandle {
    /// Asks the host to end (saving through the engine if `save`). Does nothing if it has ended.
    pub fn shutdown(&self, save: bool) {
        let _ = self.tx.send(Event::Stop { save });
    }

    /// A copy of the state windows see, as of the last change.
    pub fn model(&self) -> Model {
        lock(&self.published).model().clone()
    }
}

impl Host {
    /// Starts the host on a bound socket. The caller holds the profile lock (it was needed to
    /// bind) for as long as the host runs.
    pub fn start<E: Engine>(listener: Listener, engine: E, config: Config) -> Result<Host, HostError> {
        let pipe = chilpa_remote::unix::Waker::new().map_err(|e| HostError::Thread(e.kind()))?;
        Host::start_with(SocketSource { listener, pipe: Arc::new(pipe) }, engine, config)
    }

    /// Starts the host on any source of connections (a test injects faults through it).
    pub fn start_with<A: AcceptSource, E: Engine>(source: A, engine: E, config: Config) -> Result<Host, HostError> {
        let (tx, rx) = sync_channel(INBOX);
        let state = State::new(config.player_run);
        let published: Published = Arc::new(Mutex::new(Arc::new(state.snapshot())));
        let waker = source.waker();
        let accept_tx = tx.clone();
        let stopping = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let accept_stop = Arc::clone(&stopping);
        let accept = std::thread::Builder::new()
            .name("player-accept".into())
            .spawn(move || accept_loop(source, &accept_tx, &accept_stop))
            .map_err(|e| HostError::Thread(e.kind()))?;
        let core = Core {
            engine,
            state,
            clients: Clients::new(config.max_clients),
            published: Arc::clone(&published),
            quiet: Quiet::new(config.quiet),
            cfg: config,
            rx,
            tx: tx.clone(),
            last_sync: Instant::now(),
            fast_until: None,
        };
        let thread = std::thread::Builder::new()
            .name("player-loop".into())
            .spawn(move || core.run(accept, &stopping, &*waker))
            .map_err(|e| HostError::Thread(e.kind()))?;
        Ok(Host { handle: HostHandle { tx, published }, thread })
    }

    /// Whether the host has ended (the socket is gone or going).
    pub fn has_ended(&self) -> bool {
        self.thread.is_finished()
    }

    pub fn handle(&self) -> HostHandle {
        self.handle.clone()
    }

    /// Waits until the host has ended and the socket is gone.
    pub fn wait(self) -> HostEnd {
        self.thread.join().unwrap_or(HostEnd { reason: EndReason::LoopFailed, save_failed: true })
    }
}

/// Where new connections come from. The socket is the real one; a test puts its own in.
pub trait AcceptSource: Send + 'static {
    /// Waits for the next connection. `Ok(None)` means the waker was used: stop.
    fn accept(&mut self) -> Result<Option<UnixStream>, TransportError>;
    /// A function that makes a waiting or later [`AcceptSource::accept`] return `Ok(None)`. It
    /// may be called from any thread, never blocks and must not need the socket path (the file
    /// may be gone: a logout clears the runtime directory).
    fn waker(&self) -> Waker;
}

/// What [`AcceptSource::waker`] gives.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

struct SocketSource {
    listener: Listener,
    pipe: Arc<chilpa_remote::unix::Waker>,
}

impl AcceptSource for SocketSource {
    fn accept(&mut self) -> Result<Option<UnixStream>, TransportError> {
        self.listener.accept_or_wake(&self.pipe)
    }

    fn waker(&self) -> Waker {
        let pipe = Arc::clone(&self.pipe);
        Arc::new(move || pipe.wake())
    }
}

/// How long after a command that starts playing the engine is asked every `poll_playing`.
const START_WATCH: Duration = Duration::from_secs(3);

/// First pause after an accept error, and the longest.
const ACCEPT_BACKOFF_MIN: Duration = Duration::from_millis(100);
const ACCEPT_BACKOFF_MAX: Duration = Duration::from_secs(5);
/// How long the end waits for the accept thread (it is woken, so this is only a bound).
const ACCEPT_JOIN: Duration = Duration::from_secs(2);
/// How long the end takes at most to say goodbye to all windows, and the least each one gets.
const FAREWELL: Duration = Duration::from_secs(1);
const FAREWELL_LEAST: Duration = Duration::from_millis(50);

/// Accepts until woken. No error ends it or the host: a stranger or an interrupted call is
/// ignored, anything else (no free descriptors, no memory, a broken socket) is logged once,
/// then it waits 100 ms, doubling to 5 s, and tries again, so the music plays on and new
/// windows come back as soon as the cause is gone. Ends (and so removes the socket) when
/// it returns.
fn accept_loop<A: AcceptSource>(mut source: A, tx: &SyncSender<Event>, stopping: &std::sync::atomic::AtomicBool) {
    use std::sync::atomic::Ordering;
    let mut pause = ACCEPT_BACKOFF_MIN;
    let mut logged = false;
    while !stopping.load(Ordering::Acquire) {
        match source.accept() {
            Ok(Some(stream)) => {
                pause = ACCEPT_BACKOFF_MIN;
                if stopping.load(Ordering::Acquire) || tx.send(Event::Accepted(stream)).is_err() {
                    return;
                }
            }
            Ok(None) => return,
            // A stranger was closed on; carry on.
            Err(TransportError::WrongPeer) => {}
            Err(TransportError::Io(io::ErrorKind::Interrupted | io::ErrorKind::ConnectionAborted)) => {}
            Err(e) => {
                if !logged {
                    logged = true;
                    eprintln!("player: accepting a window failed ({e}); the music goes on, trying again");
                }
                // In short slices, so that the end does not wait for a long pause.
                let until = Instant::now() + pause;
                while Instant::now() < until && !stopping.load(Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(20).min(until.saturating_duration_since(Instant::now())));
                }
                pause = (pause * 2).min(ACCEPT_BACKOFF_MAX);
            }
        }
    }
}

struct Core<E> {
    engine: E,
    state: State,
    clients: Clients,
    published: Published,
    quiet: Quiet,
    cfg: Config,
    rx: Receiver<Event>,
    tx: SyncSender<Event>,
    last_sync: Instant,
    /// After a command that starts playing the engine is asked every `poll_playing` until this
    /// time, also while it still says stopped (a track takes a moment to start).
    fast_until: Option<Instant>,
}

impl<E: Engine> Core<E> {
    fn run(mut self, accept: JoinHandle<()>, stopping: &std::sync::atomic::AtomicBool, wake: &(dyn Fn() + Send + Sync)) -> HostEnd {
        self.sync();
        let (reason, save) = loop {
            let now = Instant::now();
            let mut wait = self.next_poll().saturating_duration_since(now);
            if let Some(d) = self.quiet.deadline() {
                wait = wait.min(d.saturating_duration_since(now));
            }
            match self.rx.recv_timeout(wait) {
                Ok(ev) => {
                    if let Some(end) = self.handle(ev) {
                        break end;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break (EndReason::Requested, true),
            }
            let now = Instant::now();
            if now >= self.next_poll() {
                self.sync();
            }
            let busy = self.clients.len() > 0 || self.playing();
            if self.quiet.update(now, busy) {
                break (EndReason::Quiet, true);
            }
        };
        // Save first: nothing below may keep the player from writing the queue down.
        let save_failed = save && self.engine.save().is_err();
        // No new window from here: the accept thread is woken (not through the socket path,
        // which may be gone), ends and takes the socket with it. The wait has a bound.
        stopping.store(true, std::sync::atomic::Ordering::Release);
        wake();
        let until = Instant::now() + ACCEPT_JOIN;
        while !accept.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        if accept.is_finished() {
            let _ = accept.join();
        }
        // One bound for all windows together, so sixteen that do not read cannot add up; each
        // still gets a moment, or the first one stuck would cost the others their farewell.
        let until = Instant::now() + FAREWELL;
        for c in self.clients.drain() {
            if let Phase::Welcomed { writer, .. } = c.phase {
                let _ = writer.send(Message::Shutdown { save });
                writer.finish_within(until.saturating_duration_since(Instant::now()).max(FAREWELL_LEAST));
            }
            let _ = c.stream.shutdown(std::net::Shutdown::Both);
        }
        HostEnd { reason, save_failed }
    }

    fn playing(&self) -> bool {
        self.state.model().transport.mode == Mode::Playing
    }

    fn next_poll(&self) -> Instant {
        let fast = self.playing() || self.fast_until.is_some_and(|t| self.last_sync < t);
        self.last_sync + if fast { self.cfg.poll_playing } else { self.cfg.poll_idle }
    }

    /// Looks at the engine and tells everybody what changed.
    fn sync(&mut self) {
        let now = Instant::now();
        self.last_sync = now;
        let observed = self.engine.observe();
        let mut events = self.state.observe(&observed, now);
        let rev = self.engine.library_rev();
        events.extend(self.state.apply(Op::LibraryChanged { rev }).events);
        if events.is_empty() {
            return;
        }
        // The copy a snapshot is cut from is updated first, so a snapshot built after a dropped
        // queue holds what the dropped frames said.
        *lock(&self.published) = Arc::new(self.state.snapshot());
        // A change that cannot be put on the wire is never skipped (that would leave a gap in
        // `seq`): every window gets a fresh snapshot, cut from the copy updated above, instead.
        let msgs = events_to_wire(&events, self.state.model());
        let mut dead = Vec::new();
        for (id, c) in self.clients.iter() {
            if !c.subscribed() {
                continue;
            }
            let failed = match (&msgs, &c.phase) {
                (Some(msgs), _) => msgs.iter().any(|m| c.send(m.clone()).is_err()),
                (None, Phase::Welcomed { writer, .. }) => writer.request_snapshot().is_err(),
                (None, Phase::Pending) => false,
            };
            if failed {
                dead.push(*id);
            }
        }
        for id in dead {
            self.clients.remove(id);
        }
    }

    /// Returns the way out if this event ends the host.
    fn handle(&mut self, ev: Event) -> Option<(EndReason, bool)> {
        match ev {
            Event::Accepted(stream) => self.accept(stream),
            Event::Gone(id, why) => {
                let _: Gone = why;
                self.clients.remove(id);
            }
            Event::Frame(id, msg) => return self.frame(id, *msg),
            Event::Stop { save } => return Some((EndReason::Requested, save)),
        }
        None
    }

    fn accept(&mut self, stream: UnixStream) {
        if let Err(stream) = self.clients.add(stream, self.cfg.commands_per_second, self.tx.clone()) {
            self.refuse(stream, RefuseReason::Other);
        }
    }

    /// Says `Refused` to a connection that has no writer yet, and closes it. A fresh socket has
    /// room for one small frame, so this does not wait on the peer.
    fn refuse(&self, mut stream: UnixStream, reason: RefuseReason) {
        let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
        let msg = Message::Refused { reason, player_protocol: CURRENT, player_build: self.cfg.build.clone() };
        let _ = write_frame(&mut stream, &msg);
        let _ = stream.shutdown(std::net::Shutdown::Both);
    }

    fn frame(&mut self, id: u64, msg: Message) -> Option<(EndReason, bool)> {
        let welcomed = matches!(self.clients.get_mut(id)?.phase, Phase::Welcomed { .. });
        match (welcomed, msg) {
            (false, Message::Hello { protocol, .. }) => self.hello(id, protocol),
            (true, Message::Subscribe { .. }) => {
                if let Some(Client { phase: Phase::Welcomed { writer, subscribed }, .. }) = self.clients.get_mut(id) {
                    *subscribed = true;
                    if writer.request_snapshot().is_err() {
                        self.clients.remove(id);
                    }
                }
            }
            (true, Message::Command { req, cmd }) => {
                let allowed = self.clients.get_mut(id).is_some_and(|c| c.limit.allow(Instant::now()));
                let result = if allowed { self.command(cmd) } else { CmdResult::Err { code: Code::RateLimited, args: Vec::new() } };
                if let Some(c) = self.clients.get_mut(id) {
                    if c.send(Message::Done { req, result }).is_err() {
                        self.clients.remove(id);
                    }
                }
            }
            (true, Message::Shutdown { save }) => return Some((EndReason::Requested, save)),
            // A message of a newer version: ignored.
            (_, Message::Unknown) => {}
            // Anything else is not what a window says at this point.
            _ => self.clients.remove(id),
        }
        None
    }

    fn hello(&mut self, id: u64, theirs: chilpa_remote::Version) {
        match CURRENT.negotiate(theirs) {
            Err(_) => {
                if let Some(c) = self.clients.get_mut(id) {
                    if let Ok(s) = c.stream.try_clone() {
                        self.refuse(s, RefuseReason::Protocol);
                    }
                }
                self.clients.remove(id);
            }
            Ok(version) => {
                let published = Arc::clone(&self.published);
                let snapshot: Arc<SnapshotFn> = Arc::new(move || {
                    let snap = lock(&published).clone();
                    Box::new(SnapshotMessages::new(snap))
                });
                let welcome = Message::Welcome { protocol: version, build: self.cfg.build.clone(), player_run: self.cfg.player_run };
                let Some(c) = self.clients.get_mut(id) else { return };
                let writer = c.stream.try_clone().and_then(|s| ClientWriter::spawn(s, snapshot));
                match writer {
                    Ok(writer) if writer.send(welcome).is_ok() => c.phase = Phase::Welcomed { writer, subscribed: false },
                    _ => self.clients.remove(id),
                }
            }
        }
    }

    /// Does one command of a window and returns the answer.
    fn command(&mut self, cmd: Cmd) -> CmdResult {
        // The engine moves on by itself: look first, so that the ids are checked against how
        // things are now and not a moment ago.
        self.sync();
        let starts = matches!(cmd, Cmd::Play | Cmd::Toggle | Cmd::Next { .. } | Cmd::Previous { .. } | Cmd::PlayFrom { .. });
        let result = self.run_command(cmd);
        if result == CmdResult::Ok {
            if starts {
                self.fast_until = Some(Instant::now() + START_WATCH);
            }
            self.sync();
        }
        result
    }

    fn run_command(&mut self, cmd: Cmd) -> CmdResult {
        let bad = || CmdResult::Err { code: Code::BadRequest, args: Vec::new() };
        let m = self.state.model();
        let index = |id: u64| m.index_of(ItemId(id));
        let current_is = |id: u64| m.current == Some(ItemId(id));
        let player = |e: &mut E, c: PlayerCmd| answer(e.player(c));
        match cmd {
            Cmd::Play => player(&mut self.engine, PlayerCmd::Play),
            Cmd::Pause => player(&mut self.engine, PlayerCmd::Pause),
            Cmd::Toggle => player(&mut self.engine, PlayerCmd::Toggle),
            Cmd::Stop => player(&mut self.engine, PlayerCmd::Stop),
            Cmd::Next { from } if !current_is(from) => CmdResult::Stale,
            Cmd::Next { .. } => player(&mut self.engine, PlayerCmd::Next),
            Cmd::Previous { from } if !current_is(from) => CmdResult::Stale,
            Cmd::Previous { .. } => player(&mut self.engine, PlayerCmd::Previous),
            Cmd::Seek { item, .. } | Cmd::SeekBy { item, .. } if !current_is(item) => CmdResult::Stale,
            Cmd::Seek { to_ms, .. } => player(&mut self.engine, PlayerCmd::Seek { to_ms }),
            Cmd::SeekBy { by_ms, .. } => player(&mut self.engine, PlayerCmd::SeekBy { by_ms }),
            Cmd::SetVolume { volume } => match convert::volume_from_wire(volume) {
                Ok(v) => player(&mut self.engine, PlayerCmd::SetVolume(v)),
                Err(_) => bad(),
            },
            Cmd::Shuffle { on } => player(&mut self.engine, PlayerCmd::Shuffle(on)),
            Cmd::Repeat { mode: chilpa_remote::RepeatMode::Unknown } => unsupported(),
            Cmd::Repeat { mode } => player(&mut self.engine, PlayerCmd::Repeat(mode)),
            Cmd::Enqueue { tracks, at } => {
                if tracks.is_empty() || tracks.len() > MAX_ENQUEUE {
                    return bad();
                }
                let Ok(tracks) = tracks.iter().map(|t| t.parse::<u64>()).collect::<Result<Vec<_>, _>>() else { return bad() };
                let at = match at {
                    chilpa_remote::At::Next => EnqueueAt::Next,
                    chilpa_remote::At::Later => EnqueueAt::Later,
                    chilpa_remote::At::After { id } => match index(id) {
                        Some(i) => EnqueueAt::After(i),
                        None => return CmdResult::Stale,
                    },
                    chilpa_remote::At::Unknown => return unsupported(),
                };
                answer(self.engine.queue(QueueCmd::Enqueue { tracks, at }))
            }
            Cmd::PlayFrom { id } => match index(id) {
                Some(i) => answer(self.engine.queue(QueueCmd::PlayIndex(i))),
                None => CmdResult::Stale,
            },
            Cmd::Remove { ids } => {
                let mut at: Vec<usize> = ids.iter().filter_map(|id| index(*id)).collect();
                at.sort_unstable();
                at.dedup();
                if at.is_empty() {
                    return CmdResult::Stale;
                }
                answer(self.engine.queue(QueueCmd::Remove(at)))
            }
            Cmd::Move { id, after } => {
                if after == Some(id) {
                    return bad();
                }
                let (Some(from), after) = (index(id), after.map(index)) else { return CmdResult::Stale };
                if after == Some(None) {
                    return CmdResult::Stale;
                }
                answer(self.engine.queue(QueueCmd::Move { from, after: after.flatten() }))
            }
            Cmd::Clear => answer(self.engine.queue(QueueCmd::Clear)),
            // Not in the first version.
            Cmd::Query { .. } | Cmd::Cover { .. } | Cmd::AddLocal { .. } | Cmd::SetOutput { .. } | Cmd::Unknown => unsupported(),
        }
    }
}

fn unsupported() -> CmdResult {
    CmdResult::Err { code: Code::Unsupported, args: Vec::new() }
}

fn answer(r: Result<(), EngineError>) -> CmdResult {
    match r {
        Ok(()) => CmdResult::Ok,
        Err(EngineError::Unsupported) => unsupported(),
        Err(EngineError::Failed) => CmdResult::Err { code: Code::Internal, args: Vec::new() },
    }
}


/// The messages for these events, or `None` if one cannot be put on the wire.
fn events_to_wire(events: &[chilpa_remote::state::Event], model: &Model) -> Option<Vec<Message>> {
    events.iter().map(|e| convert::event_to_wire(e, model).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chilpa_remote::state::{Change, Event, NowPlaying};

    #[test]
    fn a_change_that_cannot_go_on_the_wire_is_reported_not_skipped() {
        let model = State::new(1).model().clone();
        let good = Event { seq: 1, change: Change::Volume(5) };
        // Now playing an entry that is not in the queue.
        let bad = Event {
            seq: 2,
            change: Change::NowPlaying(Some(NowPlaying { item: ItemId(9), title: "t".into(), artist: "a".into(), album: "b".into(), duration_ms: 1 })),
        };
        assert!(events_to_wire(std::slice::from_ref(&good), &model).is_some());
        assert!(events_to_wire(&[good, bad], &model).is_none());
    }
}
