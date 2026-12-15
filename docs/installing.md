# Installing vana-client

## Requirements

- A GPU with Vulkan (Linux), Direct3D 12 or Vulkan (Windows), or Metal (macOS)
- On Linux: PipeWire, PulseAudio or ALSA for sound, and `libudev.so.1` (included on systemd distros and in the Steam Runtime)
- About 25 GB of free disk space for first-time game data installation (the ~7.7 GB download is deleted once installation finishes)
- A [LandSandBoat](https://github.com/LandSandBoat/server) server to connect to (or a PlayOnline / Square Enix account)

No game data is included in this repository or in the release downloads.

## 1. Get the client

Download the binary for your platform from the [releases page](https://github.com/lenonk/vana-client/releases):

| Platform | Asset |
|---|---|
| Linux (x86-64) | `vana-client-linux-x86_64` |
| Linux (ARM64) | `vana-client-linux-aarch64` |
| Windows (x86-64) | `vana-client-windows-x86_64.exe` |
| macOS (Apple Silicon) | `vana-client-macos-aarch64` |
| macOS (Intel) | `vana-client-macos-x86_64` |

If you prefer to build from source, see [Building](building.md).

### Linux

Make the downloaded binary executable and start it:

```sh
chmod +x vana-client-linux-x86_64
./vana-client-linux-x86_64
```

On first start, the client copies itself to `~/.local/share/vana-client/vana-client` and sets up desktop integration (icon and `.desktop` entry).

### Windows

Move `vana-client-windows-x86_64.exe` to a folder of your choice (renaming it to `vana-client.exe` if you like) and run it. No separate Visual C++ Redistributable is needed.

### macOS

Make the downloaded binary executable and run it from Terminal:

```sh
chmod +x vana-client-macos-aarch64
./vana-client-macos-aarch64
```

(Use `vana-client-macos-x86_64` on an Intel Mac.) Because the release binaries are not notarised with an Apple Developer ID, Gatekeeper may block the first launch; allow it in **System Settings > Privacy & Security** or clear the quarantine attribute with `xattr -d com.apple.quarantine vana-client-macos-*`.

## 2. Install the game files

Started without game files, `vana-client` opens a setup window with two ways to proceed:

- **Download and install**: downloads Square Enix's free official FFXI installer (~7.7 GB), unpacks the game files, brings them up to date from the PlayOnline patch server, and deletes the downloaded installer afterwards. Use **Change install folder...** if you want them somewhere other than the default data folder (`~/.local/share/vana-client/game` on Linux, `%APPDATA%\vana-client\game` on Windows, `~/Library/Application Support/vana-client/game` on macOS).
- **Use existing game files...**: point the client at an existing `FINAL FANTASY XI` folder on disk (or a parent folder such as `PlayOnline/SquareEnix`).

On Linux, the finish screen also lets you add `vana-client` to your application menu and create a desktop shortcut.

If you prefer to install or update game files from the command line, see [Game data](game-data.md).

## 3. Connect to a server

On the login screen, pick a **Server Type**:

- **Private**: enter your LandSandBoat server address and account credentials. Default ports and other settings live in `config.json`; see [Playing and configuration](configuration.md).
- **PlayOnline**: sign in with a PlayOnline ID and Square Enix account.

The first time you log in to a private server using a self-signed TLS certificate, the client pins that server's key in `known_servers.json`. If the server is reinstalled or its certificate changes later, see [Server certificates](certificates.md).

## 4. Updates

- **Client updates**: when a new release is published, the client offers an in-app **Update** and checks its signature against the built-in public key (`release/signing-key.pub`). On Linux, in-app updates replace the binary you launched (such as `~/.local/share/vana-client/vana-client` when started from the application menu).
- **Game data updates**: use the **Update** button on the title screen (or `vana-client update` from the command line) to apply newer retail patches.
