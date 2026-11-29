#!/bin/sh
# Publish docs/wiki/*.md to the SpheradianOS GitHub Wiki git remote.
set -eu

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
WIKI_REMOTE="https://github.com/spheradian/spheradianos.wiki.git"
INIT_URL="https://github.com/spheradian/spheradianos/wiki/_new"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT INT TERM

if ! git clone "$WIKI_REMOTE" "$TMP_DIR/wiki" 2>/dev/null; then
	echo "ERROR: Remote wiki git repository does not exist yet: $WIKI_REMOTE" >&2
	echo "Initialize the first placeholder page once in GitHub Web UI:" >&2
	echo "  $INIT_URL" >&2
	echo "Then re-run: ./scripts/sync-wiki.sh" >&2
	exit 1
fi

cp -f "$REPO_ROOT"/docs/wiki/*.md "$TMP_DIR/wiki/"
cd "$TMP_DIR/wiki"

if [ -z "$(git status --porcelain)" ]; then
	echo "GitHub Wiki is already up to date."
	exit 0
fi

git add ./*.md
git commit -m "docs(wiki): sync SpheradianOS Wiki documentation"
git push origin HEAD
echo "Published SpheradianOS Wiki successfully."
