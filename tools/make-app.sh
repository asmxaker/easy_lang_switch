#!/bin/sh
# Builds "Easy lang switch.app" (macOS app bundle with icon) from the release binary.
#
#   tools/make-app.sh                      -> dist/Easy lang switch.app
#   tools/make-app.sh ~/Applications       -> installs ~/Applications/Easy lang switch.app
#   sudo tools/make-app.sh /Applications   -> installs /Applications/Easy lang switch.app
set -eu

cd "$(dirname "$0")/.."
ROOT=$(pwd)
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
DEST=${1:-"$ROOT/dist"}

cargo build --release

APP="$DEST/Easy lang switch.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$ROOT/target/release/easy_lang_switch" "$APP/Contents/MacOS/easy_lang_switch"
cp "$ROOT/assets/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"
sed -e "s/@VERSION@/$VERSION/g" "$ROOT/assets/macos/Info.plist" > "$APP/Contents/Info.plist"

# Ad-hoc signature: gives the bundle a stable identity (dev.easylangswitch.app) that
# macOS uses for permissions and the app icon.
codesign --force --sign - "$APP" >/dev/null 2>&1 || true
touch "$APP"

if [ "$DEST" != "$ROOT/dist" ]; then
  LSREGISTER=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
  [ -x "$LSREGISTER" ] && "$LSREGISTER" -f "$APP" >/dev/null 2>&1 || true
fi

echo "built $APP"
