#!/bin/bash
# Music without a window (#38), with the real program: play, :detach, close the terminal, come back,
# control it, leave a hundred times, kill the window, kill the player, two windows, media keys, stop.
# headless.sh -b PROGRAM [-o OUTDIR] [-n TIMES] [-m MUTANT]; sound goes to a file, the session bus is private.
# shellcheck disable=SC2155,SC1091
set -u
HERE=$(cd "$(dirname "$0")" && pwd); export HERE
BIN=; OUT=; TIMES=100; MUTANT=
while getopts b:o:n:m: o; do case $o in b) BIN=$OPTARG;; o) OUT=$OPTARG;; n) TIMES=$OPTARG;; m) MUTANT=$OPTARG;; *) exit 2;; esac; done
[ -n "$BIN" ] && [ -x "$BIN" ] || { echo "-b PROGRAM is needed" >&2; exit 2; }
BIN=$(readlink -f "$BIN")
OUT=${OUT:-/var/tmp/chiltuipa-headless-$$}; mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd); RESULTS=$OUT
SOCK=$OUT/tmux.sock; : >"$OUT/report.txt"
. "$HERE/lib.sh"
export LC_ALL=C.UTF-8
P=$OUT/p
note "program: $BIN ($("$BIN" --version 2>&1 | head -1)); output: $OUT; mutant: ${MUTANT:-none}"

mkdir -p "$P"/{tmp,run,config/chiltuipa}; chmod 700 "$P/run"
echo "start = albums" >"$P/config/chiltuipa/config"
in_profile() { env -u DISPLAY -u WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS="$BUS" CHILPA_DEV=1 CHILPA_CAPTURE_REALTIME=1 XDG_CONFIG_HOME="$P/config" XDG_DATA_HOME="$P/data" \
    XDG_CACHE_HOME="$P/cache" XDG_STATE_HOME="$P/state" TMPDIR="$P/tmp" XDG_RUNTIME_DIR="$P/run" "$@"; }
export -f in_profile; export BIN P
# The pids that listen on the player's socket, as the kernel says; one line for each player.
players() { ss -xlpnH 2>/dev/null | grep -F "$P/run/chiltuipa/" | grep -oE 'pid=[0-9]+' | cut -d= -f2 | sort -u; }
cleanup() {
    T kill-server 2>/dev/null; T2 kill-server 2>/dev/null
    in_profile "$BIN" player --stop >/dev/null 2>&1
    local pid; for pid in $(players); do kill -9 "$pid"; done
    bus_stop
}
trap cleanup EXIT
bus_start || { echo "no private session bus" >&2; exit 2; }; export BUS
MUSIC=$OUT/music
if [ ! -e "$MUSIC/.done" ]; then
    for i in 1 2 3; do tone "$MUSIC/Long Band/Hours/0$i - Hour $i.flac" 1500 $((200 + 50 * i)) "Long Band" "Long Band" "Hours" "Hour $i" "$i" 2020 || exit 2; done
    touch "$MUSIC/.done"
fi

# window [ARGS]: the program in a fresh terminal, as a person starts it; what it leaves behind stays on the screen.
window() {
    T kill-server 2>/dev/null; sleep 0.1
    T -f /dev/null new-session -d -s chilpa -x 100 -y 30 "bash -c 'in_profile $BIN --log $P/log $*; echo left with \$?; sleep 3600'"
}
T2() { tmux -S "$OUT/tmux2.sock" "$@"; }
window2() { T2 -f /dev/null new-session -d -s chilpa -x 100 -y 30 "bash -c 'in_profile $BIN --log $P/log2; echo left with \$?; sleep 3600'"; }
wait2() { local u=$(( $(now) + ${2:-15} * 1000 )); while :; do T2 capture-pane -p -t chilpa | grep -qF -- "$1" && return 0; [ "$(now)" -gt "$u" ] && return 1; sleep 0.1; done; }
capture() { find "$P/tmp" "$P/data" "$P/cache" "$P/run" -type f -name '*captur*' 2>/dev/null | head -1; }
size() { stat -c %s "$1" 2>/dev/null || echo 0; }
sounds() { local a b; a=$(size "$CAP"); sleep 1; b=$(size "$CAP"); [ "$b" -gt "$a" ]; }
one_player() { local n; n=$(players | wc -l); [ "$n" = 1 ]; check "$1" $? "$n players: $(players | tr '\n' ' ')"; }
# watch_gap FILE MS: the longest time (ms) in which the sound file did not grow, looked at every 5 ms.
watch_gap() { perl -MTime::HiRes=time,sleep -e 'my($f,$ms)=@ARGV; my $end=time+$ms/1000; my($s,$t,$max)=(-s $f,time,0); while(time<$end){ sleep 0.005; my $n=-s $f; if($n!=$s){ my $d=time-$t; $max=$d if $d>$max; ($s,$t)=($n,time) } } my $d=time-$t; $max=$d if $d>$max; printf "%d\n",$max*1000' "$1" "$2"; }

