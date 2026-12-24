#!/bin/bash
# chiltuipa in a real terminal emulator on a virtual display: what --probe says
# there, and a whole session (start, first frame, Ctrl+Q) with the terminal's
# settings compared before and after.
# Usage: terminal-session.sh xterm|vte|kitty|foot PATTERN CHILTUIPA
# PATTERN is a regular expression the probe line has to match.
set -euo pipefail
name=$1
expect=$2
bin=$(realpath "$3")
work=$(mktemp -d)
work=$(realpath "$work")

# What runs inside the terminal. Its stdout has to be the terminal itself, as
# the program asks the terminal questions there: script keeps a copy of what
# the probe wrote and passes everything through.
cat > "$work/inner.sh" <<'INNER'
#!/bin/bash
work=$1
bin=$2
cd "$work"
export HOME="$work" XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data" XDG_CACHE_HOME="$work/cache" XDG_STATE_HOME="$work/state"
export DBUS_SESSION_BUS_ADDRESS=unix:path=/dev/null CHILPA_DEV=1 CHILPA_CAPTURE_REALTIME=1
unset DISPLAY WAYLAND_DISPLAY
stty -g > termios.before
script -qec "$bin --probe" probe.txt > /dev/null
if [ -z "${PROBE_ONLY:-}" ]; then
    "$bin" --output file:capture --log "$work/log"
    echo $? > status
fi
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
        # A Wayland terminal has no keys to press from outside: the probe only.
        export PROBE_ONLY=1
        export XDG_RUNTIME_DIR="$work/run"
        mkdir -m 700 "$XDG_RUNTIME_DIR"
        weston --backend=headless --renderer=pixman --socket=wl-chiltuipa --idle-time=0 > "$work/weston.log" 2>&1 &
        until [ -S "$XDG_RUNTIME_DIR/wl-chiltuipa" ]; do sleep 0.2; done
        cmd=(env -u DISPLAY WAYLAND_DISPLAY=wl-chiltuipa foot "$work/inner.sh" "$work" "$bin")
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

if [ -z "${PROBE_ONLY:-}" ]; then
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
echo "--- probe"
tr -d '\r' < "$work/probe.txt" | grep -a 'terminal=' || fail "no probe line"
tr -d '\r' < "$work/probe.txt" | grep -aE "$expect" > /dev/null || fail "the probe line does not match $expect"
if [ -z "${PROBE_ONLY:-}" ]; then
    echo "--- log"
    cat "$work/log" 2> /dev/null || true
    [ "$(cat "$work/status" 2> /dev/null)" = 0 ] || fail "the session did not end with 0"
    ! grep -q panicked "$work/log" || fail "a panic"
fi
[ "$(cat "$work/termios.before" 2> /dev/null)" = "$(cat "$work/termios.after" 2> /dev/null)" ] || fail "the terminal's settings are not as they were"
[ -e "$work/done" ] || fail "the session never finished"
echo "--- terminal"
cat "$work/terminal.log"
rm -rf "$work"
exit "$failed"
