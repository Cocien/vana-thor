# Config and Settings

The option store, the Config menu and its pages, the Config tool's options, the Settings window.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Config: the option store, the in-game Config menu, lobby Config, Config-tool settings, background resolution, target flash (2026-10-21)

Decompile: all.c / all.asm (FFXiMain) and the US "FINAL FANTASY XI Config" tool (v5.0, decompiled headless).
Inferred items are marked *(inf)*.
Offscreen: `topbar-shot --config configwi:1,conf2win:3 [--cfgset 0x07=1,...]` (also `lobycwin:5`, `settings:TAB:ROW`, list
pages `name:cursor:scroll`); shots in scratchpad config/c_*.png, live ones in config/L*.png, W*.png, X*.png.

### The option store (gamecfg.rs)
- FUN_1018e330(id, value, kind, key, min, max, default, flag) fills 0x2c-byte records (value +8, kind +0xc, key +0x10,
  min +0x18, max +0x1c, default +0x20, callbacks +0x24, flag +0x28); 198 ids for US (French / German overrides skipped).
  Value and default are equal for every id.
- Set (FUN_1018c7b0 -> FUN_1018e190 -> FUN_1018ecb0): out of [min, max] (signed; max -1 = no range) becomes the
  *default*, it is not clamped; callbacks run when the value changes or flag bit 0 is set. Registering a callback
  (FUN_1018c780 -> FUN_1018e110) calls it at once with the current value. Get FUN_1018c7d0; bit get / set of 0x99
  FUN_1018c810 / FUN_1018c870.
- Kind 4 = cnf.dat per character (FUN_1018e780 / FUN_1018e820), 6 = tig.dat (FUN_1018e3c0), 1 / 2 = PlayOnline-wide by
  key (LSKF1JHT, GOPN1_HF, GOPN1_AO ...), 5 = not saved (0x14, 0x19, 0x32..0x35: server values from s2c 0x0B4).
  Resets: FUN_1018ed00 text colours (0x1b..0x31, 0x9b, 0xb0, 0xb3), FUN_1018ed90 log masks (0xb9..0xbc), FUN_1018edd0
  all.
- Ours: config.json `game` {global (kinds 1 / 2 / 6), characters {name: kind 4}}, keys "0x07", only non-defaults;
  kind 5 lives for the session. Unit tests gamecfg::{table_is_sorted_and_retail, set_follows_ffximain,
  persistence_round_trip}.

### The in-game Config menu (client/configui.rs, configui2.rs, cfgapply.rs)
- Social menu child 7 (FUN_10147fc0 case 7) opens configwi (384, 48) with SE 0002; its 12 rows open Gameplay conf2win,
  Chat Filters cfilter, Font Colors conftxtc, Windows conf5m, Log conf11m, Misc. conf3win, Misc. 2 conf6win, Misc. 3
  conf12wi, Misc. 4 conf13wi, Effects fxfilter, Mouse/Cam. conf7, Global conf4 (FUN_1018f2a0). configwi stays open under
  its page. conf1win / conf1us is never opened (legacy; Misc. 2 took its keyboard rows).
- Events (FUN_10114f40): Up / Down / Right / Left follow element bytes 0x17 / 0x18 / 0x19 / 0x1a (listing links[2..5];
  links[0..1] are prev / next), a link to itself does nothing; SE 0001 when the cursor moves, 0002 Enter, 0004 Enter on a
  disabled child (state 5, drawn with its state-4 sprite), 0003 Escape. Escape closes the top window.
- Every change is applied at once through the setter; there is no OK / cancel and Escape never reverts. Lists
  (cfilter, fxfilter, conf11s) keep a copy stored on close in retail; ours edit the store directly (same result).
- Widgets: two-choice marker windowps 387 at the chosen child's (x + 37, y + 4) (FUN_1018f4a0), three-choice 412
  (FUN_1018f510), 15-px keys 411 at (x, y + 4), auto-disconnect keys 483 at (x, y); sliders: the fill windowps 384 at the
  child scaled in x by the value (FUN_1018f600), 0xa0a0a0a0 while editing; Enter edits, Left / Right step and apply,
  Enter / Escape stop; the hand is hidden while editing. The cursor child stays tinted under the window on top (no
  registry flag 0x80000); the hand is drawn only on top.
- Pages, children -> ids (all in configui*.rs tables):
  - Gameplay: 1 / 2 lock-on 7 = 0 / 1, 3 / 4 SE / music volume 9 / 10 (0..100), 5..7 gamma 0x37..0x39, 8 / 9 autosort
    0x9a = 1 / 0, 10 / 11 sort type 0xca.
  - Misc.: damage display 0x13 (Log 0, Both 1, Screen 2), Show / Hide (not an id: c2s 0x0DC flag 0x04 on close), shadows
    0x3a (High 2, Normal 0, Off 1), weather 0x3b, characters shown 0x3c (slider 25..50), icon type 0x99 bit 2, PC armour
    0xa5.
  - Misc. 2: clipping 0x3e (0..25), footsteps 0x3f, animation rate 0x40 (0..3), keyboard 0x42 (Full / Compact 1 /
    Compact 2, default 2), aspect 0x43 (0..5, "(4:3)" .. "(5:4)" in fontshp at (slider x1 - 20, y + 17)), Movement /
    Commands open k1assign / k2assign, Default = yes/no group 0xb 0x8a then default keys, macro palette 0x9d / 0x9e (child
    12 disabled below 1024 px wide, simplified from FUN_10193e50).
  - Misc. 3: weapon effect 0xbe, style lock 0xbf (c2s 0x053 with a 9 s cooldown in retail), area display 0xc0, target
    expressions 0x99 bit 7, party icons 0xc2, icon timers 0xc3 (range 1..1, so anything but 1 is 0), furniture camera
    0x99 bit 6.
  - Misc. 4: software keyboard 0xc9 (Compact only in Japanese: disabled).
  - Mouse/Cam. (table 0x1036dfc0): 0x90 mouse reference, 0x8f edge panning, 0x91 chase cam, 0x8c / 0x8b third-person Y /
    X invert, 0x8e / 0x8d first-person.
  - Global: language filter 0x18, auto-disconnect 0x41 = 10..60 minutes or -1 (both PlayOnline kind 1).
  - Chat Filters (table 0x1036d9c8, 53 rows of (mask bit, hold bit or 9, label group 0xb)): mask bit < 30 = 0x32, else
    0x33 bit - 30; two states OFF / ON, three OFF / ON / Hold (0x34), Tell OFF / Hold / OFF+icon / Hold+icon (0x47 =
    sound "04p0" on tells), System Lv. 1..3 set 0x35. Badges framesus 89 / 88 / 83 / 136 / 137 at the row, label at
    x + 0x21. 14 rows, Down / Up scroll at the ends, Right / Left page by 14.
  - Font Colors: categories 0x1036dae8 / dba8 / dc68 / dd28 {label, sample, colour, id}; textcol1 rows, textcol2 the
    sample in its colour at (x + 16, y + 20), textcol3 R / G / B (step 4, bars windowps 98 x v / 255 x 1.3 tinted
    0x70800000 / 0x70008000 / 0x70000080), OK writes 0x80RRGGBB, Cancel / Escape drop it; Default = confyn mode 0.
  - Windows: Shared (0xb4 second log window, 0xb5 timestamps, 0x12 frame style = file 14 + n, 0xa4 no open effect),
    Window 1 / 2 (reactive 0x0e / 0xb6, max 0x0f / 0xb7 4..20, min 0x10 / 0xb8, width 0x9c / 0xc5 step 10, resize time
    0x11 / 0xc6 3..30; window 2's -1 follows window 1; max / min pull each other; the counts in fontshp at
    (x1 - 16, y0 - 14)).
  - Log: conf11m -> conf11l (Chat / For Self / For Others / System) -> conf11s rows (tables 0x1036de00..df50) toggling
    the window's 64-bit mask (0xb9 | 0xba, 0xbb | 0xbc); Right / Left switch the window; Default = confyn mode 1.
  - Effects (table 0x1036daa0): 18 bits of 0x92.
  - confyn (384, 140): cursor on No; Yes resets the colours (mode 0) or the log masks (mode 1).
- A window under a later one at the same place (k1assign over conf6win, textcol3 over textcol2) is not drawn *(inf)*.
- Not done: keylayou (the compact keyboard picture under Compact 1), the list scroll bars (FUN_10115210), the style
  lock packet and its cooldown, the Show / Hide packet, the macro palette's position rule, auto-disconnect's
  PlayOnline timer.