note "== 1: play in an ordinary window"
window --output file:capture
wait_for "No music yet" 20; typeline ":add $MUSIC"
seen "H1 the record is there" "Hours  Long Band" 40
key Home Enter; sleep 1; key Enter
seen "H1 it plays" "Hour 1" 10; mp_wait_status Playing 10; check "H1 the desktop sees it play" $? "$(mp_status)"
sleep 2; CAP=$(capture); [ -n "$CAP" ]; check "H1 the sound goes to a file" $? "no capture file"
typeline ":vol 40"; seen "H1 volume is set" "volume 40%" 5
[ -z "$(players)" ]; check "H1 an ordinary window opens no socket" $?
quietest=$(watch_gap "$CAP" 3000)

note "== 2: :detach"
INODE=$(stat -c %i "$CAP"); BEFORE=$(size "$CAP")
watch_gap "$CAP" 6000 >"$OUT/gap" & W=$!
sleep 1; p1=$(mp_position); t1=$(now)
if [ "$MUTANT" = quit-for-detach ]; then typeline ":q"; else typeline ":detach"; fi
seen "H2 it says that the music plays on" "The music plays on" 10
seen "H2 the shell has its prompt back" "left with 0" 5
terminal_clean "H2 the terminal is as it was"
wait $W; gap=$(cat "$OUT/gap"); note "      longest pause of the sound file: $gap ms at :detach, $quietest ms in ordinary playing"
[ "$gap" -le $((quietest + 60)) ]; check "H2 no gap at :detach" $? "$gap ms against $quietest ms"
[ "$(stat -c %i "$CAP")" = "$INODE" ] && [ "$(size "$CAP")" -gt "$BEFORE" ]; check "H2 the same stream goes on" $? "the file was made anew or stands still"
one_player "H2 one player answers"
T kill-server; sleep 1.5
sounds; check "H2 the terminal is closed and it still sounds" $?
p2=$(mp_position); t2=$(now); d=$(( (p2 - p1) / 1000 - (t2 - t1) ))
[ "${d#-}" -lt 1500 ]; check "H2 the place is where it must be" $? "off by $d ms"
# What was heard is the song without a missing or doubled sample: a sine keeps its phase.
note "== 3: media keys with no window"
mpris call "$MP" "$OBJ" org.mpris.MediaPlayer2.Player PlayPause; mp_wait_status Paused 5; check "H3 pause from the desktop" $? "$(mp_status)"
mpris call "$MP" "$OBJ" org.mpris.MediaPlayer2.Player PlayPause; mp_wait_status Playing 5; check "H3 play from the desktop" $? "$(mp_status)"

note "== 4: a new window finds it"
PLAYER=$(players)
window
seen "H4 the window shows the song" "Hour 1" 15
seen "H4 it says that it is connected" "background" 5
seen "H4 the volume came along" "volume 40%" 5
s=$(prog); m=$(( $(mp_position) / 1000000 )); d=$((m - ${s:-9999})); [ "${d#-}" -le 2 ]; check "H4 the time is the player's" $? "window ${s:-none}, player $m"
clock_moves "H4 the clock moves"
one_player "H4 still one player"; [ "$(players)" = "$PLAYER" ]; check "H4 it is the same one" $?
key Space; mp_wait_status Paused 5; check "H4 pause from the window" $? "$(mp_status)"
key Space; mp_wait_status Playing 5; check "H4 play from the window" $? "$(mp_status)"
key C-Right; seen "H4 the next song" "Hour 2" 5
u=$(( $(now) + 5000 )); while [ "$(mp_title)" != "Hour 2" ] && [ "$(now)" -lt "$u" ]; do sleep 0.1; done; [ "$(mp_title)" = "Hour 2" ]; check "H4 the player went on too" $? "$(mp_title)"
typeline ":vol 55"; seen "H4 the volume from the window" "volume 55%" 5
typeline ":seek 300"; sleep 1; s=$(prog); [ "${s:-0}" -ge 299 ] && [ "${s:-0}" -le 305 ]; check "H4 a jump in the song" $? "$s"
typeline ":q"; seen "H4 :q says that the music plays on" "The music plays on" 10; mp_wait_status Playing 3; check "H4 :q leaves it playing" $?

