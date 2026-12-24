#!/usr/bin/env bash
# Drop this script into any separate Chronicle game project (e.g., sea-of-ash-and-bronze,
# station-meridian) to pull a pinned SemVer release of the Chronicle Engine Godot 4.7 addon
# from GitHub Releases without breaking other games.
#
# Usage:
#   ./scripts/update_chronicle_engine.sh v0.1.0
#   ./scripts/update_chronicle_engine.sh latest

set -euo pipefail

VERSION="${1:-latest}"
REPO="${CHRONICLE_ENGINE_REPO:-Filip01011010/chronicle-engine}"
GODOT_PROJECT_DIR="${2:-.}"

if [[ ! -f "${GODOT_PROJECT_DIR}/project.godot" ]]; then
  echo "ERROR: No project.godot found in '${GODOT_PROJECT_DIR}'. Pass the Godot project path as arg 2." >&2
  exit 1
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

if [[ "${VERSION}" == "latest" ]]; then
  echo "[Chronicle Updater] Fetching latest release from ${REPO}..."
  gh release download -R "${REPO}" -p 'chronicle-engine-addon-*.zip' -D "${TMP_DIR}"
else
  echo "[Chronicle Updater] Fetching release ${VERSION} from ${REPO}..."
  gh release download "${VERSION}" -R "${REPO}" -p "chronicle-engine-addon-${VERSION}.zip" -D "${TMP_DIR}"
fi

ZIP_FILE="$(ls -1 "${TMP_DIR}"/chronicle-engine-addon-*.zip | head -n 1)"
rm -rf "${GODOT_PROJECT_DIR}/addons/chronicle_engine"
unzip -qo "${ZIP_FILE}" -d "${GODOT_PROJECT_DIR}"

INSTALLED_VER="$(cat "${GODOT_PROJECT_DIR}/addons/chronicle_engine/VERSION")"
echo "[Chronicle Updater] Installed Chronicle Engine ${INSTALLED_VER} into ${GODOT_PROJECT_DIR}/addons/chronicle_engine"
