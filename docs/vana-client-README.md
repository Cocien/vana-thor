<p align="center"><img src="../assets/vana-client.png" alt="vana-client icon" width="160"></p>

# vana-client (Android Port)

An approved Android port of [lenonk/vana-client](https://github.com/lenonk/vana-client) — a native client for FINAL FANTASY XI, written in Rust, for [LandSandBoat](https://github.com/LandSandBoat/server) (LSB) servers. It runs without Wine and without PlayOnline: it reads the game's data files and talks to the server directly.

> **Looking for desktop builds?** Use the upstream [lenonk/vana-client](https://github.com/lenonk/vana-client) repository and its [desktop releases page](https://github.com/lenonk/vana-client/releases) for Linux (x86-64 and ARM), Windows, and macOS (Apple Silicon and Intel).

## Acknowledgements

Thank you to **Lenonk** (creator of `vana-client`), **Akreao**, **Sjshovan** and **TGffxi** for their work and contributions that made this Android port possible.

If you'd like to support **Lenonk's** work on `vana-client`:

<p><a href="https://ko-fi.com/K3K51TO6S1"><img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="Support Lenonk on Ko-fi"></a></p>

## Differences from upstream `lenonk/vana-client`

On top of the stock desktop client, this Android port adds:

- **Android runtime & APK packaging**: Native Android window/Vulkan lifecycle, Android storage/installer handling (FXPK/LZX cabinets, serialized CAB extraction, hardened RAR error reporting, UTF-8 `unrar_sys` paths), Gradle APK project (`android/`), and Android release/update channels.
- **Touch, IME, and virtual gamepad**: Multi-touch `input.on_touch` support, touch scroll/pan gestures (`touch_gesture`), Android software keyboard (`android_ime` / `swkbd`) with keyboard-safe viewport insets and back-button handling, and virtual gamepad routing.
- **Mobile readability & HUD**: Physical phone UI scaling, bounded login and focused dialogs above the on-screen keyboard, edge/corner-packed mobile HUD (`mobile_hud`), mobile thermal/render defaults, Modern UI as the default interface, and a **Trust server** button on TLS certificate mismatch dialogs.
- **Bundled Android mods**: Auto-installs, enables, grants permissions, and auto-upgrades **Touch Controls** (`1.8.5`, floating dual-thumb sticks that halt in menus), **Mobile Hotbar** (`1.0.9`, circular gamepad crossbar overlay with LT/RT triggers, base gamepad buttons, and macro manager), and **Mobile UI** (`0.1.49`, modular HUD with enlarged party frame and tap-to-inspect/action bag menus), plus default server catalogue support (`arusiasotto/vana-server-catalogue-template`).

The goal remains a faithful clone of the retail client first. Its menus, sprites, fonts, motions and cameras are rebuilt from the game's files and from the behaviour of the original executable. Improvements come after that. Retail limits that only existed because of 2002 hardware, like the 30 fps cap, become settings.

If you're having trouble or just want to chat, join us on [Discord](https://discord.gg/9WNtDsdw9y).

## Two interfaces

The client has two interfaces, switched at any time in Config > Settings > Client > Interface:

- **Classic**: the retail client's windows, drawn from the game's menu files as the original draws them.
- **Modern**: a new interface over the same game rules: movable windows, a command menu, mouse support everywhere,
  tooltips, a minimap, a chat window with tabs, and one consistent set of controls and keys (see
  [docs/modern-ui.md](modern-ui.md)).

| Modern | Classic |
|---|---|
| ![Items in the modern interface](screenshots/modern-items.jpg) | ![Items in the classic interface](screenshots/classic-items.jpg) |
| ![Config in the modern interface](screenshots/modern-config.jpg) | ![Config in the classic interface](screenshots/classic-config.jpg) |

## Status

Playable on a local LSB server: login and the lobby, zones, NPCs and events, combat, the main menu and its windows,
trading and the auction house, music, gamepads and Lua mods. The full list is in [docs/status.md](status.md).

## Documentation

- [Installing](installing.md): downloading the client, first-time setup, connecting to a server
- [Installing on Android](installing-android.md): APK install, permissions, game files, Touch Controls, mods
- [Status](status.md): what works today
- [Building](building.md): requirements, build, release builds ([Windows with MSVC](building-windows.md))
- [Game data](game-data.md): installing and updating the game files
- [Playing and configuration](configuration.md): starting the client, accounts, `config.json`
- [Gamepad](gamepad.md): buttons, the Controller window, pad settings
- [Server certificates](certificates.md): how server keys are pinned, `trust-server`
- [Writing mods](modding/README.md)
- [For developers](developers.md): MODLOG, tests, offscreen tools

## Disclaimer

This is an unofficial fan project. It is not affiliated with, endorsed by or supported by Square Enix.
FINAL FANTASY is a registered trademark of Square Enix Holdings Co., Ltd. The repository contains no game data and
no code from the original client. To use it you need the game files from Square Enix's installer.

## License

vana-client is released under the [MIT License](../LICENSE).

Bundled third-party files keep their licenses: the Fira Sans, Inter and JetBrains Mono fonts are under the SIL
Open Font License (the texts are beside them in `crates/vana-client/assets/fonts`), and SMAA's area and search textures in
`crates/vana-client/src/render/smaa` are under MIT (Jimenez et al., the text is beside them). The game's files are Square Enix's and are not
covered by this license.

Builds made with the `dlss` cargo feature use NVIDIA DLSS through NVIDIA's NGX SDK (NVIDIA RTX SDKs License); the
DLSS runtime is downloaded from NVIDIA on first use. NVIDIA, DLSS and RTX are trademarks of NVIDIA Corporation.
NVIDIA's notices for DLSS and the third-party code in its runtime are in `docs/notices/NVIDIA-DLSS.txt`.
