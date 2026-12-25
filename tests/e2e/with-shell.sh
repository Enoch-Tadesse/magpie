#!/usr/bin/env bash
# Helper of session.sh: starts GNOME Shell on the private bus, waits until
# windows can get the focus, then runs the given command.
set -euo pipefail

# An empty system bus: the real one would let the shell talk to the login
# manager and wait for hardware services.
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$MAGPIE_WORK/run/system-bus"
dbus-daemon --session --nofork --address="$DBUS_SYSTEM_BUS_ADDRESS" &
system_bus=$!

gnome-shell --headless --virtual-monitor 1280x1000 --wayland-display "$WAYLAND_DISPLAY" \
    > "$MAGPIE_WORK/shell.log" 2>&1 &
shell=$!
trap 'kill "$shell" "$system_bus" 2> /dev/null; wait 2> /dev/null || true' EXIT

is_ready() {
    local reply
    reply="$(gdbus call --session --timeout 2 -d org.gnome.Shell -o /org/gnome/Shell \
        -m org.gnome.Shell.Eval "testInput.ready" 2> /dev/null)" || return 1
    [[ "$reply" == "(true, 'true')" ]]
}

for _ in $(seq 200); do
    if is_ready; then
        "$@"
        exit
    fi
    sleep 0.1
done
echo "GNOME Shell did not start; see shell.log with MAGPIE_KEEP=1"
exit 1
