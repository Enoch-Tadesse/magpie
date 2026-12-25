#!/usr/bin/env bash
# Runs a command inside an isolated, headless GNOME session that has Magpie
# installed. Nothing outside the temporary directory is touched.
#
# Usage: session.sh COMMAND [ARGUMENT...]
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
binary="${MAGPIE_BINARY:-$root/target/debug/magpie}"
work="$(mktemp -d "${TMPDIR:-/tmp}/magpie-e2e.XXXXXX")"

cleanup() {
    # The document portal mounts a file system in the runtime directory.
    fusermount3 -uz "$work/run/doc" 2> /dev/null || true
    # MAGPIE_KEEP=1 keeps the logs of the session for inspection.
    [[ -n "${MAGPIE_KEEP:-}" ]] || rm -rf "$work"
}
trap cleanup EXIT

mkdir -p "$work"/{home,config,data/dbus-1/services,data/gnome-shell/extensions,cache,state}
mkdir -m 700 "$work/run"

extensions="$work/data/gnome-shell/extensions"
cp -R "$root/extension" "$extensions/magpie@magpie.app"
cp -R "$root/tests/e2e/helper@magpie.app" "$extensions/"
glib-compile-schemas "$extensions/magpie@magpie.app/schemas"
cat > "$work/data/dbus-1/services/app.magpie.Magpie.service" <<SERVICE
[D-BUS Service]
Name=app.magpie.Magpie
Exec=$binary daemon
SERVICE
mkdir -p "$work/config/glib-2.0/settings"
cat > "$work/config/glib-2.0/settings/keyfile" <<SETTINGS
[org/gnome/shell]
enabled-extensions=['magpie@magpie.app', 'helper@magpie.app']
welcome-dialog-last-shown-version='999'

[org/gnome/desktop/interface]
enable-hot-corners=false
SETTINGS

# Only what the session needs: the caller's own display, bus and input method
# must not leak in.
env -i \
    PATH="$PATH" LANG="${LANG:-C.UTF-8}" TERM="${TERM:-dumb}" \
    HOME="$work/home" XDG_RUNTIME_DIR="$work/run" XDG_CONFIG_HOME="$work/config" \
    XDG_DATA_HOME="$work/data" XDG_CACHE_HOME="$work/cache" XDG_STATE_HOME="$work/state" \
    XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland \
    GSETTINGS_BACKEND=keyfile WAYLAND_DISPLAY=wayland-magpie GDK_BACKEND=wayland \
    MAGPIE_WORK="$work" MAGPIE_BINARY="$binary" MAGPIE_LOG="${MAGPIE_LOG:-info,magpie_lib=debug}" \
    MAGPIE_SCREENSHOTS="${MAGPIE_SCREENSHOTS:-}" \
    dbus-run-session -- "$root/tests/e2e/with-shell.sh" "$@" 2> "$work/session.log"
