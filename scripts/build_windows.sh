#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
RUST_DIR="$ROOT_DIR/rust"
RES_DIR="$RUST_DIR/needle-win/resources"
OUT_DIR="$ROOT_DIR/build/windows"
TARGET="x86_64-pc-windows-msvc"

export PATH="/opt/homebrew/opt/llvm/bin:/opt/homebrew/bin:$PATH"

echo "==> Checking cross-compile tools..."
for bin in cargo llvm-rc llvm-readobj makensis zip; do
  command -v "$bin" >/dev/null 2>&1 || {
    echo "Missing required tool: $bin" >&2
    exit 1
  }
done

mkdir -p "$OUT_DIR"

echo "==> Compiling release Lyricis.exe ($TARGET)..."
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static"
(cd "$RUST_DIR" && cargo xwin build -p needle-win --target "$TARGET" --release)

EXE_SRC="$RUST_DIR/target/$TARGET/release/Lyricis.exe"
EXE_DST="$OUT_DIR/Lyricis.exe"
cp -f "$EXE_SRC" "$EXE_DST"

echo "==> Inspecting PE32+ binary, imports & embedded resources..."
file "$EXE_DST"
llvm-readobj --coff-imports "$EXE_DST" | grep -E "Name:" || true
llvm-readobj --coff-resources "$EXE_DST" | grep -E "Type:|Entry Offset:|Total Number of Resources:" | sed -n '1,40p'

echo "==> Creating portable zip..."
PORTABLE_TMP="$(mktemp -d)"
trap 'rm -rf "$PORTABLE_TMP"' EXIT
cp "$EXE_DST" "$PORTABLE_TMP/Lyricis.exe"
cat > "$PORTABLE_TMP/README-Windows.txt" <<'EOF'
Lyricis for Windows 10/11 (Pure Rust)
=====================================

Quick Start:
- Double-click Lyricis.exe (no external DLLs or runtime installers needed).
- Global shortcuts:
    Ctrl + Shift + L  -> Toggle Desktop Lyrics canvas
    Ctrl + Shift + G  -> Toggle Multi-Monitor Ambient Light glow
- Right-click the Lyricis tray icon (system tray) to open the Control Panel,
  pick a Live Wallpaper video (.mp4/.mov/.mkv), set a custom picture instead of
  the album cover, toggle lyrics, or preview the Lock Screen player.
- Config & caches live under %APPDATA%\Lyricis.
EOF
rm -f "$OUT_DIR/Lyricis-Windows-Portable.zip"
(cd "$PORTABLE_TMP" && zip -q -9 "$OUT_DIR/Lyricis-Windows-Portable.zip" Lyricis.exe README-Windows.txt)

echo "==> Building NSIS Windows Setup installer..."
rm -f "$OUT_DIR/Lyricis-Windows-Setup.exe"
(
  cd "$RES_DIR"
  makensis \
    -DEXE_PATH=../../../build/windows/Lyricis.exe \
    -DOUT_FILE=../../../build/windows/Lyricis-Windows-Setup.exe \
    installer.nsi
)

echo "==> Built Windows artifacts:"
ls -lh "$OUT_DIR"
