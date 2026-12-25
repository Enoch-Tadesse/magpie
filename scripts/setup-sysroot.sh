#!/usr/bin/env bash
# Unpack the development packages needed to build Magpie into ./.sysroot, for
# machines where installing them system-wide (which needs root) is not an
# option. Debian/Ubuntu only. The matching runtime libraries must already be
# installed; only headers, pkg-config files and linker symlinks come from here.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
sysroot="$root/.sysroot"
debs="$sysroot/debs"
packages=(libwebkit2gtk-4.1-dev libjavascriptcoregtk-4.1-dev libsoup-3.0-dev
          libnghttp2-dev libpsl-dev librsvg2-dev
          libkrb5-dev krb5-multidev comerr-dev)

mkdir -p "$debs"
cd "$debs"
apt-get download "${packages[@]}"
for deb in ./*.deb; do
    dpkg-deb -x "$deb" "$sysroot"
done

libdir="usr/lib/$(dpkg-architecture -qDEB_HOST_MULTIARCH)"
# The packaged "libfoo.so" links are relative and point at runtime libraries
# that live in the real /usr/lib, so re-point the dangling ones there.
find "$sysroot/$libdir" -maxdepth 1 -type l | while read -r link; do
    [[ -e "$link" ]] || ln -sfn "/$libdir/$(basename "$(readlink "$link")")" "$link"
done
# Make the .pc files describe the sysroot rather than /usr.
find "$sysroot/usr" -name '*.pc' -exec sed -i "s|^prefix=/usr|prefix=$sysroot/usr|; s|=/usr/|=$sysroot/usr/|" {} +

echo "Sysroot ready. Build with: source scripts/env.sh"