### What the ids do here (taking effect at once unless noted)
- 7 auto lock-on; 9 / 10 SE / music under our `effects_volume` / `music_volume`; 0x49 field of view (free and locked
  cameras); 0x0e / 0x0f / 0x10 / 0x11 / 0x9c log window 1 size and timing (LogCfg; fixed size = min lines = max);
  0x12 window frame style (files 14..21, textures swapped in the UI renderer); 0xb4 the full log's second-window tab;
  0xb5 timestamps "[hh:mm]" / "[hh:mm:ss]" (12-hour, local time) on chat lines (*(inf: placement)*; retail colours the
  stamp with 0x31, ours keeps the line's colour); 0x1b..0x31 / 0x9b / 0xb0 / 0xb3 text colours (FUN_101262c0 maps
  them to colour ids 0x54..0x6e, replacing the palette's static entries) for battle and chat lines, new lines only;
  0x32 / 0x33 battle message filters on the client (FUN_100abf20: kind table 0x10350a60, 11 relation tables from
  0x10351bbc; party / alliance relations not modelled); 0x3c nearest-N other PCs drawn *(inf: which are dropped)*;
  0x43 projection aspect when our `retail_aspect` is on (aspect = 1 / ((h / 0.75 w) x 0.791), FUN_100147a0); 0x8b /
  0x8c invert the mouse camera; 0x8f edge panning (pointer within 2 px of the left / right edge turns 1.5 rad/s *(inf)*);
  0x91 chase cam (the free camera eases toward the facing while moving *(inf)*); 0x4a..0x4d move keys and 0x66 / 0x67
  turn keys (keyboard type 2) from Key Assignment; 0x37..0x39 gamma (below); 0x99 bit 7 gates the forced target flash.
  `/targetcharaeffect` (cmd 0x82, FUN_1007d800) toggles 0x99 bit 7 and prints group 9 0x137 / 0x136.
- 0x13 Damage Display: read at print time (MODLOG "On-screen damage numbers").
- Stored and shown only: 0x3a, 0x3b, 0x3e, 0x3f, 0x40, 0x42, 0x99 bits 2 / 6, 0x9a, 0xca, 0x9d, 0x9e, 0xa5,
  0xbe..0xc3, 0xc9, 0x18, 0x41, 0x34, 0x35, 0x47, 0x90, 0x8d / 0x8e, 0x92, 0xa4, 0xb9..0xbc, window 2 ids, 0xac, 0xad.

### The lobby title's Config (lobycwin)
- loby2win's children are Select, Create, Delete, Back (4), Config (5); title index 4 = Config (FUN_102357b0), drawn above
  Back. Our menu index is in screen order, so the title now maps it to the child (CHILD = [0, 1, 2, 4, 3]); before, the
  highlight sat on Back while Enter on it ran Config (and the reverse).
- FUN_10235fa0 opens "menu lobycwin" (39541, (100, 100) unscaled, no repositioning in its open FUN_10195ef0), the title
  inactive meanwhile; FUN_10195ef0 reads 0xa8 / 0xab / 0xac / 0xad / 0xaf and disables tracks 7..11 whose expansion is
  not owned (FUN_1023ae80: bits 0, 2, 3, 4, 11), cursor on 5. Children: 1 volume 0xa8 (SE and music, FUN_10196390), 2 / 3
  logout destination 0xac (stored), 4 aspect 0xab, 5..11 title music 0xaf (5 newest = 0, 6 random = 1, 7..11 = 2..6;
  the music restarts at once). Help: group 8 0xf5..0x101 by child. Escape (FUN_10196310) closes it; FUN_10195fb0
  writes the values back. Kind 6 = our `game.global`.
- Child 5's sprite uses texture "menu    ustats" from file 39551 (see the title music section below).

### The Config-tool values (config.json `tool`; our settings screen)
- FUN_10014a50 -> FUN_100028e0 -> FUN_10002730 -> FUN_10016aa0: HKLM\SOFTWARE\PlayOnline\SQUARE\ (JP),
  PlayOnlineUS\SquareEnix\, PlayOnlineEU\SquareEnix\ + FinalFantasyXI; FUN_10016b00 defaults, FUN_10016c30 reads the
  table at 0x10345650 {type, &global, index}, name "%04d"; a missing value is written back. Floats as raw DWORD bits.
  `-0001sound off` on the command line overrides 0007.
- 0000 MIP filter (1 LINEAR, 0 NONE), 0001 / 0002 window = back buffer size in every mode, 0003 / 0004 background
  render texture, 0007 sound, 0011 environment animation 0 / 1 / 2 = 1 / 16 / 32 steps, 0017 bump mapping (VS / PS 1.1),
  0018 texture compression (category nibble <= value stays uncompressed; 2 = all), 0019 map images, 0020 actor update
  thinning (no UI), 0021 hardware cursor, 0022 opening movie, 0023 simple creator, 0028 gamma base, 0029 SE at once
  (a new one is dropped at the limit, FUN_10037510), 0030 3D LCD, 0034 window mode, 0035 DSBCAPS_GLOBALFOCUS, 0036 font
  (0 DXT3 moji, 1 39543, 2 39544), 0037 / 0038 UI size, 0040 skips D3DRS_WRAP0 = 7, 0042 user directory, 0043 screenshot
  size; 0024 / 0031..0033 / 0039 / 0041 never read; 0044 / 0045 tool only.
- Window modes (FUN_10015830): 0 full screen WS_POPUP | WS_EX_TOPMOST, 1 WS_OVERLAPPEDWINDOW, 2 WS_POPUP at 0001 x 0002,
  3 WS_POPUP at the desktop size; Windowed = (0034 != 0). No Alt+Enter, no in-game change; Alt / F10 blocked.
- Gamma (FUN_10016400): ramp = 65535 (i / 255)^(1 / max(base + g, 0.01)) through SetGammaRamp, full screen only.
- Ours, defaults where they differ from FFXiMain's: 0000 = 1, window 1280 x 800, background and UI 0 = the window's,
  0011 = 2, 0017 = 1, 0034 = 1, 0035 = 1. Our extras on the same screen: frame limit, anisotropy, party TP, music /
  effects volume, `retail_aspect` (3D aspect from 0x43 / 0xab instead of the window's; off by default).
- Live: 0001 / 0002 and 0034 (winit: 0 exclusive at the nearest video mode, borderless where there is none; 1 a
  decorated window; 2 undecorated at the size; 3 borderless at the desktop; test runs are always windowed), 0003 /
  0004, 0037 / 0038, 0028, 0007 (drops / reopens the device), 0029, 0035 (mutes while unfocused), frame limit, party
  TP, volumes. Next zone load: 0000, 0018, anisotropy. On restart: 0036. Stored only: 0011, 0017, 0019, 0021, 0022,
  0023, 0030, 0040, 0043.
- FFXI_CONFIG=path points a run at another config.json (test runs use a copy).

### The settings screen (client/settings.rs; NOT retail)
- Retail set these in the external Windows tool before starting; this screen is our addition, by request. Reached
  from a "Settings" button under configwi and under lobycwin (Down from the bottom row, or the mouse). Tabs as the
  tool's (General, Screen, Textures, Effects, Sound, Misc.) plus Linux; rows from blank config buttons (windowps 105's
  buttonto cells), the config pages' bullets and header strip (windowps 465 cells 2 / 1), the slider track / fill
  (383 / 384) and the game font. Up / Down rows (row 0 = tabs), Left / Right / Enter change, Tab next tab, Escape
  closes; each change is saved and applied at once; the help line says when it takes effect.

### Background resolution (render/scale.rs)
- Retail (FUN_10010080, FUN_10010d20): CreateTexture with D3DUSAGE_RENDERTARGET at 0003 x 0004 (A8R8G8B8 first) plus a
  depth surface; the world draws there, then FUN_1000b4f0 draws it as one full-window quad (-0.5 px, LINEAR min / mag,
  no mip, clamp, MODULATE2X 0x80 = 1.0); then the UI at window size, or into its 0037 x 0038 target stretched by
  FUN_1000a020. A half-size target exists too *(inf: glow)*.
- Ours: when the background size (or gamma) differs from the window, the scene (zone, actors, flyover, select,
  creator, the crossfade and fade passes) draws into an offscreen target at that size with its depth, then one
  pass scales it to the window: down = a box of ceil(src / dst) bilinear taps per axis (up to 8), up = Catmull-Rom in 9
  bilinear taps; gamma per channel in the same pass. The projection keeps the window's aspect (or the retail ratio),
  so the image is never distorted. The UI, name plates and text stay at window resolution (or the 0037 x 0038 layout,
  stretched by the UI pass's screen uniform). Unit test render::scale::scales_both_ways.
- Gamma: (base + 1 + v / 100) / 1.5 per channel, so the defaults are neutral, applied to the scene in the scaling pass
  *(not retail: retail ramps the whole screen and only in full screen)*.

### Target flash (client/flash.rs; FUN_100c94a0, asm 0x100c991f..0x100c9c87)
- The actor drawn as the target (FUN_10151430, else DAT_10475550), any kind: on the first such drawn frame with the
  latch (+0x840 bit 2) clear, 3 pulses of 40 ticks; k = (t <= 20 ? t : 40 - t) x 0.05; ambient = mix(ambient, 220 / 255,
  k), fog colour x k; then nothing until it stops being the subject for a drawn frame. Forced (+0x88 bit 0x200, set every
  frame by the sub-target cursor / area previews unless 0x99 bit 7) wraps the count 0 -> 3 and clears when a pulse ends
  at 0.
- Ours: per actor in 60 Hz ticks (not clamped to 1 a frame, so any frame limit gives retail's timing), only while drawn;
  (k, k) goes in pose[4].yz to vs_skinned and lit_actor (zone.wgsl). target::force_flash exists for the future `<st>`.
  Unit tests flash::{triangle_pulses, three_pulses_then_rearm, forced_runs_on_then_clears}.
- : a GPU-skinned Hume at night in East Ronfaure with k = 0 / 0.5 / 1
  (scratchpad config/flash/flash_cmp.png: the peak is clearly brighter at night). Not checked live: the map server was
  down when the live run was due.

From the research notes:
- FUN_100c94a0 is called by the skeleton actor draw FUN_100c9da0 (0x100c9eb1) just before the mesh draw FUN_1002a8c0;
  FUN_100c9da0 is reached through FUN_100c9d20 at vtable slot 0x288 of 0x10322540, 0x10325d70 and 0x10326218, so every
  skeleton actor (PCs, NPCs, monsters) *(inf: which class is which not mapped)*.
- The ambient is DAT_104448c0 (RS 0x8b), filled at the top by FUN_101849c0 -> FUN_10181de0, or 0x80707070 in a special
  environment branch (0x100c98d1); FUN_10029590 sets it (0x100295e6); the mesh draw FUN_1002cdf0 sets RS 0x8b again
  per material block (tag 1), each byte times the material factor and clamped, so the next actor starts fresh. The
  flash leaves its alpha byte 0. The fog colour (RS 0x22) comes from FUN_10184a00 -> FUN_10182100 and is written at
  0x100c9c9b with FOGSTART / FOGEND, which do not change. The model colour (+0x660), its alpha, vertex colours and
  texture stages are untouched.
- State: +0x840 bit 2 the latch, bits 25..26 pulses left, +0x844 f32 ticks left in the pulse (40.0), +0x88 bit 9 the
  forced flash (set with 0x400). The constructor clears them (0x100c4206..0x100c4283: +0x840 &= 0xf9f7ff03, +0x844 =
  0, +0x88 &= ~0x600). Ticks per frame FUN_10014000 (DAT_10443fe4+0x28, at least 1). The count decrement is at
  0x100c9c54. Constants: 20.0 @0x1031eb50, 40.0 @0x103261b0, 0.05 @0x1031f250, 220.0 @0x103261ac, clamps 0.0 / 255.0.
- A pulse is 41 frames at 60 fps (t 40..0, reset at -1), 21 at 30 fps; the whole flash about 2 s. It is strongest
  where the zone's actor ambient is low (night, dungeons) and almost invisible near 0.86 *(inf: why "some monsters do
  it")*; the fog dip shows only on fogged, distant targets.
- The subject: FUN_10151430 returns the target (DAT_10565d34 +0xc while +0x20) unless the target struct's +0x21 is 1,
  which FUN_10152d90 sets only for the placeholder entity with UniqueNo 0x01000000. The fallback DAT_10475550 is the
  player's target reference (FUN_1007fe00 / FUN_1007ff10), updated by FUN_101527f0 (0x1015288b) whenever a target is
  set and the player actor exists; the locked camera (FUN_1001e030), locked movement (FUN_100a6210) and "/target %d"
  (FUN_100a8510) read it too *(inf: normally the same actor)*. Kind, claim and battle status are never checked;
  lock-on (DAT_10565d34 +0x5c) is not read, so locking on neither restarts nor extends the flash. It starts on a
  selection, a server-set target (s2c 0x058) and the auto-retarget after a kill.
- The forced-flash setters, every frame: the sub-target cursor (FUN_10149900 from 0x10149c40: the sub-target actor
  while the range tint FUN_10149d00 is not the red 0xe0d04040); FUN_101f92e0 (from FUN_101f9140, modes 0 / 1 / 2:
  another cursor's actor, gated on DAT_10565d34 +0x59 and the same not-red test); FUN_1008dc40: every actor within a
  radius (FUN_100995f0) and dy^2 <= 64 of a point from entity +0xcc / +0xd0, while DAT_104cd388 != 0 and entity +0x134
  >> 20 & 0xf == 2 *(inf: an area-of-effect preview)*. Config 0x99 bit 7 (FUN_1018c810(7)) gates only these three; its
  default is 0. The plain target's three pulses have no option.

### Login errors
- A lobby or login error used to return to a black login screen: the world entry's fade-out stayed at 0. Now the
  fade restarts and the error shows in retail's OK window (menu ok, FUN_102319a0) with "Error code: FFXI-%04d" and the
  table's message for a known code (FUN_10017310), else the text; Enter / Escape / a click dismisses it (live X1).
  Every way back to the login screen (lobby errors, a refused world entry, a disconnect, a logout) goes through
  App::to_login, which restarts the fade; errors are also logged.

### Open
- keylayou, list scroll bars, the Show / Hide and style-lock packets, chat-type filters (server), second log window,
  window open / close effect, shadows / weather / footsteps / damage pop-ups (the features), first-person camera, the
  mouse movement reference, 0x3e clip scale, 0x40 animation step.

### lobycwin title music, the newest icon, cell alpha (2026-10-21)
- Option 0xaf -> (mode, n) table 0x10331ed8 (FUN_1023ae50 -> FUN_10036980): 0 (0, 0) newest, 1 (2, 0) random, 2..6
  (1, 0..4) fixed. Mode 0 starts at n = 4 and keeps the follow-up; 1 and 2 set +0x54 (no follow-up); random n =
  timeGetTime % 5. n -> (bit, entry) FUN_1023ae80; an n whose bit is clear steps down to n - 1 (never up). Entries
  {track, ticks, next} 0x10346580. Per option (child): 5 newest, 6 random, 7..11 = "1".."5":
  - "1" 108 (bit 0, base), "2" 242 (bit 2, CoP, sound3), "3" 179 (bit 3, ToAU, sound4), "4" 140 (bit 4, WotG,
    sound5), "5" 58 (bit 11, SoA, sound9); fixed options loop their track.
  - newest = the highest installed of those: its track for its ticks (242 8100, 179 7140, 140 8160, 58 8160; 60 Hz,
    so 58 runs 136 s), fade over 0x168 ticks, 4 ticks, then 108 looping (FUN_100365e0 states 5..8). Base only: 108.
  - random: one of the five, falling back below a missing one.
  - Choosing one (FUN_101960c0 case 5..0xb) sets 0xaf and calls FUN_1023ae50 at once; nothing happens when the
    track is already the wanted one (DAT_10451008), so newest after "5" stays on 58 without the switch to 108.
- The mask is NOT the server's. DAT_10444110 + 0x10 is the installed-content mask: init 1 (FUN_100149d0), FUN_101b9b80
  ORs a bit per ROMn with both /ROMn/VTABLEn.DAT and FTABLEn.DAT: ROM2..5 -> bits 1..4, ROM6..8 -> 5..7 (only with
  ROM2), ROM9..13 -> 11..15, then 0x700 (Abyssea) when bits 1 and 4 are set. The lobby step 0xd (FUN_100ea960)
  sends it; the server's reply goes to +0x14 (step 0xf). FUN_1023ae80 (title music) and FUN_10195ef0 (lobycwin
  disables child n + 7 with FUN_10115840(5, ..)) read +0x10 only; the title logos (FUN_10235810) need +0x10 and
  +0x14. This install has ROM2..ROM9 -> 0xfff; LSB here sends 0x07ff (login.lua SEEKERS_OF_ADOULIN = false).
- Before: we used the server mask, so "5" was disabled and newest fell to 140 = "4" (the "same theme" report).
  Now dat::installed / installed_mask (App.installed) drive title music, lobycwin's disabled tracks and (ANDed with
  the server's) the logos; the login screen plays the same title music, so entering the lobby no longer restarts
  it. With this install: newest 58 then 108, "1".."5" all enabled and distinct, random one of the five.
  Unit test audio::tests::title_choice_follows_ffximain.
- Child 5's "menu    ustats" (16x16 note icon) is an IMG of file 39551 (0x9a7f, "menu    magiconw" icons), which
  FFXiMain loads once at startup in FUN_10010080 with 82, 81 (table 0x1037de80 rows 0x57 / 0x58), 39542, the window
  style and 39560 (0x9a88). 39551 is now a companion of the lobby UI (dat::ui::ICONS); no name collides with
  39541 / 39542 / 14. (39560, 81, 82 not loaded: nothing of ours references them.)
- topbar-shot: `--config login` draws the credentials window; `--installed MASK` overrides lobycwin's mask.
- Cell colours (FUN_1011adf0, asm 0x1011ae93..0x1011af1d) are now transformed at load in dat::ui::cell_color (and the
  font's gaiji parts): RGB + 1 below 0xff, alpha 1..0xfe -> min(ftol((a + 1) x 1.5), 255). This covers every 0x31
  sprite cell: window style pieces (files 14..21 "win00"), all menu / lobby / icon library cells. Not plain rects.
  sprite_tint no longer adds the 1 itself. Unit test dat::ui::tests::cell_colour_as_ffximain_loads_it.
  Opacity of DXT1-textured cells x 1.53 for alpha 0x20 (window background win00 0: 25 % -> 38 %), x 1.52 for 0x40
  (alt background 9, top / bottom edges: 50 % -> 76 %), 0x08 sides 6 % -> 10 %; 0x70 / 0x7f cells reach 100 %.
  UI stage 0 is MODULATE2X for colour and alpha (FUN_10159ae0), so for DXT1 textures (alpha 1.0) ours now equals
  retail. *(inf, open)*: FFXiMain uploads DXT3 / palette textures with their PS2 alpha (FUN_10039010 gives RGB24
  pixels alpha 0x80), while our parse_img doubles it for the zone's MODULATE4X; in the UI that makes DXT3 cells
  up to 2 x retail's alpha (a full DXT3 texel with cell alpha 0x7f is ~0.80 in retail, 1.0 here). Not changed.

### Portability notes (Windows / macOS; 2026-10-21)
- Status (2026-11-05): Windows builds and runs (see "Windows: monitors of different scale ..."). macOS: a player built it
  from the source with no changes and ran it on a Mac mini (Apple M4, macOS 26.4.1) with no issues: the lobby in a
  native window, the game file update, and in game (zone, effects, plates, the classic UI) on another LSB server.
- The stack is cross-platform: wgpu (Vulkan / DX12 / Metal), winit, cpal (WASAPI / CoreAudio), egui, tokio, rustls, msi, unrar. BC textures work on Windows GPUs and Apple Silicon, and the RGBA fallback exists.
- Linux-only spots to gate:
  - Cargo.toml: cpal features "pipewire" / "pulseaudio" become target-specific (`[target.'cfg(target_os = "linux")'.dependencies]`).
  - client/cfgapply.rs: `Command::new("date")` for the UTC offset needs a portable replacement.
  - main.rs: `std::os::unix::fs::OpenOptionsExt` (0600 files) under `#[cfg(unix)]`, a plain write elsewhere.
  - Tests with hard-coded /home/lenon paths (atrac3) skip when the files are missing.
- The Wayland window workarounds (fullscreen re-request after mapping, the full-screen hop to change monitor, delayed size requests) are harmless elsewhere. On Windows and macOS, set_outer_position can move the window between monitors directly.
- Windows can be cross-compiled from Linux (cargo-xwin or x86_64-pc-windows-gnu); macOS needs a Mac to build. Both need a real test machine for audio, full screen and the GPU.
- Rename the crate ("vana-client") before shipping other platforms.

From the research notes:
- Key Assignment's ids: k1assign (Movement) 0x4a..0x69, k2assign (Commands) 0x6a..0x89.
- lobycwin is 366 x 248 at (100, 100); every value it sets is kind 6.
- textcol3's RGB editor is the only Config window with OK / Cancel.
- The Config tool's names for some registry values: 0019 map compression, 0035 sound in the background, 0036 font
  quality, 0040 graphics stabilization; 0034 0 full screen, 1 windowed, 2 borderless at the window size, 3 borderless
  at the desktop size.
- No in-game way to change the window size or mode, and no frame-rate setting.

## Config: Extras and Settings as rows and pages; timestamps on every line; the menu keeps its page (2026-10-23)

- How a Config page is drawn (menu DAT 39542): configwi's window sprite comwin 12 and each page's windowps 465 /
  464 are one sprite: cell 0 the backing (newtex, skipped by FUN_101144b0), the header strip (gauge), bullets
  (gauge 8 x 8), every heading and label as "font    font" glyph cells (the fontshp glyphs, each a full width on),
  the slider tracks (gauge caps 4 x 8 and a 64 x 8 middle, alpha 49) and, under each button, a dark copy of its
  buttonto cells at (+2, +2) coloured (1, 1, 1, 169), alpha blended. The children (buttons) are additive
  (b[1, 0, 2, 1], colour 97, 97, 128, 169): over that dark copy they read dark slate; without it, pale lavender.
  A button's caption is its glyphs twice: at (+2, +2) alpha 49 subtracted (b[1, 2, 0, 1]), then alpha 192
  additive (b[1, 0, 2, 1]); headings once, alpha blended (b[1, 0, 1, 1]). Captions start at (+5, +1) in an 88 x 16
  button. Markers: windowps 387 (88 px) / 412 (64 px) at (+37, +4).
- The caption glyphs are the small bold set at the top of "font    font" (rows 13 px apart from y 0, ASCII order
  from '!'), not fontshp's (the larger set lower down, drawn at half size, thinner). Our table (screens.rs
  CAPTION_GLYPHS) takes each glyph's rect from retail's label cells where one exists (all but ','), its top
  within the line from the rect; each glyph advances its width, a space 5 ("Game Settings" in 465).
- Ours (not retail): configwi gets rows Extras and Settings under Gamepad (y 214, 230, its 16-px pitch; the frame
  32 px taller), drawn as its rows (windowps 105's buttonto cells over the dark copy, the caption as above);
  Global -> Extras -> Settings -> Gameplay with Down, back with Up. Enter opens our page at conf2win's place
  (16, 48, 366 x 296): the frame, 465's header strip, the title, then rows of a bullet and a heading with
  conf2win's 88-px or conf3win's 64-px buttons (up to three choices) or a slider (track from 465's cells, fill
  windowps 384; Enter then Left / Right, as the pages' sliders) under it, the slider's value at the heading's end.
  Settings has seven pages, turned as miss00 turns nations (children 9 / 10: menu frames 25 / 26, 18 x 9, at (9, 11) /
  (343, 11); the page name in the game font at (+60, +10), FUN_1022de70). Ours (the user's rule for every paged
  window, retail's included when built): the page name is a cursor stop (the page opens on it; Up from the first
  row reaches it) where Left / Right turn the page; elsewhere Left / Right move between a row's buttons (a slider
  row turns the page), Ctrl / Alt + Left / Right and Tab always turn it, and so does a click on an arrow. Buttons
  whose captions do not fit 88 / 64 px widen together, from x 32. Extras (off
  by default): the map overlay (Ctrl / Alt + O) and its opacity, the synthesis amount, timestamps on all lines.
  The lobby's lobycwin keeps its Settings button; the page is centred there.
- Timestamps: retail's /timestamp (config 0xb5) stamps chat lines only (12-hour, FUN_101bf740) in colour 0x31; the
  stamp is now drawn by the log (each line keeps its arrival time and whether it is chat), in 0x31's colour, not
  baked into the text. The Extras switch stamps every line in 0xb5's format (seconds while 0xb5 is off).
- The main menu opens on the page it was closed on (the user's account of retail; FUN_1013b3f0 / socialme's
  open path not traced). Cursor row 1.
- The map overlay follows the page under the player (ours; 2026-10-25): a zone with several map records keyed by the
  collision's map key (ground::map_key_of; Windurst Waters 238: no key 0, north key 1 file 5501, south key 2 file
  5502) switches maps when the key under the player changes, at the same zoom, the player kept where they were in the
  box. It switched only on a zone change before. The menu Map window keeps the page it opened on.

## Config lists: bars, textcol1 scrolling (2026-10-24)

- cfilter / fxfilter / k1assign / k2assign (FUN_10197b80 / FUN_1019d3b0 / FUN_1019cff0): the bar at x1 - 8 over 14
  rows; conf11s has none. textcol1 (FUN_10198620, 11 rows, total the category's colours) scrolls like them
  (FUN_10198800: Down on row 11 moves the top while top + 11 < count; Left / Right page): its category 0 has 13
  colours, and ours stopped at 11. Enter and textcol2's sample take the scrolled row.
- Checked offscreen (`topbar-shot --config "conftxtc:1,textcol2:1,textcol1:11:2"`): rows 3..13, the bar's thumb at
  the bottom, the "yell" sample; k1assign scrolled by 5 with its bar.

## Extras in pages (2026-10-25)

- Nine rows ran past the page's foot (366 x 296 holds seven at the 34-px pitch). Extras is now paged as Settings: the
  arrows and page name (a cursor stop the page opens on), pages Maps (Map Overlay, Opacity, Minimap, its Position and
  Size), Timers (Timers, Timers Position), Misc. (Synthesis Amount, Timestamps on All Lines). The header strip and
  title of the one-page form are gone; the help bar's title still says Extras.

## Config: keylayou, the compact keyboard's controls picture (2026-10-28)

- Misc. 2 (conf6win, FUN_1019b030 each frame): with its cursor on child 6 ("Compact 1") "menu    keylayou" opens,
  moved (FUN_10119110) to that child's top right, 14 up (rect cached at open, FUN_1019af80); any other cursor closes
  it. (conf1win's copy at child 4, FUN_10196c90, has no layout in 39542: dead.)
- keylayou (vt 0x103370f8): windowps 488 (the controls picture: Move, Autorun, Confirm, Select Window, Heal, Change
  View, Cancel, Zoom, Toggle Walk / Run, Open Menu, Open Input Window, Screenshot, Hide Windows) and 20 cells. Its open
  (FUN_1019d5e0) reads each cell's key assignment (configs 0x4a, 0x4c, 0x4b, 0x4d, 0x63, 0x5f, 0x61, 0x5e, 0x5c,
  0x60, 0x5d, 0x62, 0x65, 0x64, 0x4e, 0x50, 0x4f, 0x51, 0x57, 0x56, table 0x1037a3e8), the key's character
  (FUN_101afce0: DIK -> table FUN_101afd10 builds per language) and the cap sprite (table 0x1037a418 by character);
  the draw (FUN_1019d6b0) puts each cap (library key1topu, key1top in Japanese; 0 -> sprite 21, the blank cap) on its
  cell. Ours: configui.rs `keylayou`, `key_cap`. Checked offscreen (topbar-shot --config configwi:6,conf6win:6).

## Config tool 0043 "Screenshot Size" (2026-10-29)

- Retail: FUN_101c74c0 (cur FUN_101d0ea0); more at the end of this entry.
- A Print Screen shot (key function 0x55) is now always 512 x 382, an area-average resample of the frame (retail's
  D3DX resample of the world target), saved as before in the game folder's `screenshots` (our stand-in for the
  PlayOnline folder 0x21), with the group 9 0x42 line. With 0043 on, a copy at the screen size goes to
  `<data dir>/ffxiuser/screenshots/<same name>` (retail: `<0042>\ffxiuser/screenshots`, 0042 being the user folder,
  which we do not have), with no message. PNG, not retail's JPEG (no encoder in the tree; by choice).
- Script and drive shots stay full size. Settings' row is live (When::Now).
- Seen live: 512 x 382 in screenshots/, 2560 x 1366 in ffxiuser/screenshots/.

From the research notes:
- 0043 = DAT_10456a84 (2019 DAT_1044416c), FFXiMain default 0; 0042 is the user directory string. Addresses below are
  the 2019 build's unless marked cur.
- The Print Screen state machine calls FUN_101c74c0 with 0 in state 3 and with 1 the next frame (state 4). The name is
  `%c%c%c%02d%02d%02d%02d%02d%02d%c` + ".jpg": three name letters, yymmddhhmmss, 'a' + the same-second count % 10.
- Mode 0: capture at 512 x 382 (FUN_101c7620 -> FUN_101c7680 -> FUN_10016eb0: device +0x194, the world target,
  resampled through D3DX *(inf)*), JPEG quality 90 (FUN_101c6ab0(w, h, px, 0x5a)), saved through polcore in folder id
  0x21 (FUN_101b7220; created if missing *(inf: the PlayOnline screenshot folder)*). Success: group 9 0x42 with group
  10 0x6e ("200 - n" left; the count is PlayOnline's); failure: SE 0004 and group 7 0x8d.
- Mode 1, only with 0043 != 0 and 0042 non-empty: capture at the screen size (DAT_10443fe4 +0x10 / +0x12), JPEG 90;
  FUN_101b8fe0 stores 0042 + "\ffxiuser", FUN_101b6f40 joins "%s/%s" and makes the directories.

## Config tool 0019 "2-D Mapping" (2026-10-29)

- Retail (FUN_10038c40, cur FUN_10039a80; more at the end of this entry): category 10
  (flag-0xB1 images with the u32 at payload 57 low nibble 10: the 209 palettized `menumap` images) are made DXT3 when
  0019 is 0 (Compressed), uncompressed when 1 (Full). The DXT map images are used as stored either way.
- Ours: client/map.rs `decode` (the map window, the overlay, the minimap): with 0019 = 0 (render::MAP_COMPRESSED,
  set at start and by Settings) a category-10 image goes through texpresso BC2 and back (ClusterFit), the lossy
  surface retail's D3DX load gives *(inf: D3DX's encoder differs in detail; the blocks are the same kind)*. Takes
  effect at the next map load (Settings row NextZone). Test map_category_10_through_dxt3.

From the research notes:
- 0019 = DAT_10456ab0 (2019 DAT_10444198), FFXiMain default 1 (Full). 2019 addresses unless marked cur.
- FUN_10038c40: the category is (+0x2c >> 4) & 0xf, which FUN_1001cb10 (the IMG parser) sets only for flag-0xB1
  images, from the low nibble of the u32 at payload offset 57 (the palette follows at 61). For images not already DXT:
  category 9 always uncompressed; 10 uncompressed when 0019 != 0; any other uncompressed when 1 <= category <= 0018,
  else compressed. Uncompressed: A8R8G8B8 (0x15) for 24 / 32-bit sources, A1R5G5B5 (0x19) for 16-bit. Compressed: DXT1
  for 16-bit sources, DXT3 for 24 / 32-bit (the palette entry size, IMG byte 53, is 0x20 for maps); FUN_10039010
  converts to A8R8G8B8 and D3DX loads that into the DXT surface. Flag-0xA1 files ("1TXD" / "3TXD") are used as stored.
- Install scan: exactly 209 images are 0xB1 category 10, all `menumap m_###_##` (512 x 512, 8-bit, a 1024-byte BGRA
  palette); the other 676 map images are 0xA1 DXT3. Category 9 = 539 images (`cntguide...`), untouched by 0019.

## Config tool 0040 "Graphics Stabilization" (2026-10-29)

- Retail (FUN_10024e10, cur FUN_10025c40; more at the end of this entry): the actor shine
  pass sets D3DRS_WRAP0 = 7 when 0040 is 0 (Off, the default; also not on the listed Intel fallback device), so each
  generated coordinate runs the short way round the 0 / 1 seam across a triangle; On interpolates plainly.
- Ours had only the plain form (= On). Now vs_skinned_shine reads its triangle's first corner from the skinned vertex
  buffer (bound as storage at group 3 binding 1; the draws are non-indexed lists, so a triangle is vertex_index / 3),
  skins its normal the same way and takes each coordinate relative to it (s0 + d - round(d)) when the shine uniform's
  uv.z is 1 (render::SHINE_WRAP, 0040 == 0). Each skinned model makes its shine group once (Skinned::shine). Settings'
  row is live.
- FFXI_SHINE_TEST puts a striped shine on our actor (checks; no effect file needed). Seen live with it, wrap on and
  off: the pass draws, no errors; the difference is limited to triangles whose corners' normals differ widely in x / y.
- fx-shot honours 0040 (it draws no actor models, so it cannot show the shine).

From the research notes:
- 0040 = DAT_10456a74 (2019 DAT_1044415c), default 0. 2019 addresses unless marked cur.
- WRAP0 = 7 (wrap U, V and W of coordinate set 0) needs 0040 == 0 and DAT_103c75f8 +0x5c == 0 (+0x5c: the device was
  made on the fallback path for listed Intel chips, FUN_10014a50 / FUN_10002ce0); FUN_10025140 sets WRAP0 = 0 after
  the pass. The generated coordinates: s = 0.5 n.x + 0.5 + U, t = 0.5 n.y + 0.5 + V. Whether drivers applied WRAP0 to
  generated coordinates varied *(inf: the reason for the setting)*.

## Config tool 0023 "Simple Character Creation" (2026-10-29)

- Retail: cur FUN_10239720 (the creator entry), FUN_10239260 / FUN_102394c0 (chdummy mode 0); more at the end of
  this entry.
- Read as the creator opens (App::creator_simple). With it on: no zone-133 backdrop, no dancer, no race music (the title
  music goes on, MusicScene::Title until the nation step); creator::Portrait is chdummy mode 0:
  - index face % 8 + (race + hair x 8) x 8, file 39631 + index (charmake<race><face>[b], 512 x 512 DXT1 + one sprite
    whose cell is 512 x 448 at 0, 0);
  - per 30 Hz frame: a change starts a 10-frame settle (a further change during it goes back to waiting), the level
    drops 8 a frame from 0x80 to 0, the file loads (a thread), the level rises 8 a frame back to 0x80; FUN_10239480(0)
    starts at level 0x80 with nothing shown, so the first picture comes after the settle and a fade-out of nothing;
  - drawn first in the 2D layer at the chdummy window's origin (0, 0, layout 39542), the cell's colour (0x80, 0x80,
    0x80, 0xc0) times the level: rgb a / 0x80, alpha min(1.5 a / 0x80, 1).
  - From the nation step on chdummy is mode 1 (the flyover, drawn without a creator scene); going back restarts mode 0.
- Not done: the forced-on cases (app state 4 after a lobby return whose dancer had drawn *(inf)*, the fallback device)
  and the screen tint reset on leaving *(inf)*.
- Seen live (lnxtest01, Create, classic and modern UI): Hume M face 1 hair A, then Down: the old picture holds through
  the settle, Hume F follows.

From the research notes:
- 0023 = DAT_10456aa4 (2019 DAT_1044418c), default 0. Readers (2019 / cur): the creator FUN_1022ef00 / FUN_10239720,
  the race / face / hair handlers FUN_1022cf10 / FUN_1022d1b0 / FUN_1022d390 (cur FUN_10237730 / FUN_102379d0 /
  FUN_10237bb0), the title FUN_10235fa0 (cur FUN_102406d0).
- Forced on (not done): app state 4 (FUN_10010d20) sets 0023 = 1 when DAT_10444038 is set (on a lobby return in a
  session whose dancer had already drawn, DAT_10623e90 *(inf)*) or DAT_103c75f8 +0x58 (the device made on the fallback
  path).
- With 0023 = 0 the title's Create fades the title music over 30 ticks (FUN_10036c50(0x1e)) and the creator builds the
  3D scene: clock FUN_10184f30(0xb), weather `suny` with area 0x85, or `fine` / 0x84 when FUN_10247240(0x10), the
  camera and the dancer (FUN_10246f10); race / face / hair changes rebuild it (FUN_10246fa0 / FUN_10246fe0 /
  FUN_10247070). With 1: FUN_10184600 (environment reset) when a world exists, the title music asked again
  (FUN_1023ae50(config 0xaf)), chdummy (DAT_10623a48, FUN_1022e970) mode 0 from race DAT_10623a1c, face DAT_10623a24
  and hair DAT_10623a28; size and job never change the picture.
- Leaving (not done): cancel restarts the title music, confirm plays music 0x78 (both creators); the simple creator
  frees the picture (FUN_1022eed0) and clears DAT_10443fe4 +0x338 (FUN_10014230(0)) *(inf: the screen tint)*. The
  portrait files 39631..39758 run in race order humem humef elvm elvf tarum taruf mithra gark, faces 1..8, `b` = hair
  B.

## Config tool 0011 "Environment Animation" (2026-10-29)

- Retail: MMB loader FUN_10168eb0, per-draw FUN_101734f0, curve FUN_10053550, curve tables FUN_10160700 /
  FUN_10160830 / FUN_101606a0; more at the end of this entry.
- Data: dat/zone.rs keeps the type-2 vertices' delta (@12 of the 48-byte vertex; Vertex::delta, Mmb::animated) and the
  curves (sway_curves: per SWAY_TAGS weather tag the type-0x19 chunks of `weat/<tag>/kfrm`, else `mode/kfrm`, at
  most 32; (t, value) pairs up to t = 1). Zone 101 has mode/kfrm only (one curve for every tag); Jugner (104) has
  weat/fine/kfrm and no mode/kfrm, so its animated meshes stand still in any other weather (retail too, as read).
- GPU (render/sway.rs): per animated instance a (timer, curve) state, the timer from rand() % 300, the curve picked
  on the first frame. A compute pass per frame, before the culling copies the instances: the timer advances by the
  frame's ticks; past 300 it wraps and picks a curve of the current weather; s = max(0, 1 - curve(timer / 300)),
  k = floor((N - 1) s) / (N - 1) with N = 1 / 16 / 32 for Off / Normal / Smooth, written into the instance's area.y.
  vs_main adds k x delta (vertex flags >> 8 index the deltas at globals binding 4; retail draws position buffer
  trunc((N - 1) s) of N baked ones, the same quantised offsets). Mesh boxes include pos + delta for the culling.
- Not modelled: undrawn instances keep advancing (retail advances an instance only when drawn *(inf: call site)*);
  the random picks are a hash, not rand(). Sub-areas share the zone's globals and get no deltas (none seen animated).
- Seen: zone-shot of La Theine (102) by an animated instance: the dandelions' heads move between Off and Smooth;
  live in East Ronfaure (2412 animated instances, 6118 deltas) with no errors.

From the research notes:
- 0011 = DAT_10456ac0 (2019 DAT_104441a8), FFXiMain default 1 (Normal; ours 2). 2019 addresses unless marked cur.
- The type-2 vertex (48 bytes): pos f32x3 @0, delta @12, normal @24, BGRA colour @36, uv @40; triangle lists. The
  loader keeps N (+0x64: 1 / 16 / 32), the animated flag +0x68 (0011 != 0) and +0x6c = float(N - 1), one static buffer
  per piece (stride 0x18: normal, colour, uv; stream 1) and N position buffers (stride 12, stream 0) holding pos + (i
  / (N - 1)) delta. Normals do not move.
- Both scenery draw paths (FUN_10175ac0 after its distance tests, FUN_10176f20) call FUN_101734f0 (cur FUN_1017a3f0)
  when +0x68 is set, then bind buffer trunc((N - 1) x inst+0x15c) (asm 0x10176df9). The instance record: +0x154 the
  first call, +0x158 timer, +0x15c s, +0x160 the curve; the timer runs on FUN_10014000 (1/60 s ticks). The curve
  (FUN_10053550): piecewise linear over (t, value) pairs, t clamped to [0, 1], walked until t >= 1.0.
- Curves: FUN_10160700 (zone set-up) fills zone +0x34428 for 20 weather tags (fine suny clod mist dryw heat rain sqal
  dust sand wind stom snow bliz thdr bolt aura ligt fogd dark); FUN_10160830 collects up to 32 per tag (the
  `mode/kfrm` fallback through FUN_100712e0 from the weather node *(inf)*); FUN_101606a0 picks one at random for the
  current weather (FUN_10181090 of DAT_106175ac). La Theine (DAT 202): `mode/kfrm/k001` values 0..0.44,
  `weat/wind/kfrm/k001` up to 0.90.
- Scan of the zone scenery DATs (zone + 100, zone + 83191 from 600): 961 type-2 MMBs in 81 zones (67,397 type 1, 5
  type 0), e.g. zones 4, 7, 8, 102..125, 215, 250.

## Config tool 0030 "3D LCD Mode" (2026-10-29)

- Retail: FUN_1000ca70 (frame flag and counter), FUN_1000c360 (eye projections), FUN_1000b4f0 (side-by-side blit),
  FUN_1000afd0 (the strip); more at the end of this entry.
- Retail draws the 3D world twice, eye 0 through projection x Translate(-0.006, 0, 0) and eye 1 through +0.006: a
  constant NDC shift, no parallax by depth. So each eye is the same picture moved 0.3 % of the width; ours draws it
  once into a scene target 0.6 % wider (the aspect widened to match, same pixel scale) and crops it twice: eye 0 =
  the right-hand part, eye 1 = the left-hand part (only the 0.3 % margins beyond the plain frustum differ from a
  second render, and those are drawn too).
- render/scale.rs blit: eye 0 squeezed into the window's left half, eye 1 into the right, bilinear (retail then puts
  its composite to the window with point filtering; ours samples the scene once). The UI draws once over it
  *(inf, as retail)*.
- Counter 0..3 per frame (App::lcd_frame); on odd values the bottom 10 window rows get the 1 x 16 strip texture
  (row 0 black, rows 1..15 (0x48, 0, 0)): one black row, nine dark red, drawn opaque, under our UI *(inf: retail's
  blend and order for it)*.
- Not modelled: retail's unused 1024 x 2 magenta / green textures (made, never bound).
- Seen live: the gate in East Ronfaure side by side, the strip on frames 2 and 4 of four.

From the research notes:
- 0030 = DAT_10456abc (2019 DAT_104441a4), default 0. 2019 addresses unless marked cur.
- FUN_1000ca70 (cur FUN_1000d630) copies 0030 into DAT_10443dd0 +0x18 at the start of every frame (FUN_10010d20) and
  runs the counter +0x1c (+0x1e is written by the creator, never read). The eye-1 targets exist only when made at
  start (FUN_10010080 -> FUN_1000bb20, FUN_1000bc90): an eye-1 scene target (device +0x198, depth +0x1a8) at the
  background size, the side-by-side target +0x824, eye-1 twins of every post-effect target (DAT_10443ffc, DAT_1044443c
  / DAT_10444444, DAT_1046901c / DAT_10469024, half-size DAT_10444024), the 1024 x 2 textures +0x814..+0x820 (even
  columns magenta or green) and the 1 x 16 strip +0x82c (A 0x80).
- While the 3D world draws (device +0x828 = 1), the DrawPrimitive / DrawIndexedPrimitive / DrawPrimitiveUP wrappers
  (FUN_1000bf60, FUN_1000c040, FUN_1000c140) draw twice when the bound target is an eye-0 target (FUN_1000be40);
  FUN_1000c360 sets D3DTS_PROJECTION = the stored projection (+0x9bc) x the eye's translate. FUN_1000b4f0 squeezes
  each eye to half width (bilinear, clamp) into +0x824, then point-filters that to the window. FUN_1000afd0's strip is
  a pre-transformed quad over (0, H - 10, W, H), Z off *(inf: a signal for the display)*.

## Config tool 0017 "Bump Mapping" (2026-10-29)

- Retail: FUN_10181b50 (the two-light model), FUN_10169d10 (the corner tangent); more at the end of this entry.
- On (read at the zone load, never in zone 182): the zone's bump DAT (dat/bump.rs: file 39831 + zone, 83991 + zone
  from 600) gives its Bp height maps, each made a normal map as FUN_1001d270 (wrapping neighbours; R from the rows
  above / below, G from the columns, B = 128 + 255 s) *(inf: the rows are taken as stored, no flip)*.
- A strip mesh (MMB header byte 4 = 1) whose every model texture has a bump map (name bytes 8..15 equal, trailing
  blanks ignored) becomes type 3: each triangle unrolled to its corners, corner a's tangent from the triangle in
  drawn order (a, b, c): d = (Pc - Pb)(ua - ub) - (Pa - Pb)(uc - ub) normalised ((0, 0, 1) when zero), T = d x Na.
  Tangents share the deltas buffer (globals binding 4) with the sway deltas; vertex flags bit 1 tells them apart.
- Opaque type-3 draws go through scenery_bump / fs_bump (the normal map at group 2): vs_main's oD1 = 0.5 (T.L, B.L,
  N.L) + 0.5 with L toward the eased light (the area's when it has one); ps r1 = sat(t1_bx2 . v1_bx2), r1 x sat(diffuse
  x vc) + sat((ambient + points) x vc), x 2 x texture. Ours keeps the per-pixel point lights; cut-out and blended
  type-3 models draw the plain way *(not retail)*.
