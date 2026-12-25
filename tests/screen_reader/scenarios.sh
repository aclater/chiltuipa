#!/bin/bash
# The scenarios. Runs INSIDE the container after session.sh is ready.
# A check marked BUG=<issue> is a known bug: it is expected to fail, and it
# turns into an error when it starts to pass, so the marker gets removed.
# shellcheck disable=SC1091
. /bench/lib.sh
: > "$RESULTS/report.md"
# Closes what is open and goes to the first row of a tab. The tabs are Home, Albums, Artists, Tracks.
albums() { press Escape; press Escape; press Escape; command_line "go library"; press Home; }
command_line() { press colon; typeit "$1"; press Return; }

section "Start (home page)"
# At start, what Orca said is in the log before our mark. Nothing is pressed: the first row has to be
# said by itself when the library is read.
wait_said 'Morning Field|Stones' 120 || { _result "Orca spoke at start" 1 "" "Orca did not speak at start"; }
SAID=$(cat "$LOG"); SAID_FLAT=$(tr '\n' ' ' <<<"$SAID" | tr -s ' ')
record "the start, without a key"
spoken "the page title / program name is spoken at start" 'Chiltuipa'
spoken "the first album is spoken at start" 'Morning Field|Stones'
if grep -qE 'Morning Field|Stones' <<<"$SAID_FLAT"; then no_garbage "no drawing characters in what is spoken at start"; else _result "no drawing characters in what is spoken at start" 1 "" "no sentence of ours was spoken at start"; fi
spoken "the active tab is named as selected or current" 'Home[ ,.]*(selected|current|active)'
press End; press Home   # let Orca settle on the window before the first checked key
press j; record "j on the home page"
spoken "j speaks a row of the home page" 'Morning Field|Stones|Start of list|End of list'
press Down; record "Down on the home page"
spoken "Down on the home page speaks the end of the list" 'End of list'

section "Library (Albums tab)"
press Home; press g t; record "gt (next tab)"
spoken "the new tab is named" 'Tab Albums, 2 of 4'
spoken "the first row of the new tab is spoken" 'Morning Field'
press End; press Home; record "Home on the album list"
spoken "Home speaks the first album" 'Morning Field'
press Down; record "Down on the album list"
spoken "Down on the album list speaks the next album" 'Stones'
spoken "Down speaks the selected album" 'Stones'
cursor_on "the cursor is on the selected album (Down)" 'Stones'
press Up; record "Up on the album list"
spoken "Up speaks the selected album" 'Morning Field'
cursor_on "the cursor is on the selected album (Up)" 'Morning Field'
for round in 1 2 3; do
  press j; record "j (vi key) on the album list, round $round"
  spoken "j speaks the selected album (vi keymap), round $round" 'Stones'
  not_spoken "j speaks only that album, round $round" 'Morning Field'
  cursor_on "the cursor is on the selected album (j), round $round" 'Stones'
  press k; record "k (vi key) on the album list, round $round"
  spoken "k speaks the selected album (vi keymap), round $round" 'Morning Field'
  cursor_on "the cursor is on the selected album (k), round $round" 'Morning Field'
done
press Down; press Down; record "Down at the end of the list"
spoken "Down at the end of the list speaks the end of the list" 'End of list'
said_once "Down at the end of the list says it once" 'End of list' BUG=#210
press Down; spoken "a second Down at the end says it again" 'End of list'
press j; record "j at the end of the list"
spoken "j at the end of the list says that it is the end" 'End of list'
said_once "and j says it once" 'End of list'
press k; spoken "k after the end speaks the album" 'Morning Field'
press k; spoken "k at the start says that it is the start" 'Start of list'

section "Album page"
albums; press Return; record "Enter on an album"
spoken "the album title is spoken when its page opens" 'Morning Field'
spoken "the first track is spoken" 'Dew'
no_garbage "no drawing characters on the album page"
cursor_on "the cursor is on the first track" 'Dew'
press Down; record "Down on the track list"
spoken "Down speaks the selected track" 'Gate'
cursor_on "the cursor is on the selected track" 'Gate'
press j; record "j on the track list"
spoken "j speaks the selected track" 'Lark'
cursor_on "the cursor is on the selected track (j)" 'Lark'
press Escape

