#!/usr/bin/env bash
# Runs packaging/build-linux.sh in an Ubuntu 22.04 container, so the downloads can
# be built on any machine (a newer glibc on the host would otherwise leak into the
# binary). The source is copied into the container; only dist/ comes back.
set -euo pipefail

cd "$(dirname "$0")/.."
ENGINE=${ENGINE:-$(command -v docker || command -v podman)}
mkdir -p dist

"$ENGINE" run --rm \
    -v "$PWD:/src:ro" -v "$PWD/dist:/out" \
    -e HOST_UID="$(id -u)" -e HOST_GID="$(id -g)" \
    ubuntu:22.04 bash -euc '
        export DEBIAN_FRONTEND=noninteractive
        apt-get update -qq
        apt-get install -y -qq build-essential curl ca-certificates file pkg-config >/dev/null
        curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal >/dev/null
        . "$HOME/.cargo/env"
        mkdir /build
        tar -C /src --exclude=./target --exclude=./dist --exclude=./.git -cf - . | tar -C /build -xf -
        cd /build
        packaging/build-linux.sh
        cp dist/* /out/
        chown -R "$HOST_UID:$HOST_GID" /out
    '