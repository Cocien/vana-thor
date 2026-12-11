# vana-thor 0.5.0

vana-thor is a fork of [vana-client](https://github.com/lenonk/vana-client) (via
[arusiasotto's Android port](https://github.com/arusiasotto/vana-client)) for the **AYN Thor** dual-screen handheld.
The game runs on the top screen; the bottom screen is an FFXI companion. It is for
[LandSandBoat](https://github.com/LandSandBoat/server) servers.

## What changed in 0.5.0

- **The GM tab starts off for everyone**, including an install that already had it on. Turn it on under Companion
  settings → **GM tab**. It is only useful for a character with GM rights. Zone, Spawn and Bring still ask for a
  second tap before they send.
- **Zone and monster pickers** read `gm-data.txt`. That file is a list of zone and monster ids and names, so the
  companion can show names instead of asking you to type an id. Generate it on a machine that has a LandSandBoat
  checkout:

  ```
  python3 tools/gen_gmdata.py /path/to/LandSandBoat
  ```

  Put `gm-data.txt` in the client's data folder (that folder is tried first). On Android it is also read from
  `Download/gm-data.txt` and `vana-thor/gm-data.txt`, which use the same All files access the game files already
  need. Adding or replacing the file is picked up without a restart, at most a minute after it changes. A file over
  8 MB is ignored, and a malformed line is skipped. Without the file the pickers say so and the id fields remain.
- **Camps** is in development builds only. A public build has no Camps tab and sends no camp commands.
- **Handwriting is gone.** The Write key and on-device ink recognition are no longer in the app. Swipe typing on
  the on-screen keyboard stays. An old config that still names the handwriting settings still loads.
- **The map** has grid letters and numbers with your square (like I-8), monster names and colours (NMs stand out;
  tap a dot for its name), pins and drawing, tracking a monster, NM or gathering point, party and alliance members
  anywhere in the zone, habitats, and a guide line that follows walkable ground to a pin or tracked target.
- **Time tab:** Vana'diel time and date, the day and its element, moon phase, the zone's weather, your local time,
  the next boat and airship departures and guild hours.
- **Progress tab:**
  - Checklists: warps, spells, trusts, maps, key items and skills, with a missing filter. The tables come from
    XIchecklist, credited in the README.
  - Survival guides by region, with favourites. Travel works only while a guide's own menu is open.
  - A **quest and mission tracker**. Steps tick themselves from your quest log, key items and bag, and each step
    lists its NPCs with distance and direction. A Guide button points the guide line at the NPC, and one pinned
    quest or mission shows its next step on the top screen. The step data is a `quest-data.txt` you generate from a
    LandSandBoat checkout with `python3 tools/gen_questdata.py /path/to/LandSandBoat` (see the README). It is not
    shipped in the APK.
- **Treasure tab:** the pool with icons, time left and lots; tap an item for its stats; Lot, Pass, Lot all, Pass
  all (sent exactly as the game's own window sends them). It also has switches for the Loot Rules mod and Loot
  Tracker's recent drops.
- **Bestiary tab:** monsters fill in as you see and defeat them, with family, levels, zones and NMs. It uses
  `gm-data.txt` for the full list.
- **Crossbar tab:** the Hotbars mod's controller crossbar on the bottom screen. It shows the layer you hold, and
  slots dim on recast or low MP/TP. Tap a slot to set its action. Edits go through Hotbars itself.
- **Faster character select on Android** (from upstream vana-client): the lobby scene and characters load off the
  screen thread, which stops the "app isn't responding" prompt.

Settings and logins carry over from 0.4.x.

## Install

Download `vana-thor-0.5.0.apk` below and check its SHA-256:

```
fcbd70253ad5acaa782eae4be19e9cc7131dee5cb4d7a0c06080e59373dd6a18  vana-thor-0.5.0.apk
```

The APK is signed with vana-thor's own key (certificate SHA-256
`91d9f2cf97793e185727489af28a8c4b4f341453480cd2118c06cc53fb537721`, the same as 0.4.0).

Install the 0.5.0 APK over 0.4.x the same way as before: open it on the Thor, or `adb install -r`. Grant **All
files access** if Android asks, and point the app at your own FINAL FANTASY XI files. vana-thor installs as its own
app (`org.vanaclient.thor`) beside vana-client, with separate settings and logins.

**Updates are installed by you**: the app only tells you a newer release is out and opens its page.

## Privacy

- The **update check** (on by default, Config → Screen → Update check): at most once a day, one request to GitHub's
  public API for this repository's releases. No account, token or device detail is sent.
- The **Wiki** tab loads [BG-Wiki](https://www.bg-wiki.com/) live, only while the tab is open.
- Handwriting no longer downloads or runs a recognition model.

## Licences

vana-thor keeps vana-client's MIT licence. Third-party notices are in
[THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) and inside the APK under `assets/licenses/`.

This is an unofficial fan project, not affiliated with, endorsed by or supported by Square Enix. FINAL FANTASY is a
registered trademark of Square Enix Holdings Co., Ltd. No game files are included.
