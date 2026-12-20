#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RUNTIME_DIR="$ROOT_DIR/web/public/runtime"
TEMP_DIR="$ROOT_DIR/target/wasm-web-dist"
MAX_TOTAL_BYTES=$((32 * 1024 * 1024)) # 32 MB budget

echo "==> Building umuryango-app for wasm32-unknown-unknown (profile: web)..."
cd "$ROOT_DIR"
RUSTC_BOOTSTRAP=1 cargo rustc --package umuryango-app --no-default-features --lib \
  --target wasm32-unknown-unknown --profile web \
  -- -C link-arg=-zstack-size=8388608

RAW_WASM="$ROOT_DIR/target/wasm32-unknown-unknown/web/umuryango_app.wasm"
if [[ ! -f "$RAW_WASM" ]]; then
  echo "ERROR: Expected WASM artifact not found at $RAW_WASM" >&2
  exit 1
fi

rm -rf "$TEMP_DIR"
mkdir -p "$TEMP_DIR"

echo "==> Running wasm-bindgen..."
wasm-bindgen "$RAW_WASM" --out-dir "$TEMP_DIR" --target web --no-typescript

BINDGEN_WASM="$TEMP_DIR/umuryango_app_bg.wasm"
BINDGEN_JS="$TEMP_DIR/umuryango_app.js"

if command -v wasm-opt >/dev/null 2>&1; then
  echo "==> Optimizing WASM with wasm-opt -Oz --all-features..."
  wasm-opt -Oz --all-features "$BINDGEN_WASM" -o "$BINDGEN_WASM.opt"
  mv "$BINDGEN_WASM.opt" "$BINDGEN_WASM"
else
  echo "==> wasm-opt not found; skipping Binaryen optimization."
fi

HASH_HEX="$(sha256sum "$BINDGEN_WASM" | awk '{print substr($1, 1, 8)}')"
HASHED_WASM="web_${HASH_HEX}_bg.wasm"
HASHED_JS="web_${HASH_HEX}.js"

sed "s/umuryango_app_bg\.wasm/${HASHED_WASM}/g" "$BINDGEN_JS" > "$BINDGEN_JS.tmp"
mv "$BINDGEN_JS.tmp" "$BINDGEN_JS"

mkdir -p "$RUNTIME_DIR"
rm -f "$RUNTIME_DIR"/web_*

cp "$BINDGEN_WASM" "$RUNTIME_DIR/$HASHED_WASM"
cp "$BINDGEN_JS" "$RUNTIME_DIR/$HASHED_JS"

VERSION="$(grep -E '^version\s*=' "$ROOT_DIR/Cargo.toml" | head -n 1 | sed -E 's/.*"([^"]+)".*/\1/' || echo "0.1.0")"
WASM_BYTES="$(wc -c < "$RUNTIME_DIR/$HASHED_WASM" | tr -d ' ')"
JS_BYTES="$(wc -c < "$RUNTIME_DIR/$HASHED_JS" | tr -d ' ')"
TOTAL_BYTES=$((WASM_BYTES + JS_BYTES))

GZIP_BYTES="$(gzip -c -9 "$RUNTIME_DIR/$HASHED_WASM" | wc -c | tr -d ' ')"
BROTLI_BYTES="N/A"
if command -v brotli >/dev/null 2>&1; then
  BROTLI_BYTES="$(brotli -c -q 9 "$RUNTIME_DIR/$HASHED_WASM" | wc -c | tr -d ' ') bytes"
fi

BUILT_AT="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"
cat > "$RUNTIME_DIR/build.json" <<EOF
{
  "version": "${VERSION}",
  "js": "${HASHED_JS}",
  "wasm": "${HASHED_WASM}",
  "wasmBytes": ${WASM_BYTES},
  "builtAt": "${BUILT_AT}"
}
EOF

echo ""
echo "==> Web runtime built successfully:"
echo "    JS:       ${HASHED_JS} (${JS_BYTES} bytes)"
echo "    WASM:     ${HASHED_WASM} (${WASM_BYTES} bytes raw)"
echo "    Gzip:     ${GZIP_BYTES} bytes"
echo "    Brotli:   ${BROTLI_BYTES}"
echo "    Manifest: $RUNTIME_DIR/build.json"

if (( TOTAL_BYTES > MAX_TOTAL_BYTES )); then
  echo "ERROR: Runtime assets ($TOTAL_BYTES bytes) exceed size budget ($MAX_TOTAL_BYTES bytes)!" >&2
  exit 1
fi
