#!/bin/sh
# Build reubeno/brush from a pinned commit SHA and stage it into the chroot
# overlay at config/includes.chroot/usr/bin/brush (ADR-017).
set -eu
cd "$(dirname "$0")/.."

BRUSH_REPO="${BRUSH_REPO:-https://github.com/reubeno/brush.git}"
BRUSH_SHA="${BRUSH_SHA:-a5f53cf462e33cc3c145b3b372dadb510bf2cc65}"
OUT="config/includes.chroot/usr/bin/brush"

for tool in git cargo; do
	command -v "$tool" >/dev/null 2>&1 || {
		echo "error: '$tool' not found" >&2
		exit 1
	}
done

tmp_dir=$(mktemp -d)
trap 'rm -rf "$tmp_dir"' EXIT INT TERM

git clone --no-checkout "$BRUSH_REPO" "$tmp_dir/src"
git -C "$tmp_dir/src" checkout --detach "$BRUSH_SHA"
cargo build --manifest-path "$tmp_dir/src/Cargo.toml" --bin brush --release --locked

mkdir -p "$(dirname "$OUT")"
install -m 0755 "$tmp_dir/src/target/release/brush" "$OUT"
strip "$OUT" 2>/dev/null || true
echo "staged $OUT from $BRUSH_SHA"
