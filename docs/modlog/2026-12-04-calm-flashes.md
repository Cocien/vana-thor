## Calm Flashes (ours, accessibility, 2026-12-04)

- Config `calm_flashes` (Off, the default, is retail): the effects' full-screen flash (update op 0x60,
  FUN_10014f70's add to the flash quad: thunder's lightning, some spells and abilities) is capped at 0.2 of full
  brightness on its brightest channel (the others keep their share, so it keeps its colour) and eased: it rises over 0.4 s, holds its last peak for 0.6 s and falls over 1.2 s, so a
  strobe becomes one soft glow. Event flashes (op 0x72) are scripted fades and stay as they are. Classic: the Effects
  page; modern: Graphics > Characters & World > Effects. Works on every adapter (not an Enhanced Graphics row).
- Turned on mid-flash, it starts no brighter than the cap. It starts afresh at each zone-in.
- Flash safety (client/calmflash.rs `no_flashes`): the effects' flash strobing at 0.5 to 30 Hz (on half, a quarter or
  one frame of each period) and at random, 60 fps for 6 s, added over dark, middling and bright grey, stays within
  WCAG 2.3.1's general flash limits (at most one a second on average and three in any second, sliding); retail fails the same
  count.