- The lighting model (FUN_10174610) follows the setting for all scenery: on, the one eased light and vertex fog over
  the eye range (RANGEFOG; ours interpolates the range and fogs per pixel); off, two lights not eased, the sun
  (E+0xa4, background sun colour E+0xe4) and the moon (E+0xc4, moon colour E+0xf4), both x the light scale (a flags-bit-0
  environment: its data direction with the sun colour, no second light), and table fog over the view depth.
  Lighting::two carries them; Uniforms / AreaGpu `two`, Uniforms `modes.x`.
- Settings' row takes effect at the next zone load (the meshes are built then; the lighting mode follows at once).
- Seen: zone-shot 230 (44 Bp, 41 used on 654 draws), on vs off differ over every directly lit face and the bumped
  walls; live East Ronfaure (20 normal maps on 225 draws) with no errors.

From the research notes:
- 0017 = DAT_10456bf0 (2019 DAT_104442d8), FFXiMain default 0 (ours 1). 2019 addresses unless marked cur.
- Enable: FUN_10171360 (cur FUN_10178250), run by FUN_10171c40 on the zone manager's first update (+0x34 == 0; once
  per process *(inf)*), sets zone +0x39498 (bump) and +0x3949c (light mode) only with 0017 != 0 and VS / PS 1.1
  (device +0x909 / +0x90a *(inf: the cap flags)*), and assembles five vs.1.1 shaders (0..4 point lights; sources
  0x1036af98 / 0x1036afe8 / 0x1036b070 / 0x1036b108 / 0x1036b1b0) and one ps.1.1 (0x1036b264). FUN_101720a0 copies the
  mode at each zone load, 0 in zone 182 (env +0x1b4 == 0xb6). 287 zones have a bump DAT with Bp chunks (1..103 each;
  FUN_10171f00, cur FUN_10178df0).
