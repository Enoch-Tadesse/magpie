#!/usr/bin/env bash
# Installs Magpie for the current user. Needs no root, and can be run again to
# upgrade. Usage: scripts/install.sh [BINARY]
set -euo pipefail

source "$(dirname "${BASH_SOURCE[0]}")/install-common.sh"

built_binary="${1:-${CARGO_TARGET_DIR:-$root/target}/release/magpie}"
[[ -x "$built_binary" ]] || fail "$built_binary does not exist; run 'make build' first"
for tool in gdbus glib-compile-schemas; do
    command -v "$tool" >/dev/null || fail "$tool is missing; see the packages listed in README.md"
done

# Moves a complete file into place, so that the target can be in use.
# Usage: install_file MODE TARGET < CONTENT
install_file() {
    local mode="$1" target="$2"
    mkdir -p "$(dirname "$target")"
    cat >"$target.new"
    chmod "$mode" "$target.new"
    mv -f "$target.new" "$target"
}

# Prints a file from data/ with its command replaced by the installed binary's
# absolute path: ~/.local/bin need not be in the session's PATH.
with_binary_path() {
    sed -E "s|^Exec=(/usr/bin/)?magpie |Exec=$escaped_binary_path |" "$1"
}

install_extension() {
    # Next to the extensions rather than among them, where GNOME would see it.
    local staging="$data_home/gnome-shell/magpie-extension.new"
    mkdir -p "$extensions_dir"
    rm -rf -- "${data_home:?}/gnome-shell/magpie-extension.new"
    cp -R "$root/extension" "$staging"
    glib-compile-schemas --strict "$staging/schemas"
    chmod -R u=rwX,go=rX "$staging"
    rm -rf -- "${extensions_dir:?}/${extension_uuid:?}"
    mv -T "$staging" "$extensions_dir/$extension_uuid"
}

# Quoted as both desktop entries and D-Bus service files expect, then escaped
# for sed.
quoted_binary_path="$binary_path"
[[ "$binary_path" != *[[:space:]]* ]] || quoted_binary_path="\"$binary_path\""
# shellcheck disable=SC2001 # The pattern is easier to read in sed.
escaped_binary_path="$(sed 's/[&|\\]/\\&/g' <<<"$quoted_binary_path")"

install_file 755 "$binary_path" <"$built_binary"
install_file 644 "$icon_path" <"$root/data/$app_id.svg"
install_file 644 "$desktop_path" < <(with_binary_path "$root/data/$app_id.desktop")
install_file 644 "$autostart_path" < <(with_binary_path "$root/data/autostart/$app_id.desktop")
install_file 644 "$service_path" < <(with_binary_path "$root/data/$app_id.service")
install_extension
# Makes GTK notice the new icon even if this theme directory has a cache.
touch "$data_home/icons/hicolor"

# The bus does not watch a directory that did not exist when it started.
call_bus ReloadConfig >/dev/null || true
if stop_daemon; then
    call_bus StartServiceByName "$app_id" 0 >/dev/null || fail "the new daemon does not start"
    echo "Restarted the running daemon."
fi

echo "Installed $binary_path"
if set_extension enable; then
    cat <<MESSAGE

One more step: log out and back in once.
GNOME on Wayland only loads new or changed extensions at login. After that,
press Super+V.
MESSAGE
else
    cat <<MESSAGE

GNOME was not found, so the extension was not enabled. Bind a key to
    $binary_path toggle
in your desktop's settings, and log out and back in once. See "Requirements" in
README.md for what works on other desktops.
MESSAGE
fi
