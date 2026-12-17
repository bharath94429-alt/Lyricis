#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"

echo "==> Rust format check..."
(cd "$ROOT_DIR/rust" && cargo fmt --check)

echo "==> Rust clippy (-D warnings)..."
(cd "$ROOT_DIR/rust" && cargo clippy --all-targets -- -D warnings)

echo "==> Rust unit tests..."
(cd "$ROOT_DIR/rust" && cargo test)

echo "==> needle-cli selftest..."
(cd "$ROOT_DIR/rust" && cargo run -p needle-cli -- selftest)

echo "==> Full macOS app build..."
"$ROOT_DIR/scripts/build_app.sh"

echo "==> All checks passed!"
