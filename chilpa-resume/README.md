# chilpa-resume

What to do when playback ends or pauses without the listener asking: say who did it, and when the
output broke, start the same track again once. A pure state machine, `event in, action out`: no
terminal, no clock, no Chilpa. The caller passes the time with each event.

- **Needs:** nothing from Chilpa and no dependency at all (it takes plain data; a frontend fills it
  from `chilpa-api`'s `NowPlaying`, its events and the media controls).
- **Wiring:** a frontend calls `Machine::step(now, event)` for each thing that happened and does
  what the returned `Action` says: show the `Note`, and when asked, play the track again from
  `position_ms` (a live stream: anew). The text of a `Note` is the frontend's, through `t()`.
- **Rules:** a pause or a stop by a key, the media controls (a headset's button) or anything else is
  a pause or stop and is never undone. A failure of the output with a default output present starts
  the track again once; a second failure within 10 seconds is only said, so there is no loop.
- **Tests:** unit tests for each rule, and a property test over thousands of generated event
  sequences (a small seeded generator, no extra dependency) checking that two resumes are never
  less than 10 seconds apart and that none follows a pause or stop. `cargo test -p chilpa-resume`.
