# HUD and the map

The target window, name plates, the party window, status icons, the cast bar, K.O. and raise, the map.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## HUD details (FFXiMain; checked live as Tuxedo)
- Party window (FUN_101facc0) swaps layouts by member count instead of resizing: "menu    ptw0" outside a
  party ("Solo"), else "ptw1".."ptw6" from 0x10378d30 + n * 0x20 (frames 34..134 px high).
- Name plates: pass FUN_10080100 (task "CXiActorNameDraw") sets ZWRITE on, fog off, alpha test > 0,
  SRCALPHA / INVSRCALPHA, stage 0 colour MODULATE2X, alpha MODULATE4X, then calls actor vtable +0x284
  (FUN_100ce4d0): position from +0x278 (FUN_100ce480: a model point via vtable +0xb4 / +0x1c4, plus height
  +0x8c0, default 0), text +0xcc via FUN_10084b20. That draws fontshp glyphs (FUN_1011ce20) as
  pre-transformed quads at the projected depth, size = screen (W, H) * 0.00234375 * scale, centred, each
  advancing its width; '\n' + 8 px. scale (FUN_100819d0): FUN_100818c0 stores trunc(z_ndc * 4096) with the
  projection's near 0.1 / far 65535 (FUN_100146e0); scale 1 below 4020, (4100 - z) / 80 up to 4100, hidden
  beyond. In view depth d: 1 up to d = 5.39, then about 0.05 + 5.12 / d (6 → 0.91, 10 → 0.56, 50 → 0.16),
  so plates do shrink with distance; no distance cut-off. All 7 actor vtables share FUN_100ce480 at +0x278.
  Quads are XYZRHW (FVF 0x144, rhw 1); anchors up to 100 px off screen still draw. Matches retail video frames. Colour = actor +0x78, chosen by FUN_1008db40 (table filled by FUN_1011c8b0; see "Name colours: the rule")
  from "menu    ncol" (23 sprites, first-cell colour): 0 white (players), 1 cyan (party), 4 green (NPCs),
  5 pale yellow (monsters), 6 red (claimed by us / party), 7 magenta (claimed by others), 8 orange, 9 grey,
  0x12..0x16 team colours. The monster flag is @0x20 bit 0 (actor +0x120 bit 13); @0x25 is the hitbox size (+0x208 = @0x25 * 0.1), not a
  monster mark (corrected 2026-10-23). The claimer is at @0x2C.
- Main menu pages: menuwind (FUN_1013b3f0) and socialme (FUN_10147fc0) open each other on left / right
  (events 3/4/7/0x1c) or children 13..15, keeping the row (pair table 0x10364220). Social children: 1
  Missions, 2 Quests, 3 Key Items, 4 View House, 5 Bazaar, 6 Macros, 7 Config, 8 Help Desk, 9 Communication,
  10 Current Time, 11 Shut Down (FUN_10159f90), 12 Log Out (FUN_1015a020). Both open the yes/no box
  FUN_102075f0 with group 0xe message 0x48 "Log out?" / 0x277 "Shut down?" (0x49 / 0x278 to cancel one in
  progress). A menu item's first string is its help message id in group 0xe (Map "40" = "View map of current area.").
- Messages (thunk_FUN_1014c660(group, id) -> FUN_1014c660): group table 0x10365f50 {group, object}; FUN_1014d350
  loads each object from FUN_10250e50(slot) = per-language file table (en at FFXiMain file 0x60280). Group 0xe =
  slot 0xc = file 55651 (ROM/165/75). Groups 8 and 10 are XISTRING files 48 / 50 (lobby strings). d_msg: header
  0x40, table size @0x1c, count @0x28, XOR 0xFF when @0x2c = 1; table of (offset, length); an entry is a field
  count, (offset, kind) pairs, and the text 0x1c bytes into the field. XISTRING v2: count @0x24, 12-byte
  entries from 0x38. Reader: dat/msg.rs.
- Zoning text: no in-game code shows a loading message (the only "Downloading %s..." is lobby group 8 id 0x58),
  so zoning is a plain fade to black. WRONG: keytops3 165..169 is the indicator (see the Downloading data section).
- Chat log (FUN_1015b660): lines 16 px apart, newest at the bottom (text area bottom - 16), x + 4. Per-line
  colours come from each line's record (configurable palette); not decoded, drawn white.

## HUD, targeting, lock-on, movement, GPU-side rendering (2026-10-21)

Decompile: the 2019 build. The research notes and sub-agent reports are summarised here, their other facts just
below. Inferred items are marked *(inf)*. Live checks on lnxtest01 / Lnxtest
(zones 230 and 101); screenshots in scratchpad hud/h4_*.png.

From the research notes:
- Key tests (FUN_1011ff30): 0 unless DAT_103612e8[id] & DAT_10362678 (the input context, FUN_1011fba0: 0x3e in the
  field, 0x42 / 0x26 / 0xffff elsewhere); binding flag 0x40 fails while the chat input types (input +0xf108 4 / 5,
  FUN_101adbd0), 0x80 while Ctrl or Alt is held. Numpad * also binds 0x7e (context 0x04: a recentre, *(inf: the
  map)*).
- /heal (FUN_1007adb0) also needs FUN_101c2550(0x60, 0) (mask bits 0x20 | 0x40, not decoded); with FUN_100f9220() &
  0x80000 it first clears DAT_10444110+0x18 bit 3 and calls FUN_100f9370(0x80000) *(inf: stops auto-run / follow)*.
- The chat input (DAT_1061d7e8, vtable 0x1032c3e0): +0xf108 3 idle, 4 / 5 typing, 2 closing. With config 0x42 == 0,
  FUN_101ac1b0 lets letters, digits and the OEM keys 0xBF, 0xC1..0xDA, 0xE0, 0xE1 open the input and type; 1 / 2 keep
  them for movement. Space (WM_CHAR) in the field with the input idle opens it without typing. Key function 0x24 is
  the gamepad's open-chat button (pad callback FUN_1011dd30, no key binding).
- Events: the message window's init FUN_10132230 clears window +0x84 when not cancellable (meaning not traced). s2c
  0x052 mode 2 (mode >> 8 == the event id) sets DAT_10472b80 = id, DAT_10470528 = 1; FUN_10094ea0 then aborts like
  Escape (SE 0003, 0x05B 0x40000000) once the event has loaded, whatever the cancel flag. LSB sends it only for events
  started with canSkip, on a hostile hit, after 0x053 msg 117 "Event skipped.".
- Lock-on (the target object DAT_10565d34): +0x5c bits 0..1 the mode (0 off, 1 lock, 2 a big-target lock: DAT_10444494
  = 5.0 adds the target's size x 5 to near / far and widens the cone x 1.5; no caller passes 2), bits 2..3 the saved
  mode (FUN_10152770 restores it), +0x51 auto-lock (config 7). Callbacks DAT_10565d38[k] (FUN_10152b50): 0 lock
  (player vtable +0x334(0), the target's look height DAT_10444490 by its vtable +0x3f8), 1 unlock, 4 mode 2. Actor
  +0xf9 = 1 free / 0 locked (vtable +0x330 / +0x334); +0xfa is toggled by key 0x45 (Numpad /, Ctrl / Alt + Z) *(inf:
  first person)*; +0xfb skips the manual rotation. Locking needs a target, not dead (status 2 / 3), +0x22 == 0, a
  target that is not us.
- The 0x058 handler (LAB_1009e570) takes an actor with +0x120 bit 9 and kind +0xee 0 / 2 / 6 / 7, or 1 with bit 13; it
  locks when the target has bit 13 or both our and its +0x1fb are in 8..9 (Belligerency), with +0x51. Unlocks: a
  target change (FUN_10151280 -> FUN_10153040), an invalid target (FUN_10151bb0), death (FUN_10151100), +0x22.
- Look heights (vtable +0x3f8): skeleton actors (FUN_100d4420) the bone at +0xbc unless 0x80, else bone 7; kind 2 / 7
  with +0x878 1 or 2 bone 5 x 0.8; other actors (FUN_100a9500) bone 5. The free look-at: pos.y - 0.6 h (h the bbox
  height, capped 2.5 with +0x14c set *(inf: mounted)*), or the vtable +0xc4 bone. The locked camera adds the player's
  size x 1.5 and widens the cone x 1.5 in FUN_10096560's state (DAT_10472c48 == 0x17, unknown) for actor kinds 2 / 7.
  The manual pitch is eye.y += ticks x y x 0.106667.
- Target point (FUN_10153470): a ground-target slot (+0x22) uses its point +0x10..+0x18 with y - 0.5; else vtable
  +0x27c = FUN_100ce680 (attach point byte +0x8a6, y += +0x8c0, vtable +0x280 projects and fails at w < 0); a failed
  projection gives (0, 0) and the arrow skips x == 0. The two 0x28-byte target slots (current, and the saved one
  during <st>): +0 index, +4 id, +7 kind (4 none), +8 record, +0xc actor, +0x10..+0x18 free point, +0x1c 1.0, +0x20
  valid, +0x21 fixed actor, +0x22 ground point, +0x24 checksum; +0xc4 the <st> callback, +0x52 a target saved.
- Name plates: with DAT_10443fe4+9 == 0 the target's colour loses its low byte (XOR AL,AL; *(inf: white turns
  yellow)*); +0x88 bit 0x400 draws a plate at scale 1.0 (set with 0x200, unknown, on an in-range <st> pick while
  config 7 == 0).
- Inferred, open: the tick unit of DAT_10443fe4+0x28 (60 Hz), who sets lock mode 2, the +0xee kinds and +0x120 bits 9
  / 13, FUN_10096560, config 0x91 as "camera locked behind" (from the help text order).

### Keys
- Numpad * (DIK 0x37): key functions 0x44 and 0x30 read the same press (FUN_1011ff30 mode 1 does not clear it).
  FUN_101516d0: no target (DAT_10565d34 +0x20 == 0) or own status 0x21 -> SE "0002" and the text command "/heal";
  else FUN_10151910 toggles the lock (FUN_10150da0). Skipped while an event holds the player (FUN_10085990).
  egui has no numpad-multiply key: it comes from the winit KeyCode (script step `act:numpad*` for drives).
- /heal (cmd 0x30, FUN_1007adb0): only with status 0, 7 or 0x21; c2s 0x0E8 {u32 Mode}: "on" 1, "off" 2, else 0.
- "/" (VK 0xBF) opens the chat input from the input object's WM_KEYDOWN (FUN_101aa930 -> FUN_101ac1a0), and the
  WM_CHAR that follows types the '/'. egui reports numpad / as Key::Slash too; the last winit key decides.
- Escape in events (key function 0x0f): only while DAT_10473068 allows it. Ops 0x2e / 0x42 set DAT_10475cb0 (and
  DAT_10473068 once loaded, DAT_104760f8); load end copies cb0 in (FUN_100ad000); 0x052 mode 0 sets it unless
  (DAT_1046df04 | event mode) & 0x2000, and op 0x38 sets DAT_1046df04 = val | 0x2000. No window: SE 0003 and abort
  (0x05B EndPara 0x40000000); prompt: cancel only when allowed; choice: allowed -> 0xff + SE 0003, else SE 0004.
  0x1f7 (San d'Oria opening) runs 0x42 first and never 0x2e (unit test client::event::opening_not_cancellable).
  Live: Arpetion's 0x294 has no 0x42, Escape on its prompt cancelled it and the server released it.

### Chat log (logwindo, FUN_1015b250 family) and input line
- Text width = clamp((W - 512) * pct / 100 + 352, 352, W - 160), pct config 0x9c = 100; frame x 16, width text + 14,
  bottom H - 16, height 134 + (lines - 8) * 16. Each new wrapped line adds 300 ticks (config 0x11 = 5 s) capped at
  8 lines (config 0x0f), the count drops one line per 5 s down to 0 (config 0x10), Escape (key 0x95) takes one off.
  Kept open while typing only while at 2 lines or fewer (open ticks <= 2 periods, asm 0x1016280f; corrected
  2026-10-23), and during events by FUN_1015ba60's rule (see "Messages" in "Cutscene fixes after the 0x1f7
  validation", events.md).
- Frame height eases 8 px a tick while more than 16 px off, else 2 px *(inf: per 1/60 tick, retail per frame)*.
- Lines 16 px apart, newest at y1 - 20, clipped to [x0, y0 + 3, x1, y1 - 4] (UiBatch now carries scissor rects);
  slide-in 16 px over 20 ticks; with the input open the text rect loses 16 px at the bottom.
- Caption: windowps sprite by default chat mode (276 "Say") at (x0 + textw - 352, y0) while lines > 0.
- msgline: (16, H - 38), (textw + 14) x 22, windowps 37, text at +2 / +2 *(inf: +2 more for the caret gap)*.
- Lines are wrapped once when they arrive (they used to be re-wrapped every frame).

### Top bar, Network, compass
- titlewin (16,16) 112x30 and helpwind (130,16) stretched to W - 260 with caption sprite 361 at x1 - 0x50. The bar
  shows the focused main-menu item's first string (a group 0xe id: "322" = "Equip weapons and armor."), scrolling
  1 px a tick after 60 ticks when too wide. The items' second strings are not group 0xe ids (20 there is a region
  help line), so titlewin stays empty for now. Both bars are off in events (matches the retail cutscene shot).
- netstat (W - 128, 16): S / R = datagram bytes sent / received per second over 3 s (FUN_100f9ba0); the percentage
  +12 every 3 s while a server datagram came within 10 s, else -6 (FUN_100f9b20); netmeter sprites in order 12,0..11,
  base 0/9/5/1, a frame every (11 - pct / 10) draws, taken at 30 draws a second *(inf)*. "S" / "R" are group 0xc
  0x5c / 0x5d, drawn as literals. Counters: NetStats in client/net.rs (whole UDP payloads, header included).
- Compass DAT_10621980: centre (0x58, region-0 top - 0x2a); region 0's top (UI object +0xa0, refreshed by
  FUN_10159080) is taken as the log's current animated top, so it rides on the log and sits at the bottom with
  the log empty. Disk sprite 0 through a 2x2 matrix (scale 0.32, turned so the camera heading is up, tilted by
  cos 1.0996); letters at radius 140; time "%d:%02d" in fontshp at (cx - 50, cy + 26); day orb framesus table
  0x10379950 at (cx - 68, cy + 26); weather badge usgaiji at (cx - 68, cy - 42) for weather 4..19. Opens over 24
  ticks; hidden in events. No-compass zones: ships and airships list of FUN_100abd90. The disk's texture-north
  alignment and the letter mapping (s4 N red, s1 E, s2 W, s3 S) are *(inf)*. Radar dots and the pointer are not drawn.

### Targeting and lock-on
- Target changes go through FUN_10151280 (client/target.rs set): SE "0009" from none, "0010" when switching; a
  different target ends the lock. The target goes when its entity does (FUN_10151bb0).
- s2c 0x058 {UniqueNo @4, AssistNo @8}: our id and a modelled actor -> set the target; lock when it is a monster
  *(inf: +0x120 bit 13 = the 0x00E monster bit)* and auto lock-on (config 7 = 0) is on. Verified live: engaging a
  Wild Rabbit locks on and shows windowps 212 ("Locked") over the target window.
- Locked camera (FUN_1001e030): look-at = midpoint of player (+ bone 13 y) and target (+ bone 5 y, x0.8 for a
  Tarutaru player *(wrong: no race factor; MODLOG "Camera audit against retail", 2026-11-04)*), eased 25 % a tick; eye kept within 3 atan(4 / (near + d)) of the target-to-player line and its
  distance eased into [near + d/2, far + d/2], near = (7.2 + 0.125 d) * 0.35, far = (8.6 + 0.125 d) * 0.35; wall ray
  from player y - 1 with 0.2 margin. After unlocking the free camera ignores turns for 20 ticks. CPU bones for the
  two look points are only posed while locked. FOV = 2 atan(192 / 350) (config 0x49 = 350) for the free camera too.
- Locked movement (FUN_100a6210): side keys circle the target at the same radius, forward / back change it down to
  0.8 *(inf: the two radii)*, the player faces the target. /lockon (cmd 0x59) toggles.
- Cursor: anc_l sprite (6 frames, 4 ticks each, tint 0xe0808080) with its tip on the target's attach point.

### Name plate and arrow anchor (FUN_100d23f0 / FUN_1002b5e0)
- Both use skeleton attach point 2 (actor +0x8a6 = +0x8a7 = 2, set by the constructor FUN_100c3d20): the attach
  table follows the 0x29 bones ({i16 bone, f32 rot xyz, f32 trans xyz}, 26 bytes, count u16), parsed now as
  Skeleton::points. Point 2 is special-cased as actor position + point2.translation x model scale: rest data, no
  pose, so the plate no longer bobs with breathing or kneeling. PCs: bone 0, (0, -h, 0), h 2.0 Hume / Mithra, 2.4
  Elvaan, 1.3 Taru, 2.6 Galka (unit test dat::character::plate_points). Lift for bone-0 points: status 5 / 85 -1.3,
  63..83 -0.5 (FUN_1002b7a0; the mount sub-cases and the +0xa4 gate are not decoded).
- About 40 NPC / monster models pick another point in their init scheduler (ops 0x9e arrow / 0x9f plate); those
  follow the animated bone in retail. Done 2026-11-01 ("Plate and arrow points from `init`").
- FUN_10084b20: the plate's letters hang down from the anchor (top edge on it), centred, -0.5 px; the arrow's tip
  is on the same point, truncated. Name pulse (FUN_100819d0): the target's alpha x (sin(ticks * 16 deg) * 32 + 96) /
  128.

### Zone name and system messages
- Zone-in prints one log line, "=== Area: <name> ===" (group 10 0x62, name = group 5 file 55465 by zone id),
  FUN_100f8730 from the 0x00A handler FUN_100f7de0 by LoginState (u32 @0x80: 2 / 0 / 6 the area; 1 MYROOM the area
  for maps 0x118 / 0x11d, else group 9 0x126 + floor; 3..5 nothing). No banner, no fade.
- s2c 0x053 {para @4, para2 @8, Number @0xc}: file 7031 (language slot 0x65) through the battle expander; LSB's
  logout countdown is #7 ("Executing logout in N seconds.", mode 0x88) and the shutdown one #35.
- The client's bracketed debug lines are gone from the log (log::info instead). Retail prints nothing for an
  unknown command, a missing /attack target, zone lines or 0x00B; a failed known command prints ">> line" and group
  9 0x78 "...A command error occurred." (mode 0x9d). Cancelling a logout runs /logout again (0x0E7 Mode 0 toggle;
  Kind 1 logout, 3 shutdown; "on" 1 / 3, "off" 2).

### Remote actor movement (0x00E handler LAB_10099c80, FUN_1008b610, FUN_1008b680, FUN_100c4390)
- A position update is a goal, not a snap: slide straight to it over (counter delta + 8) ticks, counter = u16 @0x18
  & 0x1fff (a smaller value restarts it); more than 12 units away snaps. The drawn position eases 0.125 a tick toward
  the slide. A drawn step under 0.01 a tick counts as standing; facing follows the step (-atan2(dz, dx)), else the
  server heading, turning 0.125 a tick. LSB sends a roaming mob every 400 ms with a 53-tick counter step, so the
  61-tick slide never ends between updates: live trace (FFXI_TRACE_MOVE=1) shows a rabbit at a steady 2.1-2.4 u/s,
  ratio 0.53-0.59, no stops (scratchpad hud/mvstat.py on h4_mv101.log). Rates are applied per 1/60 tick with powf so
  they hold at any frame rate *(inf: retail assumes one tick a frame or more)*.
- PCs (s2c 0x00D, the call at 0x1009875b) slide by the same rule as NPCs (0x00E, 0x1009a2c6): u16 @0x18 & 0x1fff into
  FUN_1008b610. LSB fills it from the player's c2s 0x015 @0x12 (MoveFlame, 0x015_pos.cpp) and from pathfind for
  NPCs and bots (+0x35 a step, +0x28 with a speed change, WarpTo 0).
