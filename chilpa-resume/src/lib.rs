//! Who ended or paused playback, and whether to start it again by itself.
//!
//! A pause sent by a headset stays a pause. An output that broke (a sink that
//! went away, a device error) is not the listener's decision, so the same
//! track starts again at the same place, once; a second break within
//! [`GUARD_MS`] is only reported, which keeps a failing output from looping.

/// A second automatic start is not made within this many milliseconds of the first.
pub const GUARD_MS: u64 = 10_000;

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
    /// Where the track is now.
    Position { ms: u64 },
    Paused(Source),
    Resumed,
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
    Paused(Source),
    Stopped(Source),
    /// Playback ended on an output error and was not started again.
    Failed { code: String },
    /// Playback ended on an output error and starts again by itself.
    Restarting { code: String, live: bool },
}

/// What the caller does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Nothing,
    Say(Note),
    /// Say the note and play the same track again from `position_ms`
    /// (0 and anew for a live stream).
    Resume { note: Note, position_ms: u64 },
}

/// The state: the track, its place, and when the last automatic start was made.
#[derive(Debug, Default)]
pub struct Machine {
    playing: bool,
    live: bool,
    position_ms: u64,
    last_resume: Option<u64>,
}

impl Machine {
    pub fn new() -> Machine {
        Machine::default()
    }

    /// `now` is milliseconds on any steady clock; it only has to not run backwards.
    pub fn step(&mut self, now: u64, event: Event) -> Action {
        match event {
            Event::Started { live } => {
                self.playing = true;
                self.live = live;
                self.position_ms = 0;
                Action::Nothing
            }
            Event::Position { ms } => {
                self.position_ms = ms;
                Action::Nothing
            }
            Event::Resumed => {
                self.playing = true;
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
                let guarded = self.last_resume.is_some_and(|at| now.saturating_sub(at) < GUARD_MS);
                if !was_playing || !output_available || guarded {
                    return Action::Say(Note::Failed { code });
                }
                self.last_resume = Some(now);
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

    fn playing_at(machine: &mut Machine, live: bool, ms: u64) {
        machine.step(0, Event::Started { live });
        machine.step(0, Event::Position { ms });
    }

    #[test]
    fn a_broken_output_starts_the_track_again_at_the_same_place() {
        let mut machine = Machine::new();
        playing_at(&mut machine, false, 83_000);
        let action = machine.step(90_000, failed(true));
        assert_eq!(action, Action::Resume { note: Note::Restarting { code: "ESTRPIPE".into(), live: false }, position_ms: 83_000 });
    }

    #[test]
    fn a_radio_stream_starts_anew() {
        let mut machine = Machine::new();
        playing_at(&mut machine, true, 600_000);
        assert!(matches!(machine.step(1, failed(true)), Action::Resume { position_ms: 0, note: Note::Restarting { live: true, .. } }));
    }

    #[test]
    fn a_second_break_within_ten_seconds_is_only_said() {
        let mut machine = Machine::new();
        playing_at(&mut machine, false, 5_000);
        assert!(matches!(machine.step(20_000, failed(true)), Action::Resume { .. }));
        machine.step(20_500, Event::Resumed);
        assert!(matches!(machine.step(29_999, failed(true)), Action::Say(Note::Failed { .. })));
        machine.step(30_000, Event::Resumed);
        assert!(matches!(machine.step(30_000, failed(true)), Action::Resume { .. }), "ten seconds after the first start, which the second break did not move");
    }

    #[test]
    fn no_default_output_means_no_start() {
        let mut machine = Machine::new();
        playing_at(&mut machine, false, 1_000);
        assert_eq!(machine.step(5, failed(false)), Action::Say(Note::Failed { code: "ESTRPIPE".into() }));
    }

    #[test]
    fn a_pause_from_a_headset_stays_a_pause() {
        let mut machine = Machine::new();
        playing_at(&mut machine, false, 1_000);
        let who = Source::MediaControls(Some("headset".into()));
        assert_eq!(machine.step(5, Event::Paused(who.clone())), Action::Say(Note::Paused(who)));
        // An error while paused is no reason to start playing.
        assert!(matches!(machine.step(6, failed(true)), Action::Say(Note::Failed { .. })));
    }

    #[test]
    fn a_stop_by_a_key_stays_a_stop() {
        let mut machine = Machine::new();
        playing_at(&mut machine, false, 1_000);
        assert_eq!(machine.step(5, Event::Stopped(Source::Key)), Action::Say(Note::Stopped(Source::Key)));
        assert!(matches!(machine.step(6, failed(true)), Action::Say(Note::Failed { .. })));
    }

    #[test]
    fn the_end_of_the_queue_is_not_a_break() {
        let mut machine = Machine::new();
        playing_at(&mut machine, false, 1_000);
        machine.step(5, Event::Finished);
        assert!(matches!(machine.step(6, failed(true)), Action::Say(_)));
    }
}
