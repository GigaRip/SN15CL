#!/usr/bin/env bash
# Builds the Linux downloads into dist/: a tarball, a .deb, an .rpm and an AppImage.
#
# Run it on Ubuntu 22.04 (a GitHub Actions ubuntu-22.04 runner, or the container
# packaging/build-in-docker.sh starts). The binary needs a glibc no newer than the
# one it was built against, so building on an old base is what lets it run on
# Ubuntu 22.04+, Debian 12+, Fedora, openSUSE and Arch alike.
#
# The Flatpak is built separately by packaging/build-flatpak.sh.
set -euo pipefail

cd "$(dirname "$0")/.."
ID=com.gigarip.sn15c
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ARCH=x86_64
DIST=dist
mkdir -p "$DIST"

need() { command -v "$1" >/dev/null 2>&1; }
need cargo || { echo "cargo not found: install Rust from https://rustup.rs" >&2; exit 1; }
need cargo-deb || cargo install --locked cargo-deb
need cargo-generate-rpm || cargo install --locked cargo-generate-rpm

echo "== tests (the firmware fixtures are the gate)"
cargo test --release --locked

echo "== build"
cargo build --release --locked

echo "== tarball"
STAGE=$(mktemp -d)
NAME=sn15c-$VERSION-linux-$ARCH
mkdir -p "$STAGE/$NAME"
install -Dm755 target/release/sn15c "$STAGE/$NAME/sn15c"
install -Dm644 packaging/linux/$ID.desktop "$STAGE/$NAME/share/applications/$ID.desktop"
install -Dm644 packaging/linux/$ID.metainfo.xml "$STAGE/$NAME/share/metainfo/$ID.metainfo.xml"
cp -r assets/icons "$STAGE/$NAME/share/icons"
install -Dm755 packaging/linux/install.sh "$STAGE/$NAME/install.sh"
cp LICENSE-MIT LICENSE-APACHE assets/fonts/LICENSE-OFL*.txt "$STAGE/$NAME/"
tar -C "$STAGE" -czf "$DIST/$NAME.tar.gz" "$NAME"

echo "== .deb"
cargo deb --no-build --output "$DIST/"

echo "== .rpm"
cargo generate-rpm --output "$DIST/"

echo "== AppImage"
APPDIR="$STAGE/SN-15C.AppDir"
install -Dm755 target/release/sn15c "$APPDIR/usr/bin/sn15c"
install -Dm644 packaging/linux/$ID.desktop "$APPDIR/usr/share/applications/$ID.desktop"
install -Dm644 packaging/linux/$ID.metainfo.xml "$APPDIR/usr/share/metainfo/$ID.appdata.xml"
cp -r assets/icons "$APPDIR/usr/share/icons"
cp packaging/linux/$ID.desktop "$APPDIR/$ID.desktop"
cp assets/icons/hicolor/256x256/apps/$ID.png "$APPDIR/$ID.png"
ln -sf $ID.png "$APPDIR/.DirIcon"
cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/sn15c" "$@"
RUN
chmod 755 "$APPDIR/AppRun"
TOOL="$STAGE/appimagetool"
curl -fsSL -o "$TOOL" \
    https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$ARCH.AppImage
chmod 755 "$TOOL"
# Runs without FUSE, which containers and CI runners lack.
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=$ARCH "$TOOL" --no-appstream "$APPDIR" "$DIST/SN-15C-$VERSION-$ARCH.AppImage"

rm -rf "$STAGE"
(cd "$DIST" && sha256sum -- * > SHA256SUMS)
echo "== done"
ls -l "$DIST"