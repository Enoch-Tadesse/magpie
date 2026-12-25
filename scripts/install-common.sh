# Shared by install.sh and uninstall.sh: where things go, and how to talk to
# the running session.
# shellcheck shell=bash disable=SC2034

app_id=app.magpie.Magpie
extension_uuid=magpie@magpie.app

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
data_home="${XDG_DATA_HOME:-${HOME:?}/.local/share}"
config_home="${XDG_CONFIG_HOME:-${HOME:?}/.config}"
cache_home="${XDG_CACHE_HOME:-${HOME:?}/.cache}"

binary_path="${HOME:?}/.local/bin/magpie"
desktop_path="$data_home/applications/$app_id.desktop"
icon_path="$data_home/icons/hicolor/scalable/apps/$app_id.svg"
service_path="$data_home/dbus-1/services/$app_id.service"
autostart_path="$config_home/autostart/$app_id.desktop"
extensions_dir="$data_home/gnome-shell/extensions"

fail() {
    echo "error: $*" >&2
    exit 1
}

# Usage: call_bus METHOD [ARGUMENT...]
call_bus() {
    gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
        --method "org.freedesktop.DBus.$1" "${@:2}" 2>/dev/null
}

# Prints the process ID of the running daemon; fails if there is none.
daemon_pid() {
    local reply
    reply="$(call_bus GetConnectionUnixProcessID "$app_id")" || return 1
    [[ "$reply" =~ \(uint32\ ([0-9]+),\) ]] && echo "${BASH_REMATCH[1]}"
}

# Ends the running daemon, if any. Fails if none was running.
stop_daemon() {
    local pid
    pid="$(daemon_pid)" || return 1
    kill "$pid" 2>/dev/null || return 1
    for _ in {1..50}; do
        kill -0 "$pid" 2>/dev/null || return 0
        sleep 0.1
    done
    fail "the running daemon (process $pid) does not end"
}

# Adds the extension to GNOME's enabled extensions, or removes it.
# Usage: set_extension enable|disable. Fails if GNOME is not installed.
set_extension() {
    command -v gjs >/dev/null || return 1
    gjs -m "$root/scripts/set-extension.js" "$1" "$extension_uuid"
}
