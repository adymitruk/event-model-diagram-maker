#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RUST_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
ROOT_DIR="$(cd "$RUST_DIR/.." && pwd)"
DIST_DIR="$SCRIPT_DIR/dist"
PKG_DIR="$DIST_DIR/pkg"

if ! command -v wasm-bindgen >/dev/null 2>&1; then
  if [ -x "$HOME/.cargo/bin/wasm-bindgen" ]; then
    export PATH="$HOME/.cargo/bin:$PATH"
  else
    echo "error: wasm-bindgen CLI not found on PATH" >&2
    exit 1
  fi
fi

echo "==> Building emd-web (wasm32-unknown-unknown --profile wasm-release)..."
cargo build \
  --manifest-path "$RUST_DIR/Cargo.toml" \
  -p emd-web \
  --target wasm32-unknown-unknown \
  --profile wasm-release

WASM_IN="$RUST_DIR/target/wasm32-unknown-unknown/wasm-release/emd_web.wasm"
rm -rf "$DIST_DIR"
mkdir -p "$PKG_DIR"

echo "==> Running wasm-bindgen..."
wasm-bindgen \
  --target web \
  --no-typescript \
  --out-dir "$PKG_DIR" \
  "$WASM_IN"

if command -v wasm-opt >/dev/null 2>&1; then
  echo "==> Optimizing WASM with wasm-opt -Oz..."
  wasm-opt -Oz -o "$PKG_DIR/emd_web_bg.wasm.opt" "$PKG_DIR/emd_web_bg.wasm"
  mv "$PKG_DIR/emd_web_bg.wasm.opt" "$PKG_DIR/emd_web_bg.wasm"
fi

echo "==> Copying index.html..."
cp "$SCRIPT_DIR/index.html" "$DIST_DIR/index.html"

STARTER_EMD="$ROOT_DIR/projects/unconference-organizer/EMD.md"
if [ -f "$STARTER_EMD" ] && command -v node >/dev/null 2>&1; then
  echo "==> Generating starter.events.json from unconference-organizer..."
  (
    cd "$ROOT_DIR"
    node -e "const fs=require('fs'),c=require('./diagram/compile.js');fs.writeFileSync(process.argv[1], JSON.stringify(c.emdToEvents(fs.readFileSync('projects/unconference-organizer/EMD.md','utf8'))));" \
      "$DIST_DIR/starter.events.json"
  )
fi

echo "==> Built static bundle in $DIST_DIR:"
ls -lh "$DIST_DIR" "$PKG_DIR"
