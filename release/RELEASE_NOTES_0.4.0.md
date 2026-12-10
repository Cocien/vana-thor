# vana-thor 0.4.0

vana-thor is a fork of [vana-client](https://github.com/lenonk/vana-client) (via
[arusiasotto's Android port](https://github.com/arusiasotto/vana-client)) for the **AYN Thor** dual-screen handheld.
The game runs on the top screen; the bottom screen is an FFXI companion: Map, Gear, Party, Items, Keyboard, Chat,
Wiki, GM and Camps tabs. It is for [LandSandBoat](https://github.com/LandSandBoat/server) servers.

## What changed in 0.4.0

- **Based on vana-client 1.0.16** (the Android port's `android-v1.0.16-rc7`), up from 1.0.15: about 1,200 upstream
  changes. Among them: Modern UI themes, more Enhanced Graphics settings (grass, volumetric fog, night shadows), a
  sound mixer and a server's own game folder (Account > Game files). The client itself is described in the upstream
  README, kept as [docs/vana-client-README.md](../docs/vana-client-README.md).
- **Update check**: once a day the app asks GitHub whether a newer vana-thor release is out. When one is, the title
  screen shows **Update** with the version and its title, and Update opens the release page in your browser. The
  app downloads and installs nothing by itself. Config → Screen → **Update check** turns it off; **Test builds**
  also offers pre-releases.
- The companion (bottom screen) keeps every tab and setting from 0.3.10. Settings and logins carry over when 0.4.0
  is installed over 0.3.x.
- The config export (Config → Export diagnostics → Config) also leaves out the server names and folder paths of
  upstream's new per-server game folders, and matches server names whatever their letters' case.

## Earlier: 0.3.x

**0.3.10**
- **Auto Wide Scan is off for a new install.** Turning it on shows a warning, because some servers treat automatic
  scanning as botting. A saved setting is kept.
- The Camps tab says it needs a server running the [lsb-bots](https://github.com/lenonk/lsb-bots) module.
- The NM names and swipe-typing words are regenerated from public LandSandBoat data.
- The APK carries its licence and third-party notices, with full licence texts, under `assets/licenses/`.

**0.3.9**
- Wide Scan results stay on the companion map for 20 seconds, with a short grace for the next scan's round trip, and
  stay drawn while a track is running.
- **Auto Wide Scan** steps are now 15 s, 20 s or Off (a saved 30 s becomes 20 s).

**0.3.7–0.3.8**
- **Auto Wide Scan** on the Map tab: Wide Scan runs by itself while the Map tab shows. It never runs during events,
  zoning or tracking, with the top-screen map open, or with the app in the background, and the last list stays until
  the server answers.
- Items tab: a **Sort** button (the client's own sort, with its pacing), smoother scrolling, and NMs shown out to
  Wide Scan range with their distance.
- **GM page**: buttons for standard LandSandBoat GM commands (`!pos`, `!goto`, `!bring`, `!zone`, `!speed`,
  `!setweather`, …), with a second tap for world-changing ones. Only useful for a character with GM rights.
- **Camps tab**: mark, list and switch bot camp spots on servers running the [lsb-bots](https://github.com/lenonk/lsb-bots) module (it sends
  `!botcamp`). Spots are drawn on the map.

**0.3.5–0.3.6**
- **Android keyboard mode**: the Keyboard tab can show a text box for Gboard or another system keyboard, with the
  channel buttons; Enter sends the line into the game's chat.
- **Quick-command chips** (`/sea all`, `/pcmd leave`, …): tap sends, long-press to edit or pin.
- Wiki tab: on a wide panel the navigation buttons and the search field share one row, so the page gets the full
  width.

**0.3.4**
- **Chat tab** with channel tabs (All, Say, Shout, Party, Linkshells, Tell, Emote, System, Battle), unread counts,
  a find filter, controller paging and Reply.

**0.3.0–0.3.3**
- Controller control of the bottom screen (Select + R3 by default).
- On-screen keyboard that types into the game's chat line, with a space-bar row and **swipe typing** (English plus
  FFXI words, three guesses).
- **Handwriting** input (beta, off by default).
- The companion map shows every zone's map without its key item, zooms closer, and labels NMs clear of the player
  arrow.
- Touch handling rebuilt: fast and two-thumb typing, rollover, multi-touch and pinch.

Also in earlier builds (0.1–0.2): the companion's Map, Gear (with character stats), Party, Items and Wiki tabs, NM
names on the map, a 60 fps default frame limit on Android (cooler and longer battery), and **ThorLaunch**, which
starts the game on the top screen when a launcher on the bottom one opens it.

## Install

1. Download `vana-thor-0.4.0.apk` below and check its SHA-256:

   ```
   8bb8784d95c8aabe237c7cdc8f8df3bf7d7d4918132a7a418b5b476269817c3c  vana-thor-0.4.0.apk
   ```

   (`sha256sum vana-thor-0.4.0.apk` on Linux, `Get-FileHash vana-thor-0.4.0.apk` in PowerShell.)
2. On the Thor, open the APK and allow your browser or file manager to install apps if Android asks. Or over USB:
   `adb install -r vana-thor-0.4.0.apk`.
3. First start: grant **All files access** (the game files are read from shared storage), then point it at the game
   files. You need FINAL FANTASY XI's files from **your own** Square Enix installation; the first-start screen can
   open PlayOnline's download page for the installer, unpack an installer you downloaded, or use an existing
   install.
4. Connect to a LandSandBoat server you have an account on.

vana-thor installs as its own app (`org.vanaclient.thor`) beside vana-client, with separate settings and logins.

**Updates are installed by you**: the app only tells you a newer release is out and opens its page. Install the
newer release over this one; settings are kept.

## Verify the signature

The APK is signed with vana-thor's own key. Its certificate's SHA-256 is:

```
91d9f2cf97793e185727489af28a8c4b4f341453480cd2118c06cc53fb537721
```

Check it with `apksigner verify --print-certs vana-thor-0.4.0.apk` (Android SDK build-tools). The certificate is
vana-thor's own key; its subject reads "Vana Client" for historical reasons. Later releases are signed with the
same key, so they install over this one.

## Privacy

- The **update check** (on by default, Config → Screen → Update check): at most once a day, one request to GitHub's
  public API for this repository's releases. No account, token or device detail is sent. A new install first asks
  five minutes after the title screen has come up.
- The **Wiki** tab loads [BG-Wiki](https://www.bg-wiki.com/) live, only while the tab is open.
- **Handwriting** (off by default): when you turn it on and first open Write, the recognition model is downloaded
  from Google (ML Kit), on Wi-Fi by default. Ink is recognised on the device; Google Play services may report
  anonymous usage.

## Licences

vana-thor keeps vana-client's MIT licence. Third-party notices (SCOWL, LandSandBoat data, fonts, AndroidX, ML Kit,
Rust crates) are in [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) and inside the APK under
`assets/licenses/`.

This is an unofficial fan project, not affiliated with, endorsed by or supported by Square Enix. FINAL FANTASY is a
registered trademark of Square Enix Holdings Co., Ltd. No game files are included.
