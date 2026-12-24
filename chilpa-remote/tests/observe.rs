//! `State::observe`: a mirror fed a snapshot plus the changes equals what was observed, for any
//! run of observations, `seq` has no gap, entries that stay keep their ids, and ordinary playing
//! gives no change.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chilpa_remote::convert::{update_from_wire, SnapshotMessages};
use chilpa_remote::mirror::{Mirror, Update};
use chilpa_remote::observe::{Observed, ObservedItem, ObservedText};
use chilpa_remote::state::{Change, Mode, State};
use proptest::prelude::*;

fn observed(queue: &[ObservedItem], current: Option<usize>, mode: Mode, position_ms: u64) -> Observed {
    Observed {
        queue: queue.to_vec(),
        current,
        mode,
        position_ms,
        rate_milli: 1000,
        volume: 80,
        now_playing: current.map(|i| ObservedText { title: format!("t{}", queue[i].track), artist: "a".into(), album: "b".into(), duration_ms: 1000 }),
    }
}

fn item(track: u64, key: u64) -> ObservedItem {
    ObservedItem { track, key: Some(key) }
}

/// A mirror that starts from a snapshot of `s` through the wire.
fn start(s: &State) -> Mirror {
    let mut m = Mirror::new();
    for msg in SnapshotMessages::new(Arc::new(s.snapshot())) {
        m.apply(update_from_wire(&msg, 1).unwrap().unwrap()).unwrap();
    }
    m
}

fn feed(m: &mut Mirror, events: Vec<chilpa_remote::state::Event>) {
    for e in events {
        m.apply(Update::Change(e)).unwrap();
    }
}

#[test]
fn a_new_queue_is_one_insert_and_the_first_track_is_current() {
    let mut s = State::new(1);
    let t = Instant::now();
    let q: Vec<_> = (0..5).map(|i| item(10 + i, i)).collect();
    let ev = s.observe(&observed(&q, Some(0), Mode::Playing, 0), t);
    assert!(matches!(ev[0].change, Change::QueueInsert { .. }));
    assert_eq!(s.model().queue.len(), 5);
    assert_eq!(s.model().seq, ev.len() as u64);
}

#[test]
fn an_advance_is_current_and_now_playing_not_a_new_queue() {
    let mut s = State::new(1);
    let t = Instant::now();
    let q: Vec<_> = (0..5).map(|i| item(10 + i, i)).collect();
    s.observe(&observed(&q, Some(0), Mode::Playing, 0), t);
    let ids: Vec<_> = s.model().queue.iter().map(|x| x.id).collect();
    let ev = s.observe(&observed(&q, Some(1), Mode::Playing, 0), t + Duration::from_millis(250));
    assert!(ev.iter().all(|e| matches!(e.change, Change::QueueCurrent { .. } | Change::NowPlaying(_) | Change::Transport(_))), "{ev:?}");
    assert!(ev.iter().any(|e| matches!(e.change, Change::QueueCurrent { id: Some(i) } if i == ids[1])));
    assert!(ev.iter().any(|e| matches!(e.change, Change::NowPlaying(Some(_)))));
    assert_eq!(s.model().queue.iter().map(|x| x.id).collect::<Vec<_>>(), ids);
}

#[test]
fn ordinary_playing_is_no_change_and_a_jump_is() {
    let mut s = State::new(1);
    let t = Instant::now();
    let q = [item(1, 1)];
    s.observe(&observed(&q, Some(0), Mode::Playing, 0), t);
    for k in 1..=20u64 {
        let ev = s.observe(&observed(&q, Some(0), Mode::Playing, k * 250), t + Duration::from_millis(k * 250));
        assert!(ev.is_empty(), "k={k}: {ev:?}");
    }
    // The same minute, but the player is 5 s ahead of where it should be: a seek.
    let ev = s.observe(&observed(&q, Some(0), Mode::Playing, 10_000), t + Duration::from_millis(5000));
    assert!(matches!(ev.as_slice(), [e] if matches!(e.change, Change::Transport(_))));
    // Paused: the position does not move, and a small drift is no change.
    s.observe(&observed(&q, Some(0), Mode::Paused, 10_000), t + Duration::from_secs(6));
    assert!(s.observe(&observed(&q, Some(0), Mode::Paused, 10_400), t + Duration::from_secs(60)).is_empty());
}

