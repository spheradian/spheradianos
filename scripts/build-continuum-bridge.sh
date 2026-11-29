#!/bin/sh
# Build the zero-dependency Wayland Continuum handoff bridge and stage it into
# config/includes.chroot/usr/lib/spheradianos/spheradian-continuum-bridge.
set -eu
cd "$(dirname "$0")/.."

OUT="config/includes.chroot/usr/lib/spheradianos/spheradian-continuum-bridge"
cargo build --manifest-path src/continuum-bridge/Cargo.toml --release --offline
install -D -m 0755 src/continuum-bridge/target/release/spheradian-continuum-bridge "$OUT"
echo "staged $OUT ($(wc -c <"$OUT") bytes)"
