//! The per-client writer: chunked snapshots built on its own thread, a client that leaves in
//! the middle of one, and a client that does not read.
#![cfg(unix)]

mod common;

use std::os::unix::net::UnixStream;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chilpa_remote::writer::*;
use chilpa_remote::*;
use common::*;
use proptest::prelude::*;

fn begin(seq: u64, queue_len: u64) -> Message {
    Message::SnapshotBegin {
        seq,
        now_playing: None,
        transport: transport(),
        volume: 500,
        outputs: vec![],
        library_rev: 1,
        queue_len,
        current: None,
        shuffle: false,
        repeat: RepeatMode::Off,
    }
}

/// A snapshot function over `n` queue entries at sequence `seq`, and the thread it ran on.
fn source(n: u64, seq: Arc<AtomicU64>, threads: Arc<Mutex<Vec<std::thread::ThreadId>>>) -> Arc<SnapshotFn> {
    Arc::new(move || {
        threads.lock().unwrap().push(std::thread::current().id());
        let items: Vec<QueueItem> = (0..n).map(item).collect();
        let first = begin(seq.load(Ordering::SeqCst), n);
        let chunks: Vec<Message> = queue_chunks(&items).collect();
        Box::new(std::iter::once(first).chain(chunks).chain(std::iter::once(Message::SnapshotEnd)))
    })
}

fn read_all(s: &mut UnixStream, timeout: Duration) -> Vec<Message> {
    s.set_read_timeout(Some(timeout)).unwrap();
    let mut out = Vec::new();
    while let Ok(Some(m)) = read_frame(s) {
        out.push(m);
    }
    out
}

fn change(seq: u64) -> Message {
    Message::Change { seq, change: Change::Volume { volume: (seq % 1000) as u16 } }
}

#[test]
fn a_snapshot_goes_out_in_chunks_after_what_was_queued_before_it() {
    let (a, mut b) = UnixStream::pair().unwrap();
    let threads = Arc::new(Mutex::new(Vec::new()));
    let w = ClientWriter::spawn(a, source(2500, Arc::new(AtomicU64::new(7)), threads.clone())).unwrap();
    w.send(Message::Welcome { protocol: CURRENT, build: "t".into(), player_run: 1 }).unwrap();
    w.request_snapshot().unwrap();
    w.send(change(8)).unwrap();
    let reader = std::thread::spawn(move || read_all(&mut b, Duration::from_secs(5)));
    w.finish();
    let got = reader.join().unwrap();
    assert!(matches!(got[0], Message::Welcome { .. }));
    assert!(matches!(got[1], Message::SnapshotBegin { seq: 7, queue_len: 2500, .. }));
    let sizes: Vec<usize> = got[2..5].iter().map(|m| match m { Message::QueueChunk { items } => items.len(), m => panic!("{m:?}") }).collect();
    assert_eq!(sizes, [1000, 1000, 500]);
    assert_eq!(got[5], Message::SnapshotEnd);
    assert_eq!(got[6], change(8));
    assert_eq!(got.len(), 7);
    // The snapshot was built on the writer's thread, not on this one.
    let ids = threads.lock().unwrap().clone();
    assert_eq!(ids.len(), 1);
    assert_ne!(ids[0], std::thread::current().id());
}

#[test]
fn a_change_the_snapshot_already_holds_is_not_written_after_it() {
    let (a, mut b) = UnixStream::pair().unwrap();
    let w = ClientWriter::spawn(a, source(1, Arc::new(AtomicU64::new(10)), Default::default())).unwrap();
    w.send(change(9)).unwrap();
    w.request_snapshot().unwrap();
    w.send(change(10)).unwrap();
    w.send(change(11)).unwrap();
    w.finish();
    let got = read_all(&mut b, Duration::from_secs(5));
    // 9 came before the snapshot and is written (the window had no snapshot yet and drops it);
    // 10 is in the snapshot and is skipped; 11 follows.
    let seqs: Vec<u64> = got.iter().filter_map(|m| if let Message::Change { seq, .. } = m { Some(*seq) } else { None }).collect();
    assert_eq!(seqs, [9, 11]);
}

