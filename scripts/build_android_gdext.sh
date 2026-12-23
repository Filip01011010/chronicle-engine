#!/usr/bin/env bash
# Cross-compiles `chronicle-gdext-bridge` for Android (arm64-v8a & armeabi-v7a)
# using Android NDK's LLVM clang linkers directly (works with zero external cargo plugins!)
# and installs the native `.so` libraries directly into `godot/chronicle-shell/bin/android/`.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT_DIR="${ROOT_DIR}/godot/chronicle-shell/bin/android"
API_LEVEL="${ANDROID_API_LEVEL:-24}"

# Auto-discover Android NDK if ANDROID_NDK_HOME is unset
if [[ -z "${ANDROID_NDK_HOME:-}" ]]; then
  if [[ -d "${ANDROID_HOME:-/opt/android-sdk}/ndk" ]]; then
    ANDROID_NDK_HOME="$(ls -1d "${ANDROID_HOME:-/opt/android-sdk}/ndk"/* | sort -V | tail -n 1)"
  else
    echo "ERROR: ANDROID_NDK_HOME is not set and no NDK found under \${ANDROID_HOME}/ndk" >&2
    exit 1
  fi
fi

TOOLCHAIN="${ANDROID_NDK_HOME}/toolchains/llvm/prebuilt/linux-x86_64/bin"
if [[ ! -d "${TOOLCHAIN}" ]]; then
  echo "ERROR: Expected NDK LLVM toolchain at ${TOOLCHAIN}" >&2
  exit 1
fi

mkdir -p "${OUT_DIR}/arm64-v8a" "${OUT_DIR}/armeabi-v7a"

echo "[Chronicle] Using NDK: ${ANDROID_NDK_HOME} (API ${API_LEVEL})"

echo "[Chronicle] Building aarch64-linux-android (arm64-v8a)..."
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="${TOOLCHAIN}/aarch64-linux-android${API_LEVEL}-clang" \
  cargo build --release --target aarch64-linux-android -p chronicle-gdext-bridge
cp "${ROOT_DIR}/target/aarch64-linux-android/release/libchronicle_gdext_bridge.so" \
   "${OUT_DIR}/arm64-v8a/libchronicle_gdext_bridge.so"

echo "[Chronicle] Building armv7-linux-androideabi (armeabi-v7a)..."
CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER="${TOOLCHAIN}/armv7a-linux-androideabi${API_LEVEL}-clang" \
  cargo build --release --target armv7-linux-androideabi -p chronicle-gdext-bridge
cp "${ROOT_DIR}/target/armv7-linux-androideabi/release/libchronicle_gdext_bridge.so" \
   "${OUT_DIR}/armeabi-v7a/libchronicle_gdext_bridge.so"

echo "[Chronicle] Android native libraries ready:"
ls -lh "${OUT_DIR}/arm64-v8a/libchronicle_gdext_bridge.so" "${OUT_DIR}/armeabi-v7a/libchronicle_gdext_bridge.so"
