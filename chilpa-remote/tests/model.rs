//! The model against the mirror: any run of operations, a snapshot taken at any point plus the
//! changes after it, equals the player's state; a lost or doubled change is always found; the
//! stale-id cases are written out one by one.

use chilpa_remote::mirror::*;
use chilpa_remote::script::{check_model, run_ops, run_updates};
use chilpa_remote::state::*;
use proptest::prelude::*;

fn id(n: u64) -> ItemId {
    ItemId(n)
}

fn ids(s: &State) -> Vec<u64> {
    s.model().queue.iter().map(|q| q.id.0).collect()
}

/// A state with queue 1 2 3 4 5 and 1 playing at 0.
fn five() -> State {
    let mut s = State::new(7);
    assert_eq!(
        s.apply(Op::Enqueue {
            tracks: vec![10, 20, 30, 40, 50],
            at: At::Later
        })
        .result,
        CmdResult::Ok
    );
    assert_eq!(s.apply(Op::PlayFrom { id: id(1) }).result, CmdResult::Ok);
    s
}

fn mirror_of(s: &State, chunk: usize) -> Mirror {
    let mut m = Mirror::new();
    for u in s.snapshot().updates(chunk) {
        m.apply(u).unwrap();
    }
    m
}

fn feed(m: &mut Mirror, out: &Outcome) {
    for e in &out.events {
        m.apply(Update::Change(e.clone())).unwrap();
    }
}

// --- stale ids ----------------------------------------------------------------------------

#[test]
fn next_from_is_idempotent_two_windows_skip_one_track() {
    let mut s = five();
    assert_eq!(s.apply(Op::Next { from: id(1) }).result, CmdResult::Ok);
    assert_eq!(s.model().current, Some(id(2)));
    let seq = s.model().seq;
    // The second window, which still saw 1 playing:
    let again = s.apply(Op::Next { from: id(1) });
    assert_eq!(again.result, CmdResult::Stale);
    assert!(again.events.is_empty());
    assert_eq!(s.model().current, Some(id(2)));
    assert_eq!(s.model().seq, seq);
}

#[test]
fn previous_and_seek_name_the_current_entry() {
    let mut s = five();
    s.apply(Op::Next { from: id(1) });
    assert_eq!(
        s.apply(Op::Previous { from: id(1) }).result,
        CmdResult::Stale
    );
    assert_eq!(
        s.apply(Op::Seek {
            item: id(1),
            to_ms: 5
        })
        .result,
        CmdResult::Stale
    );
    assert_eq!(
        s.apply(Op::Seek {
            item: id(2),
            to_ms: 5
        })
        .result,
        CmdResult::Ok
    );
    assert_eq!(s.model().transport.position_ms, 5);
    assert_eq!(s.apply(Op::Previous { from: id(2) }).result, CmdResult::Ok);
    assert_eq!(s.model().current, Some(id(1)));
    // At the first entry, previous starts it again.
    s.apply(Op::Seek {
        item: id(1),
        to_ms: 9,
    });
    assert_eq!(s.apply(Op::Previous { from: id(1) }).result, CmdResult::Ok);
    assert_eq!(
        (s.model().current, s.model().transport.position_ms),
        (Some(id(1)), 0)
    );
}

#[test]
fn remove_finds_the_entry_wherever_it_has_moved() {
    let mut s = five();
    assert_eq!(
        s.apply(Op::Move {
            id: id(4),
            after: None
        })
        .result,
        CmdResult::Ok
    );
    assert_eq!(ids(&s), [4, 1, 2, 3, 5]);
    assert_eq!(
        s.apply(Op::Remove { ids: vec![id(4)] }).result,
        CmdResult::Ok
    );
    assert_eq!(ids(&s), [1, 2, 3, 5]);
    // Twice: harmless, and told.
    let seq = s.model().seq;
    assert_eq!(
        s.apply(Op::Remove { ids: vec![id(4)] }).result,
        CmdResult::Stale
    );
    assert_eq!(s.model().seq, seq);
    // One of two is still there: done for that one.
    let out = s.apply(Op::Remove {
        ids: vec![id(4), id(5)],
    });
    assert_eq!(out.result, CmdResult::Ok);
    assert_eq!(out.events.len(), 1);
    assert_eq!(ids(&s), [1, 2, 3]);
}