- Type 3: strips unrolled to lists (degenerates dropped, winding kept), 48-byte vertices pos, normal, colour, uv,
  tangent @0x24; model +0xbc = the bump texture. The Bp chunk: "bp\0\0", u16 width @4, u16 height @6, 8 zero bytes,
  name[16] @16, width x height 8-bit heights @32 (powers of two); FUN_1001d130 makes the texture. FUN_1001d270 (cur
  FUN_1001e0a0), with wrapping neighbours: gy = 2(prev[x] - next[x]) + prev[x-1] + prev[x+1] - next[x-1] - next[x+1],
  gx = 2(cur[x-1] - cur[x+1]) + prev[x-1] + next[x-1] - prev[x+1] - next[x+1], s = 127 / sqrt(gx^2 + gy^2 + 255^2),
  texel R trunc(gy s) + 128, G trunc(gx s) + 128, B 128 + trunc(255 s), A 0; category 0, so stored DXT3 when the
  device can *(inf)*.
- Draw (FUN_10175ac0 case 3): the vertex shader by point-light count (zone +0x3945c..+0x39468; positions into object
  space, colour = light +0x60 x colour, range^2 from light +0x4c), the pixel shader +0x39494, stage 0 the colour
  texture, stage 1 the bump, stride 0x30. VS: oFog = clamp((c9.z - w) c9.x, 0, c10.x); B = N x T; oT0 = oT1 = uv; oT2
  = c6 x vc; oT3 = c7 x vc plus per point light max(N.Lp / |Lp|^3, 0) masked by |Lp|^2 <= c18 through the colour
  matrix c15..c17, x vc. PS alpha = 4 v0.a t0.a. Mode 0 draws type 3 with FVF 0x152 and no shaders.
