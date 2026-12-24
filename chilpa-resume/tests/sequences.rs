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

/// What a listener would expect, written from the promises and not from the machine: whether music
/// is sounding, and the times of the automatic starts.
#[derive(Default)]
struct Listener {
    sounding: bool,
    paused: bool,
    restarting: bool,
    live: bool,
    position: u64,
    starts: Vec<u64>,
}

/// How often the generated sequences reached each outcome.
#[derive(Default, Debug)]
struct Reached {
    starts: u32,
    held_by_the_guard: u32,
    held_by_the_window: u32,
    no_output: u32,
    not_playing: u32,
}

fn run(seed: u64, reached: &mut Reached) {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let (mut machine, mut who) = (Machine::new(), Listener::default());
    let (mut now, mut history): (u64, Vec<(u64, Event)>) = (0, Vec::new());
    for _ in 0..200 {
        now += rng.next(4_000);
        let event = event(&mut rng);
        history.push((now, event.clone()));
        let here = || format!("seed {seed}, events:\n{history:#?}");
        let action = machine.step(now, event.clone());
        match &event {
            Event::Started { live } => {
                (who.sounding, who.paused, who.restarting, who.live, who.position) = (true, false, false, *live, 0);
                assert_eq!(action, Action::Nothing, "{}", here());
            }
            Event::Position { ms } => {
                who.position = *ms;
                assert_eq!(action, Action::Nothing, "{}", here());
            }
            Event::Resumed => {
                if who.paused || who.restarting {
                    (who.sounding, who.paused, who.restarting) = (true, false, false);
                }
                assert_eq!(action, Action::Nothing, "{}", here());
            }
            Event::Finished => {
                (who.sounding, who.paused, who.restarting) = (false, false, false);
                assert_eq!(action, Action::Nothing, "{}", here());
            }
            Event::Paused(by) => {
                (who.sounding, who.paused, who.restarting) = (false, true, false);
                assert_eq!(action, Action::Say(Note::Paused(by.clone())), "{}", here());
            }
            Event::Stopped(by) => {
                (who.sounding, who.paused, who.restarting) = (false, false, false);
                assert_eq!(action, Action::Say(Note::Stopped(by.clone())), "{}", here());
            }
            Event::Failed { code, output_available } => {
                who.starts.retain(|at| now.saturating_sub(*at) < WINDOW_MS);
                let guard_ok = who.starts.last().is_none_or(|at| now.saturating_sub(*at) >= GUARD_MS);
                let window_ok = who.starts.len() < MOST_IN_WINDOW;
                let start = who.sounding && *output_available && guard_ok && window_ok;
                (reached.not_playing, reached.no_output) = (
                    reached.not_playing + u32::from(!who.sounding),
                    reached.no_output + u32::from(who.sounding && !output_available),
                );
                if who.sounding && *output_available {
                    reached.held_by_the_guard += u32::from(!guard_ok);
                    reached.held_by_the_window += u32::from(guard_ok && !window_ok);
                }
                if start {
                    let position_ms = if who.live { 0 } else { who.position };
                    let note = Note::Restarting { code: code.clone(), live: who.live };
                    assert_eq!(action, Action::Resume { note, position_ms }, "{}", here());
                    who.starts.push(now);
                    reached.starts += 1;
                } else {
                    assert_eq!(action, Action::Say(Note::Failed { code: code.clone() }), "{}", here());
                }
                (who.sounding, who.paused, who.restarting) = (false, false, start);
                // What the caller does with a start: most of the time it reports the play going on.
                if start && rng.next(4) != 0 {
                    history.push((now, Event::Resumed));
                    machine.step(now, Event::Resumed);
                    (who.sounding, who.restarting) = (true, false);
                }
            }
        }
    }
}

#[test]
fn the_machine_keeps_its_promises_over_generated_sequences() {
    if let Some(seed) = std::env::var("CHILPA_RESUME_SEED").ok().and_then(|seed| seed.parse().ok()) {
        return run(seed, &mut Reached::default());
    }
    let mut reached = Reached::default();
    (1..=3000).for_each(|seed| run(seed, &mut reached));
    // The generator must get to every outcome, or the promises are only tested where they are easy.
    for (what, count) in [
        ("starts", reached.starts),
        ("held by the guard", reached.held_by_the_guard),
        ("held by the window", reached.held_by_the_window),
        ("no output", reached.no_output),
        ("not playing", reached.not_playing),
    ] {
        assert!(count > 0, "the generated sequences never reached: {what} ({reached:?})");
    }
}
