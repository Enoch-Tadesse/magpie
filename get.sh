#!/usr/bin/env bash
# Installs the latest release of Magpie for the current user, or upgrades it:
#
#     curl -fsSL https://raw.githubusercontent.com/Enoch-Tadesse/magpie/main/get.sh | bash
#
# Uses sudo only to install missing system libraries. To uninstall, append
# `-s -- --uninstall` to the command.
set -euo pipefail

release_url="${MAGPIE_RELEASE_URL:-https://github.com/Enoch-Tadesse/magpie/releases/latest/download}"
archive=magpie-linux-x86_64.tar.gz

fail() {
    echo "error: $*" >&2
    exit 1
}

has_requirements() {
    local libraries
    libraries="$(PATH="$PATH:/sbin:/usr/sbin" ldconfig -p)"
    [[ "$libraries" == *libwebkit2gtk-4.1.so.0* ]] &&
        command -v gdbus glib-compile-schemas gjs >/dev/null
}

install_requirements() {
    local sudo=()
    ((EUID == 0)) || sudo=(sudo)
    echo "Installing the libraries Magpie needs..."
    if command -v apt-get >/dev/null; then
        "${sudo[@]}" apt-get update -q
        "${sudo[@]}" apt-get install -y libwebkit2gtk-4.1-0 libglib2.0-bin gjs
    elif command -v dnf >/dev/null; then
        "${sudo[@]}" dnf install -y webkit2gtk4.1 glib2 gjs
    elif command -v pacman >/dev/null; then
        "${sudo[@]}" pacman -S --needed --noconfirm webkit2gtk-4.1 glib2 gjs
    elif command -v zypper >/dev/null; then
        "${sudo[@]}" zypper --non-interactive install libwebkit2gtk-4_1-0 glib2-tools gjs
    else
        fail "install WebKitGTK 4.1, GLib's tools and gjs, then run this again"
    fi
}

# Everything runs from here, so that a download cut short does nothing.
main() {
    [[ "$(uname -s)-$(uname -m)" == Linux-x86_64 ]] ||
        fail "there are only builds for 64-bit x86 Linux; see the README to build from source"

    work="$(mktemp -d)"
    trap 'rm -rf -- "$work"' EXIT
    echo "Downloading Magpie..."
    curl -fsSL --output-dir "$work" --remote-name-all \
        "$release_url/$archive" "$release_url/$archive.sha256"
    (cd "$work" && sha256sum --check --quiet "$archive.sha256")
    tar -xzf "$work/$archive" -C "$work"

    if [[ "${1:-}" == --uninstall ]]; then
        "$work/magpie/scripts/uninstall.sh" "${@:2}"
        return
    fi
    has_requirements || install_requirements </dev/null
    "$work/magpie/scripts/install.sh" "$work/magpie/magpie"
}

main "$@"