- Lighting (FUN_10174610): mode 1 (and 2) one directional light (FUN_10184980, the eased background light), light 5
  off, vertex fog (FOGVERTEXMODE LINEAR, TABLEMODE NONE, RANGEFOG when supported); mode 0 table fog when supported.

## Config tool 0022 "Opening Movie" (2026-10-29)

- Retail: FUN_10017a90 (CXiOpening update), FUN_102143b0 / FUN_10214470 (texture renderer), FUN_10213810 (the
  quad), FUN_102137b0 (stop); more at the end of this entry.
- `mov/mov999.pmv`: "PMUS", then an MPEG-1 video elementary stream XORed by file offset with `c2 ee 9c d9 bd 6c 4d
  72` (o % 8). Ours decodes it itself (mpeg1.rs: sequence headers and matrices, I / P / B pictures, slice and
  macroblock VLCs, dequantisation, float IDCT, half-pel motion; display order) on a thread: all 12,620 pictures in about
  20 s, 21x real time. A slice's macroblocks stop at the next start code, which is then left for the picture loop
  (reading past it there lost every other picture).
- Retail, per frame: state 0 opens the movie (DirectShow, polmvf.dll + the system MPEG-1 decoder); failure: done at
  once. With sound on, `mov/music999.bgw` (plain WAVE, id 0x400 in ours: audio/format.rs music_path) plays at 0x7f.
  State 1: any input (FUN_10007c70(0)) stops the movie (the object released: nothing drawn), fades the music over
  0x3c ticks and waits 0xf0 ticks (4 s) on black; the movie's end stops it and the opening is done at once (the
  music is not stopped). Ours takes any key or mouse-button press *(inf: the three counters FUN_10007c70 reads)*.
