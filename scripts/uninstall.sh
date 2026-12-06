#!/usr/bin/env bash
# Removes what install.sh installed. Usage: scripts/uninstall.sh [--purge]
# --purge also deletes pinned items, settings and the current history.
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/install-common.sh"

purge=false
case "${1:-}" in
    "") ;;
    --purge) purge=true ;;
    *) fail "unknown option '$1'; usage: scripts/uninstall.sh [--purge]" ;;
esac

# The extension goes first, and the D-Bus service file before the daemon:
# otherwise the next copy would start the daemon again.
set_extension disable || true
rm -f -- "$service_path" "$autostart_path" "$desktop_path" "$icon_path"
call_bus ReloadConfig >/dev/null || true
if stop_daemon; then
    echo "Stopped the running daemon."
fi
rm -f -- "$binary_path"

schemas="$extensions_dir/$extension_uuid/schemas"
if $purge && [[ -f "$schemas/gschemas.compiled" ]]; then
    gsettings --schemadir "$schemas" reset-recursively org.gnome.shell.extensions.cpy || true
fi
rm -rf -- "${extensions_dir:?}/${extension_uuid:?}"
[[ ! -d "$data_home/icons/hicolor" ]] || touch "$data_home/icons/hicolor"

echo "Uninstalled Cpy."
if $purge; then
    rm -rf -- "${data_home:?}/cpy" "${config_home:?}/cpy"
    # The web view's own files.
    rm -rf -- "${data_home:?}/${app_id:?}" "${cache_home:?}/${app_id:?}"
    if [[ -n "${XDG_RUNTIME_DIR:-}" ]]; then
        rm -rf -- "${XDG_RUNTIME_DIR:?}/cpy"
    fi
    echo "Deleted pinned items, settings and history."
else
    echo "Kept pinned items in $data_home/cpy and settings in $config_home/cpy."
    echo "To delete them as well, run: scripts/uninstall.sh --purge"
fi
