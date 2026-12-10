#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
BRAND_DIR="${ROOT_DIR}/assets/brand"
MASTER_SVG="${BRAND_DIR}/openmathword-logo.svg"

if [[ ! -f "${MASTER_SVG}" ]]; then
  echo "error: master SVG not found at ${MASTER_SVG}" >&2
  exit 1
fi

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/openmathword-icons.XXXXXX")"
trap 'rm -rf "${TMP_DIR}"' EXIT

render_svg_to_png() {
  local svg_path="$1"
  local out_path="$2"
  local size="$3"

  if command -v rsvg-convert >/dev/null 2>&1; then
    rsvg-convert -w "${size}" -h "${size}" --keep-aspect-ratio "${svg_path}" -o "${out_path}"
  elif command -v resvg >/dev/null 2>&1; then
    resvg -w "${size}" -h "${size}" "${svg_path}" "${out_path}"
  elif [[ "$(uname -s)" == "Darwin" ]] && command -v swift >/dev/null 2>&1; then
    swift - "${svg_path}" "${out_path}" "${size}" <<'SWIFT'
import AppKit
import WebKit

let args = CommandLine.arguments
let svgPath = args[1]
let outPath = args[2]
let size = Int(args[3]) ?? 1024

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)

let svg = try String(contentsOfFile: svgPath, encoding: .utf8)
let html = """
<!doctype html>
<html>
<head><style>
html, body { margin: 0; padding: 0; width: \(size)px; height: \(size)px; background: transparent; overflow: hidden; }
svg { display: block; width: \(size)px; height: \(size)px; }
</style></head>
<body>\(svg)</body>
</html>
"""

final class SvgRenderer: NSObject, WKNavigationDelegate {
    let webView: WKWebView
    let outPath: String
    let size: Int

    init(size: Int, outPath: String) {
        self.size = size
        self.outPath = outPath
        let config = WKWebViewConfiguration()
        self.webView = WKWebView(frame: NSRect(x: 0, y: 0, width: size, height: size), configuration: config)
        self.webView.setValue(false, forKey: "drawsBackground")
        super.init()
        self.webView.navigationDelegate = self
    }

    func start(html: String) {
        webView.loadHTMLString(html, baseURL: nil)
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        let snapConfig = WKSnapshotConfiguration()
        snapConfig.rect = CGRect(x: 0, y: 0, width: size, height: size)
        snapConfig.snapshotWidth = NSNumber(value: size)
        webView.takeSnapshot(with: snapConfig) { image, error in
            if let error = error {
                fputs("error: WebKit snapshot failed: \(error)\n", stderr)
                exit(1)
            }
            guard let image = image,
                  let tiff = image.tiffRepresentation,
                  let srcRep = NSBitmapImageRep(data: tiff),
                  let dstRep = NSBitmapImageRep(
                      bitmapDataPlanes: nil,
                      pixelsWide: self.size,
                      pixelsHigh: self.size,
                      bitsPerSample: 8,
                      samplesPerPixel: 4,
                      hasAlpha: true,
                      isPlanar: false,
                      colorSpaceName: .deviceRGB,
                      bytesPerRow: 0,
                      bitsPerPixel: 0
                  ) else {
                fputs("error: failed to allocate RGBA bitmap\n", stderr)
                exit(1)
            }
            dstRep.size = NSSize(width: self.size, height: self.size)
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: dstRep)
            NSGraphicsContext.current?.imageInterpolation = .high
            srcRep.draw(in: NSRect(x: 0, y: 0, width: self.size, height: self.size))
            NSGraphicsContext.restoreGraphicsState()

            guard let pngData = dstRep.representation(using: .png, properties: [:]) else {
                fputs("error: failed to encode PNG\n", stderr)
                exit(1)
            }
            do {
                try pngData.write(to: URL(fileURLWithPath: self.outPath))
                exit(0)
            } catch {
                fputs("error: failed to write PNG: \(error)\n", stderr)
                exit(1)
            }
        }
    }
}

