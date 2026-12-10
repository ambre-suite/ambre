#!/usr/bin/env bash
#
# Brings a fresh cloud session to the state that `just chrome-shots`,
# `just murmure-shots` and the db tier need. Each step skips what is present,
# so a second run changes nothing.
#
# A fresh session has Docker installed with its daemon stopped, Chrome and its
# chromedriver, but no `just`, no `trunk` and no `brotli`.
#
# 1. `just` and `trunk`, as the prebuilt release binaries CI installs. The trunk
#    is the one `TRUNK_VERSION` in `scripts/client_digest.py` pins: another
#    trunk writes another page.
# 2. `brotli`, which the release hook of `Trunk.toml` runs.
# 3. The toolchain of `rust-toolchain.toml`, so the first build does not fetch it.
# 4. `just docker-up`: the daemon, then postgres, redis and a prepared garage.
#
# Run from the root of the repository, as root:
#   bash scripts/cloud_session_setup.sh

set -euo pipefail

JUST_VERSION="1.45.0"
BIN_DIR="/usr/local/bin"

cd "$(dirname "$0")/.."

TRUNK_VERSION="$(sed -n 's/^TRUNK_VERSION = "\(.*\)"$/\1/p' scripts/client_digest.py)"

fetch_binary() { # name url
    local tmp
    tmp="$(mktemp -d)"
    curl -fsSL "$2" | tar xz -C "$tmp"
    install -m 0755 "$tmp/$1" "$BIN_DIR/$1"
    rm -rf "$tmp"
}

if ! command -v just > /dev/null; then
    fetch_binary just "https://github.com/casey/just/releases/download/${JUST_VERSION}/just-${JUST_VERSION}-x86_64-unknown-linux-musl.tar.gz"
fi

if [ "$(trunk --version 2> /dev/null)" != "trunk ${TRUNK_VERSION}" ]; then
    fetch_binary trunk "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-x86_64-unknown-linux-gnu.tar.gz"
fi

if ! command -v brotli > /dev/null; then
    apt-get install -y -qq brotli || { apt-get update -qq && apt-get install -y -qq brotli; }
fi

# Any cargo call installs the toolchain that rust-toolchain.toml pins.
cargo --version > /dev/null

just docker-up