#[test]
fn ids_of_removed_entries_are_not_given_out_again() {
    let mut s = five();
    s.apply(Op::Clear);
    assert!(s.model().queue.is_empty());
    s.apply(Op::Enqueue {
        tracks: vec![10],
        at: At::Later,
    });
    assert_eq!(ids(&s), [6]);
    assert_eq!(s.apply(Op::PlayFrom { id: id(1) }).result, CmdResult::Stale);
}

#[test]
fn move_and_enqueue_after_a_gone_id_are_stale() {
    let mut s = five();
    s.apply(Op::Remove { ids: vec![id(3)] });
    let seq = s.model().seq;
    for op in [
        Op::Move {
            id: id(3),
            after: None,
        },
        Op::Move {
            id: id(2),
            after: Some(id(3)),
        },
        Op::Enqueue {
            tracks: vec![1],
            at: At::After(id(3)),
        },
        Op::PlayFrom { id: id(3) },
    ] {
        let out = s.apply(op);
        assert_eq!(out.result, CmdResult::Stale);
        assert!(out.events.is_empty());
    }
    assert_eq!(s.model().seq, seq);
    assert_eq!(
        s.apply(Op::Move {
            id: id(2),
            after: Some(id(2))
        })
        .result,
        CmdResult::Err(ErrCode::Invalid)
    );
}

#[test]
fn removing_the_current_entry_moves_on_to_the_one_after_it() {
    let mut s = five();
    s.apply(Op::Remove {
        ids: vec![id(1), id(2)],
    });
    assert_eq!(s.model().current, Some(id(3)));
    assert_eq!(s.model().transport.mode, Mode::Playing);
    s.apply(Op::Remove {
        ids: vec![id(3), id(4), id(5)],
    });
    assert_eq!(s.model().current, None);
    assert_eq!(s.model().transport.mode, Mode::Stopped);
}

#[test]
fn next_at_the_end_stops() {
    let mut s = five();
    s.apply(Op::PlayFrom { id: id(5) });
    assert_eq!(s.apply(Op::Next { from: id(5) }).result, CmdResult::Ok);
    assert_eq!(
        (s.model().current, s.model().transport.mode),
        (None, Mode::Stopped)
    );
}

#[test]
fn changes_that_change_nothing_say_nothing() {
    let mut s = five();
    s.apply(Op::Pause { position_ms: 3 });
    for op in [
        Op::Pause { position_ms: 9 },
        Op::SetVolume(100),
        Op::Move {
            id: id(1),
            after: None,
        },
        Op::Clear,
        Op::Metadata(None),
    ] {
        let out = s.apply(op);
        assert_eq!(out.result, CmdResult::Ok);
        assert!(
            out.events.iter().all(|e| matches!(
                e.change,
                Change::QueueRemove { .. } | Change::QueueCurrent { .. } | Change::Transport(_)
            )) || out.events.is_empty()
        );
    }
    let mut t = State::new(1);
    for op in [
        Op::Pause { position_ms: 0 },
        Op::SetVolume(100),
        Op::Clear,
        Op::Stop,
        Op::Metadata(None),
    ] {
        let out = t.apply(op);
        assert_eq!((out.result, out.events.len()), (CmdResult::Ok, 0));
    }
}

#[test]
fn limits_are_refused_without_a_change() {
    let mut s = State::new(1);
    assert_eq!(
        s.apply(Op::Enqueue {
            tracks: vec![],
            at: At::Later
        })
        .result,
        CmdResult::Err(ErrCode::Empty)
    );
    assert_eq!(
        s.apply(Op::Enqueue {
            tracks: vec![0; MAX_ENQUEUE + 1],
            at: At::Later
        })
        .result,
        CmdResult::Err(ErrCode::TooMany)
    );
    assert_eq!(
        s.apply(Op::SetVolume(101)).result,
        CmdResult::Err(ErrCode::Invalid)
    );
    assert_eq!(
        s.apply(Op::Play { position_ms: 0 }).result,
        CmdResult::Err(ErrCode::Empty)
    );
    let long = "x".repeat(MAX_TEXT + 1);
    assert_eq!(
        s.apply(Op::Notice {
            code: long,
            args: vec![]
        })
        .result,
        CmdResult::Err(ErrCode::TooLong)
    );
    for _ in 0..(MAX_QUEUE / MAX_ENQUEUE) {
        assert_eq!(
            s.apply(Op::Enqueue {
                tracks: vec![0; MAX_ENQUEUE],
                at: At::Later
            })
            .result,
            CmdResult::Ok
        );
    }
    assert_eq!(
        s.apply(Op::Enqueue {
            tracks: vec![0],
            at: At::Later
        })
        .result,
        CmdResult::Err(ErrCode::QueueFull)
    );
    assert_eq!(s.model().seq, (MAX_QUEUE / MAX_ENQUEUE) as u64);
}

