//! Who ended or paused playback, and whether to start it again by itself.
//!
//! A pause sent by a headset stays a pause. An output that broke (a sink that went away, a device
//! error) is not the listener's decision, so the same track starts again at the same place. That
//! happens at most once in [`GUARD_MS`] and at most [`MOST_IN_WINDOW`] times in [`WINDOW_MS`]; past
//! that the break is only reported, so a failing output cannot make a loop.
//!
//! `Source::MediaControls(name)` and the `code` of a failure come from other programs on the
//! system bus or from the sound server. The caller must strip control characters from them before
//! drawing them.

/// No automatic start is made within this many milliseconds of the one before.
pub const GUARD_MS: u64 = 10_000;
/// The span in which [`MOST_IN_WINDOW`] counts, in milliseconds.
pub const WINDOW_MS: u64 = 300_000;
/// The most automatic starts in [`WINDOW_MS`].
pub const MOST_IN_WINDOW: usize = 3;

/// Who did it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A key of this program.
    Key,
    /// The media controls (MPRIS, a headset's button), with the sender's name where known.
    MediaControls(Option<String>),
    /// Something else that the program could not name.
    Other,
}

/// What happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A track began; `live` is a radio stream, which has no place to go back to.
    Started { live: bool },
    /// Where the track is now, in milliseconds.
    Position { ms: u64 },
    /// Playback was paused by `Source`.
    Paused(Source),
    /// Playback went on after a pause.
    Resumed,
    /// Playback was stopped by `Source`.
    Stopped(Source),
    /// The play ended on its own, at the end of the queue.
    Finished,
    /// The play ended on an output error; `code` is what the output said, and
    /// `output_available` whether a default output exists to start on.
    Failed { code: String, output_available: bool },
}

/// What the caller says to the listener; the words are the caller's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// Paused by `Source`.
    Paused(Source),
    /// Stopped by `Source`.
    Stopped(Source),
    /// Playback ended on an output error and was not started again.
    Failed { code: String },
    /// Playback ended on an output error and starts again by itself.
    Restarting { code: String, live: bool },
}

/// What the caller does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Nothing to say or do.
    Nothing,
    /// Say the note.
    Say(Note),
    /// Say the note and play the same track again from `position_ms` (0 and anew for a live stream).
    Resume { note: Note, position_ms: u64 },
}

/// The state: the track, its place, and when the automatic starts were made.
#[derive(Debug, Default)]
pub struct Machine {
    track: bool,
    playing: bool,
    live: bool,
    position_ms: u64,
    starts: Vec<u64>,
}

impl Machine {
    /// A machine with no track.
    pub fn new() -> Machine {
        Machine::default()
    }

