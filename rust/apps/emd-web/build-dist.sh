#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
RUST_DIR="$(cd "$SCRIPT_DIR/../.." && pwd)"
ROOT_DIR="$(cd "$RUST_DIR/.." && pwd)"
DIST_DIR="$SCRIPT_DIR/dist"
PKG_DIR="$DIST_DIR/pkg"
EXAMPLES_DIR="$DIST_DIR/examples"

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
mkdir -p "$PKG_DIR" "$EXAMPLES_DIR"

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

echo "==> Copying Workbench and EMD-only viewer assets..."
cp "$SCRIPT_DIR/index.html" "$DIST_DIR/index.html"
cp "$ROOT_DIR/diagram/compile.js" "$PKG_DIR/compile.js"
cp "$SCRIPT_DIR/emd-loader.js" "$PKG_DIR/emd-loader.js"
mkdir -p "$DIST_DIR/emd"
cp "$SCRIPT_DIR/emd/index.html" "$DIST_DIR/emd/index.html"
cp "$SCRIPT_DIR/emd/agent.md" "$DIST_DIR/emd/agent.md"

BUILD_VER="$(sha256sum "$PKG_DIR/emd_web_bg.wasm" "$PKG_DIR/emd_web.js" "$PKG_DIR/emd-loader.js" "$PKG_DIR/compile.js" | sha256sum | cut -c1-12)"
echo "==> Stamping cache-bust build version: $BUILD_VER"
node -e '
const fs = require("fs");
const ver = process.argv[1];
for (const p of process.argv.slice(2)) {
  const raw = fs.readFileSync(p, "utf8");
  fs.writeFileSync(p, raw.replaceAll("__EMD_BUILD_VER__", ver));
}
' "$BUILD_VER" "$DIST_DIR/index.html" "$DIST_DIR/emd/index.html"
if grep -rn "__EMD_BUILD_VER__" "$DIST_DIR/index.html" "$DIST_DIR/emd/index.html"; then
  echo "error: unreplaced __EMD_BUILD_VER__ placeholder remained in dist/" >&2
  exit 1
fi

if command -v node >/dev/null 2>&1; then
  TODO_EMD="$SCRIPT_DIR/examples/todo-app.emd.md"
  UNCONF_EMD="$ROOT_DIR/projects/unconference-organizer/EMD.md"
  if [ -f "$TODO_EMD" ]; then
    echo "==> Generating examples/todo.events.json and copying todo-app.emd.md..."
    cp "$TODO_EMD" "$EXAMPLES_DIR/todo-app.emd.md"
    (
      cd "$ROOT_DIR"
      node -e "const fs=require('fs'),c=require('./diagram/compile.js');fs.writeFileSync(process.argv[1], JSON.stringify(c.emdToEvents(fs.readFileSync(process.argv[2],'utf8'))));" \
        "$EXAMPLES_DIR/todo.events.json" "$TODO_EMD"
    )
  fi
  if [ -f "$UNCONF_EMD" ]; then
    echo "==> Generating examples/unconference.events.json..."
    (
      cd "$ROOT_DIR"
      node -e "const fs=require('fs'),c=require('./diagram/compile.js');fs.writeFileSync(process.argv[1], JSON.stringify(c.emdToEvents(fs.readFileSync(process.argv[2],'utf8'))));" \
        "$EXAMPLES_DIR/unconference.events.json" "$UNCONF_EMD"
    )
  fi
fi

if command -v gzip >/dev/null 2>&1; then
  echo "==> Pre-compressing static assets (.gz) for nginx gzip_static..."
  gzip -9 -k -f "$PKG_DIR/emd_web_bg.wasm" "$PKG_DIR/emd_web.js" "$PKG_DIR/compile.js" "$PKG_DIR/emd-loader.js" "$EXAMPLES_DIR"/*.events.json "$EXAMPLES_DIR"/*.emd.md 2>/dev/null || true
fi

echo "==> Built static bundle in $DIST_DIR:"
ls -lh "$DIST_DIR" "$DIST_DIR/emd" "$EXAMPLES_DIR" "$PKG_DIR"
