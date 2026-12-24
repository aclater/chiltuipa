#!/bin/bash
# chiltuipa in a real terminal emulator on a virtual display: --probe, then a
# whole session (start, first frame, end), with the terminal's settings
# compared before and after each, and what the program found out about the
# terminal checked in its log.
# Usage: terminal-session.sh xterm|vte|kitty|foot PATTERN CHILTUIPA
# PATTERN is a regular expression the program's line about the terminal has to
# match. X11 terminals are ended with Ctrl+Q typed into them; the Wayland one
# has no way to type from outside and is ended with SIGTERM.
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
stty -g > termios.before
"$bin" --probe > /dev/tty
echo $? > probe.status
stty -g > termios.probe
if [ -n "${NO_KEYS:-}" ]; then
    timeout --preserve-status -s TERM 8 "$bin" --output file:capture --log "$work/log"
else
    "$bin" --output file:capture --log "$work/log"
fi
echo $? > status
stty -g > termios.after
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
        cmd=(kitty --config NONE -o confirm_os_window_close=0 "$work/inner.sh" "$work" "$bin")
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

if [ -z "${NO_KEYS:-}" ]; then
    if wait_for "grep -q 'first frame after' '$work/log' 2> /dev/null" 90; then
        sleep 1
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
rm -rf "$work"
exit "$failed"