// --- the mirror ------------------------------------------------------------------------------

#[test]
fn a_gap_and_a_repeat_are_found_and_a_snapshot_cures_them() {
    let mut s = five();
    let mut m = mirror_of(&s, 2);
    let a = s.apply(Op::Next { from: id(1) });
    let b = s.apply(Op::SetVolume(40));
    let c = s.apply(Op::Next { from: id(2) });
    // `a` arrives, `b` is lost, `c` arrives.
    feed(&mut m, &a);
    let first_of_c = c.events[0].clone();
    assert_eq!(
        m.apply(Update::Change(first_of_c.clone())),
        Err(MirrorError::Gap {
            expected: first_of_c.seq - 1,
            got: first_of_c.seq
        })
    );
    assert!(m.needs_snapshot());
    assert_eq!(
        m.apply(Update::Change(b.events[0].clone())),
        Err(MirrorError::NoSnapshot)
    );
    for u in s.snapshot().updates(3) {
        m.apply(u).unwrap();
    }
    assert_eq!(m.model(), Some(s.model()));

    // A frame twice.
    let d = s.apply(Op::SetVolume(10));
    m.apply(Update::Change(d.events[0].clone())).unwrap();
    assert_eq!(
        m.apply(Update::Change(d.events[0].clone())),
        Err(MirrorError::Duplicate {
            seq: d.events[0].seq
        })
    );
    assert!(m.needs_snapshot());
}

#[test]
fn a_change_that_does_not_fit_is_an_error_and_changes_nothing() {
    let s = five();
    let mut m = mirror_of(&s, 100);
    let before = m.model().cloned();
    let seq = s.model().seq + 1;
    let bad = Event {
        seq,
        change: Change::QueueRemove {
            ids: vec![id(1), id(99)],
        },
    };
    assert_eq!(
        m.apply(Update::Change(bad)),
        Err(MirrorError::Change(ChangeFault::UnknownItem))
    );
    assert_eq!(m.model().cloned(), before);
    assert!(m.needs_snapshot());
}

#[test]
fn a_broken_snapshot_is_refused() {
    let s = five();
    let ups: Vec<Update> = s.snapshot().updates(2).collect();
    // Without the last chunk.
    let mut m = Mirror::new();
    for u in &ups[..ups.len() - 2] {
        m.apply(u.clone()).unwrap();
    }
    assert_eq!(
        m.apply(Update::End),
        Err(MirrorError::Snapshot(SnapshotFault::WrongLength))
    );
    // A change in the middle, a chunk without a begin, the same chunk twice.
    let mut m = Mirror::new();
    m.apply(ups[0].clone()).unwrap();
    assert!(m
        .apply(Update::Change(Event {
            seq: 1,
            change: Change::Volume(1)
        }))
        .is_err());
    assert_eq!(
        Mirror::new().apply(ups[1].clone()),
        Err(MirrorError::Snapshot(SnapshotFault::NoBegin))
    );
    let mut m = Mirror::new();
    m.apply(ups[0].clone()).unwrap();
    m.apply(ups[1].clone()).unwrap();
    assert_eq!(
        m.apply(ups[1].clone()),
        Err(MirrorError::Snapshot(SnapshotFault::DuplicateItem))
    );
}

#[test]
fn a_newer_snapshot_replaces_one_that_was_half_way_and_the_old_model_stays_until_then() {
    let mut s = five();
    let mut m = mirror_of(&s, 1);
    let old = m.model().cloned();
    s.apply(Op::Clear);
    let mut it = s.snapshot().updates(1).collect::<Vec<_>>().into_iter();
    // Half of a snapshot of the six-entry state, then the player sends a fresh one.
    s.apply(Op::Enqueue {
        tracks: vec![1, 2, 3],
        at: At::Later,
    });
    let fresh = s.snapshot();
    m.apply(it.next().unwrap()).unwrap();
    assert!(m.is_loading());
    assert_eq!(m.model().cloned(), old);
    for u in fresh.updates(2) {
        m.apply(u).unwrap();
    }
    assert_eq!(m.model(), Some(s.model()));
}

