#!/bin/bash
# The scenarios. Runs INSIDE the container after session.sh is ready.
# A check marked BUG=<issue> is a known bug: it is expected to fail, and it
# turns into an error when it starts to pass, so the marker gets removed.
# shellcheck disable=SC1091
. /bench/lib.sh
: > "$RESULTS/report.md"
home() { press Escape; press Escape; press Escape; press Home; }

section "Library (Albums tab) at start"

# At start, what Orca said is in the log before our mark; read the first part of the log.
SAID=$(cat "$LOG"); SAID_FLAT=$(tr '\n' ' ' <<<"$SAID" | tr -s ' ')
spoken "the page title / program name is spoken at start" 'Chiltuipa'
spoken "the first album is spoken at start" 'Morning Field'
no_garbage "no drawing characters in what is spoken at start" BUG=#100
spoken "the active tab is named as selected or current" '(Albums[ ,.]*(selected|current|active))|((selected|current|active)[ ,.]*Albums)' BUG=#101

press End; press Home   # let Orca settle on the window before the first checked key
press Down; record "Down on the album list"
something_spoken "Down on the album list says something"
spoken "Down speaks the selected album" 'Stones'
cursor_on "the cursor is on the selected album (Down)" 'Stones'
press Up; record "Up on the album list"
spoken "Up speaks the selected album" 'Morning Field'
cursor_on "the cursor is on the selected album (Up)" 'Morning Field'
press j; record "j (vi key) on the album list"
spoken "j speaks the selected album (vi keymap)" 'Stones' BUG=~#99
cursor_on "the cursor is on the selected album (j)" 'Stones'
press k; spoken "k speaks the selected album (vi keymap)" 'Morning Field' BUG=~#99
press Down; press Down; record "Down at the end of the list"
something_spoken "Down at the end of the list says something (no silent change)" BUG=~#99

section "Album page"
home; press Return; record "Enter on an album"
spoken "the album title is spoken when its page opens" 'Morning Field'
spoken "the first track is spoken" 'Dew'
no_garbage "no drawing characters on the album page" BUG=#100
cursor_on "the cursor is on the first track" 'Dew' BUG=~#102
press Down; record "Down on the track list"
spoken "Down speaks the selected track" 'Gate' BUG=~#99
cursor_on "the cursor is on the selected track" 'Gate' BUG=~#99
press Escape

section "Search"
press slash; record "/"
spoken "the search prompt is spoken" 'search'
typeit sto; record "typing a search"
press Return; record "Enter in a search"
spoken "search results are spoken" 'Stones' BUG=~#99
spoken "a result group is named" 'Albums|Tracks' BUG=~#99
cursor_on "the cursor is on a result" 'Rain|Stones|Moss|Lantern' BUG=~#102
home

section "Queue"
press Return; press a; record "a (add to the queue)"
spoken "adding to the queue is confirmed in words" 'Added to the queue'
press Escape; home; press q; record "q (queue page)"
spoken "the queue page title is spoken" 'Queue'
spoken "the queued track is spoken" 'Dew'
cursor_on "the cursor is on the queued track" 'Dew' BUG=~#102
no_garbage "no drawing characters on the queue page" BUG=#100
press Escape; home

section "Help"
press question; record "? (help)"
spoken "the help page title is spoken" 'Keyboard Shortcuts'
spoken "a key and its command are spoken together" 'Space.*Play|:play'
no_garbage "no drawing characters or arrows-as-boxes on the help page" BUG=#100
press Escape; home

section "Command line"
press colon; record ": (command line)"
something_spoken "opening the command line says something"
spoken "the command line prompt shows what to type" ':|command'
typeit "bogus"; press Return; record "an unknown command"
spoken "an unknown command is spoken as an error" 'Unknown command'
spoken "the error is a whole sentence ending with a full stop" 'Unknown command; enter :help\.'
press Escape
press colon; typeit "add /nonexistent"; press Return; record "adding a folder that is not there"
spoken "a missing folder is spoken as an error" 'No such file'
not_spoken "the error is plain language, not an operating system code" 'os error' BUG=#103
press Escape
press colon; typeit "set playback.gapless maybe"; press Return; record "a refused setting"
spoken "a refused setting is spoken as an error" 'Invalid preference value'
press Escape

section "Settings page"
press colon; typeit "go settings"; press Return; record ":go settings"
spoken "the settings page says it is not available" 'not in the console version'
spoken "the settings page title is spoken" 'Settings'
press Escape; home

section "Tabs"
press g t; record "gt (next tab)"
something_spoken "gt says something"
spoken "the new tab is named" 'Artists' BUG=#101
press Escape; home

section "Ratings"
home; press Return; record "Enter on an album"
press asterisk; press 3; record "* 3 (rate the selected track)"
spoken "the new rating is spoken in words" 'Dew: 3 stars'
something_spoken "rating a track says something"
press asterisk; press 3; record "* 3 again (clear the rating)"
spoken "clearing the rating is spoken in words" 'Dew: Unrated'
press f; record "f (favorite)"
spoken "a favorite is spoken in words" 'Dew: Favorite'
press f; record "f again (not a favorite)"
spoken "taking the favorite off is spoken in words" 'Dew: Not a favorite'
press Escape; home

section "Playing"
press Return; press Return; record "Enter on a track (play)"
spoken "starting playback is spoken as words" 'playing|Dew' 
not_spoken "no progress bar drawing is spoken while playing" '━|characters' BUG=#100
settle 1; mark; sleep 8; collect
[ ${#SAID_FLAT} -lt 40 ]; _result "playing is quiet when nothing is pressed (no chatter from the clock)" $? "" "spoken without a key: $SAID_FLAT"
press space; record "Space (pause)"
spoken "pause is said in words" "paused" BUG=#103

finish
