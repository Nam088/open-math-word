#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
DIST_DIR="${REPO_ROOT}/dist"

VERSION=""
ARCH=""
BUILD_PROFILE="release"
FORCE_BUILD=0
SKIP_BUILD=0
BIN_PATH=""

usage() {
  cat <<'EOF'
Usage: scripts/package-macos.sh [version] [arch] [options]

Options:
  --debug        Package debug binary (target/debug/openmath-desktop)
  --build        Force cargo build even if binary already exists
  --skip-build   Require an existing binary and fail if missing
  --bin <path>   Explicit path to openmath-desktop binary
  -h, --help     Show this help message
EOF
}

POSITIONAL=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --debug)
      BUILD_PROFILE="debug"
      shift
      ;;
    --build)
      FORCE_BUILD=1
      shift
      ;;
    --skip-build)
      SKIP_BUILD=1
      shift
      ;;
    --bin)
      if [[ $# -lt 2 ]]; then
        echo "Error: --bin requires a path argument" >&2
        exit 1
      fi
      BIN_PATH="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    -*)
      echo "Error: unknown option '$1'" >&2
      usage >&2
      exit 1
      ;;
    *)
      POSITIONAL+=("$1")
      shift
      ;;
  esac
done

if [[ ${#POSITIONAL[@]} -ge 1 ]]; then
  VERSION="${POSITIONAL[0]}"
fi
if [[ ${#POSITIONAL[@]} -ge 2 ]]; then
  ARCH="${POSITIONAL[1]}"
fi

if [[ -z "${VERSION}" ]]; then
  VERSION="$(sed -n '/^\[workspace\.package\]/,/^\[/{s/^version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p;}' "${REPO_ROOT}/Cargo.toml" | head -n 1)"
  if [[ -z "${VERSION}" ]]; then
    VERSION="0.1.0"
  fi
fi
VERSION="${VERSION#v}"
BUNDLE_VERSION="${VERSION%%-*}"

if [[ -z "${ARCH}" ]]; then
  HOST_ARCH="$(uname -m)"
  case "${HOST_ARCH}" in
    arm64|aarch64) ARCH="arm64" ;;
    x86_64) ARCH="x64" ;;
    *) ARCH="${HOST_ARCH}" ;;
  esac
fi

if [[ -z "${BIN_PATH}" ]]; then
  BIN_PATH="${REPO_ROOT}/target/${BUILD_PROFILE}/openmath-desktop"
fi

if [[ ${FORCE_BUILD} -eq 1 ]] || [[ ! -f "${BIN_PATH}" ]]; then
  if [[ ${SKIP_BUILD} -eq 1 ]]; then
    echo "Error: binary not found at ${BIN_PATH} and --skip-build was specified" >&2
    exit 1
  fi
  echo "Building openmath-desktop (${BUILD_PROFILE})..."
  if [[ "${BUILD_PROFILE}" == "release" ]]; then
    (cd "${REPO_ROOT}" && cargo build --release -p openmath-desktop)
  else
    (cd "${REPO_ROOT}" && cargo build -p openmath-desktop)
  fi
else
  echo "Using existing binary: ${BIN_PATH}"
fi

if [[ ! -f "${BIN_PATH}" ]]; then
  echo "Error: expected binary not found at ${BIN_PATH}" >&2
  exit 1
fi

mkdir -p "${DIST_DIR}"

APP_DIR="${DIST_DIR}/OpenMathWord.app"
CONTENTS_DIR="${APP_DIR}/Contents"
MACOS_DIR="${CONTENTS_DIR}/MacOS"
RESOURCES_DIR="${CONTENTS_DIR}/Resources"

rm -rf "${APP_DIR}"
mkdir -p "${MACOS_DIR}" "${RESOURCES_DIR}"

cp "${BIN_PATH}" "${MACOS_DIR}/openmath-desktop"
chmod +x "${MACOS_DIR}/openmath-desktop"

ICON_SRC="${REPO_ROOT}/assets/brand/AppIcon.icns"
if [[ -f "${ICON_SRC}" ]]; then
  cp "${ICON_SRC}" "${RESOURCES_DIR}/AppIcon.icns"
else
  echo "Warning: macOS icon not found at ${ICON_SRC}; continuing without AppIcon.icns" >&2
fi

cat > "${CONTENTS_DIR}/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>OpenMathWord</string>
  <key>CFBundleDisplayName</key>
  <string>OpenMathWord</string>
  <key>CFBundleIdentifier</key>
  <string>com.nam088.openmathword</string>
  <key>CFBundleExecutable</key>
  <string>openmath-desktop</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleVersion</key>
  <string>${BUNDLE_VERSION}</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>LSApplicationCategoryType</key>
  <string>public.app-category.productivity</string>
</dict>
</plist>
EOF

echo "Ad-hoc signing ${APP_DIR}..."
codesign --force --deep --sign - "${APP_DIR}"

STAGE_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "${STAGE_DIR}"
}
trap cleanup EXIT

ditto "${APP_DIR}" "${STAGE_DIR}/OpenMathWord.app"
ln -s /Applications "${STAGE_DIR}/Applications"

DMG_NAME="OpenMathWord-${VERSION}-macos-${ARCH}.dmg"
DMG_PATH="${DIST_DIR}/${DMG_NAME}"
rm -f "${DMG_PATH}" "${DMG_PATH}.sha256"

echo "Creating ${DMG_PATH}..."
hdiutil create \
  -volname "OpenMathWord" \
  -srcfolder "${STAGE_DIR}" \
  -ov \
  -format UDZO \
  "${DMG_PATH}"

(
  cd "${DIST_DIR}"
  shasum -a 256 "${DMG_NAME}" > "${DMG_NAME}.sha256"
)

echo "Packaged macOS artifacts:"
echo "  App:      ${APP_DIR}"
echo "  DMG:      ${DMG_PATH}"
echo "  SHA256:   ${DMG_PATH}.sha256"
cat "${DMG_PATH}.sha256"
