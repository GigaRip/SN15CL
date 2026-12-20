#!/usr/bin/env bash
# Builds the Flatpak bundle, dist/SN-15C-<version>-x86_64.flatpak: one file that
# installs on any distro with Flatpak, pulling the runtime from Flathub.
#
# Needs flatpak and flatpak-builder (or the org.flatpak.Builder app) and the Flathub
# remote. The runtime and SDK are installed for the user on first run.
set -euo pipefail

cd "$(dirname "$0")/.."
ID=com.gigarip.sn15c
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p dist

flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
if command -v flatpak-builder >/dev/null; then
    BUILDER=(flatpak-builder)
else
    flatpak install --user -y --noninteractive flathub org.flatpak.Builder
    # Inside its sandbox XDG_DATA_HOME is the app's own folder, so point it at the
    # real user installation, where the runtime and SDK are.
    BUILDER=(flatpak run --env=FLATPAK_USER_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/flatpak"
             --command=flatpak-builder org.flatpak.Builder)
fi

# The runtime, SDK and Rust extension, installed from the host: the sandboxed
# builder app cannot always see the user's remotes to fetch them itself.
BRANCH=$(sed -n "s/^runtime-version: '\(.*\)'/\1/p" packaging/flatpak/$ID.yml)
flatpak install --user -y --noninteractive flathub \
    org.freedesktop.Platform//$BRANCH org.freedesktop.Sdk//$BRANCH \
    org.freedesktop.Sdk.Extension.rust-stable//$BRANCH

"${BUILDER[@]}" --user --force-clean \
    --repo=.flatpak-repo .flatpak-build packaging/flatpak/$ID.yml
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    .flatpak-repo "dist/SN-15C-$VERSION-x86_64.flatpak" $ID
(cd dist && sha256sum -- $(ls | grep -v SHA256SUMS) > SHA256SUMS)
ls -l dist/*.flatpak