- The picture: the decoder's RGB24 samples are copied row by row into rows 0..335 of a 512 x 512 texture, and the
  quad (x 0..W, y from (off) k to (512 + off) k, k = H x 0.00214534, off -110 English / -160 subtitled) has v = 1 at
  its top corners, so the picture is the bottom 336 rows, upright: 0.142 H..0.862 H, the full width (a 1.85:1 band at
  4:3, stretched wider on wide windows, as retail) *(inf: the samples bottom-up, the decoder's usual RGB24)*.
  render/movie.rs: Y / Cb / Cr as R8 textures, BT.601 studio range in the shader, bilinear, on black; no gamma (retail
  sets a 1.0 ramp for it). Colour 0x80808080 taken as 1.0 *(inf)*.
- Ours (client/opening.rs, App::draw_opening): the movie clock starts with the music (status bgm = 0x401) or a
  second after the open; late pictures are dropped. The title's data and flyover load behind the movie; the opening
  ends when it is over and the title can draw. The window shows with the movie. English: no subtitles (the JP
  sprite file 39531 and the 24 frame windows at 0x10345cc8 not drawn).
- Settings' row takes effect on restart; default On (FFXiMain's). Test drives skip it unless FFXI_OPENING is set; their
  script then runs as phase "opening" (a key skips, shot: photographs). `movie-shot --frames N,.. --out DIR [--size
  WxH]` writes frames (CPU colour) or the window as drawn.
