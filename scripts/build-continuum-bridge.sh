#!/bin/sh
# Build the safe Rust Wayland Continuum handoff bridge inside a digest-pinned
# Debian trixie Rust container and stage it into
# config/includes.chroot/usr/lib/spheradianos/spheradian-continuum-bridge (ADR-012).
set -eu
cd "$(dirname "$0")/.."

BUILD_IMAGE='docker.io/library/rust:1.100.0-trixie@sha256:ebc54bef33ec8f9a5cd05799366010f35efbb73b354fb4f2cb086ec6b9460ef5'
OUT="config/includes.chroot/usr/lib/spheradianos/spheradian-continuum-bridge"

command -v podman >/dev/null 2>&1 || {
	echo "error: 'podman' not found" >&2
	exit 1
}

tmp_dir=$(mktemp -d)
trap 'podman unshare rm -rf "$tmp_dir" 2>/dev/null || rm -rf "$tmp_dir"' EXIT INT TERM

cp -r src/continuum-bridge/. "$tmp_dir/"
rm -rf "$tmp_dir/target"
podman run --rm -v "$tmp_dir:/src:Z" -w /src "$BUILD_IMAGE" \
	cargo build --release --locked

mkdir -p "$(dirname "$OUT")"
install -m 0755 "$tmp_dir/target/release/spheradian-continuum-bridge" "$OUT"
echo "staged $OUT (built in $BUILD_IMAGE)"