section "Search"
press slash; record "/"
spoken "the search prompt is spoken" 'search'
typeit sto; record "typing a search"
not_spoken "typing does not read the page again" 'Nothing playing'
press Return; record "Enter in a search"
spoken "search results are spoken" 'Stones'
spoken "a result group is named" 'Albums|Tracks'
cursor_on "the cursor is on a result" 'Rain|Stones|Moss|Lantern'
albums

section "Queue"
press Return; press a; record "a (add to the queue)"
said_once "adding to the queue is confirmed in words exactly once" 'Added to the queue'
press j; press a; record "a on the next track"
said_once "the second one is confirmed too exactly once" "Added to the queue"
press space; spoken "pause is said in words on the album page" "paused"
press q; record "q (queue page)"
said_once "the queue page title is spoken exactly once" 'Queue'
spoken "the queued track is spoken" 'Dew'
spoken "the next track is spoken" 'Gate'
cursor_on "the cursor is on the queued track" 'Dew|Gate'
no_garbage "no drawing characters on the queue page"
press Home; press End; press k; record "k on the queue page"
spoken "k speaks the row of the queue" 'Dew|Start of list'
press Down; record "Down on the queue page"
spoken "Down speaks the row of the queue" 'Gate'
press d; record "d (remove from the queue)"
spoken "an edit of the queue is said in words" 'Remove from queue'
press u; record "u (undo)"
spoken "undo is said in words" 'Undo queue edit'
press Escape; record "leaving the queue page"
spoken "leaving the queue page speaks the row one is on" 'Morning Field'
albums

section "Help"
press question; record "? (help)"
said_once "the help page title is spoken exactly once" 'Keyboard Shortcuts'
spoken "a key and its command are spoken together" 'Space.*Play|:play'
no_garbage "no drawing characters or arrows-as-boxes on the help page"
for key in j Down Down k Up; do
  press "$key"; record "$key on the help page"
  speaks_sheet_line "$key on the help page speaks the first line of the sheet" "Keyboard Shortcuts"
done
press Escape; record "leaving the help"
spoken "leaving the help speaks the row one is on" 'Morning Field'
albums

section "Command line"
press colon; record ": (command line)"
something_spoken "opening the command line says something"
spoken "the command line prompt shows what to type" 'Command line'
typeit "bogus"; press Return; record "an unknown command"
said_once "an unknown command is spoken as an error exactly once" 'Unknown command'
spoken "the error is a whole sentence ending with a full stop" 'Unknown command; enter :help\.'
press Escape
command_line "add /nonexistent"; record "adding a folder that is not there"
said_once "a missing folder is spoken as an error exactly once" '/nonexistent does not exist'
not_spoken "the error is plain language, not an operating system code" 'os error'
press Escape
command_line "set playback.gapless maybe"; record "a refused setting"
said_once "a refused setting is spoken as an error exactly once" 'Invalid preference value'
press Escape

section "Settings page"
command_line "go settings"; record ":go settings"
said_once "the settings page title is spoken exactly once" 'Settings'
no_garbage "no drawing characters on the settings page"
rows_speak "settings" 6
press Home; press Return; record "Enter on a setting"
something_spoken "Enter on a setting says something"
press Escape; press Escape; press Escape
command_line "go settings"
press slash; typeit "zzzz"; record "a search without a result"
spoken "a search without a result is said" 'No setting matches'
press Escape; press Escape; press Escape; record "leaving the settings page"
albums; cursor_on "after the settings page the cursor is on an album" 'Morning Field'

section "Plugins page"
command_line "plugins"; record ":plugins"
said_once "the plugins page title is spoken exactly once" 'Plugins'
no_garbage "no drawing characters on the plugins page"
rows_speak "plugins" 4
press Home; press Return; record "Enter on a plugin"
spoken "what the plugin asks to be allowed is spoken" "asks to be allowed"
press n; record "n (no)"
spoken "a refusal is said in words" "The plugin stays off"
press u; record "u (remove a plugin)"
spoken "the question before a plugin is removed is spoken" 'Remove .?Bench first'
press n; record "n (no)"
spoken "that the plugin stays is said in words" "The plugin stays"
press Escape; record "leaving the plugins page"
spoken "leaving the plugins page speaks the row one is on" 'Morning Field'
press Escape; albums

