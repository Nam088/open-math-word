#!/usr/bin/env bash
# Renders every 2D math operation through the real GPUI renderer and saves PNG pages.
#
# Usage: scripts/render-gallery.sh [out_dir] [pages...]   (default: target/render-gallery, all pages)
#        BUILD_APP=1 scripts/render-gallery.sh ...   also builds the desktop app with the capture
#        hook, then run it with OPENMATH_UI_SHOT=<png> [OPENMATH_UI_SIZE=WxH] [OPENMATH_UI_THEME=dark]
#
# GPUI's offscreen `Window::render_to_image` sits behind gpui-kit's `test-support` feature, whose
# `gpui-pre-bench-metrics =0.3.16` dependency is not on crates.io. This script temporarily adds a
# `gallery-capture` feature, patches that crate with a local stub (copied from 0.3.11), builds the
# example, captures the pages, and restores Cargo.toml / Cargo.lock on exit.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${1:-$ROOT/target/render-gallery}"
shift || true
PAGES=("$@")
[[ ${#PAGES[@]} -eq 0 ]] && PAGES=(1 2 3 4 5 6)

UI_TOML="$ROOT/crates/openmath-ui-gpui/Cargo.toml"
WORK="$(mktemp -d)"
cp "$UI_TOML" "$WORK/ui.toml.bak"
cp "$ROOT/Cargo.lock" "$WORK/Cargo.lock.bak"
restore() {
  cp "$WORK/ui.toml.bak" "$UI_TOML"
  cp "$WORK/Cargo.lock.bak" "$ROOT/Cargo.lock"
  rm -rf "$WORK"
}
trap restore EXIT

REG="$(ls -d "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/gpui-pre-bench-metrics-0.3.11 2>/dev/null | head -1 || true)"
if [[ -z "$REG" ]]; then
  echo "gpui-pre-bench-metrics 0.3.11 not in the cargo registry cache; run: cargo fetch" >&2
  exit 1
fi
cp -R "$REG" "$WORK/bench-metrics"
sed -i.bak 's/^version = "0.3.11"/version = "0.3.16"/' "$WORK/bench-metrics/Cargo.toml"
printf '[patch.crates-io]\ngpui-pre-bench-metrics = { path = "%s/bench-metrics" }\n' "$WORK" > "$WORK/patch.toml"
printf '\n[features]\ngallery-capture = ["gpui-kit/test-support"]\n' >> "$UI_TOML"

cd "$ROOT"
cargo --config "$WORK/patch.toml" build -p openmath-ui-gpui --example render_gallery --features gallery-capture
if [[ "${BUILD_APP:-0}" == "1" ]]; then
  cargo --config "$WORK/patch.toml" build -p openmath-desktop --features openmath-ui-gpui/gallery-capture
fi
mkdir -p "$OUT"
for p in "${PAGES[@]}"; do
  OPENMATH_GALLERY_OUT="$OUT/page$p.png" "$ROOT/target/debug/examples/render_gallery" "$p"
  echo "saved $OUT/page$p.png"
done