note "== 5: two windows"
window; wait_for "Hour 2" 15; window2; wait2 "Hour 2"; check "H5 the second window has the song" $?
key C-Right; wait2 "Hour 3" 5; check "H5 the second window follows the first" $?
T2 send-keys -t chilpa Space; mp_wait_status Paused 5; T2 send-keys -t chilpa Space; mp_wait_status Playing 5; check "H5 the second one steers too" $?
wpid=$(pgrep -f -- "^$BIN --log $P/log2" | head -1)
[ -n "$wpid" ] && kill -9 "$wpid" && sleep 1 && ! kill -0 "$wpid" 2>/dev/null; check "H5 the second window is killed" $? "pid ${wpid:-not found}"
T2 kill-server 2>/dev/null
mp_wait_status Playing 3; check "H5 a killed window does not stop the music" $? "$(mp_status)"; clock_moves "H5 the first window goes on"
one_player "H5 one player"

note "== 6: $TIMES times leaving and coming back"
bad=0 i=0; fd0=$(find "/proc/$PLAYER/fd" 2>/dev/null | wc -l); rss0=$(awk '/VmRSS/{print $2}' "/proc/$PLAYER/status")
while [ $i -lt "$TIMES" ]; do
    i=$((i + 1)); window
    wait_for "Hour" 15 || { bad=$((bad + 1)); note "      round $i: no song on the screen"; snap "round-$i"; }
    case $((i % 3)) in 0) T kill-server;; 1) typeline ":detach"; wait_for "The music plays on" 10 || { bad=$((bad + 1)); note "      round $i: detach"; };; 2) typeline ":q"; wait_for "The music plays on" 10 || { bad=$((bad + 1)); note "      round $i: q"; };; esac
    [ "$(players)" = "$PLAYER" ] || { bad=$((bad + 1)); note "      round $i: players $(players | tr '\n' ' ')"; }
done
[ $bad = 0 ]; check "H6 $TIMES rounds" $? "$bad went wrong"
sounds; check "H6 it still sounds" $?
sleep 2; fd1=$(find "/proc/$PLAYER/fd" 2>/dev/null | wc -l); rss1=$(awk '/VmRSS/{print $2}' "/proc/$PLAYER/status")
note "      descriptors $fd0 -> $fd1, memory $rss0 -> $rss1 KiB"
[ $((fd1 - fd0)) -le 2 ]; check "H6 no descriptor stays behind" $? "$fd0 -> $fd1"
[ $((rss1 - rss0)) -le 20000 ]; check "H6 the memory does not grow" $? "$rss0 -> $rss1 KiB"

note "== 7: the player is killed"
window; wait_for "Hour 3" 15; typeline ":seek 600"; sleep 12
kill -9 "$PLAYER"; seen "H7 the window says so" "The player has stopped" 10
key Space; sleep 0.5; u=$(( $(now) + 20000 )); while [ -z "$(players)" ] && [ "$(now)" -lt "$u" ]; do sleep 0.1; done
one_player "H7 a key starts it again"; seen "H7 the song is there again" "Hour 3" 10
mp_status | grep -q Playing; [ $? = 1 ]; check "H7 nothing plays by itself after a crash" $? "$(mp_status)"
key Space; mp_wait_status Playing 10; check "H7 it plays again" $? "$(mp_status)"
sleep 1; s=$(prog); [ "${s:-0}" -ge 595 ] && [ "${s:-0}" -le 625 ]; check "H7 from the same place" $? "$s, wanted about 612"

note "== 8: the end"
typeline ":qa"; seen "H8 :qa leaves" "left with 0" 10; [ -z "$(players)" ]; check "H8 :qa ended the player" $? "$(players)"
in_profile "$BIN" player --stop | grep -qF "Nothing is playing"; check "H8 --stop with nothing running says so" $?
window --output file:capture; wait_for "Hour" 15; sleep 1; key Space; mp_wait_status Playing 10; typeline ":headless"; seen "H8 :headless is the same" "The music plays on" 10
in_profile "$BIN" player --stop | grep -qF "The music has stopped"; check "H8 --stop ends it" $?; [ -z "$(players)" ]; check "H8 nobody is left" $? "$(players)"
[ ! -e "$P/run/chiltuipa/default/player.sock" ]; check "H8 no socket is left" $?
[ "$(sqlite3 "file:$P/data/chilpa/library.db?mode=ro" 'pragma integrity_check')" = ok ]; check "H8 the library is whole" $?
note "== $PASS good, $FAIL bad"
[ "$FAIL" = 0 ]
