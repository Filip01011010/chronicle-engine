#!/usr/bin/env bash
# Syncs the canonical world cartridges from `worlds/` into `godot/chronicle-shell/worlds/`
# so Godot 4.7 bundles them cleanly inside `res://worlds/` for desktop & Android APK exports.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SRC_DIR="${ROOT_DIR}/worlds"
DST_DIR="${ROOT_DIR}/godot/chronicle-shell/worlds"

mkdir -p "${DST_DIR}"
for world_dir in "${SRC_DIR}"/*/; do
  world_name="$(basename "${world_dir}")"
  mkdir -p "${DST_DIR}/${world_name}"
  cp "${world_dir}/world.json" "${DST_DIR}/${world_name}/world.json"
done

echo "[Chronicle] Synced $(ls -1 "${DST_DIR}" | wc -l) worlds into godot/chronicle-shell/worlds/"
