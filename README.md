<p align="center"><img src="assets/vana-client.png" alt="vana-client icon" width="120"></p>

# vana-thor

A private build of [vana-client](https://github.com/lenonk/vana-client) for the **AYN Thor**, the dual-screen
Android handheld. The game runs on the top screen as usual. The bottom screen becomes an FFXI companion that reads
the game's own state directly: no server add-on, no lag. The Wiki tab is the only one that uses the
network, and only while it is open.

This repo is a copy of [arusiasotto/vana-client](https://github.com/arusiasotto/vana-client) (the Android port of
lenonk's client), branch `android`. Everything the client itself does (login, zones, menus, mods, controls) is
documented in the upstream README, kept here as [docs/vana-client-README.md](docs/vana-client-README.md).

> **Private.** Nothing here is sent upstream: no pull requests to arusiasotto or lenonk. Upstream changes are pulled
> in by hand (see [Keeping up with upstream](#keeping-up-with-upstream)).

## What's on the bottom screen

| Tab | Shows |
|---|---|
| **Map** | The zone map from the game's DATs (including map packs installed through Settings → Mods), north up and centred on you, with your facing, party members, your target and nearby mobs and NPCs. A notable monster's name is drawn by its dot. Pinch or +/- to zoom. Same floor choice and map key-item rule as the in-game map. |
| **Gear** | Equipped slots as icons in the retail 4×4 grid. Tap a slot for the item's description. Beside it, the status panel: jobs, HP/MP, attributes, attack, defence and elemental resistances. The matching equipment set's name stays. |
| **Party** | Your target, and every party member's HP, MP and TP on retail gauges. Members in another zone are dimmed. |
| **Items** | Each unlocked bag (inventory, mog safe, storage, locker, satchel, sack, case, wardrobes), with used/max, a gil total, and a read-only item list. Tap an item for its description. |
| **Keyboard** | An on-screen keyboard that types into the chat line on the top screen. Say, party, linkshell, shout and tell, plus recent and pinned `/` commands. |
| **Wiki** | BG-Wiki, in a page on this screen, with the quests and missions from your log as quick links. It uses the network only while this tab is open. BG-Wiki describes retail; this server can differ. |
| **GM** | Placeholder. Coming in a later version. |

The tabs wrap to the width of the panel, or collapse to a Menu button on a narrow or portrait screen. They are
drawn like the game's own menus. The app already has the `INTERNET` permission; only the Wiki tab uses it, and the
page is paused when you leave the tab or switch the second screen off.

Taps on the bottom screen stay there: they never move your character or reach the game. With no second display,
or with the companion switched off, the app behaves exactly like vana-client.

## Install on the Thor

1. Open this repo's **Releases** page on the Thor, signed in to GitHub (the repo is private, so the link only works
   when signed in). Download the latest `vana-thor-*.apk`.
2. Allow your browser to install apps if Android asks (Settings → Apps → your browser → Install unknown apps).
3. Open the APK and install. It's a separate app, **vana-thor** (`org.vanaclient.thor`), so it sits beside an
   existing vana-client without touching its settings or logins.
4. First start: grant **All files access** when asked (the game files are read from shared storage), then point it
   at your FFXI install, the same way as vana-client. Logins and config are separate from vana-client's.

Or over USB: `adb install -r vana-thor-<version>.apk`.

**Updates:** download the newer release and install it over the old one; settings are kept. The in-app updater is
off in this build, because it can't read a private repo and must never offer upstream APKs.

### Switching it off

Config → Screen (classic) or Config → Display, under Window (modern) → **Second screen**: on/off. It applies
straight away and is saved as soon as you change it. **Export diagnostics** on the same page writes
`Download/vana-thor-diagnostics.txt` (displays, inputs and recent logs) or `Download/vana-thor-config.json`
(the settings, with passwords, tokens, logins and server addresses removed). If Android shows no second display,
the game screen says so once: Config → Export diagnostics.

## Testing on the device

```
adb logcat -s VanaThor:I vana_client:I
```

At start, `VanaThor` logs every display once, then which one it picked:

```
display id=0 name=Built-in Screen size=1920x1080 ... presentation=false own=true
display id=4 name=Screen-2 size=1240x1080 ... presentation=true own=false
companion display id=4
```

On the Thor the bottom screen is display 4 (1240×1080, flagged as a presentation display). `no second display`
means Android exposed only one display to the app and nothing is drawn below. Rust then logs
`thor: companion surface <W>x<H> <format>` once the bottom screen is drawing.

Things to check: the game still takes its own keys and touch; bottom-screen taps switch tabs and zoom without moving
the character; switching apps and coming back keeps both screens working.

## How it works

- `android/app/src/main/java/org/vanaclient/ThorScreen.java` finds the other display with `DisplayManager`, shows a
  `Presentation` holding a `SurfaceView` there, and hands the surface and touch events to Rust over JNI. The Wiki
  tab adds a `WebView` beside that surface, only while the tab is open.
- `crates/vana-client/src/client/thor.rs` turns that surface into a second wgpu surface on the game's own GPU device
  and draws the tabs with the client's menu frames and font after each game frame: 30 fps while something changes
  or you're touching it, 5 fps when idle. It reuses the client's map (`map.rs`, `minimap.rs`), equipment sets
  (`equipsets.rs`), inventory and party roster.
- The hooks into the client are small: `mod.rs` (calls after each frame), `android.rs` (wakes and surface
  lifecycle), `config.rs` (`second_screen`), the settings rows and `updater.rs` (no upstream APKs).

## Building

Needs Rust with the `aarch64-linux-android` target and `cargo-ndk`, JDK 17, Gradle 8.9 or newer, and the Android
SDK with NDK 27.1.12297006 (`ANDROID_HOME`, `ANDROID_NDK_HOME`). See [android/README.md](android/README.md).

```
release/build-android-apk.sh                                   # debug-signed, for quick tests
VANA_ANDROID_APK_VARIANT=release VANA_ANDROID_RELEASE_TAG=thor-0.1.0 \
  release/build-android-apk.sh                                 # signed release
```

The APK lands in `target/assets/vana-client-android-aarch64.apk`; rename it `vana-thor-<version>.apk` for a release.

**Signing:** releases are signed with the vana-thor release key, which is **not** in this repo. It lives outside
the tree (`android/local.properties`, gitignored, points at it) with an offline backup. Every release must use the
same key, or Android refuses to update and the app has to be uninstalled first, which loses its settings.

**GitHub Actions is off** for this repo, so releases are built locally and uploaded with
`gh release create <tag> --prerelease <apk>`.

## Keeping up with upstream

```
git fetch upstream
git merge upstream/android     # on a branch; resolve, build, test on the Thor
```

`upstream` is arusiasotto/vana-client with pushing disabled. The Thor changes stay small and in their own files so
these merges stay easy.

## Roadmap

- **0.1** – bottom-screen companion: Map, Gear, Party. *(testing)*
- **Next** – an on-screen keyboard on the bottom screen that types into the game's chat line (channel toggle, Enter
  sends), so Android's keyboard no longer covers the game, plus a row of recent and pinned `/` commands.
- **Then** – a GM page on the bottom screen: the GM Tools command list and NM spawn picker.

## License and credits

vana-client is by [lenonk](https://github.com/lenonk/vana-client), and the Android port is by
[arusiasotto](https://github.com/arusiasotto/vana-client). Both are under the [MIT License](LICENSE), which this
build keeps; bundled fonts and textures keep their own licenses (see the upstream README).

This is an unofficial fan project, not affiliated with, endorsed by or supported by Square Enix. FINAL FANTASY is a
registered trademark of Square Enix Holdings Co., Ltd. The repository contains no game data; you need the game files
from Square Enix's installer.
