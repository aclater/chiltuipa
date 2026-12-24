//! Thousands of generated event sequences against the two promises: no two
//! automatic starts less than ten seconds apart, and none after a pause or a stop.

use chilpa_resume::{Action, Event, Machine, Source, GUARD_MS};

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

fn event(rng: &mut Rng) -> Event {
    match rng.next(9) {
        0 => Event::Started { live: rng.next(2) == 0 },
        1 | 2 => Event::Position { ms: rng.next(600_000) },
        3 => Event::Paused(if rng.next(2) == 0 { Source::Key } else { Source::MediaControls(Some("headset".into())) }),
        4 => Event::Resumed,
        5 => Event::Stopped(Source::Other),
        6 => Event::Finished,
        _ => Event::Failed { code: "EIO".into(), output_available: rng.next(4) != 0 },
    }
}

#[test]
fn two_starts_are_ten_seconds_apart_and_none_follows_a_pause_or_a_stop() {
    for seed in 1..=3000u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut machine = Machine::new();
        let mut now = 0u64;
        let mut last_start: Option<u64> = None;
        let mut listener_said_stop = false;
        for _ in 0..200 {
            now += rng.next(4_000);
            let event = event(&mut rng);
            match &event {
                Event::Paused(_) | Event::Stopped(_) => listener_said_stop = true,
                Event::Started { .. } | Event::Resumed => listener_said_stop = false,
                _ => {}
            }
            if let Action::Resume { .. } = machine.step(now, event) {
                assert!(!listener_said_stop, "seed {seed}: started again after a pause or stop");
                if let Some(before) = last_start {
                    assert!(now - before >= GUARD_MS, "seed {seed}: two starts {} ms apart", now - before);
                }
                last_start = Some(now);
            }
        }
    }
}
