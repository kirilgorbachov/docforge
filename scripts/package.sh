#!/usr/bin/env bash
# Build and package docforge for a Rust target triple, with a SHA-256 checksum.
# Usage: scripts/package.sh [target-triple]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
HOST="$(rustc -vV | awk '/^host:/ {print $2}')"
TARGET="${1:-$HOST}"
VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
if [ "$TARGET" = "$HOST" ]; then
  cargo build --release --locked
  BIN="target/release/docforge"
else
  cargo build --release --locked --target "$TARGET"
  BIN="target/$TARGET/release/docforge"
fi
[ -f "$BIN.exe" ] && BIN="$BIN.exe"
[ -f "$BIN" ] || { echo "error: built binary not found: $BIN" >&2; exit 1; }
NAME="docforge-$TARGET"
STAGE="release/.stage/$NAME"
rm -rf release/.stage
mkdir -p "$STAGE"
cp "$BIN" "$STAGE/docforge"
[ -f "$BIN.exe" ] && mv "$STAGE/docforge" "$STAGE/docforge.exe"
cp README.md LICENSE-MIT LICENSE-APACHE THIRD_PARTY_LICENSES.md "$STAGE/"
( cd release/.stage && tar -czf "../$NAME.tar.gz" "$NAME" )
rm -rf release/.stage
ARCHIVE="release/$NAME.tar.gz"
if command -v sha256sum >/dev/null 2>&1; then
  HASH="$(sha256sum "$ARCHIVE" | awk '{print $1}')"
else
  HASH="$(shasum -a 256 "$ARCHIVE" | awk '{print $1}')"
fi
printf '%s  %s\n' "$HASH" "$NAME.tar.gz" > "$ARCHIVE.sha256"
echo "packaged $ARCHIVE"
echo "sha256 $HASH"
echo "version $VERSION ($TARGET)"
