#!/usr/bin/env bash
# Renders LaTeX through the real 2D renderer to PNG, without opening the editor.
#
# Usage: scripts/render-latex.sh [-o out.png | -d out_dir] [-f cases.txt] ['latex' ...]
#   Each formula becomes one full-width row; 6 rows per page.
#   -o FILE   one page (default target/render-latex.png when there are at most 6 formulas)
#   -d DIR    every page as DIR/1.png, DIR/2.png ... (default target/render-latex/)
#   --svg     render through the SVG/PNG export path instead (what Word gets as an image)
#   -f FILE   read formulas from FILE, one per line (blank lines and lines starting with # skipped)
#   Env: OPENMATH_GALLERY_THEME=dark|hc, OPENMATH_GALLERY_PX=<font px>, ROWS=<rows per page>,
#        REBUILD=1 forces a build.
#
# All pages come from one process, so 30 formulas take about as long as 6. The renderer is
# built by scripts/render-gallery.sh (it needs a temporary Cargo patch) and rebuilt
# automatically when a UI, adapter or domain source is newer than the binary.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT_FILE=""
OUT_DIR=""
CASES_LIST=()
SVG=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    -o) OUT_FILE="$2"; shift 2 ;;
    --svg) SVG=1; shift ;;
    -d) OUT_DIR="$2"; shift 2 ;;
    -f)
      while IFS= read -r line || [[ -n "$line" ]]; do
        [[ -z "${line// }" || "$line" == \#* ]] && continue
        CASES_LIST+=("$line")
      done < "$2"
      shift 2 ;;
    *) CASES_LIST+=("$1"); shift ;;
  esac
done
if [[ ${#CASES_LIST[@]} -eq 0 ]]; then
  echo "usage: $0 [-o out.png | -d out_dir] [-f cases.txt] ['latex' ...]" >&2
  exit 2
fi
ROWS="${ROWS:-6}"
if [[ -z "$OUT_FILE" && -z "$OUT_DIR" ]]; then
  if [[ ${#CASES_LIST[@]} -le $ROWS ]]; then
    OUT_FILE="$ROOT/target/render-latex.png"
  else
    OUT_DIR="$ROOT/target/render-latex"
  fi
fi

if [[ "$SVG" == "1" ]]; then
  if [[ -n "$OUT_DIR" ]]; then
    mkdir -p "$OUT_DIR"
    rm -f "$OUT_DIR"/[0-9]*.png
    PATTERN="$OUT_DIR/{n}.png"
  else
    mkdir -p "$(dirname "$OUT_FILE")"
    PATTERN="$OUT_FILE"
  fi
  (cd "$ROOT" && cargo run -q -p openmath-adapter-omml --example svg_cases -- \
    "$PATTERN" "$ROWS" "${CASES_LIST[@]}")
  exit 0
fi

BIN="$ROOT/target/debug/examples/render_gallery"
stale() {
  [[ ! -x "$BIN" ]] && return 0
  [[ -n "$(find "$ROOT/crates/openmath-ui-gpui/src" "$ROOT/crates/openmath-ui-gpui/examples" \
    "$ROOT/crates/openmath-adapter-omml/src" "$ROOT/crates/openmath-domain/src" \
    -newer "$BIN" -name '*.rs' -print -quit)" ]]
}
if [[ "${REBUILD:-0}" == "1" ]] || stale; then
  echo "building renderer..." >&2
  "$ROOT/scripts/render-gallery.sh" "$(mktemp -d)" 1 >/dev/null 2>&1 || {
    echo "renderer build failed; run scripts/render-gallery.sh to see the error" >&2
    exit 1
  }
fi

# Labels are row numbers: the example splits each case at its first '='.
CASES=""
i=0
for latex in "${CASES_LIST[@]}"; do
  i=$((i + 1))
  CASES+="${CASES:+;;}$i=$latex"
done

if [[ -n "$OUT_DIR" ]]; then
  mkdir -p "$OUT_DIR"
  rm -f "$OUT_DIR"/[0-9]*.png
  PATTERN="$OUT_DIR/{n}.png"
else
  mkdir -p "$(dirname "$OUT_FILE")"
  PATTERN="$OUT_FILE"
fi
OPENMATH_GALLERY_CASES="$CASES" OPENMATH_GALLERY_COLUMNS=1 OPENMATH_GALLERY_ROWS="$ROWS" \
  OPENMATH_GALLERY_OUT="$PATTERN" "$BIN" 1 >/dev/null 2>&1

if [[ -n "$OUT_DIR" ]]; then
  FILES=("$OUT_DIR"/[0-9]*.png)
else
  FILES=("$OUT_FILE")
fi
# Trim the empty window area below the rows (needs Pillow; skipped silently without it).
python3 -I - "${FILES[@]}" <<'PY' 2>/dev/null || true
import sys
from PIL import Image, ImageChops
for path in sys.argv[1:]:
    im = Image.open(path).convert("RGB")
    bg = Image.new("RGB", im.size, im.getpixel((im.width - 1, im.height - 1)))
    box = ImageChops.difference(im, bg).getbbox()
    if box:
        im.crop((0, 0, im.width, min(im.height, box[3] + 8))).save(path)
PY
printf '%s\n' "${FILES[@]}"