section "Playlists"
command_line "playlists"; record ":playlists"
said_once "the playlists page title is spoken exactly once" 'Playlists'
spoken "a page without playlists says how to make one" 'No playlists yet'
command_line "playlist new Autumn"; record ":playlist new Autumn"
spoken "a new playlist is said in words" 'Made the playlist Autumn'
command_line "playlist new Summer"; command_line "playlist new Winter"
rows_speak "playlists" 4
no_garbage "no drawing characters on the playlists page"
press Home; press D; record "D (delete a playlist)"
said_once "the question before a playlist is deleted is a sentence exactly once" 'Delete the playlist Autumn\? y deletes, n keeps it'
press n; record "n (keep it)"
spoken "that the playlist is kept is said in words" 'Kept Autumn'
press D; press y; record "D and y"
said_once "that a playlist is deleted is said in words exactly once" 'Deleted the playlist Autumn'
albums; press D; record "D on an album"
spoken "D where no playlist is says what to do" 'Open a playlist, or put the cursor on one'
albums; press Return; press P; record "P on a track"
spoken "the title of the picker is spoken" 'Add 1 track to a playlist'
press Down; record "Down in the picker"
spoken "Down speaks the row of the picker" 'Winter'
cursor_on "the cursor is on the row of the picker" 'Winter'
press Up; record "Up in the picker"
spoken "Up speaks the row of the picker" 'Summer'
typeit "wi"; record "typing in the picker"
spoken "typing speaks the row that is left" 'Winter'
no_garbage "no drawing characters in the picker"
press Return; record "Enter in the picker"
spoken "that the track was added is said in words" 'Added 1 track to Winter'
command_line "playlists"; press End; press Return; record "Enter on a playlist"
spoken "the songs of a playlist are spoken" 'Dew'
albums

section "Themes and the first page"
command_line "theme dark"; record ":theme dark"
spoken "a new theme is said in words" 'dark'
command_line "theme pink"; record ":theme pink"
spoken "a theme that is not there is an error in words" 'theme'
press Escape
command_line "start albums"; record ":start albums"
spoken "the choice of the first page is said in words" 'albums page next time'
command_line "start home"; spoken "and back" 'home page next time'

section "Mouse notices"
command_line "mouse off"; record ":mouse off"
spoken "turning the mouse off is said in words" 'mouse'
command_line "mouse on"; record ":mouse on"
spoken "turning the mouse on is said in words" 'mouse'

section "Ratings"
albums; press Return; record "Enter on an album"
press asterisk; record "* (the question)"
spoken "the question for the stars is spoken" '0 to 5 stars'
press 3; record "* 3 (rate the selected track)"
spoken "the new rating is spoken in words" '3 stars: Dew'
something_spoken "rating a track says something"
press j; press k; record "back on the rated track"
spoken "the stars are spoken with the track" '3 stars'
press asterisk; press 3; record "* 3 again (clear the rating)"
spoken "clearing the rating is spoken in words" 'Unrated: Dew'
press f; record "f (favorite)"
spoken "a favorite is spoken in words" 'Favorite: Dew'
press f; record "f again (not a favorite)"
spoken "taking the favorite off is spoken in words" 'Not a favorite: Dew'
albums

