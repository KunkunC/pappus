#!/usr/bin/env bash
set -euo pipefail
# 全量回归门禁：fmt / clippy / 测试（workspace + GUI + src-tauri）
if [[ "$(uname -s)" == "Darwin" ]]; then
  export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.87.0-aarch64-apple-darwin}"
fi
export npm_config_cache="${npm_config_cache:-$(mktemp -d /tmp/npm-cache.XXXXXX)}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

echo "== workspace: fmt/clippy/test =="
cargo fmt --check
cargo clippy --workspace -- -D warnings
cargo test --workspace

echo "== gui: npm test/build =="
cd apps/pappus-gui
npm test
npm run build

echo "== src-tauri: check/clippy/fmt =="
cd src-tauri
cargo check
cargo clippy -- -D warnings
cargo fmt --check
cargo test

echo "check.sh: all green"