let renderer = SvgRenderer(size: size, outPath: outPath)
renderer.start(html: html)
RunLoop.main.run()
SWIFT
  else
    echo "error: install rsvg-convert, resvg, or run on macOS with swift" >&2
    exit 1
  fi
}

resize_png() {
  local src="$1"
  local dst="$2"
  local size="$3"
  sips -z "${size}" "${size}" "${src}" --out "${dst}" >/dev/null
}

echo "Rendering master 1024x1024 PNG from ${MASTER_SVG}..."
render_svg_to_png "${MASTER_SVG}" "${BRAND_DIR}/icon-1024.png" 1024

echo "Generating 512x512 PNG..."
resize_png "${BRAND_DIR}/icon-1024.png" "${BRAND_DIR}/icon-512.png" 512

echo "Building macOS AppIcon.icns..."
ICONSET_DIR="${TMP_DIR}/AppIcon.iconset"
mkdir -p "${ICONSET_DIR}"

resize_png "${BRAND_DIR}/icon-1024.png" "${ICONSET_DIR}/icon_16x16.png"      16
resize_png "${BRAND_DIR}/icon-1024.png" "${ICONSET_DIR}/icon_16x16@2x.png"   32
resize_png "${BRAND_DIR}/icon-1024.png" "${ICONSET_DIR}/icon_32x32.png"      32
resize_png "${BRAND_DIR}/icon-1024.png" "${ICONSET_DIR}/icon_32x32@2x.png"   64
resize_png "${BRAND_DIR}/icon-1024.png" "${ICONSET_DIR}/icon_128x128.png"    128
resize_png "${BRAND_DIR}/icon-1024.png" "${ICONSET_DIR}/icon_128x128@2x.png" 256
resize_png "${BRAND_DIR}/icon-1024.png" "${ICONSET_DIR}/icon_256x256.png"    256
resize_png "${BRAND_DIR}/icon-1024.png" "${ICONSET_DIR}/icon_256x256@2x.png" 512
resize_png "${BRAND_DIR}/icon-1024.png" "${ICONSET_DIR}/icon_512x512.png"    512
cp "${BRAND_DIR}/icon-1024.png"         "${ICONSET_DIR}/icon_512x512@2x.png"

iconutil -c icns "${ICONSET_DIR}" -o "${BRAND_DIR}/AppIcon.icns"

echo "Building multi-resolution Windows icon.ico (16, 24, 32, 48, 64, 128, 256)..."
ICO_DIR="${TMP_DIR}/ico-frames"
mkdir -p "${ICO_DIR}"

for sz in 16 24 32 48 64 128 256; do
  resize_png "${BRAND_DIR}/icon-1024.png" "${ICO_DIR}/${sz}.png" "${sz}"
done

python3 - "${ICO_DIR}" "${BRAND_DIR}/icon.ico" <<'PYTHON'
import os
import struct
import sys

frames_dir = sys.argv[1]
out_path = sys.argv[2]
sizes = [16, 24, 32, 48, 64, 128, 256]

images = []
for sz in sizes:
    with open(os.path.join(frames_dir, f"{sz}.png"), "rb") as f:
        images.append((sz, f.read()))

# ICONDIR header: reserved (0), type (1 = ICO), count
header = struct.pack("<HHH", 0, 1, len(images))
offset = 6 + 16 * len(images)
entries = []

for sz, data in images:
    dim = 0 if sz >= 256 else sz
    # width, height, color_count, reserved, planes, bit_count, bytes_in_res, image_offset
    entries.append(struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset))
    offset += len(data)

with open(out_path, "wb") as f:
    f.write(header)
    for entry in entries:
        f.write(entry)
    for _, data in images:
        f.write(data)
PYTHON

echo "Done:"
ls -lh "${BRAND_DIR}/icon-1024.png" "${BRAND_DIR}/icon-512.png" "${BRAND_DIR}/AppIcon.icns" "${BRAND_DIR}/icon.ico"