- c2s 0x015 @0x12 (FUN_10096c00, built every frame): while the actor moved this frame (actor +0xf8) the frame's ticks
  (FUN_10014000, at least one) add to +0x1b4 and the sum is sent; standing, the frame's ticks plus +0x1b4 are sent and
  +0x1b4 clears. Ours sent 0 / 1 until 2026-11-02, so other clients slid us 8 or 9 ticks after each 400 ms update and
  then stood: stop and go. Ours now counts 60 Hz time (not a tick a frame) and keeps it under 0x2000.
- Live trace 2026-11-02 (FFXI_TRACE_MOVE=1 logs every PC update as "pcupd"): LSB bots walking by themselves arrive
  every ~0.4 s with +53 and slide smoothly; a bot following its party leader arrived with counters 0 / 1 (moved in
  small jumps, a WarpTo sets 0; where the 1 comes from was not found in LSB), so it is stop and go in any client.
- Ground: NPC ids without u32 @0x18 bit 15 and kind (@0x30 & 7) not 2 / 3 follow the collision floor every frame
  (FUN_1008dfb0 entity level, FUN_1017a400: a ray from y - 2 down 50, else from y + 2 up 15, nearest hit to the
  start, all faces). Before, only packets snapped, and monsters spawned before the zone loaded kept LSB's navmesh y
  (a few tenths high). The near-camera front-face variant (FUN_100a3560, depth <= 10) is not separate here.
- Retail's per-actor ground shadow (FUN_10032f80, "system kage tex"): see "Actor ground shadows". The bone 0 turn and
  scale channels in posing: done 2026-11-01 ("Motion scale and the root turn").

### Frame limiter and present mode (not retail)
- config.json `frame_limit` (30, 60, 75, 90, 100, 120, 144, 165, 180, 200, 240, 300, 360 or 0 = unlimited; default
  300; FFXI_FRAME_LIMIT overrides for test runs), also on the lobby Config screen. Every screen paces from its frame
  start (the creator's 30 fps hold is gone). Present mode: vsync when the limit is at or under the monitor rate, else
  Mailbox, else Immediate. Game ticks stay 60 Hz and motions 30 frames a second; only drawing runs faster.
- `anisotropy` (default 16) for scenery, model and creator samplers.

### GPU-side rendering
- World actors: bind-pose corners with two weighted influences uploaded once per model (ZoneRenderer::new_skinned);
  vs_skinned skins from a per-actor pose region (model matrix, alpha, (quat, translation) per bone) in one storage
  buffer at dynamic offsets. The motion keys and skeletons go up once per model / motion file (render/anim.rs); a
  compute pass evaluates every actor's motions (rest pose, latest track wins, the 16-tick cross-fade slerp) into
  those regions each frame, at the fractional frame, so motions interpolate between keys at any frame rate. GPU vs
  CPU pose: under 1e-3 (unit test render::anim::gpu_pose_matches_cpu); offscreen select-shot with FFXI_GPU_SKIN=1
  vs the CPU path: 1 pixel over 8 levels apart.
- The creator dancer: shapes, bind tangents and per-vertex influence lists (up to 75 per vertex, so lists in a
  storage buffer) upload once; per frame only the joint matrices (cur x bind_inv) and the pass uniforms. vs_skin does
  the skinning, the D3D8 lighting, ramp, env / phong texgen, aniso and the planar shadow; the passes and states are
  build_draws'. The channels are sampled at the fractional frame every frame. "_sort" triangle orders and the idle
  camera's bounds still come from CPU positions once per 30 Hz frame. With the old texture path the creator shots
  match the CPU version except a few shadow-edge pixels (scratchpad hud/crs, crdiff.py).
- Scenery: one vertex and one index buffer per zone (draw_indexed with base vertex), bind groups only when the
  texture changes, file order kept (zone shots before / after identical).
- UI: one persistent vertex buffer, written only when the batch changed.
- Textures: DXT1 / DXT3 IMG data kept and uploaded as BC1 / BC2 (sRGB) when the device has
  TEXTURE_COMPRESSION_BC; DXT3's PS2 alpha (0x80 opaque) is doubled in the 4-bit alpha in place. Full mip chains:
  level 0 is the file's blocks, lower levels box-filtered in linear light from the decoded RGBA and re-encoded
  (bounding-box BC1/BC2 encoder); alpha-tested images keep their coverage at the 0.3 cut-off per level (alpha scaled,
  smallest scale that reaches level 0's coverage). Palette images get RGBA mips. Trilinear + 16x anisotropic. East
  Ronfaure: 45 zone textures, 53.5 MB with mips vs 112.5 MB as RGBA without (logged at zone load). The IMGs carry no
  mips. FFXI_TEX_OLD=1 restores the old upload for comparisons (hud/h4_ground_old.png / _new.png).

### Send cadence (FUN_100f7270 / FUN_100f7ae0 / FUN_100fac80)
- One datagram every 400 ms (config +0xd0 = 400; s2c 0x005 PacketCnt would change it, LSB never sends it), queued
  or not; each carries a fresh 0x015 (one rewritten slot, built every frame by FUN_10096c00) and every sub-packet
  the server has not acked yet (sync = the seq of its first send; acked once the server header u16 @2 reaches it).
  Commands go out on the next datagram. Network S standing: ~165 B/s (was ~250 with the old 250 ms flush), in
  retail's 114..180. Not done: the adaptive +50 ms step when the server lags, the 1000 ms per-id refusal.

### CPU (release, 1280x800 window, eGPU RX 6800 XT, cpal thread on alsa:null excluded)
| place | before | after |
|---|---|---|
| East Ronfaure (101), 10 actors | 77 % of a core, 114 fps (vsync), 6.6 ms CPU a frame (actors 6.0) | 19 % at 296 fps (limit 300, Mailbox), 0.61 ms (actors 0.12, encode 0.35) |
| S. San d'Oria (230) auction house, 17 actors | 101 %, 74 fps, 13.4 ms (actors 11.8) | 33 % at 296 fps, 1.1 ms (actors 0.27, encode 0.64) |
| Creator, race step | 12.9 % at 30 fps (creator agent) | 23.5 % at 300 fps (~0.8 ms a frame) |
- Motion name lookups are cached per actor (actmotion::FindCache) until its model or file list changes.
- The cost was CPU skinning plus per-corner vertex rebuilds and uploads for every actor every frame (~0.7 ms an
  actor), then the per-draw buffer binds of the scenery. F12 shows fps, the limit and present mode, CPU ms a frame by
  span, entity / actor / posed / drawn counts, scenery draws and UI vertices; FFXI_PERF=1 logs the same every 2 s.

## Top bar fade, menu titles, target gauge, map window, log focus, lock-on release, loading indicator (2026-10-21)

Decompile: all.c / all.asm (FFXiMain). Research notes and sub-agent reports summarised
here. Inferred items are marked *(inf)*. Offscreen: `topbar-shot` (new; bars at a fade state, main menu, party row,
target window, `--map ZONE,X,Z[,owned]`, `--downloading N`). Shots in scratchpad topbar/ (t_*.png offscreen,
live1_* / live2_* on lnxtest01 / Lnxtest in zone 230).

### Top-bar fade (FUN_10159080, asm 0x1015951e..0x10159654; window part fade FUN_10116230, asm 0x101163e7)
- Windows with registry bit 0x8000 (helpwind, titlewin, titlehan, netstat) fade their frame part. Active = a
  titlewin or helpwind text slot not empty (FUN_102179a0). The titlewin HN mode (+0x448), titlehan and the +0x64
  busy icon are not modelled.
- Not active: the manager timer (+0x78) counts down by ticks while > 0; at <= 0 every 0x8000 window gets state 2
  (fade out), count 20, and the timer is 0. Active: only when the timer is <= 0, state 3 (fade in), count 20, timer
  180. So the 180 is re-armed only after the bars went down (unit test hudtop::timer_not_rearmed_while_up).
- Part update: count -= ticks; at 0 state 2 -> 1 (hidden), 3 -> 0 (shown). Alpha 1 / 0 / count * 0.05 /
  1 - count * 0.05. Frame and window sprite drawn with ftol(alpha * 128) << 24 | 0x808080, the frame alpha blended
  (0x44) while alpha < 1, skipped when hidden (FUN_101144b0 at 0x101147a8). The "Help" sprite 361 only while
  shown (FUN_10117b60). Window content (netstat icon, %, S / R; the bar texts) always.
- Manager init sets the timer to 30 and parts start shown: HudTop::enter() on every zone-in *(inf: FUN_10010080
  is the in-game start)*. The rule runs only in game state 0x60; zoning and the zone load are taken as 0x70 *(inf)*.
  The bars' in-event hide is gone (the rule hides them); the compass keeps it. 60 Hz whole ticks.
- Live (zone 230): 1.5 s after closing the menu the bars are up without text (live1_4), at 4 s gone, only the
  netstat content left (live1_5, as images/31.png). At the script's "world" phase the bars were already down:
  that phase starts after the zone fade-in, which outlasts the 30 ticks.

From the research notes:
- Active also while titlewin's "HN" mode (+0x448, a PlayOnline handle *(inf)*) is on or titlehan is open (its handler
  DAT_10565a4c +8, FUN_1014a4f0). Empty (FUN_102179a0) = +0x64 == 0 and (the shown slot +0x70 > 3, no text +0x48, or
  text width +0x50 == 0): a non-zero +0x64 (an animated busy icon mid-bar, set by FUN_102174d0 with bit 0x40 from
  FUN_1013fc40 / FUN_10141b70 / FUN_101cf8e0; not decoded) counts as active, the corner icons +0x68 / +0x6c
  (FUN_10085be0) do not.
- The rule runs in the window manager's update (manager 0x105dc2e0, timer +0x78) only while the value at DAT_10444110 is
  0x60; 0x70 is set by FUN_100897b0 ('zmrq') and FUN_1009d500 case 8, cases 5 / 9 set 0x60 back *(inf: zoning)*; the
  fades freeze there. The HUD setup is FUN_1015e3f0 (from FUN_10010080; also FUN_10156f70 from FUN_10091f70).
- Part 0 (FUN_10114f00): +0x44 state, +0x48 count, +0x0c alpha factor; state 0's factor is 0.58 when part +0x4c is set
  *(inf: dimmed)*. The frame sprites: netstat windowps 3 (with the "Network" caption, so it fades), titlewin 7,
  helpwind 4. The handler's draw (vt +0x10) runs when entry +0x6a != 0 and the type != 0xe, whatever the fade; "Help"
  (sprite 361) at (x1 - 0x50, y0). While rem4line (DAT_105657b8) +0x48 is set only that window and windows with flags
  & 0x40 draw.
- No event, chat-input or cutscene case: in a cutscene the bars go because the bar is empty *(inf: no event text writes
  helpwind or titlewin; not checked site by site)*; whether netstat's content hides in cutscenes is not traced.

### Text slots and menu titles (FUN_10217230 class, FUN_102178e0; FUN_10115380 / FUN_101152c0 / FUN_10115320)
- Group 0xd (file 55652) loaded beside group 0xe. Item strings: first = group 0xe id (help), second = group 0xd id
  (title), "-1" none; an empty item string falls back to the window header's (element 0).
- Shown slot: 3, else the highest non-empty of 2 > 1 > 0, separately for helpwind and titlewin.
- Slot 1: the focused window's cursor child: the main menu, the Items / Equipment windows (inventor header
  "3" / "2" = "Select an item." / "Items"; equip header "-1" / "20" "Equipment", items 243.. help), map0.
  Per-item overrides (+0x4c / +0x50) are not traced.
- Slot 0: the action menu (FUN_10127790): help = group 0xe by the command table (u16 at 0x103634fc + 12 * cmd);
  title = group 0xd 7 "Battle Mode" (engaged) / 6 "Ready Mode" (a FUN_101c26a0 target: conflict allegiances, not
  modelled) / 5 "Commands". Help 0x1b -> 0x1c and 0x1e -> 0x327 special cases not modelled.
- The main menu's "Commands" caption (menuwind child 15, comwin 16) is right already: type-1 parts are drawn at
  window + raw (x, y) = (0, 0) (FUN_101167b0), and sprite 16's own cell bounds start at (19, -3).
- Live: "Map" / "View map of current area." on the menu's Map item (live1_3, as images/27.png); "Commands" and
  the chat command's help with the action menu (live1_6).

From the research notes:
- Slot 1: help = the item's +0x4c override, else +0x40, else the header's part0 +0x3c / +0x28 (FUN_101152c0); title =
  +0x50, else +0x44, else part0 +0x40 / +0x2c (FUN_10115320); a focus loss (FUN_10117240) clears it. Slot 2 has about
  60 writers, e.g. the map base FUN_101e6ca0 on every draw (this +0xb4 to helpwind, +0xb8 to titlewin; -1 clears, 0
  leaves alone). Slot 3 is the notice ticker DAT_105657e4 (group 0x1a). Item strings resolve as atoi ->
  thunk_FUN_1014c660(0xe / 0xd, id); group 0xe is file 55651.
- menuwind items (help 0xe / title 0xd): 1 321 / 81 "Status", 2 322 / 20 "Equipment", 3 323 / 76 "Magic List", 4 324 /
  2 "Items", 5 325 / 68 "Abilities", 6 326 / 19 "Party", 7 327 / 10 "Trade", 8 328 / 0 "Search", 9 329 / 71
  "Linkshell", 10 816 / 170 "Synthesis", 11 331 / 1 "Region Info", 12 40 / 8 "Map".
- The compass's grid text is FUN_102165b0 -> FUN_101ee6e0 through FUN_101ee5d0, "(?-?)" with no map; the map's "(G-9)"
  (FUN_101f1a60) is drawn only when mapframe +0x100 != 6, the region index +0xf8 >= 0, titlewin is open and the player
  marker +0x98 exists.

### Target window gauge, HP colour, name plates (FUN_10149900 asm 0x10149976; 0x1009adbb; FUN_10082ec0)
- No entity-kind check: the gauge is hidden by actor +0x128 bit 3 or +0x130 bit 20. 0x00E with mask 0x04:
  u8 @0x22 bit 0 sets bit 20 and clears bit 3; else bit 3 = u8 @0x2B bit 0x20 (u32 @0x28 bit 29). 0x00D clears
  bit 3, so players always have a gauge. Bit 3 also hides the name plate (FUN_100ce4d0 gate 3).
- LSB sends m_flags at u32 @0x21 (u8 @0x22 bit 0 = flags 0x100) and namevis at @0x2B; its NPC data defaults
  (entity_flags 3, name_vis 0, e.g. Home Point #2, Cheval River) set neither, so on LSB NPCs show a gauge (live3c_1).
  Retail's server presumably sets one of them for ordinary NPCs *(inf)*; the client follows the decoded rule.
- HP colour (FUN_101f93e0): hpcol sprite 0 at >= 75 %, 1 >= 50, 2 >= 25, else 3 (strict <, 0-based), vertex 0 of
  cell 0. hpcol 0 is (127, 127, 127) = white, 1 (127, 127, 64) yellow. images/26.png's gauge is about 60 % full, so
  its yellow "658" is band 1, not full HP. The cell loader (FUN_1011adf0, asm 0x1011ae93) adds 1 to RGB below 0xff
  (now in screens::sprite_tint) and maps alpha 1..0xfe to min((a + 1) * 1.5, 255) (not applied anywhere yet).
- Name plates in events: nothing on the plate path (FUN_10080100 -> vtable +0x284 FUN_100ce4d0 -> FUN_100ce480 /
  FUN_100819d0 -> FUN_10084b20) reads DAT_1046df04, the event mode or the event camera; the task runner FUN_10074050
  has no gate either. In an event a plate goes exactly when the model is hidden (FUN_1008cdc0: (df04 | Mode) & 2
  for PCs, & 0x10 for others, unless taking part; then FUN_10091150 deletes the drawobj), which event::hidden already
  does. Participants (the player in most cutscenes) keep their plates. Op 0x38's 0x2000 is not read there. Other
  gates: first person, the +0x8ac invisible bit, +0x128 bit 3 (now done), drawobj state codes 1..4 / 0x54, model ids
  0xb22..0xb31, the /names-off command (DAT_1046ad64), +0xb2 hide bits. Not done: the state codes and model range.

### Map window (main menu item 12: FUN_1013b3f0 case 0xc -> FUN_101ee8f0 -> FUN_101f0af0 mode 0)
- Region table 0x10376010, 14-byte records until scale (+5) is 0: zone s16, sub-map key s8 (FUN_1017a2d0: the
  collision map id under the player, not decoded; key 0 used), map number, flags (low nibble file base, high nibble
  key-item base), scale, key item, file index s16, origin ox / oy s16. File (FUN_101ef690): idx + 0x14c0 / 0xd02f /
  0xd417 by the low nibble, else 0x1592 (m_000_00, "NO MAP"). Key item (FUN_101ee560): < 0 always, 0 none needed,
  else 0x180 / 0x73f / 0x8fd + ki, owned = bit (id & 31) of word id >> 5 (s2c 0x055 GetItemFlag[16] @4, table @0x84).
  Jugner (104): file 5317 (ROM/17/28), origin (-264, -256), key item 0x181 (unit test map::jugner_region).
- The map DAT is a menu DAT: one 2048 x 2048 DXT3 image and a sprite whose cell is the 512 x 512 map-pixel quad at
  the origin. Drawn at (origin - view) * zoom + 0.5, colour 0xa0404040 (ours 0.5 grey, alpha 1), alpha blended
  (FUN_101e6ca0). Not owned: the NO MAP image at (0, 0) and markers shifted by the origin (+0x6c).
- Zoom W / 512 x config 0x8a / 1000 (default 2000); W / 512 when no map is needed (then no marker and no map0, as
  decompiled). View: the player under (W * 200 / 512, H / 2) clamped to [base, base + max(0, 512 - W / zoom)]
  (FUN_101e7a60 / FUN_101e6110); retail animates that scroll, ours starts there *(inf)*.
- World to map (FUN_101ee650): px = ftol(x * |scale| / 5 + 0.5), py = -ftol(z * |scale| / 5 + 0.5).
- Player marker: keytops3 159 (table 0x10375f6c[2]), flags 0x9f (fade in, blink 6 alpha a tick), turned by the
  player's facing (the sprite points east; ours from our facing, retail's heading sign not decoded).
- "(%c-%d)" = ('A' + (px - ox - 16) / 32, 1 + (py - oy - 16) / 32) in fontshp at (titlewin x0, y1 + 3) = (16, 49)
  (FUN_101f1a60). helpwind slot 2 = the zone name (FUN_101c2090(zone, 1), group 0x14 file 55465); titlewin "Map"
  from map0's header "8" (slot 1).
- map0 (384, 48) right-anchored: Markers / Wide Scan / Change Map (keytops3 2 / 3 / 494), caption child 4 comwin 28
  "Map"; Up / Down along the links, Escape closes both. Offscreen t_map_owned.png / t_map_none.png vs images/32.png.
- Not done: the open / close fades, the recentring scroll, pan / zoom keys (input context 0x26, not traced), the
  sub-map key, Markers (mapv3) / Wide Scan / Change Map, other markers (party, POIs, .MRK files), the Mog House
  branch (myroom), the group 7 messages 97 / 98, the mouse.

