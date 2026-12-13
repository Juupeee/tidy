#!/bin/sh
# Builds Tidy.app and a distributable DMG. Run from the repo root or anywhere.
set -eu
cd "$(dirname "$0")/.."

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
APP=dist/Tidy.app
DMG="dist/Tidy-$VERSION.dmg"

cargo build --release

rm -rf dist build-icon
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" build-icon

# Render the SVG at 1024 px, then cut the sizes an .icns needs.
qlmanage -t -s 1024 -o build-icon assets/icon.svg >/dev/null 2>&1
ICONSET=build-icon/Tidy.iconset
mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
  sips -z "$s" "$s" build-icon/icon.svg.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  sips -z "$((s * 2))" "$((s * 2))" build-icon/icon.svg.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/Tidy.icns"

cp target/release/tidy "$APP/Contents/MacOS/tidy"
sed "s/__VERSION__/$VERSION/g" packaging/Info.plist > "$APP/Contents/Info.plist"
codesign --force --sign - "$APP" >/dev/null 2>&1 || true

STAGE=build-icon/dmg
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname Tidy -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null

echo "$DMG"