#[test]
fn snapshot_is_built_from_a_copy_and_cut_into_chunks() {
    let mut s = State::new(1);
    s.apply(Op::Enqueue {
        tracks: (0..4000).collect(),
        at: At::Later,
    });
    let snap = s.snapshot();
    s.apply(Op::Clear); // the copy does not move
    let ups: Vec<Update> = snap.updates(1500).collect();
    assert_eq!(ups.len(), 2 + 3);
    assert!(matches!(&ups[3], Update::Chunk(c) if c.len() == 1000));
    let mut m = Mirror::new();
    for u in ups {
        m.apply(u).unwrap();
    }
    assert_eq!(m.model().map(|x| x.queue.len()), Some(4000));
}

// --- generated runs ------------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    /// Any bytes read as a run of operations: the promises of the model hold and every mirror,
    /// from any snapshot point, ends equal to the state.
    #[test]
    fn mirror_equals_state(data in proptest::collection::vec(any::<u8>(), 0..1500)) {
        prop_assert_eq!(run_ops(&data), Ok(()));
    }

    /// Any bytes read as updates: no panic, and a mirror never takes a change after an error.
    #[test]
    fn mirror_survives_any_updates(data in proptest::collection::vec(any::<u8>(), 0..1500)) {
        prop_assert_eq!(run_updates(&data), Ok(()));
    }

    /// Losing one change that is followed by another is always found, and a new snapshot
    /// brings the mirror back in step.
    #[test]
    fn a_dropped_or_doubled_change_is_always_found(
        data in proptest::collection::vec(any::<u8>(), 20..400),
        which in any::<u16>(),
        double in any::<bool>(),
    ) {
        let mut s = State::new(3);
        s.apply(Op::Enqueue { tracks: (0..30).collect(), at: At::Later });
        let mut m = mirror_of(&s, 7);
        // Play ops from the bytes, collecting all changes.
        let mut events = Vec::new();
        for w in data.chunks(3) {
            let sel = u64::from(w[0]);
            let cur = s.model().current.unwrap_or(id(1));
            let op = match w[0] % 6 {
                0 => Op::Next { from: cur },
                1 => Op::SetVolume(w.get(1).copied().unwrap_or(0) % 100),
                2 => Op::Remove { ids: vec![id(1 + sel % 40)] },
                3 => Op::Move { id: id(1 + sel % 40), after: Some(id(1 + u64::from(w.get(1).copied().unwrap_or(0)) % 40)) },
                4 => Op::Enqueue { tracks: vec![sel], at: At::Next },
                _ => Op::Pause { position_ms: sel },
            };
            events.extend(s.apply(op).events);
        }
        prop_assume!(events.len() >= 2);
        let k = usize::from(which) % (events.len() - 1);
        for e in &events[..k] {
            m.apply(Update::Change(e.clone())).unwrap();
        }
        if double {
            m.apply(Update::Change(events[k].clone())).unwrap();
            prop_assert_eq!(m.apply(Update::Change(events[k].clone())), Err(MirrorError::Duplicate { seq: events[k].seq }));
        } else {
            // events[k] is lost; the next one shows it.
            let got = events[k + 1].seq;
            prop_assert_eq!(m.apply(Update::Change(events[k + 1].clone())), Err(MirrorError::Gap { expected: got - 1, got }));
        }
        prop_assert!(m.needs_snapshot());
        for u in s.snapshot().updates(5) {
            m.apply(u).unwrap();
        }
        prop_assert_eq!(m.model(), Some(s.model()));
        prop_assert_eq!(check_model(s.model()), Ok(()));
    }
}

/// Inputs the fuzzer should start from (and any it finds are added here): a few fixed byte runs.
#[test]
fn seed_inputs() {
    let seeds: [&[u8]; 6] = [
        &[],
        &[0, 0, 5, 3, 1, 1, 0, 0, 0],
        &[7; 64],
        &[
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
        ],
        &[2, 0, 9, 0, 1, 7, 0, 1, 7, 0, 1, 3, 0, 1, 3, 0, 1, 5, 0, 0],
        &[255; 300],
    ];
    for s in seeds {
        assert_eq!(run_ops(s), Ok(()));
        assert_eq!(run_updates(s), Ok(()));
    }
}
