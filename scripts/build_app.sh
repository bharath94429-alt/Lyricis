#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
MACOS_DIR="$ROOT_DIR/macos"
BUILD_DIR="$ROOT_DIR/build"

"$ROOT_DIR/scripts/build_rust.sh"

echo "==> Generating Xcode project via XcodeGen..."
(cd "$MACOS_DIR" && xcodegen generate)

echo "==> Building Music Lyrics.app (Release, arm64)..."
rm -rf \
  "$BUILD_DIR/DerivedData" \
  "$BUILD_DIR/Products" \
  "$BUILD_DIR/MusicLyrics.app" \
  "$BUILD_DIR/MusicLyrics-Rust.dmg" \
  "$BUILD_DIR/dmg_stage"
mkdir -p "$BUILD_DIR"
xcodebuild \
  -project "$MACOS_DIR/MusicLyrics.xcodeproj" \
  -scheme MusicLyrics \
  -configuration Release \
  -arch arm64 \
  -derivedDataPath "$BUILD_DIR/DerivedData" \
  CONFIGURATION_BUILD_DIR="$BUILD_DIR/Products" \
  build

cp -R "$BUILD_DIR/Products/Music Lyrics.app" "$BUILD_DIR/MusicLyrics.app"

echo "==> Creating distributable MusicLyrics-Rust.dmg..."
STAGE="$BUILD_DIR/dmg_stage"
rm -rf "$STAGE"
mkdir -p "$STAGE"
cp -R "$BUILD_DIR/MusicLyrics.app" "$STAGE/Music Lyrics.app"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname "Music Lyrics" -srcfolder "$STAGE" -ov -format UDZO "$BUILD_DIR/MusicLyrics-Rust.dmg" >/dev/null
rm -rf "$STAGE"

echo "==> Built: $BUILD_DIR/MusicLyrics.app"
echo "==> Packaged: $BUILD_DIR/MusicLyrics-Rust.dmg"
