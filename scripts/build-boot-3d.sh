#!/bin/sh
# Build the real-time Rust + wgpu 3D boot engine (`spheradian-boot-3d`) and stage it
# into config/includes.chroot/usr/lib/spheradianos/.
set -eu

REPO_ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
SRC_DIR="$REPO_ROOT/src/boot-3d"
OUT_BIN="$REPO_ROOT/config/includes.chroot/usr/lib/spheradianos/spheradian-boot-3d"

if ! command -v cargo >/dev/null 2>&1; then
	echo "error: cargo not found on PATH" >&2
	exit 1
fi

TMP_BUILD=$(mktemp -d)
trap 'rm -rf "$TMP_BUILD"' EXIT

cp -r "$SRC_DIR/." "$TMP_BUILD/"
cd "$TMP_BUILD"
cargo build --release --offline

install -D -m 0755 "$TMP_BUILD/target/release/spheradian-boot-3d" "$OUT_BIN"
ls -lh "$OUT_BIN"
