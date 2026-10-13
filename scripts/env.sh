# Source this file to build against ./.sysroot (see setup-sysroot.sh).
# It does nothing when the sysroot has not been created.
_cpy_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ -d "$_cpy_root/.sysroot/usr" ]]; then
    _cpy_lib="$_cpy_root/.sysroot/usr/lib/$(dpkg-architecture -qDEB_HOST_MULTIARCH)"
    export PKG_CONFIG_PATH="$_cpy_lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
    export LIBRARY_PATH="$_cpy_lib${LIBRARY_PATH:+:$LIBRARY_PATH}"
    unset _cpy_lib
fi
unset _cpy_root
