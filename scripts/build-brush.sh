#!/bin/sh
# Build reubeno/brush from a pinned commit SHA inside a digest-pinned Rust
# container and stage it into config/includes.chroot/usr/bin/brush (ADR-017).
set -eu
cd "$(dirname "$0")/.."

BRUSH_REPO="${BRUSH_REPO:-https://github.com/reubeno/brush.git}"
BRUSH_SHA="${BRUSH_SHA:-a5f53cf462e33cc3c145b3b372dadb510bf2cc65}"
BUILD_IMAGE="${BRUSH_BUILD_IMAGE:-docker.io/library/rust:1.100.0-trixie@sha256:ebc54bef33ec8f9a5cd05799366010f35efbb73b354fb4f2cb086ec6b9460ef5}"
OUT="config/includes.chroot/usr/bin/brush"

for tool in git podman; do
	command -v "$tool" >/dev/null 2>&1 || {
		echo "error: '$tool' not found" >&2
		exit 1
	}
done

tmp_dir=$(mktemp -d)
trap 'rm -rf "$tmp_dir"' EXIT INT TERM

git clone --no-checkout "$BRUSH_REPO" "$tmp_dir/src"
git -C "$tmp_dir/src" checkout --detach "$BRUSH_SHA"
podman run --rm -v "$tmp_dir/src:/src:Z" -w /src "$BUILD_IMAGE" \
	cargo build --bin brush --release --locked

mkdir -p "$(dirname "$OUT")"
install -m 0755 "$tmp_dir/src/target/release/brush" "$OUT"
echo "staged $OUT from $BRUSH_SHA (built in $BUILD_IMAGE)"