#[test]
fn a_window_that_leaves_in_the_middle_of_a_snapshot_ends_its_writer_and_nothing_else() {
    let dir = std::env::temp_dir().join(format!("cw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let paths = chilpa_remote::unix::SocketPaths::new(Some(&dir), "p").unwrap();
    struct Held;
    impl chilpa_remote::unix::HoldsProfileLock for Held {}
    let policy = chilpa_remote::unix::Policy::current();
    let l = chilpa_remote::unix::Listener::bind(&paths, policy, &Held).unwrap();
    // 50 000 entries: about 50 chunks, far more than the socket buffers hold.
    let src = source(50_000, Arc::new(AtomicU64::new(1)), Default::default());
    for round in 0..10 {
        let mut c = chilpa_remote::unix::connect(&paths, policy).unwrap();
        let w = ClientWriter::spawn(l.accept().unwrap(), src.clone()).unwrap();
        w.request_snapshot().unwrap();
        // Read the beginning and one chunk, then go away without a word.
        assert!(matches!(read_frame(&mut c).unwrap(), Some(Message::SnapshotBegin { .. })));
        assert!(matches!(read_frame(&mut c).unwrap(), Some(Message::QueueChunk { .. })));
        drop(c);
        let t = Instant::now();
        while !w.is_closed() {
            assert!(t.elapsed() < Duration::from_secs(5), "round {round}: the writer did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(w.send(change(2)), Err(Closed));
        assert_eq!(w.request_snapshot(), Err(Closed));
        drop(w);
    }
    // The listener still serves a new window, which gets a whole snapshot.
    let mut c = chilpa_remote::unix::connect(&paths, policy).unwrap();
    let w = ClientWriter::spawn(l.accept().unwrap(), src).unwrap();
    w.request_snapshot().unwrap();
    let mut n = 0;
    loop {
        match read_frame(&mut c).unwrap().unwrap() {
            Message::QueueChunk { items } => n += items.len(),
            Message::SnapshotEnd => break,
            _ => {}
        }
    }
    assert_eq!(n, 50_000);
    drop(w);
    drop(l);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_client_that_does_not_read_never_slows_the_sender_and_gets_a_fresh_snapshot_after_the_gap() {
    let (a, mut b) = UnixStream::pair().unwrap();
    let seq = Arc::new(AtomicU64::new(0));
    let w = ClientWriter::with_limits(a, source(3, seq.clone(), Default::default()), 64, Duration::from_secs(30)).unwrap();
    w.request_snapshot().unwrap();
    // Messages of about 2 KiB each, so the socket buffer fills after a few hundred.
    let fat = |seq: u64| Message::Change { seq, change: Change::Notice { code: "x".repeat(2000), args: vec![] } };
    const N: u64 = 3_000;
    let t = Instant::now();
    for i in 1..=N {
        // The state first, then the change, as the player does.
        seq.store(i, Ordering::SeqCst);
        w.send(fat(i)).unwrap();
    }
    assert!(t.elapsed() < Duration::from_secs(5), "the sender waited for the client: {:?}", t.elapsed());
    assert!(w.resyncs() >= 1, "the queue never overflowed");
    // Now the client reads: whenever it sees a snapshot it learns the seq, and from there on every
    // change is the next one. It ends with the last change.
    b.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut current: Option<u64> = None;
    let mut snapshots = 0;
    while let Ok(Some(m)) = read_frame(&mut b) {
        match m {
            Message::SnapshotBegin { seq, .. } => {
                current = Some(seq);
                snapshots += 1;
            }
            Message::Change { seq, .. } => {
                if let Some(c) = current {
                    assert_eq!(seq, c + 1, "a gap or a double after a snapshot");
                }
                current = Some(seq);
            }
            _ => {}
        }
        if current == Some(N) {
            break;
        }
    }
    assert!(snapshots >= 2, "only {snapshots} snapshot");
    assert_eq!(current, Some(N));
}

#[test]
fn a_client_that_never_reads_is_cut_off_after_the_write_timeout() {
    let (a, _b) = UnixStream::pair().unwrap();
    let w = ClientWriter::with_limits(a, source(50_000, Arc::new(AtomicU64::new(1)), Default::default()), 8, Duration::from_millis(200)).unwrap();
    w.request_snapshot().unwrap();
    let t = Instant::now();
    while !w.is_closed() {
        assert!(t.elapsed() < Duration::from_secs(10), "never cut off");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(w.send(change(1)), Err(Closed));
}

#[test]
fn dropping_the_writer_ends_its_thread_at_once_even_while_a_write_waits() {
    let (a, _b) = UnixStream::pair().unwrap();
    let w = ClientWriter::spawn(a, source(50_000, Arc::new(AtomicU64::new(1)), Default::default())).unwrap();
    w.request_snapshot().unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let t = Instant::now();
    drop(w);
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
}

#[test]
fn no_message_is_lost_or_reordered_when_the_client_keeps_up() {
    let (a, mut b) = UnixStream::pair().unwrap();
    let w = ClientWriter::spawn(a, source(1, Arc::new(AtomicU64::new(0)), Default::default())).unwrap();
    let reader = std::thread::spawn(move || read_all(&mut b, Duration::from_secs(10)));
    for i in 1..=200 {
        assert_eq!(w.send(change(i)).unwrap(), Queued::Ok);
        if i % 50 == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    w.finish();
    let got = reader.join().unwrap();
    let want: Vec<Message> = (1..=200).map(change).collect();
    assert_eq!(got, want);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    /// Whatever mix of snapshots and changes is queued, the window decodes exactly the frames the
    /// writer was given, in order, with the snapshot in chunks of at most QUEUE_CHUNK.
    #[test]
    fn what_goes_in_comes_out_in_order(
        steps in proptest::collection::vec(prop_oneof![Just(None), (0u64..2500).prop_map(Some)], 0..20)
    ) {
        let (a, mut b) = UnixStream::pair().unwrap();
        // The snapshots asked for, in order; each call of the function takes the next one.
        let asked: Arc<Mutex<VecDeque<(u64, u64)>>> = Default::default();
        let asked2 = asked.clone();
        let src: Arc<SnapshotFn> = Arc::new(move || {
            let (seq, len) = asked2.lock().unwrap().pop_front().unwrap();
            let items: Vec<QueueItem> = (0..len).map(item).collect();
            let all: Vec<Message> = std::iter::once(begin(seq, len))
                .chain(queue_chunks(&items)).chain(std::iter::once(Message::SnapshotEnd)).collect();
            Box::new(all.into_iter())
        });
        let w = ClientWriter::spawn(a, src).unwrap();
        let reader = std::thread::spawn(move || read_all(&mut b, Duration::from_secs(10)));
        let mut want = Vec::new();
        let mut seq = 0u64;
        for s in &steps {
            match s {
                None => { seq += 1; w.send(change(seq)).unwrap(); want.push(change(seq)); }
                Some(len) => {
                    // The expected frames are the ones asked for, in the order asked.
                    asked.lock().unwrap().push_back((seq, *len));
                    w.request_snapshot().unwrap();
                    let items: Vec<QueueItem> = (0..*len).map(item).collect();
                    want.push(begin(seq, *len));
                    want.extend(queue_chunks(&items));
                    want.push(Message::SnapshotEnd);
                }
            }
        }
        w.finish();
        let got = reader.join().unwrap();
        prop_assert_eq!(got, want);
    }
}

#[test]
fn a_snapshot_function_that_panics_closes_that_client_and_nothing_else() {
    let (a, mut b) = UnixStream::pair().unwrap();
    let w = ClientWriter::spawn(a, Arc::new(|| -> Box<dyn Iterator<Item = Message> + Send> { panic!("snapshot failed") })).unwrap();
    w.request_snapshot().unwrap();
    let t = Instant::now();
    while !w.is_closed() && t.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(w.is_closed());
    assert_eq!(w.send(change(1)), Err(Closed));
    // The window sees the end of the stream, not silence.
    assert!(read_all(&mut b, Duration::from_secs(2)).is_empty());
    drop(w);
}