    /// Takes one event. `now` is milliseconds on any steady clock; it only has to not run backwards.
    pub fn step(&mut self, now: u64, event: Event) -> Action {
        match event {
            Event::Started { live } => {
                (self.track, self.playing, self.live, self.position_ms) = (true, true, live, 0);
                Action::Nothing
            }
            Event::Position { ms } => {
                self.position_ms = ms;
                Action::Nothing
            }
            // Going on needs a track that was started: nothing sounds before that.
            Event::Resumed => {
                self.playing = self.track;
                Action::Nothing
            }
            Event::Finished => {
                self.playing = false;
                Action::Nothing
            }
            Event::Paused(source) => {
                self.playing = false;
                Action::Say(Note::Paused(source))
            }
            Event::Stopped(source) => {
                self.playing = false;
                Action::Say(Note::Stopped(source))
            }
            Event::Failed { code, output_available } => {
                let was_playing = std::mem::replace(&mut self.playing, false);
                self.starts.retain(|at| now.saturating_sub(*at) < WINDOW_MS);
                let too_soon = self.starts.last().is_some_and(|at| now.saturating_sub(*at) < GUARD_MS);
                if !was_playing || !output_available || too_soon || self.starts.len() >= MOST_IN_WINDOW {
                    return Action::Say(Note::Failed { code });
                }
                self.starts.push(now);
                let position_ms = if self.live { 0 } else { self.position_ms };
                Action::Resume { note: Note::Restarting { code, live: self.live }, position_ms }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed(output_available: bool) -> Event {
        Event::Failed { code: "ESTRPIPE".into(), output_available }
    }

    fn said() -> Action {
        Action::Say(Note::Failed { code: "ESTRPIPE".into() })
    }

    fn playing_at(machine: &mut Machine, live: bool, ms: u64) {
        machine.step(0, Event::Started { live });
        machine.step(0, Event::Position { ms });
    }

    #[test]
    fn a_broken_output_starts_the_track_again_at_the_same_place() {
        let mut machine = Machine::new();
        playing_at(&mut machine, false, 83_000);
        let note = Note::Restarting { code: "ESTRPIPE".into(), live: false };
        assert_eq!(machine.step(90_000, failed(true)), Action::Resume { note, position_ms: 83_000 });
    }

    #[test]
    fn a_radio_stream_starts_anew() {
        let mut machine = Machine::new();
        playing_at(&mut machine, true, 600_000);
        let note = Note::Restarting { code: "ESTRPIPE".into(), live: true };
        assert_eq!(machine.step(1, failed(true)), Action::Resume { note, position_ms: 0 });
    }

    #[test]
    fn a_second_break_within_ten_seconds_is_only_said() {
        let mut machine = Machine::new();
        playing_at(&mut machine, false, 5_000);
        assert!(matches!(machine.step(20_000, failed(true)), Action::Resume { .. }));
        machine.step(20_500, Event::Resumed);
        assert_eq!(machine.step(29_999, failed(true)), said());
        machine.step(30_000, Event::Resumed);
        assert!(matches!(machine.step(30_000, failed(true)), Action::Resume { .. }), "ten seconds after the first");
    }

    #[test]
    fn three_starts_in_five_minutes_are_the_most() {
        let mut machine = Machine::new();
        playing_at(&mut machine, false, 5_000);
        for at in [20_000, 40_000, 60_000] {
            assert!(matches!(machine.step(at, failed(true)), Action::Resume { .. }), "at {at}");
            machine.step(at, Event::Resumed);
        }
        assert_eq!(machine.step(80_000, failed(true)), said());
        machine.step(80_000, Event::Resumed);
        // The first of the three is more than five minutes back.
        assert!(matches!(machine.step(320_001, failed(true)), Action::Resume { .. }));
    }

    #[test]
    fn no_default_output_means_no_start() {
        let mut machine = Machine::new();
        playing_at(&mut machine, false, 1_000);
        assert_eq!(machine.step(5, failed(false)), said());
    }

    #[test]
    fn a_pause_from_a_headset_stays_a_pause_whoever_the_sender_is() {
        for who in [Source::MediaControls(Some("headset".into())), Source::MediaControls(None), Source::Other] {
            let mut machine = Machine::new();
            playing_at(&mut machine, false, 1_000);
            assert_eq!(machine.step(5, Event::Paused(who.clone())), Action::Say(Note::Paused(who)));
            // An error while paused is no reason to start playing.
            assert_eq!(machine.step(6, failed(true)), said());
        }
    }

    #[test]
    fn a_stop_by_a_key_stays_a_stop() {
        let mut machine = Machine::new();
        playing_at(&mut machine, false, 1_000);
        assert_eq!(machine.step(5, Event::Stopped(Source::Key)), Action::Say(Note::Stopped(Source::Key)));
        assert_eq!(machine.step(6, failed(true)), said());
    }

    #[test]
    fn the_end_of_the_queue_is_not_a_break() {
        let mut machine = Machine::new();
        playing_at(&mut machine, false, 1_000);
        machine.step(5, Event::Finished);
        assert_eq!(machine.step(6, failed(true)), said());
    }

    #[test]
    fn a_resume_with_no_track_started_sounds_nothing() {
        let mut machine = Machine::new();
        assert_eq!(machine.step(1, Event::Resumed), Action::Nothing);
        assert_eq!(machine.step(2, failed(true)), said());
    }
}
