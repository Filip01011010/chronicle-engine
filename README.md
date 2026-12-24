# Chronicle Engine — Modular Rust World-Graph Core + Godot 4.7.2 Android 3D Shell

A **zero-dependency, memory-safe Rust** reactive World-Graph engine paired with a **Godot 4.7.2-stable (`api-4-7`)** modular 3D Android shell designed to power **six distinct worlds** from one shared simulation & narrative core.

## Why Godot 4.7.2-stable + Rust?

- **Godot 4.7.2-stable** (MIT, 100% free forever, zero royalties across all 6+ titles) brings built-in `VirtualJoystick`, `AreaLight3D`, `AwaitTweener`, Jolt Physics default, standalone Android export improvements, and full **`godot-rust` (`gdext` 0.5.5+ `api-4-7`)** support, while targeting **OpenGL ES 3 Compatibility** so games run smoothly from budget Android phones to flagships.
- **Rust (`chronicle-core`)** gives memory safety, zero GC pauses, sub-millisecond graph queries, and tiny Android `.so` binaries (`arm64-v8a` & `armeabi-v7a`).

## Repository Structure

```
chronicle-engine/
├── crates/
│   ├── chronicle-json/           # Zero-dependency safe RFC-8259 JSON parser/serializer
│   ├── chronicle-core/           # 5-layer World-Graph Core, NPC Schedules, Multi-Hop Rumors, Dialogue Graphs, Linter & Simulator
│   ├── chronicle-gdext-bridge/   # Thin Godot 4.7.2 GDExtension (api-4-7) bridge wrapper
│   └── chronicle-cli/            # Interactive CLI, Lore Consistency Linter & 6-World Persona Demo
├── worlds/                       # 6 distinct, self-contained World Cartridges running on the exact same Rust core
│   ├── sea_of_ash_and_bronze/    # 1180 BCE Late Bronze Age Mediterranean
│   ├── canopy_of_salt_and_glass/ # 3400 CE Solarpunk Living Biotech
│   ├── the_brass_concordat/      # Alternate 1624 Alchemical & Clockwork City-State
│   ├── the_drift_between_rings/  # Year 812 Deep-Space Generation Megastructure
│   ├── the_cartographers_wake/   # Original Mythic World with Shifting Continents
│   └── station_meridian/         # Alternate 1998 Sub-Arctic Shortwave Radio Mystery
├── godot/chronicle-shell/        # Shared Godot 4.7.2 Android 3D vertical slice (stylized shaders, touch rig, pluggable modules, HUD)
└── scripts/build_android_gdext.sh
```

## Quick Start

```bash
# 1. Run all Rust unit & 6-world integration tests
cargo test --workspace

# 2. Lint & simulate ALL 6 worlds side-by-side (4 player personas each)
cargo run -p chronicle-cli -- demo

# 3. Play any world interactively in your terminal
cargo run -p chronicle-cli -- play worlds/sea_of_ash_and_bronze/world.json
cargo run -p chronicle-cli -- play worlds/canopy_of_salt_and_glass/world.json
cargo run -p chronicle-cli -- play worlds/station_meridian/world.json

# 4. Build native Linux + Android (arm64-v8a & armeabi-v7a) Rust GDExtension & run live Godot 4.7.2 tests
cargo build --release -p chronicle-gdext-bridge
mkdir -p godot/chronicle-shell/bin/linux
cp target/release/libchronicle_gdext_bridge.so godot/chronicle-shell/bin/linux/
./scripts/build_android_gdext.sh
godot --headless --path godot/chronicle-shell -s res://tests/run_godot_tests.gd

# 5. Export signed dual-arch Android APK (with embedded Rust arm64-v8a & armeabi-v7a .so)
godot --headless --path godot/chronicle-shell --export-debug "Android" ../../build/chronicle-shell-debug.apk
```

## Multi-Project Game Architecture & Engine Updates

Keep **`chronicle-engine`** as the lean engine repository, and create **one separate Godot project / GitHub repo per game** (e.g., `sea-of-ash-and-bronze`, `station-meridian`, `canopy-of-salt-and-glass`) so 3D models, textures, audio, Play Store signing keys, and release schedules stay isolated.

1. **Release an Engine Version**: Tag a SemVer release (e.g., `git tag v0.1.0 && git push --tags`). [`.github/workflows/ci-and-release.yml`](.github/workflows/ci-and-release.yml) runs all Rust + live Godot 4.7.2 GDExtension tests, builds Linux + Android `.so` binaries, packages `chronicle-engine-addon-v0.1.0.zip` (`addons/chronicle_engine/`), and publishes a GitHub Release.
2. **Update Any Game Project Safely**: Each game repo pins an engine tag and updates on demand with one command:
   ```bash
   ./scripts/update_chronicle_engine.sh v0.2.0
   ```
   Games never silently break when you evolve the engine—each game upgrades explicitly when ready and re-validates with `chronicle-cli lint`.
