//! Thousands of generated event sequences against a plain model of the promises: a start follows
//! only a failure of a playing track with an output present, at the last place (0 for a live
//! stream), never after a pause or a stop, with the notes and sources as they came; no two starts
//! under 10 s apart and no more than three in five minutes.
//!
//! One run can be replayed: `CHILPA_RESUME_SEED=123 cargo test -p chilpa-resume`. A failure prints
//! the seed and the events up to it.

use chilpa_resume::{Action, Event, Machine, Note, Source, GUARD_MS, MOST_IN_WINDOW, WINDOW_MS};

/// A small seeded generator: the same sequences on every run, no dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self, below: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % below
    }
}

fn source(rng: &mut Rng) -> Source {
    match rng.next(4) {
        0 => Source::Key,
        1 => Source::MediaControls(Some("headset".into())),
        2 => Source::MediaControls(None),
        _ => Source::Other,
    }
}

fn event(rng: &mut Rng) -> Event {
    match rng.next(9) {
        0 => Event::Started { live: rng.next(2) == 0 },
        1 | 2 => Event::Position { ms: rng.next(600_000) },
        3 => Event::Paused(source(rng)),
        4 => Event::Resumed,
        5 => Event::Stopped(source(rng)),
        6 => Event::Finished,
        _ => Event::Failed { code: format!("E{}", rng.next(5)), output_available: rng.next(4) != 0 },
    }
}

/// The model: what a listener would expect, written without the machine's own bookkeeping.
#[derive(Default)]
struct Model {
    track: bool,
    playing: bool,
    live: bool,
    position: u64,
}

fn run(seed: u64) {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let (mut machine, mut model) = (Machine::new(), Model::default());
    let (mut now, mut starts, mut history): (u64, Vec<u64>, Vec<(u64, Event)>) = (0, Vec::new(), Vec::new());
    for _ in 0..200 {
        now += rng.next(4_000);
        let event = event(&mut rng);
        history.push((now, event.clone()));
        let here = || format!("seed {seed}, events:\n{history:#?}");
        let was_playing = model.playing;
        match &event {
            Event::Started { live } => {
                (model.track, model.playing, model.live, model.position) = (true, true, *live, 0)
            }
            Event::Position { ms } => model.position = *ms,
            Event::Resumed => model.playing = model.track,
            Event::Paused(_) | Event::Stopped(_) | Event::Finished => model.playing = false,
            Event::Failed { .. } => model.playing = false,
        }
        let action = machine.step(now, event.clone());
        match (&event, &action) {
            (Event::Paused(who), action) => assert_eq!(action, &Action::Say(Note::Paused(who.clone())), "{}", here()),
            (Event::Stopped(who), action) => assert_eq!(action, &Action::Say(Note::Stopped(who.clone())), "{}", here()),
            (Event::Failed { code, output_available }, Action::Resume { note, position_ms }) => {
                assert!(was_playing && *output_available, "a start without a playing track and an output\n{}", here());
                assert_eq!(*position_ms, if model.live { 0 } else { model.position }, "{}", here());
                assert_eq!(note, &Note::Restarting { code: code.clone(), live: model.live }, "{}", here());
                starts.retain(|at| now - at < WINDOW_MS);
                let apart = starts.last().is_none_or(|at| now - at >= GUARD_MS);
                assert!(apart, "starts under {GUARD_MS} ms apart\n{}", here());
                assert!(starts.len() < MOST_IN_WINDOW, "too many starts in {WINDOW_MS} ms\n{}", here());
                starts.push(now);
            }
            (Event::Failed { code, .. }, action) => {
                assert_eq!(action, &Action::Say(Note::Failed { code: code.clone() }), "{}", here())
            }
            (_, action) => assert_eq!(action, &Action::Nothing, "{}", here()),
        }
    }
}

#[test]
fn the_machine_keeps_its_promises_over_generated_sequences() {
    match std::env::var("CHILPA_RESUME_SEED").ok().and_then(|seed| seed.parse().ok()) {
        Some(seed) => run(seed),
        None => (1..=3000).for_each(run),
    }
}
