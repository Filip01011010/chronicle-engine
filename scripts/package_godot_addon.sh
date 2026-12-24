#!/usr/bin/env bash
# Packages the reusable Chronicle Engine Godot 4.7.2 addon (`addons/chronicle_engine/`)
# into a versioned zip archive for separate game repositories to consume.
#
# Usage: ./scripts/package_godot_addon.sh v0.1.0

set -euo pipefail

VERSION="${1:-v0.1.0}"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
STAGE_DIR="${ROOT_DIR}/build/addon_stage"
ADDON_DIR="${STAGE_DIR}/addons/chronicle_engine"
OUT_ZIP="${ROOT_DIR}/build/chronicle-engine-addon-${VERSION}.zip"

rm -rf "${STAGE_DIR}"
mkdir -p "${ADDON_DIR}/bin/android/arm64-v8a" \
         "${ADDON_DIR}/bin/android/armeabi-v7a" \
         "${ADDON_DIR}/bin/linux" \
         "${ADDON_DIR}/scripts/core" \
         "${ADDON_DIR}/scripts/player" \
         "${ADDON_DIR}/scripts/modules" \
         "${ADDON_DIR}/shaders"

cat > "${ADDON_DIR}/chronicle_bridge.gdextension" <<'EOF'
[configuration]

entry_symbol = "gdext_rust_init"
compatibility_minimum = "4.7"
reloadable = false

[libraries]

android.debug.arm64 = "res://addons/chronicle_engine/bin/android/arm64-v8a/libchronicle_gdext_bridge.so"
android.release.arm64 = "res://addons/chronicle_engine/bin/android/arm64-v8a/libchronicle_gdext_bridge.so"
android.debug.arm32 = "res://addons/chronicle_engine/bin/android/armeabi-v7a/libchronicle_gdext_bridge.so"
android.release.arm32 = "res://addons/chronicle_engine/bin/android/armeabi-v7a/libchronicle_gdext_bridge.so"
linux.debug.x86_64 = "res://addons/chronicle_engine/bin/linux/libchronicle_gdext_bridge.so"
linux.release.x86_64 = "res://addons/chronicle_engine/bin/linux/libchronicle_gdext_bridge.so"
EOF

echo "${VERSION}" > "${ADDON_DIR}/VERSION"

# Copy compiled Rust GDExtension binaries
cp "${ROOT_DIR}/godot/chronicle-shell/bin/android/arm64-v8a/libchronicle_gdext_bridge.so" "${ADDON_DIR}/bin/android/arm64-v8a/"
cp "${ROOT_DIR}/godot/chronicle-shell/bin/android/armeabi-v7a/libchronicle_gdext_bridge.so" "${ADDON_DIR}/bin/android/armeabi-v7a/"
cp "${ROOT_DIR}/godot/chronicle-shell/bin/linux/libchronicle_gdext_bridge.so" "${ADDON_DIR}/bin/linux/"

# Copy reusable GDScript core, touch rig, base module, and stylized shaders
cp "${ROOT_DIR}/godot/chronicle-shell/scripts/core/"*.gd "${ADDON_DIR}/scripts/core/"
cp "${ROOT_DIR}/godot/chronicle-shell/scripts/player/hybrid_touch_controller.gd" "${ADDON_DIR}/scripts/player/"
cp "${ROOT_DIR}/godot/chronicle-shell/scripts/modules/chronicle_module.gd" "${ADDON_DIR}/scripts/modules/"
cp "${ROOT_DIR}/godot/chronicle-shell/shaders/"*.gdshader "${ADDON_DIR}/shaders/"

rm -f "${OUT_ZIP}"
(cd "${STAGE_DIR}" && zip -rq "${OUT_ZIP}" addons)
echo "[Chronicle] Packaged reusable Godot 4.7 addon: ${OUT_ZIP}"
ls -lh "${OUT_ZIP}"