#[test]
fn a_shuffle_keeps_every_id_and_equal_tracks_are_told_apart_by_key() {
    let mut s = State::new(1);
    let t = Instant::now();
    let q = vec![item(7, 1), item(7, 2), item(8, 3), item(7, 4)];
    s.observe(&observed(&q, Some(0), Mode::Playing, 0), t);
    let by_key: HashMap<u64, _> = q.iter().zip(&s.model().queue).map(|(o, m)| (o.key.unwrap(), m.id)).collect();
    let shuffled = vec![q[3], q[0], q[2], q[1]];
    let ev = s.observe(&observed(&shuffled, Some(2), Mode::Playing, 0), t);
    assert!(ev.iter().all(|e| !matches!(e.change, Change::QueueInsert { .. } | Change::QueueRemove { .. })));
    for (o, m) in shuffled.iter().zip(&s.model().queue) {
        assert_eq!(by_key[&o.key.unwrap()], m.id);
    }
}

#[test]
fn one_moved_entry_is_one_move() {
    let mut s = State::new(1);
    let t = Instant::now();
    let q: Vec<_> = (0..50).map(|i| item(i, i)).collect();
    s.observe(&observed(&q, None, Mode::Stopped, 0), t);
    let mut r = q.clone();
    let first = r.remove(0);
    r.push(first);
    let ev = s.observe(&observed(&r, None, Mode::Stopped, 0), t);
    assert_eq!(ev.len(), 1, "{ev:?}");
}

#[test]
fn values_past_the_limits_are_cut_and_never_refused() {
    let mut s = State::new(1);
    let t = Instant::now();
    let mut o = observed(&[item(1, 1)], Some(0), Mode::Playing, u64::MAX);
    o.volume = 250;
    o.rate_milli = 0;
    o.now_playing = Some(ObservedText { title: "x".repeat(10_000), artist: String::new(), album: String::new(), duration_ms: u64::MAX });
    let ev = s.observe(&o, t);
    let mut m = Mirror::new();
    let snap = State::new(1);
    for msg in SnapshotMessages::new(Arc::new(snap.snapshot())) {
        m.apply(update_from_wire(&msg, 1).unwrap().unwrap()).unwrap();
    }
    feed(&mut m, ev);
    assert_eq!(m.model(), Some(s.model()));
}

