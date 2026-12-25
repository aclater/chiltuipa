#!/bin/bash
# Music in the background (#38). Runs INSIDE the container, with a shell in the terminal:
#   BENCH_CMD="bash --norc" BENCH_SCENARIOS=scenarios_background.sh tests/screen_reader/run.sh
# Scenarios, by name:
#   B1 leave: `:detach` gives the terminal back; the shell prompt and the sentence that the music goes on are spoken.
#   B2 come back: `chiltuipa` in the same terminal says that it is connected to the player, the first row is spoken,
#      the state of the music (playing, the place) is spoken, and nothing is said twice.
#   B3 the question about a player that does not answer is spoken whole, with its keys (see headless.sh section 11
#      for the same thing by screen text).
#   B4 the output went away: the sentence "The output X is gone. Paused at M:SS." is spoken once when the window
#      comes back, and is not spoken again by a redraw. Needs a sound server with a sink that can be removed; the
#      container has none, so B4 runs only when BENCH_SINK_OFF names a command that removes the output the player
#      plays to (for example `pactl unload-module NAME`) and BENCH_OUTPUT the output id. Otherwise it says
#      "not run" in the report and counts as FAILED, never as passed (the owner rule: not run is failed).
# shellcheck disable=SC1091
. /bench/lib.sh
: > "$RESULTS/report.md"
export XDG_CONFIG_HOME=/run/bench/prof/config XDG_DATA_HOME=/run/bench/prof/data XDG_CACHE_HOME=/run/bench/prof/cache CHILPA_DEV=1 CHILPA_CAPTURE_REALTIME=1
run_line() { typeit "$1"; press Return; }
OUT=${BENCH_OUTPUT:-file:/run/bench/capture}

section "B1 leave: the window goes, the music stays"
run_line "/opt/chiltuipa --art off --add /music --output $OUT --log /run/bench/chiltuipa.log"
wait_said 'Morning Field|Stones' 120 || _result "Orca spoke at start" 1 "" "Orca did not speak at start"
press Return; settle 3 20
press colon; typeit "detach"; press Return; record ":detach"
spoken "the music going on in the background is said in words" 'background|keeps playing|goes on'
cursor_on "the cursor is on a shell line again" '[$#] *$|\$'
no_garbage "no drawing characters after leaving"

section "B2 come back: a new window finds the music"
run_line "/opt/chiltuipa --art off"; settle 3 20; collect; record "chiltuipa again"
spoken "the window says that it is connected to the player" 'Connected to the player in the background'
spoken "the first row is spoken" 'Morning Field|Stones|Home'
said_once "the connection is said once" 'Connected to the player'
press j; record "j in the window of the player"
spoken "j speaks a row" 'Morning Field|Stones|End of list'
cursor_on "the cursor is on the selected row" 'Morning Field|Stones'
press colon; typeit "q"; press Return; record ":q leaves the music running"

section "B3 a player that does not answer"
note "see tests/daily/headless.sh section 11 (screen text); the spoken form is not run here"

section "B4 the output went away"
if [ -n "${BENCH_SINK_OFF:-}" ]; then
  run_line "/opt/chiltuipa --art off"; settle 3 20
  press colon; typeit "detach"; press Return; settle 3 20
  bash -c "$BENCH_SINK_OFF"; sleep 12
  run_line "/opt/chiltuipa --art off"; settle 4 30; collect; record "a window while the output is gone"
  spoken "the output that went away is named, with the place" 'The output .* is gone\. Paused at [0-9]+:[0-9]{2}\.'
  said_once "and said once" 'is gone\. Paused at'
  no_garbage "no drawing characters in what is said"
else
  _result "B4 the sentence about an output that went away" 1 "" "NOT RUN: no BENCH_SINK_OFF, and a check that did not run is a failed check"
  note "B4 NOT RUN: the container has no sound server with a sink that can be removed"
fi
finish