- Seen: a driven run, the movie with its music, Escape, 4.0 s of black, the title and its music; the GPU frames
  match the CPU conversion.

From the research notes:
- 0022 = DAT_10456be4 (2019 DAT_104442cc), default 1. 2019 addresses unless marked cur.
- The app state machine FUN_10010d20 (cur FUN_10011a00), state 1: with 0022 != 0 FUN_10012cf0 (cur FUN_100139e0) runs
  every frame until done, then state 2 (the title); with 0 straight to state 2. The path is the working directory +
  "\mov" when DAT_103c75f8 +0x20 is 1 or 2 (the normal launch *(inf)*), else "c:\image\ffxi\mov". CXiOpening
  (FUN_10017900, cur FUN_100186c0) saves the gamma ramp and sets 1.0 when device +0x915. The movie list at 0x10345cbc
  has one entry; CXiMovie FUN_10213720 -> FUN_10213d00 builds a DirectShow graph with a custom "TEXTURERENDERER"
  filter. A failed start: done, the music stopped. The skip fades the music with FUN_1023c090(-1, 0x3c).
- The texture renderer keeps four rotating 512 x 512 A8R8G8B8 textures (A1R5G5B5 fallback). off is -110 for English
  (language 1, or German / French forced to English by +0x18 bit 7) and -160 for subtitled languages, where the
  picture spans 0.034 H..0.755 H *(inf: bottom-aligned rows)*.
- Subtitles (FUN_10017c90, cur FUN_10018a50; at frame = movie time x 30, FUN_10017d90): language DAT_10444110 +8 (0
  JP, 1 EN, 2 DE, 3 FR *(inf: ids)*); files JP 39531 (`screens opmovtxt` + Msb `screens subtites`), DE 55747, FR
  56167, EN none; 24 windows {start, end} in 30 fps frames at 0x10345cc8 (the first (86, 160), (160, 230), (240,
  394)), drawn at y = UI height x 400 / 512 in 0x80808080. In this install 55747 / 56167 hold `menu keytophd` images
  instead (no subtitle sprites).
- Data (`mov/`, the same in the 2019 base): mov999.pmv 315,815,512 bytes; 512 x 336, aspect code 1, frame rate code 4
  (29.97), 6,000,000 bit/s, no 0xB5 extensions, 848 sequence headers / GOPs, 21 slices a picture, 421.1 s. Retail
  decoded it through PlayOnline's DirectShow source filter polmvf.dll ("PlayOnline Movie File Source", CLSID
  {E697F40A-B701-4F75-A201-635FA69A41B3}, registered for MEDIATYPE_Stream check bytes 0, 4, FFFFFFFF, 504D5553) and
  the system MPEG-1 decoder. music999.bgw: PCM 16-bit stereo 48,000 Hz, 80,720,640 data bytes (420.4 s).

## Misc. 2: Animation frame rate (2026-11-03)

- Config 0x40 (Misc. 2 > animation frame rate, slider 0..3, default 3) was saved but never read. Retail
  (FFXiMain.dll, checked 2026-11-03):
  - LAB_101aa650 case 0x40 (FUN_10002e40): DAT_10456c00 = 3 - value.
  - FUN_100cbde0 (0x100cc9b4), per actor, with the frame count FUN_10014d50 (DAT_104568fc +0x34) and the actor's
    slot +0x9fc (0..3, the least used one when FUN_100c62e0 makes it): rate 1 skips the frame where count % 4 is
    the slot, rate 2 the frames off the slot's parity, rate 3 every frame but the slot's; a frame is never skipped
    twice running (+0xa00), nor while +0xa04 forces an update (set when the actor is made and by FUN_100a4b40). Not
    for an actor whose vt +0x358 holds, one on a mount (status 0x55, FUN_100956a0), or with entity +0x120 bit 7 / 8.
  - A skipped frame clears DAT_10457460, so FUN_100224d0 doesn't skin (FUN_10023290): the old pose stays.