### Numpad + and the chat log (FUN_10151550, FUN_1015ba60, FUN_1015ae20; fulllog FUN_10132e60 / FUN_10133890)
- Numpad + (DIK 0x4E, flag 0x80) and Ctrl / Alt + F are key functions 0x11 and 0x78 together; "=" / main "+"
  (DIK 0x0D) is not bound. 0x78 cycles logwindo -> buff -> none with SE "0013"; with a state set and nothing
  focused it only resets to 0 (so after Escape the next press does nothing). Not while typing, in events or with
  the full log open. 0x11 sends message 8 to the active menu (the full log's next tab).
- Focused, logwindo is held at config 0x0f lines (8, frame 134) every frame; Enter (message 5) opens the full
  log, Escape (6) unfocuses. The buff window (state 2) is not modelled.
- Full log: frame (16, 48, text width + 14, H - 64), 23 + (H - 448) / 16 rows (unit test logwin::full_log_keys),
  lines 16 px apart up from y1 - 4 (16 more while typing), the small log hidden meanwhile. Up / Down move the row,
  scrolling at its ends (Ctrl / Alt: scroll only), Left / Right a page older / newer, SE "0001"; Escape closes it
  and refocuses logwindo; an event closes it. Tabs (table 0x1032867c): fep sprites from (x0, y0 - 9), slot s
  unselected A[2s] / selected A[2s + 1], 30 px after an unselected one; the filter-8 tab only with config 0xb4
  (default 0 *(inf)*); filter 0 selected. The hand at (x0 + 3, row bottom - 15) *(inf)*.
- Not done: filters 1..8 (FUN_10125940 not decoded, so numpad + in the full log does nothing), charlnk on Enter
  (SE "0004" instead), the mouse wheel and scrollbar, ~100-line history (ours keeps 512 wrapped lines).
- Live (zone 230): numpad + holds 8 lines (live2_2), Enter opens the full log with the tabs (live2_4), Escape back
  to the focused log (live2_5), Escape, shrinking (live2_6), two presses: reset then focus (live2_7).
- Focus over an open window (user, 2026-10-25: + then Enter must expand the log while engaged): a window that takes
  the keys (main menu, item windows, action menu, confirm, config) takes the focus from the log when it opens, not
  while it stays open *(inf: the newest window has the focus)*; ours dropped the log's focus every frame the action
  menu was up, so engaged the log could never be focused. While the log has the focus the action menu and the main
  menu take no keys and draw no hand.

### Lock-on and target release (FUN_10151100, FUN_10151bb0, FUN_10152c70, FUN_10089d50 case 3, FUN_1001e030)
- Per frame, in events too: own death unlocks (FUN_10150e30). Our status leaving 1 for anything but 3 unlocks and
  keeps the target. The target goes at once, with the lock (no delay), when: its entity is gone; it is hidden
  (+0xb2 bit 1: server bits 14 / 15 or the event hide); it is attackable (+0x120 bit 13 = 0x00E @0x20 bit 0) and
  dead / despawning (status 3 / 2) or flagged off (u8 @0x2B bit 0x08, +0x130 bit 7, also sends "/attackoff"); or it
  is more than 50 away (FUN_10152ff0(50.0)). Engaged with no target, the lowest-index attackable, living actor we
  claimed (0x00E @0x2C) is targeted without a lock (FUN_101514a0). 0x058 with 0 does nothing.
- Unlock keeps the camera's eye and look: for 20 ticks the eye holds and the look eases 25 % a tick to the player's
  look point; then (look - eye) (d - 6) 0.012 a tick pulls it in, pushed out below 3. Ours: rest = the free camera
  distance (6 by default), handed back to the yaw / pitch orbit once settled or on manual input; the height hold and
  the wall-ray recovery are simplified to a ray from the look point *(inf)* (unit tests target::target_drop_rules,
  target::release_spring). Not checked live (the drives targeted an NPC and then the account was busy).
- Before: the target only went with the entity, and the lock never ended on a kill.

### Party TP (FUN_101f9560 / FUN_101f9750 -> FUN_101f9940)
- Config `party_tp` (default true, NOT retail: retail's config 0xae bit 0 defaults to 0) drives retail's path: TP
  right-aligned at (+0x30, +10), 0x80606060, 0x802060d0 from 1000, for party and alliance rows except trusts
  (FUN_101f8ee0: +0x7a and index >= 0x700). Nothing else in the row moves with the bit (HP at (+0x58, +1), MP at
  (+0x62, +10) party / (+0x68, +8) alliance). Offscreen t_tp.png. Only our row exists yet.

### "Downloading data ..." (menu chdummy mode 2, FUN_1022eca0 asm 0x1022eda8..0x1022eec3)
- One sprite with the text and beads baked in: keytops3 165 + (n >> 2) % 5 (the dimmed bead pair steps outside in,
  then none), n = draws since the open (FUN_1022e9d0 zeroes it), at (W - 234, H - 48 + 8 - min(2n, 8)) with y scale
  min(n / 4, 1), 0x80808080, no fade. +0x84 / +0x88 screen fractions are 0 *(inf: no other writer found)*.
- Opened in phases 6 (lobby to world), 8 and 7 (zone change, after the server's zone-change message; not on touching
  the zone line), closed in phase 10 step 3 after the zone load (FUN_100135c0). Ours: from world entry and
  NetEvent::Zoning to the end of the zone load; draws are taken at 30 a second *(inf)*; while it shows, only it
  is drawn and at full level (the HUD is not drawn under the black screen; a UI uniform cannot differ per pass in
  one submit). Offscreen t_dl10.png vs images/34.png (retail's capture is ~0.95 scale and a little greyer).
- Correction: the HUD details note "no in-game code shows a loading message ... zoning is a plain fade to black"
  is wrong.

### Open
- The 0x00E gauge / plate bits on LSB (above); the buff window; full-log filters; the map items and keys.
- A live check of the lock-on release after a kill, and of the indicator during a real zone change.

## Target window name (2026-10-22)

- The target window (object DAT_10578478, vtable 0x10334f18, draw FUN_101501a0; the old build's FUN_10149900) copies
  the actor's display name each frame (+0x214 when u16 +0x210 != 0, else +0x7c) and draws it with FUN_101c9fa0(W - 13,
  L + 5, T + 6, name, drawobj +0x78 = the name-plate colour, centre 1, split = no gauge drawn).
- FUN_101c9fa0: cut to 24 bytes; fit = FUN_101c96d0 (leading glyphs whose advances, width - 1 each, total <= max);
  fits and no ':' -> one line at y + 6 (centre). Else the break: after the first ':' before fit (unless right at it),
  else the last ' ', '-', '@', ''' or ':' scanning fit + 1 down to fit / 4, else fit. Split (no gauge): line 1, then the
  rest as its name at (x + 4, y + 12), max - 4 (centre off). Gauge: cut at the break when the rest fits in max - 4,
  else at fit; line 2 through FUN_101c9d50 (the ellipsis fit, old FUN_101c04c0) at (x + 4, y + 12), max - 4.
- "Door:Count's Manor" (fit 14 of 99): "Door:" / "Count's Mano..." with a gauge in NPC green (seen live), "Count's
  Manor" whole without one or in white.
- Pets (master found): pet name, then "(" master ")" on line 2. Event mode: an event string, colour +0x68, split 0.
  Not done: the pet line, the event mode.
- Names when 0x00E has none (asm 0x1009b666..0x1009b7b5, FUN_10093430): index >= 0x700 with mask 0x08 from @0x34;
  index < 0x400 with @0x34 == 0x01 the text at @0x35; else the zone list by full server id, else "NPC".

## Objects: no target gauge, no name plate (2026-10-22)

- The 0x00E look handler (jump table 0x1009ce88 on u8 @0x30 & 7; EBX = 1, EDI = 8 set at 0x1009c8fd) ORs EDI into
  actor +0x128 (bit 3) for SubKind 2 doors (0x1009cbc4), SubKind 3 / 4 elevators and ships (0x1009cd26) and SubKind 0
  model ids 0x32..0x3b, 0x32e..0x331, 0x3c0..0x3c9, 0x737..0x746, 0x974..0x97d, 0x9ba..0x9c3 (0x1009ca3c..0x1009caff).
  Bit 3 hides the target gauge (FUN_101501a0: +0x128 bit 3 or +0x130 bit 20) and the name plate (FUN_100ce4d0), so the
  target name wraps in split mode. Nothing in this path clears it.
- Ours: Entity.object (sticky), forcing no_gauge / no_plate. The earlier note that stub-model NPCs (50 / 52) show a
  plate while targeted is ours, not retail's: they have none.

## Clock grid position and map sub-keys (2026-10-23)

From the grid spec (scratchpad gridpos/SPEC.md; current [2019] addresses there).
- FUN_102201f0: "%d:%02d  %s" (two spaces) at the time's place; the suffix (FUN_10220350) is cached and rebuilt
  when its countdown drops below 0, then every 31 ticks (DAT_10385ed0 = 30); opening the compass clears it.
- FUN_101f7600(1): "" with no player or with zone flag 0x100 (0x00A LoginState 1, 4, 5); "(?-?)" with no record
  for exactly (ZoneNo, sub-key) or one needing no map (key item byte 0, 0x180); else "(%c-%d)" from the map pixel
  (Region::px, origin, 16 / 32 cells). No key-item check: unowned maps show the grid.
- Sub-key, FUN_101811d0: a vertical ray from y - 0.51 10 down, else from y + 0.51 15 up; the hit face's MZB object
  flags @0xa4 give ((f >> 26) & 3) << 3 | ((f >> 3) & 7) (collision +0x34154). Checked: Pso'Xja keys 1..16 with no
  key-0 record, Palborough Mines 1..3, Jugner 0. The region table's key is this (the old "not decoded" note is wrong).
- /clock (text command 0x3c) toggles the time line: not done.
- Ours: Ground::map_key, map::Region::find_key / here, map::grid_text, hudtop's cached suffix. The map window and
  overlay now open the record under the player (else key 0), so the 40 zones without a key-0 record open a map and
  multi-floor zones show the floor you are on.
- `<pos>` (FUN_10076ff0 type 0xe) calls FUN_101f7600(1) at expansion time, not the compass's cached suffix. Ours
  read hudtop's cache, empty with the compass closed or in the modern UI, so the tag stayed literal (fixed 2026-11-12).

## Name colours: the rule (2026-10-23)

From scratchpad ncol/SPEC.md (FUN_1008db40; 0x00D FUN_10099ae0, 0x067 FUN_1009cee0, 0x037 FUN_1009d0f0 decompiled
there). In order: event op 0xae override (+0x1d8 < 0x17); SubKind 2..4 -> 4; applied status 2 / 3 -> 9 grey; PCs on
a team (allegiance 2..99 but not 0x28..0x2b) team colours 0x12..0x16, party members cyan; GM level 3..7 (@0x23 & 7) ->
0x0c..0x10; the monster flag (or PvP allegiance 8 / 9) with a claimer: a player's pet cyan, claimer in our party 6
red, in another alliance party (c6 >> 1) + (c7 >> 1), else 7 magenta (red with our +0x18c shared-claim flag); anyone
in our party but us 1 cyan; yell flag (0x00E: LSB CallForHelp) 8; LFG / LFG master / auto-party 2; anonymous 3; PCs
and allegiance-1 actors without the charm flag 0 white; no charm flag (@0x27 bit 3): 5 monster, else 4 NPC; charm +
@0x28 bit 6 or @0x2B bit 1: cyan only for a trust (@0x28 bit 0) whose owner index (0x067 type 3, +0x2a4) is ours,
else 4; otherwise (a player's pet) 1 cyan. Pugils came out green because @0x25 (hitbox 23 -> 0x17) has bit 3 clear;
LSB trusts keep @0x25 = 0x08 and their owner in @0x2C, so ours read as "claimed by us" (red).
- Ours: the monster flag from @0x20 bit 0 everywhere (auto lock-on, Enter, F8, the action menu); the rule above
  without the override, PvP teams / ballista, the charmed pet's master and the shared-claim flag.

## Door target arrow (2026-10-23, corrects "Door target arrow at the door part's origin")

- The arrow's screen point is the target actor's vtable +0x27c (FUN_10159d40 from FUN_10150090); for an XiDoorActor
  (vtable 0x1032fd58) that is FUN_100ac390: its position (+0x1bc, the 0x00E position) projected, with no lift and no
  part matrix. FUN_100acab0 (attach point k = door part k's origin, 4 = the position) serves effects, not the arrow.

## Cast bar (2026-10-23)

- "menu    casttime" (128x24, frames 58 "Casting Time"; layout (16, 94), drawn at (16, 47) unless gaugewin is open,
  FUN_1012c0f0): opened by our 0x028 category 8 with cmd_arg "ca??" (FUN_1022b3d0, spell = the result's value) for the
  spell's cast byte x 20 ticks (Cure 8: 160 ticks, LSB casts it in 2 s); any other category 8 ("sp??", an interrupt)
  closes it (FUN_1022b420). Draw FUN_1012bf60: windowps 38 / 97 gauge at (+8, +9) by the fraction done, "%d" right-
  aligned at +0x6a and '%' at +0x70, y + 7, sprite font. Not done: Chainspell (status 48) skipping it, items (mode 1,
  item +0x26 x 20), the event mode 4, gaugewin.

## K.O. window (2026-10-23)

From scratchpad ko/SPEC.md. FUN_10096c90 mode 1 opens "menu    dead" (FUN_1012e0c0) on the first frame our applied
status is 2 / 3, after closing every window FUN_1015f3e0(0x800) closes (main menu, items, config, ...; the logs, bars,
party, map stay). Deadline = end - 360 s, end = dc2 when ahead of now else now + dc1 / 60 (0x037 @0x3C / @0x40, only
with dc1 > 0; 0x00A DeadCounter @0xA4: now + it / 60). The window: framesus 65 ("Time Left:" baked), 144 x 44 by
FUN_1011ad50 (non-Japanese: the frame sprite's bounds), child 1 windowps 254 "Back to Home Point" with the hand; the
time "%d:%02d" (minutes unwrapped) at (+75, +6) in the sprite font, 0x80808080; help 0xe 0xf1, title 0xd 0x39 "K.O."
from child 1's strings. Enter / click: comyn 0xe 0x46 "Return to Home Point?", default No; Yes sets +0x24 and the state
machine sends 0x01A 0x0B, again every 600 ticks while dead; the deadline passing does the same and closes the window.
Escape is not taken (the log shrinks). Alive again: all of it goes. Not done: raise / tractor offers (s2c 0x0F9 ->
resynus / comyn 0x60, 0x01A 0x0D / 0x13), camp mode, mp_dead.

## Map window: pan, zoom, fades, event maps (2026-10-23)

Full spec: scratchpad mapwin/SPEC.md of that session (current-build addresses; the "Map window" section above uses
2019 ones: base draw FUN_101eebd0 [101e6ca0], open FUN_101f7810 [101ee8f0], core open FUN_101f9a50 [101f0af0], base
update FUN_101ef0a0 [101e7170]). Done so far:
- Zoom: fit = W / 512, range [fit, 4 fit]. Base zoom mode 0 = fit x config 0x8a / 1000 (default 2000), mode 1 = 1.75
  fit (0x1033a910), others fit; a no-map record always fit. Closing writes config 0x8a = zoom x 1000 / fit whatever
  the mode (FUN_101fa420). Keys (context 0x26, mask 4): 0xa4 / 0xa5 (PageUp / PageDown, Num9 / Num3, Ctrl / Alt + . / ,)
  and the compact I / K stick (axis 0x7c) 0.04 a tick, doubled with 0x9a (LAlt); 0x7d (Num5, Ctrl / Alt + V) or both
  held eases back to the base zoom (a fifth a frame, done under 0.003). FUN_101ede30 keeps the map pixel under the
  cursor point (W x 200 / 512, H / 2). No mouse-wheel zoom in retail.
- Scroll: axes 0x79 / 0x7a (Num6 / Num4, Num2 / Num8, compact W / A / S / D; FUN_10122e30) x 15 x ticks / 2, doubled
  with 0x9a; arrows never scroll. Under 2 px a retail frame is dead (ours judges that per 2-tick frame, so it works at
  any frame rate). 0x7e (Num*) eases back to the player. Bounds FUN_101ee040: view in [base, base + (512 zoom - W) /
  zoom]. The left-drag joystick (W / 21 from the press point) is not done.
- Open: view = player pixel - cursor point (screen pixels from map pixels, as decompiled), clamped, then the scroll-to
  (FUN_101ef990: each 2-tick frame the view moves (target - point) / zoom map pixels, halved over 2 x zoom; one exact
  step once it moves under sqrt(0.8)). Fade level 0x80 -> 0 at 8 a frame; the image alpha min(0xff - level, 0xa0); the
  player arrow and the grid text only at level 0. The arrow's pixel and heading are taken at open only.
- Close (slot 20, FUN_101ee580): map0 and the other sub-windows go at once, the image fades to 0xff at 0x10 a frame,
  the window goes when that ends or after 3 s; then the close callback reopens the main menu (LAB_101faff0).
- /map (command 0x4f, FUN_1007d2c0): group 7 0x44 in a room (zone flag 0x100), nothing when already open, else mode 0.
  No record: group 7 0x62 "There is no map for this area." (FUN_101f86b0).
- Event maps: 0x89 (zone val@1, key -1), 0x8d (key val@3), 0xc8 (arrow with val@5) open modes 1 / 2 (zone <= -100) /
  3 (zone < 0), reopened only for another map; no map0, Escape does nothing; illustrations take no keys. A negative
  key is the one under the player in that zone, else 0 *(inf)*. Without the arrow the view starts at the image base
  *(inf)*. 0x8a closes (fade-out; op 0xb4 0x15 waits through it). Op 0xb4 sub 0x14 (x, y, zoom factor, speed, flags,
  each x 0.001; FUN_101fb070 / FUN_101edee0): zoom = zf x base, view centred on (x, y) unclamped, t += ticks x speed x
  0.005 (mode 1 linear, 2 x (1 - t + 0.02), 3 x (t + 0.02)); speed 0 jumps; flag 0x80 shows at once; the keys, fade
  and closing stop.
- Live (Lnxcsfix, Southern San d'Oria): /map eases to the player in about 2 s, Escape fades out and returns. Keys
  not driven live (scripted keys are one-frame taps).
- Left: markers (mapv3 / mapv2, the .MRK file, sets 0..3), party dots (c2s 0x0D2 / s2c 0x0A0), Change Map, Wide
  Scan, event marker ops 0x8b / 0xb8 / 0xa8 / 0xb9 drawing, the no-key-item chat line (group 10 id 7).
- Markers (mapv3 / mapv2, spec 5 / 7): the .MRK file (client/mapmark.rs; USER/<id>/M%03d%02d.MRK, "KMIX", CRC-32 of
  the 0x1b8 data bytes, 2 sets x 10 records {x, y s16, name[16], valid u8, pad}; the old name M%03d%02d_%08d.MRK with
  magic @0, CRC @8, data @0x10 is read and removed on save) loads at open and saves on close when changed. map0's
  Markers opens mapv3 (rows: icon table 0x10382178 at (16, 5 + 16 i), name at (0x1f, 7 + 16 i); font 0x44 taken as
  fontshp *(inf)*); Left / Right step the set skipping empty ones (FUN_101fad70); Enter on set 0 opens mapv2 (View /
  Place-Remove / Rename; its place beside the row is inferred), set 1 scrolls to the marker, sets 2 / 3 show only that
  member's label and scroll. Place: cursor mode (axes 0x9d / 0x9e numpad and stick, speed 8, the cursor box, overflow
  scrolls), Enter puts the marker under the cursor and opens the 15-character name entry (Enter keeps, Escape
  discards). Markers of the shown set fade in 6 a tick while mapv3 is open, the rest fade out; labels (colour 2,
  0x606070 x alpha) at (+16, +1). Sets 2 / 3: party then alliance members here with a model on the same sub-map, from
  the actors (FUN_101f7db0); the c2s 0x0D2 / s2c 0x0A0 positions are not done. Mode 1 event maps open mapv3 on set 1.
- Event marker ops (FUN_100b9490 0x8b, FUN_100b9600 0xb8, FUN_100b9780 0xa8, FUN_100b9820 0xb9; DAT_104896e6 = an
  event map is open): with one open, FUN_100b2570(1, zone, key) reopens it if needed, the slot is set (FUN_101f8d50 at
  world x / z x 0.001 through the region) and scrolled to (FUN_101f8de0), named (FUN_101f8e30); without one, a mode-4
  load of the file, the change, then FUN_100b2a60 closes and saves. 0xa8 / 0xb9 sub 0 the same way, sub 1 only on the
  loaded data. 0x8b and 0xa8 pass key -1.
- Live (Lnxcsfix): /map, Markers, slot 1, Place, Enter, "Westgate": the marker drew and USER/5/M23000.MRK held it.

## Wide Scan leftovers: the busy strip, the call-for-help pointer, `<ht>`, scanlist paging (2026-10-23)

- helpwind busy strip (text object at window +0x20, bits +0x64; set FUN_10221270, clear FUN_10221300, draw
  FUN_102214d0, tick FUN_102213e0): while any bit is set the help text and its marquee are replaced by keytops3
  165..169 (table 0x10385fcc, 8 ticks a frame, looping; each set restarts at 165), centred in the text box (x = box
  centre - half the widest frame - the frame's x0, y = y0 + 8), 0x80808080, unfaded. It is the "Downloading data ..."
  strip. FUN_10221740 counts a busy bar as active (the bars stay up; inferred from the caller testing AL).
  - Bits: 0x80 Wide Scan (set by FUN_101fb7d0 after c2s 0x0F4 or the 0x0F6 sent in its place; cleared by the 0x0F6
    list end, a 30 s timer, scanlist closing), 4 party positions (c2s 0x0D2; cleared by every s2c 0x0A0 and the map
    closing), 0x40 "menu    level" after c2s 0x061, 2 after c2s 0x05A (inf: region info), 0x10 message windows, 8 /
    1 list windows (not identified). Ours: 0x80 and 4 (Scan::busy / party_busy). +0x68 / +0x6c are separate
    right-aligned indicators from session flags (not done).
- FUN_1021f030 (the compass's untracked pointer and `<ht>`): over all actors, those with a model (+0xa0), the monster
  flag (+0x120 bit 13), the call-for-help flag (+0x127 bit 0: 0x00E u32 @0x20 bit 13, our marks.yell) and not dead
  (+0x170 not 2 / 3); the nearest by horizontal distance (first match, then strictly nearer); 0.0 = none. No range,
  claim or party test.
  - Compass (FUN_102203b0 tail), only when not tracking: the same kaipage arrow as tracking in 0x80802020, the name
    (zone NPC list by index) at (cx + 36, cy + 26) in ncol entry 8; nothing when none qualifies. Both arrows and names
    use fixed colours, not the disk's open alpha (ours faded them before).
  - `<ht>`: in text (FUN_10076ff0 type 0x16, where `<t>` expands) the NPC-list name; as a command target
    (FUN_1007a1c0) that actor, else the generic unresolved-tag path.
- scanlist paging (list base FUN_101f6c70 messages 3 / 4; the base sets +0x47 = 1, so plain Right / Left page): a
  page of 10 with the cursor row kept; at the last page Right puts the cursor on the last row, at the first page Left on
  the first; SE 0001 when something moved.
- Done later: mapscan's disabled look for untrackable rows (keytops3 300 at 0x30808080, with the cursor 0x40402810 at
  (+1, +1); FUN_101177d0's rule) and map0 child 2's cursor highlight (keytops3 20 at (+1, +1) in 0x80805020).
- Checked offscreen: `topbar-shot --window busy` draws the strip. Not seen live: the call-for-help pointer, `<ht>`,
  the paging (paging and the strip seen later, see Recycle Bin).

## Party-list cursor: `<stpt>` / `<stal>` (2026-10-23; spec: scratchpad stpt/SPEC.md of that session)

- FUN_10076ab0 modes 6 / 7 call FUN_10202d30(LAB_10077a20, .., 2 / 3), not the 3D prompt: a cursor on the party
  window's slots (DAT_106643e0) below a count of 6 (`<stpt>`) or 18 (`<stal>`, through raid1 / raid2), no candidate
  filter, the world target and lock untouched, nothing refused (slot 0 = us always exists). Opens on the current
  target's slot when below the count, else on us; then one preview run of the line gives the hand its range.
- Keys (FUN_102036f0 via the window events; its window is raised and takes them): Down / Up the next / previous used
  slot, wrapping (FUN_10203570 / FUN_10203630; the fellow row -1 between is not modelled), SE 0001; Left / Right
  nothing; Enter SE 0002, the line with the slot's id (or quoted roster name for flag 0x08), then closed; Escape SE
  0003, a macro line stops the macro. F-keys / Tab still change the world target (the lock is bypassed). A slot that
  empties steps the cursor back (FUN_10203c80).
- The hand (FUN_10202110 -> FUN_102022b0): the window's kind-6 cursor ref `anc     anc2s` (6 frames, half size) at the
  row child's top-left; tint from base 0xa04040d0 by the range (red 0xe0d04040 past range + 0.5 or at 25, yellow
  0xe0d0d040 past range - 0.5), the pick flashing unless red. With no cursor, the current target's slot gets the hand
  in 0x80808080 (so targeting a party member, or a 3D prompt's pick, marks their row). No second world arrow.
- "Sub-target up" (T+0x59 || T+0xc4) gates: typed lines need flag 0x02, macros wait, Ctrl / Alt list shortcuts, the
  lock bypass. Ours: target::sub_up.
- Not done: the hand on raid1 / raid2 rows (we do not draw those windows yet), the fellow row, the mouse.
- Live (Lnxcsfix, solo): F1 put the white hand on our row; `/ta <stpt>` + Enter targeted us (0x5); `/ma Cure <stpt>`
  showed the blue hand and sent `/ma Cure 5`.

- List cursor memory (FUN_10221b90; magic +0x74 / +0x98 + 4 x type for list / cast mode, abilities +0x70 + 4 x type,
  written by the close hooks FUN_1022c990 / FUN_102243d0): the list reopens on the remembered row (scrolled into
  view: inferred). Ours records it as the cursor moves. Live: Ctrl+M, three rows down, Escape, Ctrl+M: back on the
  fourth row; the Manual order from the earlier session came back from mix.dat (written at logout). (2026-11-03) The
  modern list's kit keys and the mouse moved the cursor without recording it, so the list reopened on its first row;
  the row is now also kept on Enter and Escape, as the close hooks keep it. Live (modern, Lnxcsfix): Abilities, Job
  Abilities, two rows down, Escape, Abilities, Job Abilities: back on Provoke.

- The item count (FUN_101cb590, from the main list\x27s update FUN_101f2740 tail and the bank\x27s FUN_101dcb40): while an
  item list is focused, titlewin\x27s right edge shows "items/size": "/" at (x1 - 0x16, y0 + 8), the count
  right-aligned at (x1 - 0x13, y0 + 4), the size (ItemNum - 1) right-aligned at (x1 - 1, y1 - 0x10), 0x80808080
  (Japanese: x1 - 0x1c / 0x1e / 6). Retail takes temporary items and a few table counts off the main list\x27s count
  (not traced); ours counts the rows. Live: "11/30" in Items, "0/80" in the Mog Case.

- s2c 0x067 kind 2 (@4 = 2, char sync; LSB packets/char_sync.cpp): @8 the character id, @0x20 the owner of the Mog
  House being visited (own client only; 0 = none / ours: FUN_100f9600 / FUN_101cc0a0), @0x24 open to visitors,
  @0x25 main job level, @0x27 bit 0 the 2F / Safe 2 flag (the owner\x27s when visiting: FUN_100f97a0). Parsed now
  (World.mh_owner / mh_floors): /bank2 opens Safe 2 when set (else group 7 0xa8), itmstora / the Alt cycle offer
  Safe 2, FUN_101dae10 refuses with 0xbc while visiting, and the Mog House door menu takes its 2F and owner tests
  from it (myroom::OWNER and the "2F off" placeholder are gone).

- Storage colour rule 4 now: the lobby reply\x27s feature bits (u32 @0x24, World.features) 0x04 << (c - 0xb) gate
  Wardrobe 3..8; without the bit every row of that view is grey. Live: /wardrobe3 with LSB defaults left a dagger
  white (gear) and the rest grey.

- The window registry (records 0x2c apart from "menu    menuwind", flags u32 @0x24) was keyed with retail\x27s space
  padding, so a lookup by a short layout name ("menu    raid1") missed and read flags 0. Keys and lookups are
  normalised now (trimmed, lower case). No visible change yet: the short names with flag 8 (no open zoom: inline,
  fep, cnttime, quest01, guide01) are not drawn through the gate.

## Alliance windows: "menu    raid1" / "menu    raid2" (2026-10-23; spec: scratchpad raid/SPEC.md of that session)

- Handlers DAT_106643ac / DAT_106643b0 (vtables 0x1033b028 / 0x1033afd8), draws FUN_10204660 / FUN_10204770, rows
  FUN_10202720 (2019: FUN_101f9750). raid1 = window slots 6..11 (the first other party met in roster order), raid2
  = 12..17 (FUN_10202b80, as our party::Slots). Layouts 112x100, places (384, 48) / (384, 150) anchored right and
  bottom: (W - 128, H - 400) / (W - 128, H - 298); six row children at (3, 4 + 16 (k - 1)), 106x14; frame framesus
  16 (only the style frame shows). Always six rows (no layout swap); empty rows blank. Registry flags 3 (they zoom
  open; no stacking flags).
- FUN_10203c80: shown while their party exists and none of the windows with registry word +0x2a bit 0x01 / 0x80 is
  up (main / social menu, magic / ability lists, map, config, party menus, auction, search, ...), nor the equipment
  window, the macro palettes, an event holding the player (FUN_10087070(1)) or text-input +0xf100 (inf: the
  auto-translate list); a party-menu member pick keeps them. Closing them turns the party-list cursor off without its
  callback. Ours maps that to world.menu / win / config / map / magic / ability / palette / event (inferred).
- Rows (FUN_10202720): in zone the HP gauge (windowps 38 / 97, eased) at (+26, +7), the name (fontshp, 8-character
  ellipsis) at the row, HP right-aligned (+88, +1) in the HP colour, MP right-aligned (+104, +8); TP (+48, +10) with
  config 0xae, not for trusts; no MP gauge. Out of zone the name alone in 0x80606060 (no "(zone)" text, unlike the
  party rows). Marks as on the party rows (FUN_10201ff0; the quartermaster 433 / level-sync 493 marks are not done
  on either). The hand (anc2s) on these rows as on the party window: passive grey for an alliance-member target,
  range-tinted under `<stal>`.
- Not done: the lot column and the lnowin shift (FUN_10202440, FUN_1013f1c0: no loot window yet). Not testable live
  with lnxtest01 (three characters, one session); checked offscreen: `FFXI_UISHOT_MEMBERS=6 FFXI_UISHOT_ALLIANCE=6,4
  ui-shot`.

- Refusal lines (table 0x103763b0, 4-byte entries {group 7 id, 3, 0, mode}, indices 0..0x23, printed by
  FUN_10129d90(index)): the target failures are indices, so the magic list\x27s "no target" is 0x16 -> group 7 0x5a
  "You must specify a valid target for that spell." and the ability / ranged one 0x1b -> 0x5d (ours printed group 7
  0x16 / 0x1b, lobby errors). Chat mode per line: 0x7a for 0x56..0x5f, 0xb5, 0xb7, 0xbd, 0xbf; 0x7b for the status
  lines and the rest (textcmd::refusal_mode, both refuse helpers).
- subwindo modes 2 / 10 (FUN_1014fc20): "Next" sits on the second line (+0x1a) with the first empty.

## Name plates under the screen fade (2026-10-23)

- Frame order in FUN_10010d20 (30261006_0): the scene target is bound (FUN_1000a800, 0x10011b50); every scheduler
  task runs into it (FUN_10074c30, 0x10011ca2): the actor draw at priority 6, then CXiActorNameDraw (FUN_100817f0,
  vtable 0x10329c18, priority 0xc), which draws the plates at once (DrawPrimitiveUP, no deferred queue); the op 0x10
  crossfade and the op 0x72 flash also go into the target. Then the back buffer (FUN_1000a1d0, 0x100126a1), the
  target copied with the op 0x0f colour as MODULATE2X (FUN_1000c0b0, 0x10012745), then the 2D windows (FUN_101604b0
  .. FUN_10160650; the target arrow is a window too *(inf)*), then the op 0x51 level over everything (FUN_1000a820,
  0x100129ea). The fade colours are stored by the scheduler tasks (renderer +0x338 / +0x334 / +0x328) and copied to
  the draw copies at the frame end, so they apply one frame late.
- So op 0x0f darkens the plates but not the windows. Ours draws plates in the HUD batch after ScreenFx; their colour
  is now scaled by the same multiply (and the zoning fade), which equals retail for an alpha-blended plate *(inf:
  up to the clamp of MODULATE4X)*. Seen before: a "Moogle" plate bright over the fdo1 black in the AMK cutscene.
- Not done: op 0x51 multiplies the scene too in retail (ours only the 2D layer); the one-frame delay.
- The modern plates' badges and master stars take the same multiply (2026-10-28): drawn white, the new-adventurer "?"
  stayed bright over an opening's fade to black (Port Bastok) while the name went dark.
- MODLOG's FUN_10080100 / FUN_10084b20 / FUN_100ce4d0 / FUN_1005f630 names are the 2019 build's.
- Also live 2026-10-23: talking to the Mog House moogle with AMK on starts LSB's AMK mission 1 cutscene (event
  30023); it played to its end, and talking again opened myroom through s2c 0x02E.

## Status icons: "menu    buff" (2026-10-24)

Class, life time, files and draw detail at the end of this entry.
- Its window (object DAT_106671b8, registry A 0x93 / B 0x00400015): open in the field, out of battle, engaged and
  in events, closed on zoning / logout; not tied to gaugewin. Cells = the layout's children (142 + 2 + 26 (k % 9),
  48 + 2 + 26 (k / 9)), 24x24, up to 32 icons; the window's 240x4 line is not drawn (the user's retail shows none).
- s2c 0x037: icon i = hi << 8 | lo from u8 @4 + i and 2 bits each @0x4C (none: lo 0xff with hi 0). s2c 0x063 sub 9:
  u16 ids @8, u32 end times @0x48 = (remaining + Vana'diel timestamp) x 60, wrapping; 0x7fffffff no timer; used only
  where the id matches the 0x037 id at that index. rem = (i32)(end - now x 60 + 59) / 60.
- Status info files: language slot 0x3a (English 87, 32x32, drawn x0.75) / 0x3b (39557, 16x16, x1.5) by config 0x99
  bit 2 (slots in current numbering: dat::msg::current_slot_file); 640 entries of 0x1800: the first 0x1fc masked
  (FUN_1021e870), byte @2 cancellable, @3 0xff never timed, string table @4 = the description; the icon @0x284 (32 bpp
  BGRA bottom-up; the size field @0x280 is not read). xiPrime replaces file 87 whole (its alpha runs 0..255).
- Icon at cell + 1; in its last 15 s it dims to rgb 0x40..0x80 on a 40-tick triangle (+0x288). Label (config 0xc3):
  "%dh" from an hour (at most 99h), "%dm" from a minute, seconds below, none at 5 s or less; fontshp x0.85 centred
  at (cell x + 14, y + 20), 0x80808080 (FUN_101c97b0).
- Live: Haste "21" (dimming at 12), Protect "1m", Regen "9m" beside each other at (142, 48).
- Not done yet: Num+ focus (cursor, name / description, Enter cancels with c2s 0x0F1), the party member icons (0x076).

From the research notes:
- Class vtable 0x1033c218 (ctor FUN_102278b0, 26 slots): [4] draw FUN_10221f50 (the paged list base: the icon callback
  LAB_10227f70 and the label callback LAB_10228080 per item, then the cursor unless blurred); [6] messages
  FUN_10227ab0 (5 cancels; the rest FUN_10222150 with step 9); [19] cursor moved FUN_10227ea0 -> FUN_10227ed0 (help
  and title slot 2 cleared); [21] open FUN_10227970 (36 visible, 9 columns, blurred, window +0x69 = 0: no scroll bar;
  the hand scaled 0.74 and offset (-5, -5); opens the party icon object); [22] close FUN_10227a20; [23] focus
  FUN_10227a60; [24] per frame FUN_10227bf0; [25] FUN_10227e90 -> the party icons' draw.
- Life time by the registry broadcast FUN_1015f3e0: 0x4 (in the field, game state 0x60) opens every A & 0x80 window
  unfocused (buff, logwindo, partywin, helpwind, titlewin, netstat); 0x8 (zoning / logout, inf) closes those without A
  0x100; 0x200 (state 0x40) closes those without B 0x8; 0x800 (event start) keeps it (B bit 2); battle neither opens
  nor closes it. No region bits in A: it never stacks on another window *(inf)*.
- Layout (39542): the window (142, 48) 240 x 4 with refs "menu    buff" 0 and "anc     anc_equi"; children 1..36 24 x
  24 at (2 + 26 (k % 9), 2 + 26 (k / 9)), each with sprite 1 "menu    corner" (not drawn by the list code; inf: the
  focused cursor box). Library sprite 0 = hfr1 240 x 4 at (0, 28)..(240, 32), colour (128, 128, 128, 97), additive;
  whether the window drawer draws that line was not traced (open: compare with a retail screenshot).
- Per frame (FUN_10227bf0): a change of config 0x99 bit 2 reopens the reader on slot {0x3b, 0x3a}[+0x65] (FUN_10227f40
  -> FUN_10227280); ids 0xffff and 0 (KO) are skipped and the rest compacted; cache slots of ids that left are freed;
  a count change clears the bars (FUN_10227ed0); count 0 while focused gives the focus up (FUN_10157620). The blink:
  +0x28c counts down from 40.0 by the frame ticks (FUN_10014cf0, at least 1), +0x288 = (t <= 20 ? t : 40 - t) x 0.05
  (ours advances by real 60 Hz ticks).
- The 0x037 list is DAT_10485a30 (32 x u16, reset to 0xffff by FUN_10093720; handler FUN_1009d0f0). 0x063 sub 9
  (handler 0x10099270, case 9 at 0x1009939c) copies 0xc0 bytes to 0x10485904 (ids) / 0x10485944 (ends) and sets
  DAT_10485824 |= 0x10, never cleared (FUN_10099230). LSB sends 0x037 and 0x063 together from the same set, so the
  indexes line up; unused slots carry id 0xff.
- Files: slot 0x3a English 87 (ROM/119/57.DAT, "sts_iconstNN_32"), 0x3b 39557 (ROM/287/81.DAT, "sts_iconstNN"), the
  names slot 0x5c (55732 = 55725, loaded whole into DAT_106671b4 by FUN_102271d0). Loader FUN_102272b0 ->
  FUN_10227140. The image @0x284: flag byte 0x91, name[16], BITMAPINFOHEADER (32 bpp), BGRA bottom-up, alpha 0 / 0x80;
  4153 bytes at 32 x 32, 1081 at 16 x 16; retail ignores the size field @0x280 (FUN_10026890 -> FUN_1001d940). Retail
  caches 32 icon textures and draws an icon only once its read has finished.
- Draw: FUN_10026ad0; while scaled, MIN / MAG linear and D3DRS_ALPHAREF 0x60, positions -0.5 px (DAT_10329a08). The
  pulse colour c = 0x40 + trunc(64 x phase). Label: rem capped at 356400 (99 h); formats 0x1038627c "%dh", 0x10386278
  "%dm", 0x10352ff0 "%d"; font 0 = "font    fontshp" (DAT_10662e50[0]), advance (w - 1) x 0.85, start x = x + 14 -
  width x 0.85 / 2 (FUN_101c9550's width), glyphs at truncated pen positions; the colour fixed.
- Open: the 240 x 4 line and the per-cell corner sprite against a retail screenshot; whether retail hides the window
  in cutscenes by other means (the registry keeps it in events).

## Status icons: Num+ focus and cancelling (2026-10-24)

- Num+ (key 0x78) cycles logwindo -> buff -> none; the buff step is skipped (and given up) with no icons.
- Focused (FUN_10227970 / FUN_10227bf0): the hand scaled 0.74 at the cell's cursor point - (5, 5); Left / Right one
  icon, Up / Down a row (SE 0001); title slot 2 = the status name (file 55725 field 0; each word capitalised,
  inferred for FUN_102588c0(2)), help slot 2 = the entry's description; Escape does nothing.
- Enter (FUN_10227eb0) on a cancellable entry (byte @2): c2s 0x0F1 {u16 id} and the icon goes at once.
- Live: Haste and Regen up, the bars read "Regen" / "HP are gradually restored.", Enter on Haste cancelled it.
- Not done: the party member icons (s2c 0x076, config 0xc2).

## Status icons: party members (2026-10-24)

- s2c 0x076 (FUN_10098f70 / FUN_10098f90): 5 x {u32 UniqueNo, u16 ActIndex, pad, u64 bits, u8 icons[32]}; icon i =
  (hi << 8 | lo) & 0x3ff with hi = 2 bits from the u64, none when lo 0xff with hi 0; LSB sends members in our zone,
  not us.
- The party icon object (DAT_106671bc, draw FUN_10228440, config 0xc2), only while the buff window is up: the target
  window's target when it is a party member other than us (name in "< >"), else the party cursor's member; icons 8 a
  row at 14 px (24 x 0.6) from (log x + 200, log y - 8 - rows x 14), above the party window instead when x + 144
  reaches it; the name 16 above in fontshp, 0x80808080 in our zone, else 0x80404040 (FUN_10202cc0, inferred).
- Untested live (needs two characters in a party).

## Party rows for members in other zones (2026-10-24)

- In our zone (FUN_10202cc0, also FUN_10202530 / FUN_10202720 / FUN_102033c0): the slot used, record zone (+0x2e) ==
  ours (G+0x3c350) and marker (+0x30) == 0. 0x0C8 writes zone and marker together when the zone is new or changed;
  0x0DD sets the marker to its ZoneNo (@0x20); 0x0E2 sets the zone and clears the marker; 0x0DF touches neither; a
  0x0DD / 0x0E2 with an empty name is dropped whole. LSB's 0x0DD for a member elsewhere carries ZoneNo only (HP, MP,
  TP, ActIndex and jobs 0).
- Party window away row: the name in 0x80606060 and "(%s)" (0x10382120) with the short area name (FUN_101cbc10,
  group 4) right-aligned in fontshp at (+0x69, +0xb), no gauges; alliance rows: the grey name only. The gauges ease
  only for rows in our zone. The party status-icon name turns 0x80404040 by the same test.
- Fixed: our text pass counted rows per text kind, so after an away row every row showed the previous member's name
  and HP; the slots now carry their row. The party cursor's hand on an away member keeps the base tint 0xa04040d0
  and flashes nothing (it matched entities by a stale ActIndex).
- LSB bots teleport to their leader at once (modules/bots/bot_ai.cpp), so an away row needs a bot leader. Live:
  Gavrel (leader) and Korrin in Southern San d'Oria, Lnxtest in West Ronfaure: "Gavrel (SSandOria)", "Korrin
  (SSandOria)" grey, the leader dot on Gavrel.

From the research notes:
- Roster records (0x70 bytes) at G+0x57d8; the party window's slot table DAT_10663ad8 holds 18 x 0x7c with slot +4 + x
  = record +x: rec+2 name, +0x14 UniqueNo, +0x18 ActIndex, +0x2e zone, +0x30 marker; slot +0x24 / +0x28 / +0x2c HP /
  MP / TP, +0x30 / +0x31 HPP / MPP, +0x78 / +0x79 the gauge anim bytes, +0x7a used. The in-zone test reads nothing
  else (not GAttr rec+0x34, not the Mog House field rec+0x1a).
- 0x0C8 on a known record writes zone and marker only when the zone differs; a new record gets both. 0x0DF writes
  ActIndex (@0x14) even for a marked member, unused while away. Back in our zone 0x0C8 marks the member (+0x30 = zone)
  and the 0x0DD that follows clears it.
- LSB: 0x0C8 carries ZoneNo = DB pos_zone (pos_prevzone when 0) for every member, ActIndex when the character is on
  this map process; 0x0DD's MoghouseFlg @0x1B is the party flag PARTY_MOGHOUSE 0x200, not a location; a member in a
  Mog House is in the city's zone; 0x0DF goes to every alliance member with real HP *(inf: also those in other
  zones)*; 0x076 rows come only for members in our zone. After a zone change or a join: 0x0C8, then one 0x0DD per
  member.
- The away row's name is slot +6 (never the Monstrosity name) through FUN_10202380 -> FUN_101ca180 (the 8-byte
  ellipsis rule); the gauge anim bytes freeze while away *(inf: the bars ease from the frozen value on return and
  reset only when the slot's id changes)*. Marks draw in both cases: leader windowps 71 / alliance leader 70 at (x -
  3, y + 10), quartermaster 433 at (x + 99, y + 3), level sync 493 at (x + 99, y + 3) or (x + 103, y + 7); also the
  lot column (FUN_10202440) and the job icons (FUN_102028a0; LSB sends jobs 0 for an away member).
- Zone names: FUN_101cbc10(zone, 0) = group 4 (file 55466, short names), else group 9 0x40 *(inf: "---------")*; mode
  1 = group 0x14 without a fallback. Ours prints "unknown" for a missing name.
- For an away member: the F-keys do nothing (FUN_102033c0 -> FUN_102034a0 fails); the party cursor that follows the
  target steps back (FUN_10203c80) to the nearest earlier slot with an actor; <stpt> / <stal> (DAT_106643e0) test only
  "used", so away rows are selectable and Enter hands the callback the slot's UniqueNo, ActIndex (0 from LSB, or the
  last 0x0DF's) and name, the hand keeping its base tint (0xa04040d0 in a selection) without a flash; <p0>..<p5> and
  <a10>..<a25> expand to the name (FUN_10202c90, no zone test); the chat line's name completion (FUN_1018d7f0) offers
  all 18 used names.

## Target flash: the ambient bytes (2026-10-24)

- DAT_104448c0 is D3DRS_AMBIENT (FUN_10029590: SetRenderState 0x8b, then SetLight / LightEnable for slots 0..3 from
  DAT_104449a0, LIGHTING 1). Its bytes are ftol(env actor ambient / 255 x 128) (FUN_10181de0 mode 1; 0x1031fcd0 =
  128.0; current FUN_10188e00). Actor material (FUN_1002a8c0, template DAT_10346380, current DAT_10351518): diffuse
  0.5, ambient = actor colour +0x660 (0x80808080) / 128 = 1.0, specular / emissive 0. No vertex colour (COLORVERTEX
  falls back to the material); the light ambient DAT_106174dc is never written *(inf: 0)*. Stage 0 MODULATE2X, stage
  1 MODULATE2X by TFACTOR 0x80 (neutral).
- So an actor's vertex colour is clamp(Ga + 0.5 x sun x ndl), Ga = the RS bytes / 255; the flash mixes those
  (already halved) bytes toward a full 220. Ours halved after the mix, so the flash peaked at 110: at noon in Valkurm
  (actor ambient 167..173, sun 196 x 1.5) a shaded texel 0.5 went 84 -> 110 where retail goes 83 -> 220. Without a
  flash both formulas agree (within the ftol rounding). lit_actor now follows retail; flash-shot zone 103 hour 12:
  peak difference 155 (was 43).
- Since done: each 0x8010 material record's light factor f ("Material light factor").

## The raise prompt: placement and the K.O. focus (2026-10-24)

Decoded from 30261006_0. Corrects "Window groups, region stacking and the raise prompt".
- FUN_1015f790 moves the window's rect (element 0: layout pos + anchor shift, layout size; FUN_10118f70 /
  FUN_10119110), not its frame: rect top = log top - h - 2 (log bottom - h with no lines), at least 16; the frame
  keeps its header offset from it. resynus is the only stacked window in 39542 with a frame offset (0, -8), so its
  frame sits 10 px above the log (H - 224 with a full 8-line log); ours stacked the frame, 2 px above.
- playermo (flags 0x08011c02) and resynus are both region-0 windows at x 16, 112 wide; retail never shows both:
  FUN_1012e0c0 (the K.O. window) closes the 0x800 set twice (FUN_1015f3e0: every row whose state @0x28 lacks bit
  0x4: playermo, mp_pmode, menuwind, comyn, resynus); the K.O. window or resynus holds the focus (FUN_1015e7e0 /
  FUN_10119200: DAT_1057876c+0x74 bit 0) and FUN_101585f0 (Enter, the mouse release, the target keys) returns while
  that bit is set; Num- goes to the focused window (message 7). Groups: resynus / dead / comyn 0, playermo 4.
- FUN_10096c90 mode 2 (the offer): comyn closes every frame; with the K.O. window not visible it reopens it
  (FUN_1012e0c0, closing the 0x800 set again).
- Ours: world_window_open counts the K.O. window and the prompt (world clicks, the hit cursor); the target keys,
  Minus and Pause's log-out prompt wait; the K.O. window under the prompt shows no hand and takes no click; mode 2's
  rules in ko_step. A plain left click while dead used to open the action menu over the prompt (the user's report).
- Live (Lnxtest, Valkurm, killed by goblins, `!raise 3`): the prompt 10 px above the log, a world click / Tab /
  Minus open nothing, Enter accepts and the character rises.

## Name plates while K.O. (2026-10-24)

No K.O. case in retail: FUN_100ce480 [current FUN_100d04c0] projects
vtable +0x1c4 of point +0x8a7 (2 from the constructor) plus f32 +0x8c0; FUN_1002b5e0 point 2 is the rest translation
times the size (no bone, no rotation, no status), lifted only for status 5 / 0x55 (-1.3) and 0x3f..0x53 (-0.5). A
dead PC's plate stays at standing head height, as ours (plate_point). The PC `dead` scheduler (7072) has no 0xb4 /
0x9f.
- Not done: scheduler op 0xb4 (+0x8c0 for the op's duration; only 8 `cst0` schedulers, -1.5 for 600 ticks); the current build's mount sub-case (asm 0x100d4619..0x100d4714: -0.5, or per-race tables for mount
  entity +0x1db 0x1d {0, .5, .5, .5, 1.1, -.7, -.7, .5, .05} / 0x25 {0, .4, .4, .4, .4, -.8, -.8, .4, .4}; -1.3
  without a mount actor or with k = FUN_10022340(race) 0 / 6, k not decoded).

## Party window hand over the log (2026-10-24)

- FUN_10202110's hand (anc2s) sits at the party / alliance row's top-left and reaches left over the chat log. The
  registry layers (0x103722d8 +0x29) decide draw order: logwindo 1, raid1 / raid2 2, partywin 3, so retail draws it
  over the log. Ours drew it inside hud_screen, before the log, which covered it (the user: "behind the chat window").
  Now screens::push_party_hand runs after the log and the party rows' text (GameUi::party_hand; ui-shot too).
- Live (Lnxtest, F1): the hand left of our row, over the log's edge.

## Compass radar dots (2026-10-24)

FUN_102203b0 (old FUN_10216610; more at the end of this entry); ours client/radar.rs, hudtop.rs
draw_compass.
- Every entity but us, in slot order, that passes FUN_10098210(0) (no door / lift / ship, not hidden or asleep, not
  invisible: InvisFlag u32 @0x20 bit 29 of 0x00D / 0x00E, not untargetable (@0x2B 0x08) or radar-off (0x00E @0x2B
  0x40), not an object model), within the compass range horizontally and 4 in height: local (P.x - E.x, E.z - P.z)
  through S(2k) Rz(h') Rx(-1.0996), truncated; sprite 5 of "menu    compass" (an additive 6x6 dot).
- Alpha from the compass alpha A: trunc((1 - t) A) past the fade start, then trunc((1 - u) a) past 2 high (x87,
  truncating; the vectors below are unit tests). Colour by the kind bits (FUN_1008e290, ported as radar::kind_bits:
  1 PC, 2 NPC, 0x10 monster, 4 party, 8 roster, 0x20 / 0x40 / 0x80 door / lift / ship, 0x100 charm, 0x200 us, 0x400
  allegiance, 0x800 our fellow (0x037 u16 @0x48), 0x1000 trust): PC 0x0040f0 (party / alliance 0x3060e0) unless in
  Monstrosity (0x00D u16 @0x3E), charm flag (pets, trusts) 0x30d000, NPC 0x00b040, then only when monsters are shown
  0x808080 (dead 0x206060).
- The compass's job fields are sampled at each open once the stats are in (FUN_1021ee70): NIN main or sub: scale 1.0,
  range 36; else 0.8 / 28.8; fade start half the range; monsters shown for THF / BST / RNG / NIN / SMN / BLU main, or
  sub with a level. The disk and letters use S(scale x k x 0.4) (NIN draws them 1.25x larger), the arrow the sampled
  range.
- One heading h' = atan2(f.x, -f.z) + (1 - k) pi for the disk, letters, dots and arrow: the compass turns half a turn
  while it opens and closes (asm 0x10216671). Draw order disk, letters, dots, time, arrow.
- Not modelled: +0x120 bit 15 (own model hide), the s2c 0x077 NPC hide (LSB never sends it), SubKind 6 object models.
- Live (Lnxtest, Southern San d'Oria): green NPCs, Pellam blue beside us, a faded one past the fade start.

From the research notes:
- The radar code is the same in the 2019 build (FUN_10216610) but for entity offsets 4 lower there (kind bits +0x1cc,
  Monstrosity +0x20c, status +0x16c, allegiance +0x1fb).
- Only when the zone has a compass (FUN_100ad7c0) and our actor exists (none: no dots and no time). Slots 0 .. 0x8ff of
  DAT_10480af0 in order (later on top), skipping ours and empty ones; the actor's +0xb2 bit 7 and +0xb3 bit 0 clear; the
  kind bits non-zero.
- Alpha (A = compass +0x20, an int 0..0x80): past the fade start C38, t = (dist - C38) / (C34 - C38), a = trunc((1 - t)
  A); then past 2 high, u = (h - 2) x 0.5, a = trunc((1 - u) a); a NaN takes the fade too. Vectors (WAR, A = 128): d 10
  -> 128, 14.4 -> 128, 20 -> 78, 28.7 -> 0, 28.9 no dot; d 10 h 3 -> 64; d 20 h 3 -> 39; h 4 -> 0; h 4.1 no dot. NIN: d
  27 -> 64.
- An NPC at status 0x31 gets no dot: client-made actors (FUN_100a9b60, slots below 0x400). There is no target, claim or
  seeking colour.
- Position: (dx, dz, 0, 1) through the dot matrix (FUN_10028170), x = trunc(out.x) + C+0x28, y = trunc(out.y) + C+0x2a -
  C+0x2c; FUN_10220cf0(1, 5), then FUN_1011fb60(x, y, colour). Sprite 5 of "menu    compass" ("compassd" / "compassf" in
  German / French): one 6 x 6 cell centred on the point, texture "menu    marker" at (48, 21), colour (128, 128, 128,
  145), blend b[1, 0, 2, 1] = additive; the texels are a red dot (core 0xff3831), so monsters draw red, PCs dim blue,
  NPCs green.
- The compass object DAT_10666e84: init FUN_1021eeb0 (+0x28 = 0x58, +0x2c = 0x2a, +0x30 1.0, +0x34 32.0, +0x38 16.0,
  +0x2f 0 until the first open); open FUN_1021ef10 (24 ticks); FUN_1021f240's state 1 waits for DAT_10472e20 bit 0 (set
  by s2c 0x119, never cleared) before sampling the jobs (0x061 @0x0c main, @0x0e sub, @0x0f sub level); state 2 +0x20 =
  (24 - t) x 128 / 24, +0x24 = 1 - t / 24; close the reverse.
- h = wrap(4.712389 - camera yaw) (FUN_10220c20). Letters at (0, 140) sprite 4 N, (-140, 0) 1 E, (0, -140) 3 S, (140, 0)
  2 W (local frame lx = P.x - E.x, ly = E.z - P.z). The disk's 4 cells are one quadrant mirrored.
- Kind bit sources (FUN_1008e290, rebuilt each frame from FUN_1008e9a0): 2 / 0x10 by +0x120 bit 13 (0x00E u32 @0x20 bit
  0); 4 roster mode 0 (FUN_100e5dd0 / FUN_100e5ec0: record 0 us, then members with ((own ^ member+0x34) & 3) == 0), 8
  mode 5 (every listed member); 0x20 / 0x40 / 0x80 by +0xee 3 / 4 / 5; 0x100 +0x12c bit 13 (0x00E u8 @0x27 bit 3); 0x400
  allegiance 2..99 (u8 @0x29; 0x037 u32 @0x34 >> 21); 0x800 a non-PC non-trust at player +0x29c; 0x1000 +0x12c bit 22
  (u8 @0x28 bit 0). LSB sets the charm flag on every PC-owned pet and trust (trusts @0x28 |= 0x45), so a charmed monster
  is 0x10 | 0x100 (green-yellow); our pet is no bit.
- FUN_10098210(0) in full: kinds outside {0, 1, 2, 6, 7, 8}; +0x120 bits 14, 15, 18; +0x128 bit 6 (InvisFlag); outside
  events +0x130 bit 7 or 15, in events +0x120 bit 17 instead; kinds 2 / 7 whose model +0xfc is in 0x32..0x3b,
  0x32e..0x331, 0x3c0..0x3c9, 0x737..0x746, 0x974..0x97d, 0x9ba..0x9c3; +0x124 bit 12 (despawned) unless an event
  participant; +0x130 bit 21 (client-made).
- Not part of this draw: FUN_10215760 / FUN_10216030 / FUN_10216160 (PvP / zone 0x47 extras drawn before the compass).

## Name plate icons, job master stars, invisible players (2026-10-25)

FUN_10097840 / 10097500 / 10097730 / 100977a0 / 100979b0, the draw FUN_10086210 / FUN_10086900, the target window
FUN_101501a0.
- The icons are fontshp glyph bytes 0x8e..0xb1 (sprites 110..145, texture "menu    ustatshd") put in front of the
  name with a space; one main glyph from the priority chain (POL, link dead, Monstrosity, Campaign / Ballista side,
  away, GM by level, Campaign sword, recruiter, auto party, seeking party, level sync, trial, mentor, New Adventurer,
  bazaar, else the linkshell pearl in the shell's colour), a badge after it on a side or in Campaign, a Belligerency
  rank in front. GM table 0x1035b61c: 1-2 leaf, 3 blue orb, 4-6 red "GM", 7 grey "E" orb; GmIconFlag drops only the
  badge. User-confirmed on the retail client (Testerthree at visible levels 1..7, pale blue name at 3, red 4..6, pink 7).
- Drawn per FUN_10086210: the first cell only, size = corner extent - 1, placed at the sprite's top-left; a badge
  after the first glyph at 0.8 x 0.8, a rank star at half; the recruiter's star 0xad at half on the icon's corner;
  icons in 0x80808080 (the pearl in the shell's colour), alpha 0x80, no target pulse. Our letters keep their current
  widths (retail uses extent - 1 for them too: not changed, unchecked against retail).
- Line 2 (FUN_10086900): the job master stars, 16 glyph units above the name: glyph 0xad small, big, small.
- The target window draws the plate glyph (no pearl; 0xa9 for a rank) at (R - 24, T - 8), the whole sprite.
- Our plate now takes its icons from 0x037 and its GM name colour from 0x037's GM level.
- Fields: 0x00D Flags1 b14 / b16..18, @0x24..0x26 the shell colour, Flags2 b28, Flags3 b23 / b24, @0x32 / @0x33 on
  every non-despawn update; 0x037 Flags0..3, @0x31..0x33, @0x39, @0x54, @0x58, @0x5a; 0x067 type 2 @0x10 (bit 1
  Campaign, bit 2 Level Sync; LSB writes it at 0x10). The Petra word (+0x29c) is not read *(inf: LSB has no Ballista)*.
- InvisFlag (FUN_100973f0): our model at colour 0x27808080 and no plate, another PC at alpha 0 and no plate. A
  party / alliance member stays translucent (0x27) with a plate, as the user knows retail; the client has no party
  case, so the retail server must send them something else *(inf)*. LSB sends the flag to everyone. Ours drew
  invisible players opaque before.
- Live: Lnxcsfix shows the "?" (LSB's new player), `!togglegm` the grey "E" orb and a pink name.

From the research notes:
- Call path: the pass FUN_10080100 "CXiActorNameDraw" -> drawobj vt+0x284 FUN_100d0510; vt+0x278 FUN_100d04c0 ->
  FUN_100830c0 (anchor, scale, colour = drawobj +0x78; alpha pulses on the target). Line 1: vt+0xcc FUN_10082f20 ->
  FUN_10097840 -> FUN_100d0880 -> FUN_10086210(anchor, text, scale, name colour, icon colour drawobj +0x7c); line 2:
  vt+0xd0 FUN_10082f60 -> FUN_100979b0 -> FUN_100d08b0 -> FUN_10086900. Neither draws when drawobj +0xb2 != 0; with no
  actor the text is drawobj +0xb8.
- FUN_10097840 (buffer DAT_104855b0, 0x80 bytes): no name (FUN_100977f0 false), no icons. a = 0x92 for a PC with
  LinkShellFlag (+0x124 bit 27), then a = FUN_10097500(0, a); x = FUN_10097730(0); c = FUN_100977a0(). With c, a is
  kept only when 0xab and c goes first; after a main glyph come x (if any) and a space; then the name (+0x214, the
  Monstrosity name, when +0x210, else +0x7c). The icon colour is the LS colour (+0x1d4) for 0x92, else 0x80808080. A
  Belligerency gladiator without a main glyph reads "[rank]Name", no space.
- The name gate FUN_100977f0: +0x120 bit 9 and not +0x128 bit 3; then either (+0x120 bit 7 with DAT_104807f5: not
  +0x12c bit 16 and not +0x120 bit 17) or (not +0x120 bits 14..15 and not +0x130 bit 7); and FUN_100973f0 == 0.
- The chain FUN_10097500, first match: +0x124 b26 POL 0x8e; b28 link dead 0x8f; +0x210 Monstrosity 0xab; a team (2 <=
  +0x1ff < 100, not 0x28..0x2b): the team rule, and stop; +0x124 b22 away: a PC 0x90, an NPC by MonStat (+0x124 >> 1 &
  7) 5 / 6 / 7 0xae / 0xaf / 0xb0, else the default; the GM level (+0x128 >> 11 & 7) without GmIconFlag (+0x12c b18):
  table 0x1035b61c (1, 2 0x93; 3 0x95; 4..6 0x96..0x98; 7 0x99); +0x1da Campaign 0x94; +0x140 b3 recruiter 0xac;
  +0x124 b21 auto party 0x9d; b20 seeking 0x91; +0x130 b23 Level Sync 0xa8; b14 trial 0x93; b12 mentor 0xa2 (a non-PC
  0xb1 "i"); b13 New Adventurer 0xa1; +0x128 b9 bazaar 0x9c; else the default (0x92 or none).
- The team rule: i = +0x294 (Ballista info), else allegiance - 1 below 7: 1 0x9e San d'Oria, 2 0x9f Bastok, 3 0xa0
  Windurst, 4 0xa3 Wyverns, 5 0xa4 Griffons, 6 +0x29c ? 0xa5 : 0xa3, 7 +0x29c ? 0xa5 : 0xa4 (0xa5 a crystal shard
  *(inferred: carrying Petra; +0x29c = 0x067 type 2 u32 @0x14)*); allegiance 0x20 / 0x22 / 0x24 / 0x26 -> 0xa6, 0x21 /
  0x23 / 0x25 / 0x27 -> 0xa7 *(inferred: Brenner sides)*. The badge FUN_10097730 (team members or Campaign): 0xac,
  0x9d, 0x91, 0xa8 in that order. The rank FUN_100977a0 (allegiance 8 / 9): {0xc8, 0xc9, 0xca, 0}[+0x13c >> 4 & 3]
  with Monstrosity, else {0xcb, 0xcc, 0xcd, 0}[+0x13c >> 2 & 3]; FUN_10086210 expands 0xc8..0xcd to 0xa9 and 0 / 1 / 2
  / 0 / 1 / 2 stars 0xaa (tables 0x1032d36c / 0x1032d374).
- FUN_10086210: the text cut to 36 bytes, each 0xac followed by a 0xad. The size (FUN_1011fa80) is (TR.x - TL.x - 1,
  BL.y - TL.y - 1) of the first cell (icons 15 x 15, 'A' 8 x 10, space 3). Pass 1 width: the first glyph w (not 0xad);
  later 0x8e..0xa8 add w / 2 and take the size (0.8 w, 0.8 h) truncated; 0xaa halves the size and adds w' / 2; 0xad
  nothing; others w. Pass 2 from -W / 2: a badge at 0.8 of the 0.8 size, dx = -w' / 2, dy = h' / 2, advance 0.625 w';
  a rank star dx = -w', dy = h', advance w' / 2; 0xad at 0.5, dx = -2 - w, dy = -2, no advance (on the previous icon's
  corner); '\n' moves 8 down. Icons stand 2 units above the letters (off.y -2). Glyphs from 0x8e (the second texture;
  its start byte from FUN_10120660) take 0x80808080 or the LS colour, alpha forced to 0x80, ALPHAREF 0x60.
- Line 2 (FUN_10086900): anchor.y -= 16 glyph units; 0xd2 -> 0xd3 0xd4 0xd5: the outer stars 0xad at half (7 x 7,
  off.y + 7), the middle one 15 x 15; W 29: left (-14.5, 5)..(-7.5, 12), middle (-7.5, -2)..(7.5, 13), right (7.5,
  5)..(14.5, 12).
- s2c 0x00D (0x10099ae0): on every non-despawn packet @0x32 -> +0x294; @0x33 bit 0 -> +0x130 b25, bit 1 trial -> b14,
  bits 2..3 -> +0x13c b4..5, bits 4..5 -> b2..3, bit 6 job master -> +0x13c b7; u16 @0x3e -> +0x210 (FUN_1009acb0).
  With mask 0x04, Flags1 @0x20: b11 LFG -> +0x124 b20, b12 anon -> b23 (the name colour only), b14 away -> b22, b16
  POL -> b26, b17 LS -> b27, b18 link dead -> b28, b24..26 GM -> +0x128 b11..13, b29 invisible -> +0x128 b6, b31
  bazaar -> b9; Flags2 @0x24: r g b @0x24..0x26 -> +0x1d4, b28 GmIconFlag -> +0x12c b18, b31 auto party -> +0x124 b21;
  Flags3 @0x28: b1 recruiter -> +0x140 b3, b23 New Adventurer -> +0x130 b13, b24 mentor -> +0x130 b12; @0x29 Ballista
  team -> +0x1ff.
- s2c 0x037 (0x1009d0f0): Flags0 @0x28 b4 LFG, b5 anon, b7 away, b24 POL, b25 LS, b26 link dead, b29..31 GM; Flags1
  @0x2c b15 invisible, b29 bazaar, b31 GmIconFlag; @0x31..0x33 the colour; Flags2 @0x34 b2 auto party, bits 21..28 ->
  +0x1ff; Flags3 @0x38 b0 recruiter, b1 trial, b3 New Adventurer, b4 mentor, @0x39 -> +0x294; u16 @0x54 Monstrosity;
  @0x58 b7 job master; @0x5a bits 0..1 -> +0x13c b4..5, bits 2..3 -> b2..3. s2c 0x00E: Flags1's away and GM as 0x00D,
  @0x2b b0 -> +0x130 b12 (the "i"), MonStat @0x2a & 7 -> +0x124 b1..3 only with Flags1 b0 or Flags3 b26. s2c 0x067
  (0x1009cee0): type 2 @0x10 b1 Campaign (+0x1da), b2 Level Sync (+0x130 b23), u32 @0x14 -> +0x29c; type 3 @0x10 b1
  Campaign, b2 -> +0x130 b22 (not an icon).
- On LSB: visibleGmLevel = min(GM + 3, 7) with GM mode on; GmIconFlag and AutoParty always 0; the LS colour (c << 4) +
  15 per channel; 0x00D leaves @0x33 bits 2..5 at 0, so others always show rank 0; POL, trial and the NPC icons are
  never sent.
- No other callers of the glyph builders: no icons in the party lists or the log. No config hides them alone;
  /jobmasterdisp (config 0x99 bit 8 + c2s 0x11B) asks the server to drop our JobMasterFlag.

## Correction: invisible party members (2026-10-25)

- Retail hides every invisible PC but ourselves, party members included (FUN_100973f0 has no party case; the user
  remembered tracking party members by the target arrow, and had mixed it up with FFXIV). The previous note's
  "the retail server must send them something else" is wrong.
- Ours keeps party and alliance members translucent (0x27) with their plates anyway: a deliberate improvement, the
  user's call ("this client is all about quality of life improvements").

## Name plate letters at extent - 1 (2026-10-25)

- FUN_10086210 sizes and advances every glyph, letters included, by its first cell's corner extent - 1 (FUN_1011fa80),
  the quad that size with the full texture cell. Checked against the user's retail shots of Testerthree: the GM orb
  (15 units) is ~68 px and the name ~367 px = ~81 units; fontshp's widths sum to 89 for "Testerthree" (78 at extent -
  1, plus the last letter's ink). Ours drew whole sprites at full width, about 1 unit wider per letter.

## The party cursor with the mouse (2026-10-25)

- The `<stpc>` / party menu party cursor (FUN_102036f0) takes the party windows' generic mouse events *(inf, as the
  other windows)*: hovering a used row of ptw*/raid1/raid2 inside the cursor's range (Rearrange's second stage: that
  member's window party) moves it with SE 0001, a click on the cursor row is Enter, a right click on a party window
  Escape. The world click stays off there (the party window is a blocker). Not tried live (needs a party).

## Own name plate jitter at rest (2026-10-25)

- The user saw our name plate shake a few pixels left and right while standing. The camera and the drawn position
  wobbled in the last float bit every frame: glam's lerp is a(1 - t) + bt, which is not a when a == b, and the camera's
  draw (prev -> current by the tick fraction) used it; the three-step average of the drawn position ((a + b + c) / 3)
  did the same. Our plate sits on the screen centre, x = W / 2 - 0.5, exactly the rounding edge of its pen
  (`(x - W / 2).round()`), so the noise flipped it a pixel a frame. Both are now offsets from the older value
  (a + (b - a) t); standing, the camera and the plate hold still to the bit.

## The raise prompt's frame, larger (ours, 2026-10-26)

- The user found the prompt cramped: framesus 90 bakes "Allow yourself / to be revived?" into the window's sprite,
  reaching x 111 of its 112 px and the frame's top edge, and the compass behind it showed past the right edge.
  Retail's layout and the compass (kept while dead, FUN_1021ed90; closed only by group-4 windows, FUN_1015ed10)
  were checked; which of the two retail draws on top was not traced.
- Ours, at the user's call: resynus draws through GameUi::lobby_window_padded, the frame 8 px wider each side and
  4 px taller top and bottom, its left and bottom edges where the layout puts them (the content moves right and up).

## The raise offer during a zone-in event (2026-10-26)

- s2c 0x0F9's handler LAB_100a2540 reads only the type @0xA and stores DAT_10485ff8 (1 raise -> 2, 2 tractor -> 3,
  else 0): no UniqueNo or dead check. The K.O. machine FUN_10096c90 (reset to 0 when we are not dead,
  FUN_10097a60 status 2 / 3) is called by FUN_10096640 (c:115815) only outside events (status not 4 / 0x1a..0x1f,
  +0x1fe clear, and some globals not traced). The 0x00A handler (c:114400) sets mode 1 when the zone-in death timer
  (+0x40ddc) is set.
- Ours dropped an offer that came while our status was not yet dead and ran the K.O. step during events (which
  declined and cleared a pending offer). Live, 2026-10-26: Nine's body moved to Bastok Markets ran a zone-in event;
  `!raise` came 11 s in, before the event ended and our status turned 3 (43 s in): no prompt, and LSB sends no
  second 0x0F9 while `m_hasRaise` is set (sendRaise), so the next `!raise` did nothing. Now the offer is stored as
  retail does, the tractor prompt opens from the K.O. step (mode 3), and the K.O. step waits out events.
- Live (Lnxcsfix): `!hp 0` in Valkurm, `!pos` to Bastok Markets dead, `!raise 3` at once: the offer (logged twice),
  "Allow yourself to be revived?", Enter, standing 4 s later.

## Party member status icons, live (2026-10-26)

- Lnxcsfix as WHM 20 (`!changejob 3 20`, `!zone 230`), `!goto Vespera` (an LSB bot, RNG 52 in Windurst Woods),
  `/pcmd add Vespera` (the bot accepts), Protect then Shell on it, F2 to target it: s2c 0x076 brings its icons and the
  icon object draws "Vespera" in fontshp with the Protect and Shell icons above the log (x + 200), the party window
  beside it listing both. LSB sends 0x076 only for PC members in the same zone (CParty::PushEffectsPacket), never
  for trusts.
- Undone: back to WAR 22 (its EXP restored), the enhancing magic skill row removed, /pcmd leave, the old place.

## The help bar's busy strip: the other bits (2026-10-26)

- Setters of FUN_10221270 (and clears FUN_10221300) by bit, from every call site: 0x80 Wide Scan (FUN_101fb7d0), 4
  party positions (FUN_101f9070), 0x40 the stats request (FUN_10144ca0 / FUN_10147030, "menu    mp_stat"), 1 the
  journal lists (FUN_10229770, FUN_1022dcf0, FUN_1022f670), 2 conquest (FUN_101e8030), **8** a search query
  (FUN_1020a9d0; cleared with its answer, FUN_1020a550, and the results window's close FUN_1020b3a0) and the Help
  Desk's Q&A loader / GM call (FUN_10212760, FUN_10217d20), **0x10** the mail windows (mes1rcv / mes2frnd / msgline /
  msglist, FUN_101ff3e0..FUN_10200d70; MODLOG "The busy strip's 0x10"), **0x20** only cleared (FUN_101e3430, link5), **0x80000000** an
  auction bid in flight (LAB_101d95b0 with DAT_1066344e; cleared FUN_101d7ac0 / FUN_101da370).
- Ours now adds the search (search::busy) and the bid (bid.pending) to the strip, and msgline's sends (friends.strip);
  the Help Desk's (its Q&A never loads in ours) and the other mail windows' are not modelled.

## Model radii (+0x208) in the prompt arrow's range (2026-10-27)

- Actor +0x208 = u8 x 0.1 (0x1032a378): 0x00D mask 0x04 @0x43 (asm 0x1009aa40), 0x00E mask 0x04 @0x25 (0x1009c7cb),
  0x037 @0x59 for us (0x1009d90c). Only FUN_10150610 (the prompt arrow's tint) reads it here.
- FUN_10150610 walks the prompt's range record (+0x6c, FUN_101577c0): up to two entries {origin kind (1 us, 2 a pet /
  the other actor), range, y kept, radii}; the distance (y zeroed unless kept) less the two actors' +0x208 when the
  radii byte is set: red past range + 0.5 (or the distance at 25 and more), yellow past range - 0.5. Spells set one
  entry {1, table 0x103644a8[+0x45], 0, 1} (FUN_1022bc..), abilities {1, range, 0, 1} and for pet abilities {2, ...}
  (FUN_102233xx): the radii always count. Ours: target.rs `range_tint` subtracts ours and the target's (the pet
  origin entry is not modelled).
- LSB: ours 0.4 (Mithra), NPCs 0 (Rumoie); a monster's not seen yet.

## The party roster at a zone change (2026-10-27)

- User report: trusts stayed in the party list after zoning, shown as members in the zone left. LSB releases the
  trusts on the zone change and, with nobody else in the party, sends no 0x0C8 afterwards (live: Lnxcsfix summoned
  Kupipi in West Ronfaure, tables [us, 0x1064801/0x701 z100]; after `!zone 230` no table came).
- Retail: each map connection (FUN_100f02b0 state 7 -> FUN_100f9a30 -> FUN_100f9eb0) zeroes the whole session object
  (DAT_104dfd98, 0x1038e dwords) and runs the subsystem inits (FUN_100fa050), FUN_100e8930 among them: the party
  roster G+0x57d8 (0x1024 dwords) zeroed and the 0xC8 / 0xDD / 0xDF / ... handlers registered. So every zone-in starts
  with an empty roster and the new zone's 0x0C8 fills it.
- Ours: the zone-in handler resets world.party (and party_asked). Live: Kupipi listed in West Ronfaure; after the zone
  change the window shows Solo with us alone. 0x0C8 tables are logged (info), 0x0DD at debug.

## s2c 0x075: the battlefield countdown, objective bars and text (2026-10-28)

- Handler FUN_10098e90 (registered at 0x1009468e; the bulk registrations are PUSH handler / PUSH id / CALL 0x100fc3a0
  around 0x100944xx, not in all.c's FUN_100fc370 calls). LSB GP_SERV_COMMAND_BATTLEFIELD: Mode @4, Timestamp @8,
  Duration @0xc, DurationWarn @0x10, FenceX / FenceY @0x14 / @0x18 (x 1000), radius @0x1c, show distance @0x20, Flags
  @0x24 (1 countdown, 2 bars, 4 help, 8 gate), colour @0x25, gate @0x26, data[128] @0x28, title / description @0xa8 /
  @0xaa. Store DAT_10480800.. (FUN_100878b0..FUN_10087a20): Mode 0 drops every flag; a flag absent clears its bit
  (help and gate only ever set); the border values are stored on every packet (FUN_10087990, which remakes the
  player's border parts, or drops them at radius 0). The zone load clears the store (FUN_10093720 -> FUN_10093af0).
- Countdown (FUN_100873b0 each frame: Mode != 0 and flag 1 opens "menu    cnttime", else it closes). cnttime (class
  FUN_1012c590, 128 x 24, frame framesus 196): placed (FUN_1012c7f0) at x 16 under casttime's bottom while it is up,
  else y 94 under gaugewin, else 47. Draw FUN_1012c660: left = FUN_10103a50(stamp + duration) (0 once past), " %s" of
  FUN_101c93c0(left) right-aligned (FUN_101c9b50) at right - 16, y + 6; the sand glass framesus 197 at (+4, +4).
  Colour 0x80808080, 0x80804040 under the warning (0 = 60 s), 0x80606060 at 0. Under the warning (not 0) the alpha
  (+0x20, 9 bits) is 0xff on each new second, then loses 6 a tick (FUN_10014cf0 x 6.0 at 0x1032a3e8), back to 0xff
  below 0x20. Ours keeps the alpha unrounded so the pulse holds at any frame rate. The play palettes' 0x82 shift now
  counts cnttime (FUN_101a3840).
- Bars (FUN_1021fe10, called first by the compass draw FUN_102203b0, so whatever the compass's visibility): anchor
  FUN_1021f360 = the first window up of cnttime, casttime, gaugewin, titlewin (pointers 0x10385ed4) -> its bottom b.
  Mode 0xffff: 6 rows {u32 progress, name[16]}; row k (name non-empty) at y = b + 12 + 16 k: gauge FUN_101cb040 (windowps
  frame 38, fill 97) at (16 + 24, y) by progress x 0.01, the name in the sprite font at (16 + 16, y - 8). 0xfffe: name
  first, the gauge only for progress >= 0. 0x1000 (FUN_10220010, the scoreboard): keytops3 540 at (x, b + 4), "%2d "
  of the first score right-aligned at x + 40 and "%2d" of the second from there, keytops3 541 at x + 56; then
  FUN_102201a0 rows at b + 20 / b + 36 (icon 540 / 541 at (x, y), gauge at (x + 24, y + 8), name at (x + 16, y)):
  "Marchland" and "Stronghold" ("Balamor's Adumbration" when the override u32 @0x1c of the data is set), progress /
  max (0 when max 0). LSB never sends the scoreboard (no script uses it).
- Help (flag 4, FUN_100873b0): title and description + 19 from message group 0x1a (file 55679); both non-zero set
  entry 0 of the ticker object (FUN_10139f40), else it clears (FUN_10139fb0); the flag is consumed. Ticker
  (FUN_1013a010 per helpwind update): while FUN_10087070(0) (an event, frozen, charmed, fishing) it hides (slot 3
  cleared, 0x5a frames before it shows again); otherwise once shown or both bars hold text or every 0x5a idle ticks,
  it shows the entry in titlewin and helpwind slot 3 (FUN_10150ce0 / FUN_1013a320 -> FUN_10221030), which outranks
  slots 0..2. A packet without the help flag (LSB's bare objectiveUtility()) leaves it up; only a help of 0 / 0 clears.
  Ours drops it at the zone load *(inf: retail's helpwind teardown FUN_1013a450 clears it)*.
- Ours: client/objective.rs (Objective, frame, draw_countdown, draw_bars), NetEvent::Objective; modern: a "Time Left"
  gauge panel (the time in retail's colour and pulse) and an objective panel of the bars (or the two scoreboard rows);
  the top bar shows slot 3 as before.
- Live (Lnxcsfix, both UIs): `!exec player:countdown(70)` white then red and pulsing under 60 s; Motivation 80 / Pep
  30 bars under it with "Objectives" / "...even Esuna won't make you whole." (group 0x1a 1 / 62) in the top bars;
  objectiveUtility() cleared the countdown and bars, the help stayed until help 0 / 0. The chat line truncates long
  `!exec` text: build the table in steps (`!exec xi.tmpo={...}`, `xi.tmpo.bars=...`, then
  `!exec player:objectiveUtility(xi.tmpo)`).
- The border: see "s2c 0x075: the border".

## s2c 0x075: the border (2026-10-28)

Follows "s2c 0x075: the battlefield countdown, objective bars and text".
- FUN_10087990 on every 0x075 (our entity present): radius != 0 -> FUN_1009adb0 (FUN_10092760 drops all ten parts,
  entity +0x134 bits 9..18, then wants parts 0..7: | 0x1fe), radius 0 -> FUN_1009add0 (wants none). So any 0x075
  remakes the border, even unchanged. The entity update (FUN_1008f740's block, all.c ~112270) makes each wanted part
  with FUN_100c59b0(entity pos, entity, kind 0x35 + k), file FUN_100d43e0 = table 0x10330f34 by colour @0x25 (0x3b2,
  0x3bc) + 0xca53 = 52741 red, 52751 blue (anything over 1 counts as 0).
- The file: skeleton toum, a 208-byte mesh hf_t, idl0; schedulers init (-> efkl), pop0, lp00 (generators bou3 and
  bou2, mesh glg4 / glg3, 59 ticks), efon (op 0x73: lp00 looping), efof (op 0x2d on bou3 / bou2, op 0x5f lp00), efkl
  (op 0x1e, 0x5f). The walls are those generators on each part.
- Placement FUN_100c9c10 (asm 0x100c9c10.., the player's actor, parts at actor +0x770) each frame once all 8 parts
  are ready (vt +0x1e4), radius r > 0: d = (player - camera) with y 0, normalised; q = camera + d x render (the source
  computes |d - d| + render, so the length of d drops out); bearing deg = ftol(-atan2(q.x - cx, q.z - cz) x 57.29578);
  start = (-4 - deg / 15) x 15 (C division); part k at angle a = (start + 15 k) degrees wrapped to [-pi, pi]: position
  (cx + r sin a, the player's y, cz + r cos a), rotation (0, a, 0). near = |r - |player - c|| < render (y ignored):
  a part not yet on plays `efon` (+0x8ac bit 2 set), one on and no longer near plays `efof`.
- The gate (flag 8, @0x26; FUN_10087890 returns it once DAT_104808a8 bit 1 is set, which a mode 0 does not clear):
  while it is non-zero FUN_100cd040 hides (+0xb2 | 0x20) any other entity of an ordinary class (+0x1d0 & 0xffffff1f,
  FUN_1008e290: PCs, NPCs, monsters, pets, party) whose gate (+0x13f & 0xf = +0x13c bits 24..27) differs from our
  non-zero one. The gates: 0x00D mask 4 u8 @0x44 low nibble (asm 0x1009aa6a), 0x00E mask 4 u8 @0x26 high nibble
  (0x1009c7f3), ours 0x037 u8 @0x5a high nibble (0x1009d8d1); LSB fills all three from the Confrontation / Elvorseal
  sub power. Ours: Entity.gate, World.my_gate, objective::gated in event.rs's hidden set. Live: Elvorseal sub power 13
  and a fence with gateId 13 hid the bot and the NPC beside Lnxcsfix; removing Elvorseal showed them again.
- Ours: client/border.rs (Parts, arc, update, remove; actor ids 0x0800_0000 | k; actor_place takes the arc). A
  removal stops the looping lp00 with the actor *(inf: retail frees the part's file with it)*.
- Live (Lnxcsfix in 230, both UIs): `!exec player:objectiveUtility({fence={pos={x=..,z=..},radius=..}})` red and blue
  walls (translucent blue panels, red / yellow bars) where the arc puts them: between the camera and the player for a
  line 2 yalms behind her, through her for a circle beside her; render 1 with the player 3 from the line: parts made,
  no efon, nothing drawn. Not compared with retail footage.

## map-grid: a position's map grid square (2026-10-29; tool)

- `vana-client map-grid ZONE x,y,z ...`: the sub-map key under each position (Ground::map_key), the map record it
  shows (Region::find_key, else the zone's key 0) and its square by FUN_101f1a60 as the location panel's grid_text.
  Checked: East Ronfaure (86, -62, 268) gives (G-6), as the panel live.

## map-borders: where a zone's maps meet (2026-10-30; tool)

- `map-borders ZONE A B`: floor triangles (|normal y| > 0.6) of sub-map key A whose corners lie within 0.6 of key-B
  floor corners (Ground::key_borders), clustered within 8, each with its square on both maps; also each key's floor
  triangle count.
- Beadeaux (147): keys 1 (map 1, lower; 114,776 floor triangles) and 15 (map 2, upper; 45,027) meet at four ramps,
  all near y 11.5: (230.5, 6.6) K-8, (-193.4, 30.5) F-8, (-33.4, 89.5) H-7, (153.4, 150.5) J-6 (the same squares on
  both maps). zone-path from the Pashhow arrival reaches only the H-7 one.

## Wide Scan: a track the server refuses (2026-10-30)

- LSB's c2s 0x0F5 (packets/c2s/0x0f5_tracking_start.cpp) sets the tracked entity only when it is wide-scannable
  (not gone, name not hidden, targetable; a monster without MobMod NoWidescan) and within the wide-scan range at that
  moment (charutils getWideScanRange: RNG / BST by level, other jobs 150 with map.ALL_JOBS_WIDESCAN, else 0). A
  refusal answers nothing; s2c 0x0F5 (Level 1, State 1 Start / 2 Lose) comes only with each of our c2s 0x015 (every
  400 ms) once it is set.
- User report: tracking one Heraldic Imp showed nothing on the compass, another worked. *(inf: the first was out of
  range or gone when Track was clicked; the panel's list is up to 10 s old.)* The modern Wide Scan panel then kept
  the row lit as tracked, offered Stop tracking and stopped its 10 s refresh (it keyed off the index alone).
- Ours (modern panel only; retail's map shows nothing either way): a track not confirmed within 2 s (Scan.asked) is
  dropped with the error sound, and the list refreshes again. Not seen live.

## Plate and arrow points from `init` (scheduler ops 0x9e / 0x9f / 0xad) (2026-11-01)

- User report: Laughing Bison's (Mhaura, model 1315 = file 2615, skeleton `kan-`) name and target arrow hung about 1.4
  to the side of her. Her `init` runs ops 0xad, 0x9e and 0x9f, each with byte @8 = 0x1c: point 28 for the arrow and the
  plate. Point 28 and point 2 are both bone 0 at (-1.4, -2.6, -0.1), but only point 2 takes the unrotated rest path.
- Scheduler ops (asm 1005b759 / 1005b789 / 1005b7b9): FUN_100617c0 (actor1 through its dolls), vtable +0xb0 / +0xb8 /
  +0xc0 with byte @8 = FUN_100a3150 / FUN_100a3170 / FUN_100a3190: actor +0x8a6 (arrow), +0x8a7 (plate), +0x8a8 (reader
  not traced). FUN_1002b5e0 for any point but 2, with actor +0x30 bit 4: FUN_10029930, the posed point (the drawn
  bone matrices, so it turns with bone 0's rest quarter turn and the facing and follows the motion).
- Ours: Effects::anchor_points -> Actor::anchors (reset to 2 with each new model), Actor::anchor_at (posed in the actor
  loop, CPU bones for such actors), client anchor_point (arrow 0 / plate 1). Seen live by the user: Laughing Bison's
  plate and arrow over her.

## Cast bar: no bar under Chainspell (2026-11-03)

`FUN_1022b3d0` (the 0x028 category 8 "ca??" handler on us) opens "menu    casttime" only when
`FUN_1021e670(0x30) == 0`, that is only when status **48** (Chainspell) is not in our status icon list
(`DAT_10485a30`, 32 u16, 0xffff holes). With Chainspell up the bar never appears; nothing else changes, and the
"sp??" close still runs. The same scan helper serves any status id, so it is now `magic::has_status(&w.buffs, id)`.

The other two openers already match retail, from the same trace:

- Mode 1 at item use: the bar opens for item record +0x26 x 20 ticks before the c2s 0x037 send (and stays up if the
  send is refused) - `items::use_slot`.
- Mode 4 (event op 0xb4 sub 7): `FUN_1012bfe0` draws only the seconds left, white 0x80808080, with no gauge or
  percent - `magic::draw_cast_bar`'s `cast_event` branch.

## Party window: the pet and fellow rows (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch5-build.md §5 and batch 1 §4) draws two frameless
  rows beside the party window: our pet and, above it (or in its place), our adventuring fellow. Ours had neither.
  - FUN_102041d0 (0x10204462..0x10204597): the rows end 8 px left of the party window when they fit beside the log,
    else they sit over the log's (or log window 2's) right side; first row y = that bottom less 0x17, rows 16 px
    apart. Skipped while a group-8 window is open (lists, config windows, map, full log, macro editor, ...), an
    event runs, or a two-step party pick is on its second stage.
  - FUN_10202960 / FUN_10202a40: the name (fontshp, cut at 102 px with the ellipsis glyph, FUN_101c9d50) in ncol 1
    (pet) / ncol 4 (fellow); with a model the HP gauge (windowps 38 frame, 97 fill, never eased); the pet's TP with
    /showtp (not for the luopans 0xb22..0xb31, only from 0x068 when its index is our pet's).
  - The party-list cursor of `<stpt>` / `<stal>` gets row -1: past the last row (or Up from row 0) it lands on the
    fellow, then row 0; Enter passes the fellow's id or name. The party menu's picks and the mouse can't reach it.
    The hand there is the anc2s hand at the row, tinted by range.
- Ours: client/petrow.rs (origin / draw), target.rs PartyCursor.fellow and fellow_hand, render/screens.rs
  push_shape_limited.

## Name plates: scheduler op 0xb4's lift, and none on luopans (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch12.md item 80): scheduler op 0xb4 (0x1005c81d ->
  0x10062180) starts a task that sets the scheduler actor's +0x8c0 to the op's f32 @8 for s16 @6 x speed ticks. When
  it ends (0x10062140), +0x8c0 goes back to 0. The plate projection FUN_100d04c0 adds +0x8c0 to the anchor's y
  (0x100d04e3). Y is down, so the 8 `cst0` schedulers' -1.5 for 600 ticks raise the plate. The op does not wait.
- Ours: fx/tasks.rs queues `Effects::plate_lifts`; client/mod.rs keeps `Actor::plate_lift` and counts it down by
  frame ticks; `plate_point` adds it.
- Item 79, the plate gates (FUN_100d0510):
  - The chocobo / mount / rod / chair actors (+0xa4 1..4, 0x54, ...) have no plate. Ours draws plates only for
    entities, and those actors are not entities, so this already held.
  - Models 0xb22..0xb31 (the luopans, FUN_10098320, the same test petrow.rs uses for TP) have no plate. They now
    have none.
- Not built:
  - Ending the scheduler's actor link ends the task early (0x10062100). Ours runs the lift to its last tick.
  - 0x100d0710 reads +0x8c0 too *(inf: the arrow's twin)*; ours lifts only the plate.

## Target window: event op 0xb4's named gauge (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch12.md item 79): with the target window's +0x65
  set, FUN_101501a0 draws only a gauge (FUN_101cb090 at (L + 0x1c, T + 0x1d), +0x66 percent) and the name +0x14,
  centred, unsplit, in +0x68.
  - Event op 0xb4 sub 2 (FUN_100b0a00, case 0x100b0b94) sets +0x65 = 1, the 16-byte string var@2 as the name (byte
    15 = 0), white 0x80808080, and val@4 as the percent only when it is 0..100. It opens "menu    targetwi" unless it
    is up. pc += 6.
  - Sub 3 (0x100b0e45) closes the window. Its close hook 0x10150910 clears +0x65.
- Ours: the VM hands sub 2's string and value to the host (`event_vm.rs`, test `target_event_mode_b4`).
  `World::target_event` holds them until sub 3. The HUD draws the target window from it, whatever is targeted:
  the gauge at the percent, the name centred in white, no plate glyph.
- Not changed:
  - Fishing. The note says FUN_10088bd0 puts "Fish" in the same mode (+0x65 = 2), but ours keeps the gauge
    MODLOG's fishing entry describes (FUN_10202af0, under the party window). Which one is right needs a live check.
  - The pet line ("name" / "(master)"). Its master search reads actor +0x74, +0x1fa and +0x1d0 bit 0x100, which
    aren't mapped to our fields yet.

## The busy strip's 0x10: PlayOnline message jobs (2026-11-02)

- Every call of the strip's set / clear (FUN_10221270 / FUN_10221300) read in Rizin (62 call sites; the bit is the
  pushed argument). Bit 0x10 is set at seven sites:
  - FUN_101ff3e0 (msgline's commit; job FUN_100f7340), FUN_101ffc20 (job FUN_100f70e0; called from the search
    results' menu at 0x1020ca93), FUN_101ffdb0 (job FUN_100f7130), FUN_101fff30 (job FUN_100f7230) and FUN_10200080
    (job FUN_100f72b0; called from FUN_102002e0 and mes2frnd's FUN_10200550). Each also sets DAT_10663ac8 (one
    operation at a time) right after.
  - FUN_102007c0 (msglist's load, FUN_100f74b0 / FUN_100f7470) and FUN_10200d70 (FUN_100f75f0) set the bit without
    DAT_10663ac8.
- It is cleared by the jobs' answers: FUN_101ff8a0 / FUN_101ff920 (the callbacks the five jobs above pass),
  FUN_102008f0 (msglist's), FUN_10200230 (mes1rcv's mark-read answer), FUN_10200c90 / FUN_10200fe0, and the small
  function at 0x101ffb10 after /befriend's search.
- Not set by /befriend's search (FUN_101ffa20 sets only DAT_10663ac8, 0x101ffaa3), by Ignore (FUN_10200280: list
  calls only), or by mes1rcv's mark-read (FUN_100f7590 with DAT_10663ac8 at 0x10200217).
- Ours: friends.strip is bit 0x10, set with msgline's commit (friends::send, every mode) and cleared with its
  answer. hudtop counts it. The other setters are not modelled: ours has no wait for msglist's load (local folders)
  and no counterpart for FUN_101ffc20 / FUN_101ffdb0 / FUN_101fff30 / FUN_10200080 / FUN_10200d70 yet (their jobs
  are not identified).

## Name plates: the hidden-name bit

- FUN_10096000 (the plate name getter) returns no name when actor +0x130 bit 7 is set (0x00E u8 @0x2B bit 0x08),
  unless the actor is bound (+0x120 bit 7) to a running event, where its own +0x12e bit 0 / bit 17 rule applies. So
  no plate. LSB sets this bit (HideName) on stealth roamers and on Chigoes, which clear it when engaged and set it
  again when disengaged: retail shows the model with no plate until the fight. Ours: the plate filter in
  client/mod.rs skips `untargetable` actors that are not in the running event's bound list. Live (Caedarva Mire,
  Chigoe 11): the plate is up while it attacks.

## Map markers: a parity pass over mapv3 / mapv2 and the .MRK file (2026-11-12)

<!-- dll-build: 30261102_0 -->

Queue row 141. The gaps row still said "Not built", but the markers were built on 2026-10-22 ("Markers (mapv3 /
mapv2, spec 5 / 7)" above). This is the audit of that build against FFXiMain 30261102_0: every function of the map
window between 0x101f9200 and 0x101fdc00 read in Ghidra, the float and key paths in Rizin. Thirteen things differed
and are fixed here; what was marked *(inf)* in the first entry is settled. Addresses are 30261102_0 (the first
entry's are 30261006_0: FUN_101f80b0 is now FUN_101f96c0, and so on through `dll.py map`).

**The window's marker records.** The map window holds 40 records of 0x20 bytes at +0x174 (flags u16, sprite kind u8
at +2, alpha u8 at +5, map pixel s16 x 2 at +6, label offset (16, 1) at +0xa, colour index 2 at +0x10, name pointer
at +0x18) over 40 file-shaped records of 0x16 bytes at +0x6d4 (x, y, name[16], valid, pad). Sets 0 and 1 (slots
0..19) are the .MRK file; sets 2 and 3 (slots 20..39) are party and alliance members and are never saved. Flags:
0x80 the slot holds a marker, 1 it is shown (fades in), 8 no label.

**The file (FUN_101f96c0 load, FUN_101f98c0 save).**

- The name is `M%03d%02d.MRK` with the zone and the sub-key the map was *asked* for (+0x102), which is the sub-key
  under the player even when the zone only has a key-0 record and that one is shown. Ours used the record's key.
- The layout follows the file's size, not its name: 0x1c0 bytes is magic, CRC, data; any other size is read whole
  and must be 0x1c8 bytes (magic at 0, CRC at 8, data at 0x10). The old name `M%03d%02d_%08d.MRK` is only the
  second name tried. Ours tied each layout to its name.
- A marker exists only when its valid byte is exactly 1 (`cmp byte, 1`); ours took any non-zero byte.
- FUN_101f95f0 only repairs a name with no NUL in its 16 bytes (the 16th becomes 0); it never fails the file.

**Removing keeps the name (FUN_101fa3b0).** Remove clears the valid byte and the 0x80 flag and nothing else: the
name and the pixel stay in the record and in the file. mapv3's draw (FUN_101fd4d0) prints the name of a set 0 / 1
row whether or not it holds a marker, so a removed marker's row keeps its name next to the empty icon, and placing
there again keeps it. Ours wiped the slot. The event ops 0xa8 / 0xb9 call FUN_101fa3b0 and then FUN_101fa440 with
an empty string, so they clear the name but keep the pixel.

**mapv2 closes after every choice (FUN_101fda10).** All three options end in `FUN_1015fee0("menu    mapv2")`: View
scrolls and closes, Place starts the cursor and closes, Remove removes and closes, Rename opens the name entry and
closes. Ours kept mapv2 open behind each of them. View on an empty slot is disabled at open (FUN_101fd930:
`FUN_10119ff0(5, 1)`), as map0's Wide Scan is.

**mapv2's place (FUN_101fd930), was inferred.** FUN_101fd340 takes the rect of mapv3's cursor row (child row + 1,
FUN_10119d90) and the window moves to (row x0 + own x0 - own x1, row y0): its right edge on the row's left edge, its
top on the row's top.

**The name entry (FUN_101fd3a0, FUN_101fd450).** The shared text input, 15 characters, starting from the slot's
name. mapv3's handler (FUN_101fd680) passes Enter, Left and Right to the input (`FUN_101c7ef0(1 / 5 / 4)`), and the
input's done callback sends message 0x11. Messages 6 (Escape), 9 and 0x11 all end in `FUN_101fd450(1)`
(0x101fd83d: `jne 0x101fd87b`), which copies the input's text into the slot. So Escape keeps what was typed, the
same as Enter; ours discarded it.

**Placing (FUN_101fa130, FUN_101fa1a0).** The cursor starts at the cursor point (W x 200 / 512, H / 2) in the
cursor box, speed 8, as built. On Enter the marker goes to
`trunc(cursor / zoom + view + 0.5) + trunc(sprite width x 0.5 / zoom + 0.5)` on both axes, the sprite being the
cursor (keytops3 151, the window's sprite list entry 1 at +0x118; the width is its x1 - x0, words +0x22 / +0x20, read
each time, so a sprite pack that resizes it moves the point too): the centre of the cursor sprite, not its top-left
corner as ours had it.

**Markers show only while mapv3 is open.** mapv3's open (FUN_101fd280) hands the window the 40 records (+0x94,
count 0x28 at +0x7a) and its close (FUN_101fd310) takes them away, and the window's update and draw walk only that
list (FUN_101f0670 0x101f0e5d, FUN_101f01a0). So the markers vanish the moment mapv3 closes, with no fade-out, and
keep their alpha: opening mapv3 again shows them at once. Only a set change fades (FUN_101fc380 → FUN_101fc350 /
FUN_101fc310: flag 1 off for all 40, on for the shown set's slots with 0x80). The alphas reset when the map window
closes (FUN_101fbb60 → FUN_101fc350(1)). Ours faded them out after the close.

**The fade (FUN_101f0560).** dt x 0.5 x 12 a tick up or down (6 a tick, as built). Two blink flags: 4 turns into
0x400 at 0x80 and falls at 12 x 0.5 (the player arrow, as built); 0x1000 turns into 0x2000 and falls at 3 x 0.5
(`sbb eax, eax; and al, 0xf7; add eax, 0xc`), so an unregistered teleport point drops four times slower than it
rises. Ours blinked those at 6 both ways.

**Sets 2 and 3 (FUN_101fa720).** Fixed slots, not a packed list:

- A member of our party ((flags ^ ours) & 3 == 0) takes the first free slot from 20.
- Any other alliance member takes the first free slot from 0x13 + the party window's count for our party
  (DAT_10665548 + 0x13, which counts us), or from 25 when that window does not exist. A slot of 40 or more is
  dropped.
- A slot already holding the same name ends the search: the first position wins. So an s2c 0x0A0 answer does not
  move a member the actors already placed; ours replaced the position.
- Slots 20..29 are set 2 and 30..39 set 3. Set 3 can be shown only when an alliance member landed in it (+0xa48);
  set 2 when it has anyone (+0x10e party count, +0x10f the rest). Ours showed set 3 as a second list of every
  alliance member.
- mapv3's row icon for set 2 is the party one for rows under the party count and the alliance one from there on.
- Members get flags 0x88: no label until the row is picked (FUN_101fa6d0 sets 8 on the set's ten, clears it on the
  pick, scrolls). The flag stays on the record, so the picked label survives a set change; ours forgot it.

**Where members come from.**

- At open (FUN_101f93c0), modes 0 and 5 only and only for a map of the zone we are in: every listed member after us
  whose actor has a model, when the sub-key under *them* equals the sub-key under *us*. Each goes through the s2c
  0x0A0 handler (FUN_101f94d0; in 30261006_0 FUN_101f7db0 calls FUN_101f7ec0 directly), so the pixel is the
  answer's: the record of (our zone, that key), or scale 0x10 when there is none. Event maps and the teleport preview
  get none. Ours filled them in every mode and compared with the shown record's key.
- The menu map opens on set 2 (30261006_0: FUN_101f7810 passes 2 for mode 0 to FUN_101f9a50), then FUN_101fc380(0)
  moves on past empty sets: with members placed, Markers opens on set 2 and asks for positions at once (map0's
  Enter, FUN_101f9270, asks when the set is above 1). Ours started on set 0.
- c2s 0x0D2 (FUN_101fa680, once per map, +0xa45): when Markers opens on set 2 or 3, and on every Left / Right in
  mapv3 whatever the set. A mode 5 map of another zone never asks (FUN_101fa620(0) presets +0xa45). Ours asked only
  when the set was 2 or 3 around the step.
- s2c 0x0A0 (FUN_100f07b0 → FUN_101f94d0): the packet's zone must be our zone, the member not us and listed, and
  the sub-key under the packet's position must equal the sub-key the map was asked for. Ours compared with the
  record's key and with the map's zone.

**Event maps are locked.** FUN_101f8ef0 opens every event map with the lock argument 1 (+0x10a) and set 1 for modes
1 and 4 (set 2 for the others, which have no mapv3). With +0x10a set, mapv3's handler returns at once and its open
leaves the window's input bit alone: no cursor, no keys. Ours let the arrows and Enter work there and only blocked
Escape. Set 0 needs +0xa46, which only modes 0, 5 and 6 work out, so an event map never has it.

**mapv3's names (FUN_101cb320 with 0x44), was inferred.** 0x44 is not a font: it is the width limit of the fitted
fontshp draw (the pen starts 8 in reserve, each glyph adds its width - 1, and at 68 the ellipsis sprite takes over).
Ours drew the whole name.

**The file edits without a window (ops 0x8b / 0xb8 / 0xa8 / 0xb9 with no event map open).** menu_mapframe_fn(4, zone,
key) → FUN_101f8ef0 with its last argument 0: a negative key is the sub-key under the loaded area's origin (0, 0, 0),
not under the player, and the file is named by it. Ours took the key under the player in the zone we are in.

**The sub-key for -1, everywhere (30261006_0: FUN_100b2570, FUN_101f78e0, FUN_101f79e0, FUN_101f7810).** None of
them tests the zone: FUN_101811d0 runs on the loaded collision whatever zone the map is of.

- Ops 0x89 / 0x8d / 0xc8 (FUN_100b9300 / FUN_100b9330 / FUN_100b9370) call FUN_100b2570(1, zone, key, flag, 0): the
  last 0 makes FUN_101f78e0 use the origin, as the file edits do. Ours used the player in our zone and 0 elsewhere
  *(inf)*, so an event map and a file edit of the same zone could name different files.
- The op 0xd4 preview passes 1 (under the player); its reopen and Change Map's mode 5 go through FUN_101f79e0, under
  the player too; the menu map (FUN_101f7810) under the player.

**FUN_100b2570's same-map test.** It keeps the op's mode (DAT_104882b4), zone (DAT_104896e6) and raw key
(DAT_104897f6) and reopens only when the mode or the zone differ, or the new key is not negative and differs from the
kept one. So a key whose sub-map has no record (the key-0 record shown) is still the same map, and further 0x8b
marks land on it. Ours compared with the shown record's key and reopened, dropping the unsaved marks.

**Ops 0xa8 / 0xb9 by sub (FUN_100b9780 / FUN_100b9820).** Sub 1 clears the slot in whatever map the window holds,
with no zone or key test. Sub 0 always goes through the file: FUN_100b2570(4, ...) closes an event map first, loads
the file, and FUN_100b2a60 → FUN_101fa420(1) saves it and closes whatever map was up. Ours cleared the open map's
slot when the zone matched (either sub) and edited the file only otherwise. Ops 0x8b / 0xb8 with no event map open
take the same file path, so they close a map that is up too.

**What that close does to the open map's marks (30261006_0).** They are dropped, not saved:

- The only call of the save, FUN_101f82b0, is in FUN_101fa420 (0x101fa420), and only with +0xa44 set and +0xfc not
  -1.
- An event map's mapframe close (FUN_1015e910 → FUN_1015e790 → FUN_10118f30 → the menu's handler at +0xc, the map
  object, whose +8 is the menu (FUN_10118f40): its vtable 0x1033a8b8 + 8, FUN_101fa550) closes map0 / mapv3 / mapv2 / scanlist / mapscan and frees +0x6c4 / +0x6c8 at once, without a save
  and without storing config 0x8a.
- The mode-4 open (FUN_101f9a50) then clears +0xa44 and loads the file over the records. The change sets +0xa44 again,
  and FUN_100b2a60 → FUN_101fa420(1) saves the file. It closes a map that is still up (the menu map: +0x6c4 still
  set) with the fade (vtable + 0x50, FUN_101ee580) and stores 0x8a.
- When FUN_101f9a50 refuses (on a lift, FUN_10129d90(0x1f) = group 7 0x61; no record for the zone, FUN_101f86b0 →
  0x20 = group 7 0x62), nothing is loaded. The change lands in the open map's records instead (FUN_101f8d50 through
  its +0xfc, FUN_101f8da0, FUN_101f8e30), and FUN_101fa420(1) saves them under that map's name, unsaved marks
  included.
  With no map open, +0xfc is -1 and nothing is saved.

Ours saved the open map's marks on that close. Now `through_file` and `MapWin::close_for_file` do the above.

Ours: client/map.rs (`add_member`, `set_shown`, `locked`, `list_key`, `marker_row`, `draw_list`, `rest_from`,
`sub_key`, `shows_event`, `through_file`, `close_for_file`),
client/mapmark.rs (`MarkFile::read`), the s2c 0x0A0 arm in client/mod.rs. Tests `mapmark::tests` and
`map::marker_tests`. Offscreen: `topbar-shot --map 230,0,0,owned,2000,marker-menu` (a removed row keeping its name,
the ellipsis, mapv2 with its first row disabled). mapv2's first row reads "Mark" in the US sprites (keytops3 5,
disabled 332); the first entry called it View. Not checked against retail footage. Not done: the name entry accepts
ASCII only (retail's is the shared input); the has-a-model test on a member's actor (ours: the actor is known).

## Party dots on the map: the request, the answer, and a live check (2026-11-12)

<!-- dll-build: 30261102_0 -->

Queue row 142. The gaps row still said "Not built", but party positions were built with the markers and their
retail path was re-read for row 141 (the "Where members come from" part of that entry). This is the rest: the two
packets compared with LSB, the answer's handler read once more in Ghidra and Rizin, and a live run with two
characters in a party. Four small things differed in how the answer is taken and are fixed here.

**c2s 0x0D2 (FUN_100f0800).** 8 bytes: ZoneNo u32 at 4, the map window's zone (+0x100, a short, `movsx`). The same
call stores the answer's handler and the map's asked sub-key (+0x102) in the session object (+0x1c794 function
pointer, +0x1c798 the key). Nothing else in the DLL reads or writes those two fields (searched by displacement), so
they are never cleared: the handler set by the first request of a session stays for good. FUN_101fa680 sends it
once per map (+0xa45) and turns on the busy strip (bit 4, FUN_10222880).

**s2c 0x0A0 (FUN_100f07b0).** UniqueID u32 at 4, zone s16 at 8, x / y / z floats at 0xc / 0x10 / 0x14. With no
handler stored the packet does nothing at all. Otherwise it calls the handler with (zone, the *stored* key, id, x,
y, z).

**The handler (FUN_101f94d0).** Busy bit 4 off (FUN_10222910) first, whatever follows. Then: a map window exists,
the id is not ours (+0x3c440), the packet's zone is our zone (+0x3c400), and the sub-key under the position
(FUN_101827a0, 0 with no floor) equals the stored key. The member is looked up by id in the party list; our party's
when the low two flag bits equal ours. The pixel is FUN_101f8a40(zone, stored key, 0) → FUN_101f8b80: the record of
exactly that zone and sub-key, x × (1 / (2560 / |scale|)) × 512 + 0.5 truncated to 16 bits, y negated. Then
FUN_101fa720 places the name on whatever map window is open.

What ours did differently:

- It used the open map's key, not the key stored at the request. Now `Scan::party_key` holds it (set where 0x0D2 is
  sent).
- It took an answer before any map had asked. Now nothing happens until a request has been sent (not even the busy
  strip clears).
- It dropped the answer on a map of another zone. Retail has no such test: a late answer lands on whatever map is
  open (a mode 5 map of another zone never asks itself, but does not refuse one).
- It converted the position through the shown record. Retail looks the record up by (zone, stored key); when the
  zone has no record for that key (the key-0 record is shown instead) the lookup returns -1 and FUN_101f8bd0 reads
  the scale byte 14 bytes before the table, 0x103832af, which is 0x10 in this build. Ours now does the same
  (`reply_px`).
- With no collision loaded ours let any position pass; retail's key is 0 then.
- The members placed from the actors at open take the same path (30261006_0: FUN_101f7db0 calls the handler,
  FUN_101f7ec0, with our zone and the sub-key under us), so their pixel uses the same lookup and 0x10 default. Ours
  converted them through the shown record, 16 times off the answer's pixel on a zone with only a key-0 record.

The answer is now applied with the other map requests (`map::Cmd::Party`), where the map records are.

**LSB.** Both layouts match (src/map/packets/c2s/0x0d2_map_group.h, s2c/0x0a0_map_group.h). LSB refuses the request
during an event and when ZoneNo is not the character's zone; it answers with one 0x0A0 for every party and alliance
member in the same zone and Mog House state, the asker included (the client drops the asker's id). Nothing to change on
the server.

**Live (test server, Bastok Markets, two accounts).** Opencs invited Partyb (`/pcmd add`), Partyb joined. Markers →
Right asked for positions and stayed on set 1; the next Right showed set 2 with Partyb, picking the row labelled it
and scrolled to it. With Partyb standing next to Opencs the dot came from the actor (FUN_101f93c0); after Partyb
warped 148 yalms away (out of actor range, by the third home point) and the map was reopened, the dot was at the
home point: placed by the 0x0A0 answer. Not checked live: alliance members (set 3), a member on another sub-map.

Ours: client/map.rs (`Cmd::Party`, `reply_px`, `px_of`, `party_pos`), the `AskParty` arm in client/mod.rs,
`Scan::party_key` in client/widescan.rs. Test `map::marker_tests::reply_pixel_and_placing`.

## Zone 0x11e: the battlefield sidebar and map overlay (2026-11-17)

<!-- dll-build: 30261102_0 -->

Follow-up to "Zone-in: the handler walk's c2s 0x0DB, 0x112 and 0x05A; s2c 0x072": the readers of s2c 0x072's two
blocks and the c2s 0x112 kind 2 send. All of them are gated to zone 0x11e, which has no area name in this client.

- Sidebar: the compass draw FUN_102219c0 (ECX = the compass struct DAT_1066803c) calls FUN_10220a20 first, then the
  objective bars (FUN_102212f0). FUN_10220a20: our entity (FUN_101cdac0) with +0x1d0 bit 10 (team byte +0x1ff in 2..99,
  FUN_1008e290); +0x1ff 0x28..0x2b draws nothing; 8 / 9 draws nothing outside zone 0x11e (session +0x3c400), and in
  it FUN_10220f60 then FUN_10220a90; any other team byte FUN_10220a90 alone (the Conflict sidebar, not built).
- FUN_10220f60 at FUN_10220970's rect (our objective anchor: x 16, the bottom of cnttime / casttime / gaugewin /
  titlewin), y = its bottom:
  - y + 4, FUN_102210a0: glyph 0xa9 (sprite font, white); FUN_101cc660 at (+0x1a, +7) of record 1's first field
    (FUN_101f8810(1)); "Base" (0x10386fdc) at (+0x14, 0) in name colour 0x13 (DAT_104e2d9c = table 0x104e2d50 [0x13]);
    FUN_101cc800 at (+0x24, +0x11) of FUN_101f8870(1) = record 1's third field x 100 / 15000.
  - y + 0x20, FUN_10221190: FUN_101ccb20 at (+0x10, +7) of FUN_101f87d0(1, 2) = record 1's second field x 100 / (both
    sides' second fields); glyph 0xa9 at (0, 0), glyph 0xab at (+0x50, 0).
  - y + 0x34: as y + 4 for record 2, glyph 0xab, name colour 0x12 (DAT_104e2d98).
  - y + 0x52, FUN_10221120: glyph 0xaa, then "x %02d" (0x10386fe4) of the block's 3-bit value at +0x10.
- The gauges: FUN_101cc660 -> FUN_101cc5d0 -> FUN_101cc4d0 with windowps 97 / 38 (lib 1 +0x184 / +0x98), FUN_101cc800
  with 98 / 39 (+0x188 / +0x9c) and the fill 0.7 wide. FUN_101cc4d0(v, &st): equal, the fill to v; else the fill to
  min and a ghost to max; then st += trunc((v - st) x 0.15) (0x1032be5c), or st = v when that is 0. FUN_101cc2d0: out of
  [0, 1] counts as 0; the fill (blend 8) when lo x 100 + 0.5 truncates to non-zero; the ghost (0x30808080) at x + 4 +
  trunc(fill width x lo), (hi - lo) x sx wide; the frame 0x30505050 while lo is 0. FUN_101ccb20 -> FUN_101cca00 ->
  FUN_101cc850: f = min(v, st) x 0.01; 0x80001080 to f, 0x80801000 for 1 - f (each clamped and rounded as above),
  frame 38 in 0x80808080. The state bytes are the compass struct's +1, +2, +4, +5, +6, zeroed once by FUN_102204c0
  (FUN_10010d20 -> FUN_10222db0 -> FUN_10220340).
- Map overlay: win_mapframe_v10 = the base draw, FUN_101fbfd0 (the player arrow, the grid text), FUN_101fc130.
  FUN_101fc130 runs while FUN_101fc0c0 holds: the map's record (+0xfc >= 0), its zone (+0x100) 0x11e, titlewin open
  (DAT_10579638 +8) and the player's record set (+0x98, FUN_101fa4b0). FUN_101fc150(i) for i 0..9 while the overlay
  block is valid: (x, z) = the record's third and fourth fields to map pixels (FUN_101f8b80 = our Region::px) and to
  the window (FUN_101f11d0: (px - +0x6c - +0x24) x +0x58 + 0.5, truncated); keytops3 150 (lib 2, table 0x10383240
  [1]) at (-6, -6), blend 0x48, colour by the second field (table 0x1033b904: 0x80202020, 0x80001080, 0x80801000; 3 or
  more the first); "#%02d" of i at (+10, -2); a second field other than 0 adds FUN_101fc270 at (-13, +10): windowps 97
  at (+2, +1) scaled (min(first field x 0.6 x 0.01, 1), 0.72) in that colour (blend 8), windowps 38 scaled (0.6, 0.8)
  in 0x80404040 (blend 0x48).
- Kind 2: FUN_101fb060 (every mapframe setup: main menu, /map, an event map or illustration, Change Map, the preview,
  the Primer) ends with FUN_101fc100: FUN_101fbc90(.., 2) while FUN_101fc0c0 holds. FUN_10098100 sends only while the
  sidebar callback is clear, so in zone 0x11e it goes once the zone-in's kind 0 has been answered.
- Ours: battlefield.rs (draw_sidebar, draw_overlay, map_set_up, the getters), MapWin::battlefield / title_up set
  each frame, World::title_up (GameUi::was_up: the last walk's titlewin, read without opening it). The gauges ease
  only on frames the sidebar is drawn, as retail's draw does: one step at the first draw, then 30 a second, and a
  frame without the sidebar drops the time since (Battlefield::frame / ease).
- Not built: FUN_10220a90 (the Conflict sidebar of the entity's +0x27c..+0x298, which we do not parse).
- Not matched exactly: the sidebar draws in the classic UI only, with the objective bars (the modern layer has no
  panel for it); the gauge
  bytes start at 0 with each World, retail's once a run; FUN_101f87d0 with both second fields 0 is an integer divide
  fault in retail, 0 in ours; titlewin's "open" is our window walk's (last frame's) view.
- Tests: battlefield.rs (getters, the ease step and its per-draw timing, the gates, kind 2).
