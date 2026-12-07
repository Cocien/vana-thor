# Building vana-client

## Requirements

- A GPU with Vulkan (Linux), Direct3D 12 or Vulkan (Windows) or Metal (macOS)
- On Linux, PipeWire, PulseAudio or ALSA for sound
- The game data from Square Enix's official installer, `FFXIFullSetup_US.part1.exe` and its other parts
- A LandSandBoat server to connect to

No game data is included in this repository.

## Build

Building needs Rust 1.95 or newer (egui's minimum; the crate is edition 2024) and a C and C++ compiler (Lua, UnRAR
and ring are built from source).

```sh
cargo build --release
```

On Linux the build also needs pkg-config and the headers of PipeWire, ALSA and libudev, plus libclang for the PipeWire
bindings. On Debian and Ubuntu:

```sh
sudo apt install build-essential pkg-config libpipewire-0.3-dev libasound2-dev libudev-dev libclang-dev
```

Where PipeWire's headers are too old for cpal's PipeWire bindings (Ubuntu 22.04 fails, 24.04 builds), `cargo build --release --no-default-features` leaves PipeWire output out; sound then goes through PulseAudio (or PipeWire's PulseAudio server) or ALSA. The binary needs `libudev.so.1`, which every systemd distro and the Steam Runtime have.

On macOS the Xcode command line tools are enough (`xcode-select --install`). For a native Windows build with MSVC and
VS Code, see [docs/building-windows.md](building-windows.md).

NVIDIA DLSS (Settings > Graphics > Upscaling, for NVIDIA RTX cards) is in builds with the `dlss` cargo feature only,
off by default. Its build needs NVIDIA's DLSS SDK (`DLSS_SDK`), the Vulkan headers (`VULKAN_SDK`, `/usr` on Linux)
and clang; `release/build-dlss.sh` fetches the part of the SDK it needs (under 1 MB on Linux, 8 MB on Windows) and builds
(`release/build-dlss.sh --profile dist` for the dist profile). Plain `cargo build --features dlss` without
`DLSS_SDK` fails in dlss_wgpu's build script. More in [upscaler-engine.md](upscaler-engine.md).

Neural Rendering's engine (`upscale-engine.so`, Linux only) is built on its own with `engine/build.sh`; see
[engine/README.md](../engine/README.md).

The binary is `target/release/vana-client` (`vana-client.exe` on Windows). Release builds are incremental, without link-time optimisation; for a binary to hand out, `cargo build --profile dist` (fat LTO, one codegen unit) writes `target/dist/vana-client`.

Published releases are built with `release/build-linux.sh` (in the Steam Runtime 3 "sniper" SDK container, so one binary runs on every current distro); `release/fetch-ci-builds.sh` runs the Release builds workflow on GitHub for Linux on ARM (the SDK's arm64 image), macOS (Apple Silicon and Intel) and Windows (MSVC, the C runtime linked in) and downloads those. Then `release/publish.sh VERSION` tags them, signs each with the release key (Ed25519, kept outside the repo; its public half is `release/signing-key.pub`, built into the client) and creates the GitHub release that the in-app Update offers. The client installs a release only when its signature checks.
