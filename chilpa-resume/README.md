# chilpa-resume

What to do when playback ends or pauses without the listener asking: say who did it, and when the
output broke, start the same track again. A pure state machine, event in and action out: no
terminal, no clock, no Chilpa. The caller passes the time with each event.

- **Needs:** nothing from Chilpa and no dependency at all. It takes plain data; a frontend fills it
  from `chilpa-api`'s `NowPlaying`, its events and the media controls.
- **Wiring:** a frontend calls `Machine::step(now, event)` for each thing that happened and does what
  the returned `Action` says: show the `Note`, and when asked, play the track again from
  `position_ms` (a live stream: anew). The words of a `Note` are the frontend's, through `t()`. The
  sender's name and the failure code come from other programs: strip control characters before
  drawing them.
- **Rules:** a pause or a stop, by a key, the media controls (a headset's button) or anything else,
  stays a pause or stop and is never undone. A failure of the output with a default output present
  starts the track again, at most once in 10 seconds and at most three times in five minutes; past
  that it is only said, so a failing output cannot make a loop.
- **Tests:** unit tests for each rule, and a generated-sequence test (3000 seeded sequences of 200
  events against a plain model; a small generator, no extra dependency) that checks the place a
  start resumes at, the notes and sources, and the 10 s and three-in-five-minutes limits. Replay one
  with `CHILPA_RESUME_SEED=123 cargo test -p chilpa-resume`; a failure prints the seed and the events.
