#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
RUST_DIR="$ROOT_DIR/rust"
OUT_DIR="$ROOT_DIR/build/windows"
TARGET="x86_64-pc-windows-msvc"

export PATH="/Users/bharath/.cargo/bin:/opt/homebrew/opt/llvm/bin:/opt/homebrew/bin:$PATH"

echo "==> Checking cross-compile tools..."
for bin in cargo llvm-rc llvm-readobj; do
  command -v "$bin" >/dev/null 2>&1 || {
    echo "Missing required tool: $bin" >&2
    exit 1
  }
done

mkdir -p "$OUT_DIR"
rm -f "$OUT_DIR/Lyricis-Windows-Portable.zip" "$OUT_DIR/Lyricis-Windows-Setup.exe"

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

echo "==> Built single-file Windows artifact:"
ls -lh "$EXE_DST"