section "Playing"
press Return; press Return; record "Enter on a track (play)"
spoken "starting playback is spoken as words" 'playing: Dew'
no_garbage "no progress bar drawing is spoken while playing"
settle 1; mark; sleep 8; collect
silent "playing is quiet when nothing is pressed (no chatter from the clock)"
press z; record "z (cover view)"
said_once "the cover view says so exactly once" 'Cover view'
not_spoken "the arrow between source and output is not read as a sign" 'arrow|right|→'
no_garbage "no drawing characters in the cover view"
press z; record "z again (leave the cover view)"
spoken "leaving the cover view says the row one is on" 'Dew'
press End; press j; record "j at the end of a list while music plays"
spoken "the end of a list is said while music plays" 'End of list'
press Down; spoken "and with Down" 'End of list'
press Home
press space; record "Space (pause)"
spoken "pause is said in words" "paused"
press space; record "Space (play again)"
spoken "playing again is said in words" "playing"
command_line "vol 50"; record ":vol 50"
spoken "the new volume is said in words" 'Volume 50 %'
command_line "lyrics"; record ":lyrics"
spoken "our sentence for the lyrics page is spoken" 'Lyrics, (The search failed|Searching)'
# Observed only, because it comes and goes: the terminal can hand Orca a new page in two pieces, and then its end is
# read twice (#210). A plain marker would turn the runs red in which it is right.
said_once "our sentence for the lyrics page is spoken exactly once" 'Lyrics, (The search failed|Searching)' BUG=~#210
no_garbage "no drawing characters on the lyrics page"
press j; record "j on the lyrics page"
something_spoken "j on the lyrics page says something"
command_line "lyrics nonsense"; record ":lyrics nonsense"
spoken "a wrong lyrics command is an error in words" 'Use :lyrics'
press Escape; press Escape; record "leaving the lyrics page"
press space

section "A list longer than the window"
command_line "add /many"; press Escape; albums
for _ in $(seq 60); do press End; caret_line_text | grep -q 'Record 40\|Stones' && screen_text | grep -q 'Record' && break; sleep 1; done
press Home; spoken "Home speaks the first row of the long list" 'Morning Field'
long=0 lost=0
for n in $(seq 1 32); do
  if [ $((n % 2)) = 1 ]; then press Down; else press j; fi
  record "step $n in the long list"
  row=$(caret_line_text | grep -oE 'Record [0-9]+|Stones')
  if [ -n "$row" ] && grep -qF -- "$row" <<<"$SAID_FLAT"; then long=$((long + 1)); else lost=$((lost + 1)); note "lost at step $n: row '$row'"; fi
done
[ "$lost" = 0 ]; _result "every step through a list longer than the window speaks its row" $? "" "$lost of 32 steps did not"
press Next; record "Page Down in the long list"
spoken "Page Down speaks the row it went to" 'Record [0-9]+|Stones'
press Prior; record "Page Up in the long list"
spoken "Page Up speaks the row it went to" 'Record [0-9]+|Stones|Morning Field'
press End; record "End in the long list"
spoken "End in the long list speaks its last rows" 'Record 40'

section "Outputs page"
# Last, because it leaves the output of the bench. The devices in the list are only names here: the container
# has no sound device, so playing on one is the error a person gets when a device is gone.
press Escape; albums
command_line "outputs"; record ":outputs"
said_once "the outputs page title is spoken exactly once" 'Outputs'
no_garbage "no drawing characters on the outputs page"
rows_speak "outputs" 2
press Home; press Down; press Return; record "Enter on an output"
spoken "choosing an output is said in words" 'Asked Chilpa|Now using|no output|cannot|could not'
press Escape; record "leaving the outputs page"
spoken "leaving the outputs page speaks the row one is on" 'Morning Field'
albums; press Return; press Return; settle 3 20; collect; record "playing on a device that is not there"
spoken "an output that fails is an error in words" 'the device is gone'
not_spoken "and not a code" 'os error|ENOENT|errno'

section "The log of what was spoken"
# The module is still running and was never asked to quit, and the log exists and has text: a module that died
# along the way, or never started, leaves a log that proves nothing.
pid=$(cat /run/bench/module.pid 2>/dev/null)
if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null && [ ! -e /run/bench/module.quit ] && [ -s "$LOG" ]; then broke=0; else broke=1; fi
_result "the module that writes the log ran to the end (claims no speech; red means this run proves nothing)" "$broke" "" "module pid '${pid:-none}' alive: $([ -n "$pid" ] && kill -0 "$pid" 2>/dev/null && echo yes || echo no); quit marker: $([ -e /run/bench/module.quit ] && echo yes || echo no); log: $(wc -c < "$LOG" 2>/dev/null || echo missing) bytes"

finish
