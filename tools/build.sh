#!/bin/sh
# Builds the release binary and collects ready-to-run files in dist/.
#
#   macOS: dist/Easy lang switch.app and dist/easy_lang_switch-macos.zip
#   Linux: dist/easy_lang_switch-linux-<arch> and ...tar.gz
#
# Usage: ./tools/build.sh
set -eu

cd "$(dirname "$0")/.."
ROOT=$(pwd)

cargo build --release
mkdir -p "$ROOT/dist"

case "$(uname -s)" in
  Darwin)
    "$ROOT/tools/make-app.sh" "$ROOT/dist" >/dev/null
    ZIP="$ROOT/dist/easy_lang_switch-macos.zip"
    rm -f "$ZIP"
    ditto -c -k --keepParent "$ROOT/dist/Easy lang switch.app" "$ZIP"
    echo "app:     $ROOT/dist/Easy lang switch.app"
    echo "archive: $ZIP"
    ;;
  Linux)
    ARCH=$(uname -m)
    BIN="$ROOT/dist/easy_lang_switch-linux-$ARCH"
    cp "$ROOT/target/release/easy_lang_switch" "$BIN"
    chmod +x "$BIN"
    TAR="$BIN.tar.gz"
    rm -f "$TAR"
    tar -C "$ROOT/target/release" -czf "$TAR" easy_lang_switch
    echo "binary:  $BIN"
    echo "archive: $TAR"
    ;;
  *)
    echo "unsupported OS: $(uname -s)" >&2
    exit 1
    ;;
esac
