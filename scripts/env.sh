# shellcheck shell=bash
# Source this file to build against ./.sysroot (see setup-sysroot.sh).
# It does nothing when the sysroot has not been created.
_magpie_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ -d "$_magpie_root/.sysroot/usr" ]]; then
    _magpie_lib="$_magpie_root/.sysroot/usr/lib/$(dpkg-architecture -qDEB_HOST_MULTIARCH)"
    export PKG_CONFIG_PATH="$_magpie_lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
    export LIBRARY_PATH="$_magpie_lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
    unset _magpie_lib
fi
unset _magpie_root
