#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
RUST_DIR="$ROOT_DIR/rust"
GEN_DIR="$ROOT_DIR/macos/Sources/Generated"
BRIDGE_DIR="$ROOT_DIR/macos/bridge"

mkdir -p "$GEN_DIR"

echo "==> Building needle-core (release)..."
(cd "$RUST_DIR" && cargo build --release -p needle-core)

echo "==> Generating Swift UniFFI bindings..."
(cd "$RUST_DIR" && cargo run --release -p uniffi-bindgen -- generate \
  --library "$RUST_DIR/target/release/libneedle_core.dylib" \
  --language swift \
  --out-dir "$GEN_DIR")

# Ensure module.modulemap matches what Swift expects
if [ -f "$GEN_DIR/needle_coreFFI.modulemap" ] && [ ! -f "$GEN_DIR/module.modulemap" ]; then
  cp "$GEN_DIR/needle_coreFFI.modulemap" "$GEN_DIR/module.modulemap"
fi

echo "==> Building clean-room MediaRemote Perl bridge dylib..."
clang -shared -fobjc-arc -arch arm64 \
  -mmacosx-version-min=14.0 \
  "$BRIDGE_DIR/needle_mr_bridge.m" \
  -framework Foundation \
  -o "$BRIDGE_DIR/libneedle_mr_bridge.dylib"

echo "==> Done building Rust core & MediaRemote bridge."