- Ours: anim_skip; an actor other than ours keeps last frame's whole pose (AnimHeld: motion frames, reaction
  overlay frame and weight, head look) on a skipped frame, as long as it plays the same animations, and its cloth
  step waits for the next posed frame *(inf: retail may drop that tick)*. The GPU still re-skins the held pose
  each frame (the look matches; retail's saving of the skinning work is not mirrored). Slots are dealt in turn;
  vt +0x358, +0x120 bits 7 / 8, the +0x34c / +0x768 check and FUN_100a4b40's callers are not mirrored *(inf)*.

## Misc. 4: Chat filter setting (2026-11-03)

- Config 0xce (Misc. 4 chat filter: 1 hide, 2 replace, 0 off) was saved but never read. Retail (FFXiMain.dll,
  checked 2026-11-03): turning it on (and login, as the callback runs on registration) loads prohibited.txt and
  allowed.txt from the game folder (FUN_1019bec0 -> FUN_101bd820 -> FUN_101bd880); without prohibited.txt it
  prints group 9 0x15a and sets the option back to 0. Shouts, yells and assist lines (s2c 0x017 kinds 1, 0x1a, 0x22,
  0x23) from non-GMs are checked against the sender's name and the plain text (FUN_100da5e0 -> FUN_101bcf80): an
  allowed.txt hit passes, a prohibited.txt hit hides the line (1) or swaps its text for group 9 0x159 (2).
- Ours: client/spamfilter.rs ports the file parser ("(isn)" prefixes, "\" escapes, [..] / [^..] / [a-z] / [.]
  patterns, folding of case, width and half-width katakana) and the matcher (FUN_101bd510). Its results were
  checked against the retail functions run under an x86 emulator (about 1,500 random files and lines, all equal);
  the unit test keeps a sample.
- White space above U+00FF uses Rust's classes in place of Windows' GetStringTypeW; the "replaced" line's extra
  flag (LAB_100e37a0 local 0x18) is not used.

## Misc. 2: Footsteps setting (2026-11-03)

- Config 0x3f (Misc. 2 > Footsteps, 0 On / 1 Off, `/footstep`) was saved but never read. Retail (FFXiMain.dll,
  checked 2026-11-03): LAB_101aa650 case 0x3f sets DAT_10456a70 = 1 - value (FUN_10002e20). FUN_100d4bc0 tests it
  at 0x100d4caa: Off skips the water surface for the wade point (it stays the position) and lands on FUN_100d6550,
  which stops the wading ripple. At 0x100d51ab / 0x100d5351, after the step sound has played (0x100d514f), Off
  skips the footprints (`fmrk`) and the dust generator. The step sound, its folder and the foot heights
  (LAB_100d53bc) are unaffected.
- Ours: footsteps::wade passes no water while config 0x3f != 0; footsteps::steps still plays the step sound but
  passes no dust and no footprint.

## Misc.: Hide PC armour (2026-11-03)

- Config 0xa5 (Misc. > PC armour, `/hidearmor`) was saved but never read. Retail (FFXiMain.dll, checked
  2026-11-03): FUN_1009afe0, the look of a PC (0x00D look mask), with 0xa5 != 0 and the actor not ours
  (DAT_10485f7a), not a client-made model in the slot (+0x78 high byte, set by FUN_100ab750 for the menu preview
  FUN_101cd3b0 and the lobby's FUN_10242cd0, never a server actor's 0x00D) and not a model look (+0xee): head,
  body, hands, legs and feet become (slot << 12) | table 0x1032d678 (0, 8, 8, 8, 8); the face, main, sub and
  ranged stay from the packet. Nothing re-reads the looks on a change (FUN_10080350 only sets the id and prints
  line 0x100), so it shows as each PC's next look arrives.
- Ours: client::hide_armour on the 0x00D look of every PC but us, for the model only; the entity's appearance
  (and the Lua look) keeps the packet's gear.

## Config: the key-reset prompt in comyn (2026-11-03)

- conf6win's Default (reset keyboard assignment) asked in 39542's "menu    yesno" with the question in a frame above
  it *(inf)*. Retail (checked in Steven's unpacked FFXiMain.dll, sha256 8097dbf8..., 2026-11-03) opens
  "menu    comyn" through FUN_10210e30 on DAT_10664520: group 0xb 0x8f "Reset keyboard assignment to default?",
  default No, Escape answers No, at comyn's layout place; Yes resets both k1assign and k2assign (0x4a..0x89).
- Ours: the config stack's page is now `comyn` (configui2.rs), the question inside at (+4, +4) wrapped to w - 8
  (FUN_10211050). Not checked on screen (no game data in the cloud container).

## Misc. 2: Macro palette position setting (2026-11-03)

- Config 0x9e (Misc. 2, second macro palette option) was saved but never read; the palettes always used the
  0 behaviour. Retail (FFXiMain.dll, checked 2026-11-03): FUN_1019b6d0 copies the Misc. 2 values into the macro
  object (0x9d to DAT_106218ed, 0x9e to DAT_106218ee), storing -1 for 0x9e when the UI is under 640 wide and the long
  palette is off. The palette placers (0x101a38a0, 0x101a3f20, 0x101a4871, 0x101a4f4b) read DAT_106218ee: 0 moves
  the palette 0x82 right while gaugewin or cnttime is up, 1 always moves it, anything else never.
- Ours: macroedit::palette_dx follows the same rule for the play and edit palettes.

## Misc.: Weather effects setting (2026-11-03)

- Config 0x3b (Misc. > Weather, 1 Normal / 0 Off) was saved but never read; the generator clock had a fixed
  1.0. Retail (FFXiMain.dll, checked 2026-11-03):
  - LAB_101aa650 case 0x3b (FUN_10002d70): DAT_10456a68 = the value as a float. FUN_10002d80 reads it, or 1.0
    while DAT_10487ef5 is set: event op 0xab subs 9 / 10 (FUN_10087120 = 1 / 0); the zone load FUN_10093720
    clears it.
  - FUN_100496f0 (0x1004a654): a generator with +0xde bit 1 counts its emission clock down by dt x density, so
    Off stops new weather particles.
  - FUN_10063c80 (CMoVuDist, 0x10063c89..0x10063cc5): N from 20 up on a generator with +0xde bit 0 draws
    N x density x 0.5 each draw (was a fixed 0.5 at emission). Ours: Draw::VuDist keeps N and the weather bit, and
    render/effects.rs vu_dist_count works out the draws each frame; the batched particle count in effects.wgsl
    uses the same formula.
  - FUN_1003fbb0 (D3b), FUN_10040ba0 (D3m) and FUN_10043320 (DistModel) draw nothing from a generator with +0xde
    bit 7 while the density is 0.
- Ours: fx::Effects::weather_density each frame (World::weather_forced for the event flag), Params.extra.z in
  render/effects.wgsl.

## Plain setting descriptions (2026-11-04, ours)

- Not retail. Our Settings and Extras rows (client/settings.rs) and the Settings window's sub-page buttons
  (client/modern/config.rs `SUBS`) get plain help lines that say what a player sees, not how it is drawn. The Config
  tool ids ("0034: ") are gone from the text; each row's `Tool("…")` still names its id. Graphics Stabilization now
  says it is retail's fix for old cards and only touches the moving shine some effects put on characters.

## Settings window: search, Retail only, details (2026-11-04, ours)

- Not retail. The modern Settings window (client/modern/config.rs) gets a search field over its topic pages: typing
  there (`find_events`, ahead of the game's keys) shows every page's matching settings under the page's name. A
  setting matches by its name, by a word of its help starting with the text (3 letters or more), or by the heading
  it is under. Backspace deletes a letter, Escape clears the search, a page picked in the list ends it.
- A Retail only button (or Ctrl+R) leaves our settings out of the pages and the search.
- A details column on the right shows the setting under the cursor or the pointer: its name, its help (the bottom
  line now lists the keys instead), whether it is retail's, and its page while searching.
- Mods and Mod Settings show only their tabs (Mods; the Lua mods' pages), not the classic Settings' or Extras'.
- Tests: client::modern::config::tests::search_and_retail_only, mod_tabs_only. `modern-shot --settings` now draws a
  search for "shadow".

## Modern Settings window (2026-11-04, ours)

- Not retail. The modern interface's Config window (client/modern/config.rs) becomes "Settings": retail's Config list
  (Gameplay, Chat Filters, Font Colors, Misc. 1..4, Effects, Mouse/Cam., Global) and our Settings / Extras entries are
  replaced by fourteen topic pages in five groups (Game: Gameplay, Interface, Chat & Log, Maps & Timers; Graphics:
  Display, Image Quality, Lighting & Shadows, Characters & World, Effects & Colour; Sound; Input: Mouse & Cursor,
  Camera & Keys, Controller; System: Startup & Account, Mods).
- `PAGES` lists each page's lines: a heading, retail's setting by its Config page and first control (its captions,
  options and help still read from the page's layout), ours by its row's label (`SettingsUi::item` / `item_set` find a
  row of Settings or Extras whatever page that state is on), or a button opening Chat Filters, Effects, Font Colors,
  Mods or the Lua mods' pages (`SUBS`, Escape or Back returns to the topic page). Rows of ours left out here (the
  lobby's volumes in game, the minimap's and timers' places with the modern interface) go, and so do headings with
  nothing under them.
- Unchanged: the Windows and Log pages and Mouse/Cam.'s mouse rows stay left out; the title screen's Config keeps its
  list; the classic interface keeps retail's Config windows. `/lua settings` opens Mods > Mod Settings.
- Tests: client::modern::config::tests::every_setting_has_a_page (each retail setting of the old list and each row of
  ours on exactly one page), empty_headings_go. `modern-shot --settings` draws the Display page.

## The Settings window search opens on its first key too (2026-11-05)

- Ours: the Settings window's search (modern/config.rs, `find_open`) opens on the first typed letter like the list
  search, and gets the same check in `key_functions`, so that letter runs no key function.

## The Settings window's search keeps its keys (2026-11-05, ours)

- The Settings window's search (modern/config.rs) took the typed text from the egui events, but the key functions
  (input.rs, run first in `key_functions`) only knew the fields listed in `typing_elsewhere`, so each letter typed there
  also fired its game hotkey. It now counts as typing while it has text (`config::finding`). Key functions with mask
  0x41 then fail, as for the chat line.

## Config: the chat filters go to the server (2026-11-08)

- Config 0x32 / 0x33 (the Chat Filters masks) and 0x35 (System Lv.) live on the server too (FFXiMain.dll checked
  2026-11-08). Their setter LAB_101aa980 writes them into the session's SAVE_CONF copy (+0x2cfdc, +0x2cfe0, +0x2cfd9
  bits 3..4) and sends c2s 0x0DB kind 0 (FUN_100e4610 -> FUN_100e4630: @8..@0x13 the three words, @0x24 the party
  languages +0x2cff8) for every change; "Config send failed" is logged when it cannot. s2c 0x0B4 has a second handler
  FUN_101aaa50 (registered by FUN_101ab6a0 after the session's LAB_100e4f20) that sets 0x32 = @8, 0x33 = @0xc,
  0x35 = byte @5 bits 3..4; the setter only runs on a change, so the first 0x0B4 after login is echoed back once (LSB's
  0x0DB handler says it expects the client to send the filters at login).
- Ours: cfgapply::server_conf (from config_out's changed ids) and cfgapply::from_server (NetEvent::ConfSys);
  partymenu::send_0db builds the packet for both kinds. The Mouse/Cam. mouse reference (0x90) stays off (our mouse
  camera, Steven's choice), and 0x3e clipping / 0x40 animation rate were already in use.

## Config: the Show / Hide packet and the macro palette's narrow-screen rule (2026-11-08)

- Misc.'s Show / Hide (conf3win children 3 / 4, FFXiMain.dll checked 2026-11-08): the page opens on our anonymous flag
  (win_conf3win_v04: FUN_100e47c0(0) = flags +0x2cfd8 bit 2), a pick only marks the page (+0x38 value, +0x3c = 1), and
  closing it (win_conf3win_v08) sends c2s 0x0DC which 0 (flag byte +4 bit 2, SetFlg 1 hide / 2 show) when anything was
  picked, even the value already held. Ours: ConfigUi::anon follows 0x037 flags bit 5 until a pick, configui2::closed
  hands it to config_out, which sends textcmd::config_flag(0, hide). The modern Config page has no conf3win window,
  so its pick goes out at once.
- Misc. 2's macro palettes (FUN_1019b6d0, run by conf6win's draw and by config 0x9d / 0x9e changes): under 1024 wide
  the long palette row (child 12) is off and config 0x9d is written 1; under 640 wide the palette position rows
  (children 14 / 15) are off too (window manager +0xb6 = -1, the palettes never move). Ours: configui::disabled and
  ConfigUi::narrow (while conf6win is open, and on the modern page's conf6win rows). The palette placement itself
  (macroedit::palette_dx) already matched.
- Auto-disconnect (Global, 0x41) stays as it is: its timer is PlayOnline's.
