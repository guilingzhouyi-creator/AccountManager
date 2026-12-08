#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_NAME="AccountManager-m.app"
SOURCE_APP="${SCRIPT_DIR}/${APP_NAME}"

if [[ ! -d "${SOURCE_APP}" ]]; then
  echo "[ERROR] ${APP_NAME} not found next to install-macos.sh (${SCRIPT_DIR})." >&2
  exit 1
fi

TARGET_ROOT="/Applications"
if [[ "${1:-}" == "--user" ]] || [[ ! -w "${TARGET_ROOT}" ]]; then
  TARGET_ROOT="${HOME}/Applications"
  mkdir -p "${TARGET_ROOT}"
fi

DEST_APP="${TARGET_ROOT}/${APP_NAME}"

echo "[1/3] Removing macOS Gatekeeper quarantine attributes..."
xattr -cr "${SOURCE_APP}"

echo "[2/3] Installing ${APP_NAME} -> ${DEST_APP}..."
rm -rf "${DEST_APP}"
ditto "${SOURCE_APP}" "${DEST_APP}"
xattr -cr "${DEST_APP}"
chmod +x "${DEST_APP}/Contents/MacOS/AccountManager-m" || true

LSREGISTER="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
if [[ -x "${LSREGISTER}" ]]; then
  echo "[3/3] Refreshing macOS Launch Services registration..."
  "${LSREGISTER}" -f "${DEST_APP}" >/dev/null 2>&1 || true
fi

echo "Done! Launch from Applications or run:"
echo "  open \"${DEST_APP}\""
