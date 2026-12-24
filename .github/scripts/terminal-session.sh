#!/bin/bash
# chiltuipa in a real terminal emulator on a virtual display: --probe, then a
# whole session (start, first frame, end), with the terminal's settings
# compared before and after each, and what the program found out about the
# terminal checked in its log.
# Usage: terminal-session.sh xterm|vte|kitty|foot PATTERN CHILTUIPA
# PATTERN is a regular expression the program's line about the terminal has to
# match. X11 terminals are ended with Ctrl+Q typed into them; the Wayland one
# has no way to type from outside and is ended with SIGTERM once it has drawn.
set -euo pipefail
name=$1
expect=$2
bin=$(realpath "$3")
work=$(realpath "$(mktemp -d)")

# What runs inside the terminal, with the terminal as its standard output, as
# the program asks the terminal questions there.
cat > "$work/inner.sh" <<'INNER'
#!/bin/bash
work=$1
bin=$2
cd "$work"
export HOME="$work" XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data" XDG_CACHE_HOME="$work/cache" XDG_STATE_HOME="$work/state"
export DBUS_SESSION_BUS_ADDRESS=unix:path=/dev/null CHILPA_DEV=1 CHILPA_CAPTURE_REALTIME=1
unset DISPLAY WAYLAND_DISPLAY
# Some terminals (VTE) set the pseudo-terminal up a moment after they start.
sleep 1
stty -g > termios.before
stty -a > stty.before
# What the terminal says to the question every terminal answers (for the log).
saved=$(stty -g)
stty raw -echo
printf '\033[c' > /dev/tty
IFS= read -r -s -t 3 -d c reply < /dev/tty
stty "$saved"
printf '%s\n' "$reply" | cat -v > da.txt
"$bin" --probe > /dev/tty
echo $? > probe.status
stty -g > termios.probe
stty -a > stty.probe
# The program's own process id is written down, so that the end by signal is sent to it and to nothing by name.
sh -c 'echo $$ > pid; exec "$0" --output file:capture --log "$1"' "$bin" "$work/log"
echo $? > status
stty -g > termios.after
stty -a > stty.after
# Which modes the terminal has now, asked of it (DECRQM): 1 is set, 2 is reset.
saved=$(stty -g)
stty raw -echo
printf '\033[?1049$p\033[?25$p\033[?2004$p' > /dev/tty
: > modes.txt
for _ in 1 2 3; do
    IFS= read -r -s -t 3 -d y reply < /dev/tty || break
    printf '%s\n' "${reply#*\[}" >> modes.txt
done
stty "$saved"
touch done
INNER
chmod +x "$work/inner.sh"

class=
case $name in
    xterm)
        class=XTerm
        cmd=(xterm -ti vt340 -geometry 100x30 -e "$work/inner.sh" "$work" "$bin")
        ;;
    vte)
        class=Xfce4-terminal
        cmd=(xfce4-terminal --disable-server --geometry=100x30 -x "$work/inner.sh" "$work" "$bin")
        ;;
    kitty)
        class=kitty
        cmd=(kitty --config NONE -o confirm_os_window_close=0 -o allow_remote_control=socket-only --listen-on "unix:$work/kitty.sock" "$work/inner.sh" "$work" "$bin")
        ;;
    foot)
        export NO_KEYS=1
        export XDG_RUNTIME_DIR="$work/run"
        mkdir -m 700 "$XDG_RUNTIME_DIR"
        # A compositor with no screen, which ends when its one client does.
        cmd=(env -u DISPLAY WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 cage -- foot "$work/inner.sh" "$work" "$bin")
        ;;
    *)
        echo "unknown terminal $name" >&2
        exit 2
        ;;
esac

"${cmd[@]}" > "$work/terminal.log" 2>&1 &
terminal=$!

wait_for() {
    local until=$((SECONDS + $2))
    until eval "$1"; do
        if [ "$SECONDS" -ge "$until" ]; then
            return 1
        fi
        sleep 0.5
    done
}

if wait_for "grep -q 'first frame after' '$work/log' 2> /dev/null" 90; then
    sleep 1
    if [ "$name" = kitty ]; then
        kitten @ --to "unix:$work/kitty.sock" get-text > "$work/screen.txt" 2>&1 || true
    fi
    if [ -n "${NO_KEYS:-}" ]; then
        # No keys to type from outside a Wayland compositor: the same end as a closed terminal.
        kill -TERM "$(cat "$work/pid")" || true
    else
        # xdotool needs the X display: this script runs under xvfb-run only (see terminals.yml).
        window=$(xdotool search --sync --onlyvisible --class "$class" | head -n 1)
        xdotool windowfocus --sync "$window" || true
        xdotool key --clearmodifiers ctrl+q
    fi
fi
wait_for "[ -e '$work/done' ]" 60 || true
kill "$terminal" 2> /dev/null || true

failed=0
fail() {
    echo "FAILED: $1"
    failed=1
}
echo "--- log"
cat "$work/log" 2> /dev/null || true
echo "--- terminal"
cat "$work/terminal.log"
echo "--- device attributes: $(cat "$work/da.txt" 2> /dev/null)"
diff "$work/stty.before" "$work/stty.probe" > "$work/stty.diff" 2>&1 || { echo "--- stty before and after --probe"; cat "$work/stty.diff"; }
diff "$work/stty.before" "$work/stty.after" > "$work/stty.diff" 2>&1 || { echo "--- stty before and after the session"; cat "$work/stty.diff"; }
echo "--- settings before, after --probe, after the session"
cat "$work/termios.before" "$work/termios.probe" "$work/termios.after" 2> /dev/null
echo "--- checks"
grep -a 'chiltuipa: terminal=' "$work/log" > /dev/null 2>&1 || fail "the program never said what the terminal is"
grep -aE "chiltuipa: $expect" "$work/log" > /dev/null 2>&1 || fail "its line about the terminal does not match $expect"
[ "$(cat "$work/probe.status" 2> /dev/null)" = 0 ] || fail "--probe did not end with 0"
[ "$(cat "$work/status" 2> /dev/null)" = 0 ] || fail "the session did not end with 0"
! grep -q panicked "$work/log" || fail "a panic"
before=$(cat "$work/termios.before" 2> /dev/null)
[ -n "$before" ] || fail "no settings were read"
[ "$before" = "$(cat "$work/termios.probe" 2> /dev/null)" ] || fail "--probe left the terminal's settings changed"
[ "$before" = "$(cat "$work/termios.after" 2> /dev/null)" ] || fail "the session left the terminal's settings changed"
[ -e "$work/done" ] || fail "the session never finished"
for want in "?1049;2$" "?25;1$" "?2004;2$"; do
    grep -qF -- "$want" "$work/modes.txt" 2> /dev/null || fail "after the session the terminal does not report $want (alternate screen off, cursor shown, paste off): $(tr '\n' ' ' < "$work/modes.txt" 2> /dev/null)"
done
if [ "$name" = kitty ]; then
    grep -q "Nothing playing" "$work/screen.txt" || fail "the screen of the terminal does not show the window: $(cat "$work/screen.txt")"
fi
rm -rf "$work"
exit "$failed"
