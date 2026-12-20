#!/bin/sh
# Installs SN-15C from the unpacked tarball for the current user: the program in
# ~/.local/bin, and its launcher entry and icons under ~/.local/share.
# Run with PREFIX=/usr/local (as root) to install for everyone.
set -eu
HERE=$(dirname "$(readlink -f "$0")")
PREFIX=${PREFIX:-$HOME/.local}
install -Dm755 "$HERE/sn15c" "$PREFIX/bin/sn15c"
mkdir -p "$PREFIX/share"
cp -r "$HERE/share/applications" "$HERE/share/metainfo" "$HERE/share/icons" "$PREFIX/share/"
command -v update-desktop-database >/dev/null && update-desktop-database "$PREFIX/share/applications" || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" || true
echo "SN-15C installed. It is in your application launcher; or run: $PREFIX/bin/sn15c"