#[derive(Clone, Debug)]
enum Step {
    Shuffle(u32),
    Remove(u16, u8),
    Insert(u16, u8, u8),
    Advance,
    Jump(u16),
    SetCurrent(u16),
    Play,
    Pause,
    Stop,
    Volume(u8),
    Tick(u16),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        any::<u32>().prop_map(Step::Shuffle),
        (any::<u16>(), 1..4u8).prop_map(|(a, b)| Step::Remove(a, b)),
        (any::<u16>(), 1..4u8, 0..4u8).prop_map(|(a, b, c)| Step::Insert(a, b, c)),
        Just(Step::Advance),
        any::<u16>().prop_map(Step::Jump),
        any::<u16>().prop_map(Step::SetCurrent),
        Just(Step::Play),
        Just(Step::Pause),
        Just(Step::Stop),
        any::<u8>().prop_map(Step::Volume),
        (0..2000u16).prop_map(Step::Tick),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// With keys or without: a mirror ends equal, `seq` is gapless, and with keys an entry that
    /// is in two observations in a row has the same id in both.
    #[test]
    fn a_mirror_equals_what_was_observed(steps in proptest::collection::vec(step(), 1..40), keyed in any::<bool>(), start_len in 0..12usize) {
        let mut next_key = 0u64;
        let mut fresh = |track: u64| { next_key += 1; ObservedItem { track, key: keyed.then_some(next_key) } };
        let mut q: Vec<ObservedItem> = (0..start_len).map(|i| fresh((i % 5) as u64)).collect();
        let mut cur = if q.is_empty() { None } else { Some(0usize) };
        let mut mode = Mode::Stopped;
        let mut pos = 0u64;
        let mut vol = 50u8;
        let t0 = Instant::now();
        let mut now = t0;
        let mut s = State::new(1);
        let mut mirror = start(&s);
        let mut ids: HashMap<u64, u64> = HashMap::new();
        let mut anchor_at = now;
        for st in steps {
            match st {
                Step::Shuffle(seed) => {
                    let cur_key = cur.map(|i| q[i]);
                    let mut k = seed;
                    let mut order: Vec<(u32, ObservedItem)> = q.iter().map(|it| { k = k.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (k, *it) }).collect();
                    order.sort_by_key(|(k, _)| *k);
                    q = order.into_iter().map(|(_, it)| it).collect();
                    cur = cur_key.and_then(|c| q.iter().position(|x| *x == c));
                }
                Step::Remove(at, n) => {
                    for _ in 0..n {
                        if q.is_empty() { break; }
                        let i = at as usize % q.len();
                        q.remove(i);
                        cur = match cur { Some(c) if c == i => None, Some(c) if c > i => Some(c - 1), c => c };
                    }
                }
                Step::Insert(at, n, track) => {
                    let i = at as usize % (q.len() + 1);
                    for k in 0..n {
                        let it = fresh(u64::from(track % 3 + u64::from(k) as u8));
                        q.insert(i + k as usize, it);
                    }
                    if let Some(c) = cur { if c >= i { cur = Some(c + n as usize); } }
                }
                Step::Advance => { cur = match cur { Some(c) if c + 1 < q.len() => Some(c + 1), _ => None }; pos = 0; }
                Step::Jump(p) => pos = u64::from(p) * 7,
                Step::SetCurrent(c) => cur = if q.is_empty() { None } else { Some(c as usize % q.len()) },
                Step::Play => mode = Mode::Playing,
                Step::Pause => mode = Mode::Paused,
                Step::Stop => { mode = Mode::Stopped; pos = 0; }
                Step::Volume(v) => vol = v % 101,
                Step::Tick(ms) => { now += Duration::from_millis(u64::from(ms)); if mode == Mode::Playing { pos += u64::from(ms); } }
            }
            let mut o = observed(&q, cur, mode, pos);
            o.volume = vol;
            let ev = s.observe(&o, now);
            // seq has no gap.
            let before = s.model().seq - ev.len() as u64;
            for (k, e) in ev.iter().enumerate() { prop_assert_eq!(e.seq, before + 1 + k as u64); }
            if ev.iter().any(|e| matches!(e.change, Change::Transport(_))) { anchor_at = now; }
            feed(&mut mirror, ev);
            let m = mirror.model().unwrap();
            prop_assert_eq!(Some(m), Some(s.model()));
            // The model is what was observed.
            prop_assert_eq!(m.queue.iter().map(|x| x.track).collect::<Vec<_>>(), q.iter().map(|x| x.track).collect::<Vec<_>>());
            prop_assert_eq!(m.current.map(|c| m.index_of(c).unwrap()), cur);
            prop_assert_eq!(m.transport.mode, mode);
            prop_assert_eq!(m.volume, vol);
            prop_assert_eq!(m.now_playing.as_ref().map(|n| n.title.clone()), cur.map(|i| format!("t{}", q[i].track)));
            let expected = m.transport.position_ms + if mode == Mode::Playing { now.duration_since(anchor_at).as_millis() as u64 } else { 0 };
            prop_assert!(expected.abs_diff(pos) <= 1000, "anchor {} expected {} observed {}", m.transport.position_ms, expected, pos);
            if keyed {
                for (it, mi) in q.iter().zip(&m.queue) {
                    let key = it.key.unwrap();
                    if let Some(old) = ids.get(&key) { prop_assert_eq!(*old, mi.id.0); }
                }
                ids = q.iter().zip(&m.queue).map(|(it, mi)| (it.key.unwrap(), mi.id.0)).collect();
            }
        }
    }
}
