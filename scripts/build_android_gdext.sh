#!/usr/bin/env bash
# Cross-compiles `chronicle-gdext-bridge` for Android (arm64-v8a & armeabi-v7a)
# and installs the native `.so` libraries directly into the Godot 4.7 project.
#
# Prerequisites on your local build machine:
#   rustup target add aarch64-linux-android armv7-linux-androideabi
#   cargo install cargo-ndk
#   export ANDROID_NDK_HOME=/path/to/android-ndk

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${ROOT_DIR}/godot/chronicle-shell/bin/android"

mkdir -p "${OUT_DIR}"

echo "[Chronicle] Building Rust GDExtension bridge for Android (arm64-v8a & armeabi-v7a)..."
cargo ndk \
  -t arm64-v8a \
  -t armeabi-v7a \
  -o "${OUT_DIR}" \
  build --release -p chronicle-gdext-bridge

echo "[Chronicle] Done! Libraries installed in ${OUT_DIR}"
ls -lh "${OUT_DIR}/arm64-v8a" "${OUT_DIR}/armeabi-v7a"
