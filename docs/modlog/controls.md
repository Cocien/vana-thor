# Controls and the camera

Keys, targeting, the mouse, the camera, movement modes, lock-on, autorun, the gamepad.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Targeting keys (2026-10-22)

From the targeting spec (scratchpad target_spec/SPEC.md; current-build addresses, old -> new in
~/ffxi/lab/current/tables_port/funcmap.json).
- Tab / Num0 (key fn 0x84) and with Shift (0x97): FUN_10158ca0. No valid target: FUN_10083620, the nearest actor in
  front of the character's facing (local forward >= 0, distance^2 < 2500). With a target: screen order,
  FUN_10083d00 right / FUN_10083b40 left, key x_view / max(|z_view|, 1) x focal (DAT_104568fc+0x2f4), candidates
  within 50 of the camera, smallest step under 3600; none that way wraps to the far end the other way (Tab: the
  leftmost); nothing else: the nearest. No line of sight, no height test, behind-camera actors included.
- Filter FUN_10083430 (no prompt): no name test; rejects self, actors not drawn (+0xb2 != 0, +0x8c < 0), dead or
  despawning monsters (status 2 / 3), event-untargetable (+0x128 bit 4, event ops 0x12..0x15: not done), Mog House
  layout furniture (+0xc0 == 2), and two options off by default (config 0x97, 0xaa). Doors are candidates.
- Enter with no target: the same nearest pick, only targeted; with none, "menu playermo" (the action menu).
- F8 (0x4d) nearest monster else non-PC; Ctrl+F8 (0xab) monsters only; F10 (0x52) / Alt+F8 (0xac) NPC or monster
  else non-PC; F9 (0x4e) nearest PC. All FUN_10083f20 in the nearest frame. F1 / F2..F6 / F11 / F12 (self, party,
  alliance) wait on self targets and the party list.
- Ours: client/target.rs cycle / nearest / nearest_kind / enter_nearest. Entity kind bits inferred from ours: PC by
  id, door, monster, else NPC.

## Mouse cursor (2026-10-22)

From the cursor spec (scratchpad cursor_spec/SPEC.md; current build).
- Config 0021 (DAT_10456bf8, "hardware cursor", default 0): 0 = the game draws its sprite cursor (FUN_10124eb0,
  after all window layers, UI pixels) and hides the system pointer; != 0 = Windows cursors from the game folder
  (LoadCursorFromFileA, 18 at 0x1034fbb0: mousenor, mousehit, oarw_* (loaded, never selected), arw_n..arw_nw).
  mousenor.cur is referenced by nothing.
- Sprite table 0x1036e4c8 by kind (+0x4c): 0 anc_m1, 1 / 2 anc_m2 (with an additive "photobut" glow), 3 anc_scro,
  4 kaipage x2, 5 kaipage x2 tint 0x80202080, 6 anc_m1; all in 39542. One sprite step per drawn frame (30 fps: per
  2 ticks, inf), cycle 0..5 then 0 again (a null sprite resets the counter). Rotation for 4 / 5:
  x' = x cos - y sin, y' = x sin + y cos, then scale; position - 0.5.
- Kind (FUN_10125360): field 2 over an actor (FUN_10083750) else 0; a focused window 1 over an enabled item; 3 / 6
  scroll thumb / autoscroll; 4 left-drag walk, 5 right-drag camera with angle atan2(dy, dx) - pi/2 from the press
  point and +0xa6 = arw index by 45 deg bins (10 n .. 17 nw); +0xa6 only changes in state 5. Windows cursor: 0 for
  kinds 0 / 3 / 6, 1 for 1 / 2, +0xa6 for 4 / 5. Screen edges don't change the cursor.
- Shown on motion (window messages: only past 2 px) or a mouse button; hidden by other key functions (not during a
  drag), with the UI hidden, in movies, and at start until the mouse moves.
- Ours: dat/cursor.rs (.ani / .cur), client/mousecur.rs. Our mouse scheme differs (both drags turn the camera, both
  buttons run), so a drag shows the camera arrow and both buttons the move arrow pointing ahead. Not done: kind 1 over
  menu items, 3 / 6, hiding with the UI.

## Tab candidates: the per-frame visibility cull (2026-10-23)

From the cull spec (scratchpad tabcull/SPEC.md).
- The filter's +0xb2 test is what keeps Tab on screen: bit 0 is cleared each frame by the actor update
  FUN_100c63d0 and set again when the skeleton bounding box (6 floats at the end of the point table, L + 0x18 i;
  i by status: 2 dead, 1 engaged / sitting / riding, else 0) is missing, wholly behind the near plane (0.1), past the
  draw distance, not faded in (+0x59c == 0), off the viewport after projection (corners pulled to -P._22), or fails
  FUN_1006c280's occlusion test: the rect at zmin + 0.25 (zmax - zmin) depth-tested against the scene, any passing
  sample visible; each actor every 4th frame, a hidden one reported hidden once more on its way back. Doors: a 0.6
  cube at the door position, every frame. +0x8c is the farthest corner's depth (the sort key), not a visibility test.
- FUN_10082d70 sorts ascending (near first). Config 0x3c (characters displayed) only skips mesh draws past the cap;
  actors past it stay targetable.
- Ours: client/mod.rs box_on_screen / box_corners / box_index, World::visible; render/occlusion.rs (an 8 x 8 sample
  compute pass over the scene depth every frame, read back a frame or two late; no hysteresis).

## UI hide, screenshots, Pause (2026-10-23)

- Key function 0x56 (Scroll Lock / ], FUN_10160710): menu manager +0xb4 toggles the UI; nothing draws (cursor
  too); Esc shows it again (consumed); any game-state change (zoning) shows it.
- Key function 0x55 (Print Screen, FUN_101d0c70 state machine -> FUN_101d0ab0 / FUN_101d0ea0): only with the UI
  hidden, in the field (game state 0x60), map closed. Shutter SE "0016" (FUN_10037fb0), then the capture next frame.
  Name "%c%c%c%02d%02d%02d%02d%02d%02d%c": the first three letters of the player's name (zone object +0x3c3a4, the
  chat name), local yy mm dd hh mm ss, 'a' + a same-second counter % 10; ".jpg" in the working folder, or
  "screenshots\%s.jpg" under a setting (DAT_10456ae0 / DAT_10456a84). Success: group 9 0x42 (with a remaining-count
  part from group 10 0x6e, 200 - n); failure: SE "0004" and group 7 0x8d. Ours: PNG in the game folder's
  screenshots, the count part left out, group 7 not loaded.
- Key function 0x13 (Pause, FUN_101609f0): the Log out prompt (comyn), in the field, not engaged, UI shown, no event.
- Correction to "First person": the eye uses attach point 12 (point 6 resting / seated) through vt+0x1c4, not bone
  12 (FUN_10020ba0); point 12 is on the root at head height.

## Party roster and F-key targets (2026-10-23)

From the party spec (scratchpad party/SPEC.md; current addresses).
- Roster G+0x57d8 (G = DAT_104dfd98): list 0, 20 records x 0x70, record 0 ourselves (refreshed with our name, id,
  ActIndex and zone by FUN_100e8b80). Kinds 0 / 5 both use list 0.
- s2c 0x0C8 GROUP_TBL (LAB_100e9ee0): 20 x {id, ActIndex u16, flags u8, zone u16} from @8; present ids updated or
  allocated (FUN_100ea140: first free, else the oldest update), zone and marker set on a change; every other record
  zeroed (the only removal). 0x0DD (100ea390): updates only listed ids (ours = record 0), marker +0x30 = ZoneNo @0x20
  (LSB: only when elsewhere); own GAttr G+0x97f8. 0x0E2 (100ea570): same, creates, zone set, marker 0 (LSB never
  sends it). 0x0DF (100e9cc0): HP / MP / TP / jobs of listed ids. A nameless member asks c2s 0x076 {u8 0}.
- Slots DAT_10663ad8 (18 x 0x7c, FUN_10201fb0 / FUN_10202b80): self first in party 0, our party number's members
  0..5, other numbers 6..11 then 12..17; leaders per party (flag 4) and the alliance leader (flag 8); "ptw0" iff our
  party has no leader, else "ptwN". Our slot 0 too takes its party number and leader bits from record 0's +0x34
  (written by 0x0C8 as for anyone), not from our GAttr G+0x97f8: we stay in slot 0, but a table-only change
  can change its party number or leader bits (calling trusts sets our leader bit 4: ptw0 to ptw3).
- F1 / F7 (0x46 / 0x4c) target ourselves (we are an ordinary entity in retail); F2..F6 (0x47..0x4b) slots 1..5, F11
  (0x53) slot 6, F12 (0x54) slot 12 (FUN_102033c0: used, in our zone, no marker, model loaded; no distance). A re-pick
  of the same target plays "0010" again. Lock-on refuses self; Enter on self opens playermo.
- Ours: client/party.rs (Roster, Slots, tests), target::pick / slot_target, self_entity for the target window,
  invalid() keeps a self target. Not done: the party windows' rows (only our row draws), party name colours, battle
  music count, the effects filter's party class.

## Mouse picking in the world (2026-10-23; spec: scratchpad mousepick/SPEC.md)

- FUN_10083750 (the hover via FUN_10126270 every frame, the click via FUN_10158d90): pointer in NDC from UI pixels;
  the actor list near-first (FUN_10082d70: the box's farthest corner depth); filter FUN_10083430 with the target
  object's kinds, **self allowed** outside a prompt (T+0x60 = all, bit 0x200), inside one only with 0x200; no name
  test, no distance limit. First candidate whose rect holds the pointer (inclusive) with every corner in front, then
  whose fine test hits, wins (the fine test's depth is never written: in effect the first hit near-first).
- Rect (FUN_100cfc10): the status box (FUN_100cfad0) as a plain box, x {b2, b3}, y {b0, b1}, z {b4, b5}; b0 == b1
  widened by 1, then b2 == b0 (sic) widens b2 / b3; RotY(yaw) x Translate(pos), no scale, no tilt. No box: not
  pickable. Doors without a region box (FUN_100ad320): a 0.5-tall box at the door, always a hit inside it (the RID
  box path is not done; "StreetLamp" without one is not pickable).
- Fine test (FUN_100cff40): fading-in actors (+0x59c < 0.01) miss; <= 2 bones hit; circles at each geometry bone
  (skeleton byte bit 0x80: bones a loaded mesh weights and their ancestors) whose parent has geometry too, the parent
  and the midpoint, radius 0.4 x the segment's NDC length (no aspect correction); else circles around attach points 1
  and 3 of world radius 0.75 x min(L13, L15) + 0.25 x max(L13, L15) (horizontal offsets of points 13 / 15).
  Ours reads the bones back from the GPU pose (render/points.rs) for the actors whose rect held the pointer, a
  frame or two late; before any came back the rect decides *(inf)*.
- Clicks (FUN_101585f0, results 0x16 left / 0x17 right from key functions 0x8b / 0x8c): left on another actor
  targets it; on the target, on nothing with a target, or on a refused actor: the confirm FUN_10158db0 (talk to an
  NPC, else "menu    playermo"); on nothing without a target: playermo (no nearest search, unlike Enter). Locked
  (no prompt): no pick, every click is the confirm, so a locked monster opens the action menu (the earlier note
  "monsters take no action" was wrong). Right: cancels the prompt, clears an unlocked target, or with none stops
  autorun. A drag (65 UI px^2 from the press or 25 ticks held, FUN_10125040) release only picks. After a confirm
  the rest of the frame's keys fail (FUN_10123ea0); ours swallows the click for the windows. In a prompt the click
  moves the pick or, unchanged, confirms it (confirm_sub). Blocked during an event, typing, a focused window
  (unless a prompt is up), the UI hidden.
- Ours: App::under_pointer / fine_hit, target::mouse_candidate / click / confirm_target (Enter uses it too),
  App::mouse_button (window and test-script pointer events alike). Not done: the hover's frame lag, the talk lock,
  the Num+ focus mode gate, the ground point (T+0x22).
- Live (Lnxcsfix, Mog House): a click on ourselves targets us, a second opens the action menu; right click clears;
  a click on the moogle targets it, a second talks (myroom through s2c 0x02E).

## Log focus and the camera keys (2026-10-24)

- FUN_10151550's state (ours `log_focus`) stays at 1 when Escape (logwindo message 6) or another window unfocuses
  the log; only the focus itself takes the arrow keys. Ours gated the camera on the state, so after Escape or a menu
  the arrows did nothing until the next Num+ reset it (user's run, 2026-10-24: `log_focus 1`, no window open). The
  camera gate now reads the focus (`log_active`, or the status icons at state 2); F12 shows both.

## Text fields block the game keys (2026-10-25)

- Retail's "typing" test (FUN_101adbd0) is the text engine in mode 4 (the chat line) or 5 (a window's field), so key
  functions with mask 0x41 and movement are off in every text field, not only the chat line. Ours told the input layer
  only about the chat line (Frame.typing = World.typing): letters typed into a macro title or line, a book or set name,
  a search name, a linkshell name, a bazaar comment, a mail name, a map marker, the GM call field or the event input
  window also moved the character and ran their key functions (user report, macro editor). Now text_field_open() feeds
  Frame.typing and the log cycle (key function 0x78) test.

## Camera collision as retail (2026-10-25)

FUN_1001ee60 [2019 FUN_1001e030], the same code in both builds (details at the end of this entry).

- Correction to "Free camera": there is no sweep from the frame's start eye. The final ray runs from a stack copy of
  the **look** (2019 asm 0x1001fc5d `[ESP+0xe4]`, slot +0xe0; Ghidra's `local_114` label is wrong). Ours swept from
  the tick's start eye and stopped 0.2 short, which froze the orbit whenever that chord clipped relief (pilasters,
  door frames, crate corners, uneven ground under a low eye): the user's "camera gets stuck".
- Per tick now (ours; retail per frame): (A) when the unlock hold is over, the look -> eye ray puts the eye 0.5 in
  front of a hit, toward the look (no lower bound), or, blocked with no camera input after 4 trail points, path mode;
  an unblocked view records the look's trail (FUN_1001e320: a point 0.1 from the newest, count a wrapping i8). Path mode
  replaces chase, spring, height memory and (A): the eye eases 5 % a tick toward the oldest point, ends within 0.05,
  on camera input, or with the look 10 away. Then the tail, shared with the locked branch: (B) when the eye moved more
  than 0.005 this tick *(inf: retail 0.01 a frame)* or in the 120 ticks after face() *(inf: 60 frames after a zone load)*,
  0.17 clear of the floor below, else 0.17 under the ceiling above (each within 10); (C) the side bar (+-0.17 along the
  camera x: two faces crossing it move the eye until the +x end touches the face nearest the -x end; one face, the same
  point within 1e-4 from both ends *(inf)*, changes nothing); (D) free branch outside the unlock hold: the eye 0.2 in front
  of what the look -> eye ray hits; (E) a move under 0.0001 snaps back.
- Chase cam's push gate: with 0x91 on and the eye 1..3 out horizontally, a hit within 3.1 out from the look stops the
  spring's push that tick.
- Locked: the player (y - 1) -> eye ray, 0.2 in front (no lower bound), then the tail without (D).
- The camera's segment test (Ground::cam_ray = FUN_10169140 / FUN_1016b1d0): pieces of 1 + trunc(len / 4), the first
  with a hit; per piece the MZB cells within 2 of its start (none off the grid), object y range against the piece,
  closed doors' boxes, both sides, 0 <= t < 1, edges inclusive 1e-4, the hit strictly nearest the start. Faces with a
  non-zero mesh word (+0xe) and v2 bit 14 are camera-passable (crate / stall sides and low walls in towns, some trunks):
  collision.rs keeps them as `cam_pass`. The floor ray keeps every face. Characters are never tested.
- Not done yet: Mog House furniture in the camera ray. (The near-camera character fade: done since, section "The
  near-camera character fade".)

From the research notes:
- Globals (current [2019]): path mode DAT_10456d70 [DAT_10444458]; manual hold (10 after input or a spring push)
  DAT_10456d74 [DAT_1044445c]; unlock hold (20 after the lock, 8 after first person) DAT_10456d7c [DAT_10444464];
  zone-in countdown (60 frames, set by FUN_10184380 -> FUN_1001d480) DAT_10456d80 [DAT_10444468]; first person
  DAT_10487f80 [DAT_10475578]; collision manager `[0x10631f24] + 0x178` [`[0x105ec9cc]`]. Camera object: the trail
  buffer +0xbc (4 points, stride 0xc), its count +0xf0 (i8).
- Constants (current): 0.5 @0x10329a08, 0.2 @0x1032a39c, 0.17 @0x1032a398, 0.01 @0x10329a18, 0.0001 @0x1032a1a8,
  0.05 @0x1032a3e0, 10 @0x10329cec, the trail step 0.1 @0x1032a378; 3.1 is an immediate (0x40466666).
- Calls (current [2019]): segment test FUN_101815b0 -> FUN_10169140 -> FUN_1016b1d0 [FUN_1017a6b0 -> FUN_10162320 ->
  FUN_101643b0]; floor ray FUN_10181210 -> FUN_101693b0 [FUN_1017a310 -> FUN_10162590]; ceiling ray FUN_10181370 ->
  FUN_1016b1d0 [FUN_1017a470]. FUN_101815b0 has only the camera's six calls, so the face skip is a camera rule; the
  ceiling ray reaches FUN_1016b1d0 directly and gets the skip and the furniture too. First person (FUN_10021110
  [FUN_100202e0]) has no collision calls.
- Piece test FUN_1016b1d0: cell lists with head bit 0x2000 (open doors) are skipped; an object whose +0xbc equals the
  loaded sub-area id (manager +4) is skipped. The skip bit is byte 5 of the 8-byte face record & 0x40 (v2 bit 14); the
  loader FUN_10161130 never writes it (it only sets v1 bit 14 for zero-length edges), so it comes from the file. Inside
  test FUN_10165570: every component of (b - a) x (p - a) times the same component of the face normal >= -0.0001. A
  hit also writes the manager's normal, surface type and area / map key / lights; the camera reads only the point.
- Furniture in that test: only while DAT_106631d4 (the Mog House object) is set, config 0x99 bit 6 is clear and
  FUN_101d5fe0 is false; every XiModelActor with a collision box (+0x5c4), FUN_1016c5d0 [FUN_101657b0].
- Floor ray FUN_101693b0: cells +-1 (+-2 with the loader flag +0x3413a), no camera skip, no actors, nearest hit to the
  start. Ceiling ray: FUN_1016b1d0 from (x + 1e-6, y, z + 1e-6) to 10 above.
- Side bar (current 0x10020846..0x10020a62): X = normalize(cross((0, -1, 0), eye - look)), the x axis of the look-at
  matrix (FUN_10021c10, D3DXMatrixLookAtRH, up from camera +0xa8). h1 = the first hit of R -> L, h2 of L -> R (L / R =
  eye -+ 0.17 X); x1 / x2 = their camera-space x. h1: eye = eye0 + (x1 + 0.17) X; then h2: eye = eye0 + (x2 - 0.17) X,
  which wins when both hit. Retail compares h1 == h2 exactly.
- Camera-passable faces in the current install (distinct meshes): East Ronfaure 62, La Theine 530, Jugner Forest
  1054, Southern San d'Oria 812 (948 as placed, all walls, 1..4 units), Northern San d'Oria 944. The flagged meshes'
  floor faces are mostly not flagged, so the floor ray still stands on them.

## Zone-in ends autorun and first person (2026-10-26)

- FUN_10011a00 state 5 (each zone-in, +0x48 == 0) zeroes DAT_10487f80 (first person: FUN_100a8cc0, toggled by key
  function 0x10) and DAT_10487f81 (autorun: FUN_100a6070), and DAT_1047d694 (a toggle of FUN_100790e0, not
  identified). Written directly, so no "Follow canceled." line (FUN_100a6070(0) prints group 9 0x41). Ours: the
  0x00A zone reset clears autorun, its vector, /follow and first person. User report: autorun kept running after a
  zone line.
- Live (Lnxcsfix): Num7 and Num5 in Southern San d'Oria, a GM zone change: standing, third person after zone-in.

## Gamepad (2026-11-03)

From the 30261006_0 decompile; ours in client/gamepad.rs (gilrs for the device), input.rs, target.rs, mod.rs.

- Registry (HKLM ...\SquareEnix\FinalFantasyXI, read once by FUN_10002840; the pad manager DAT_10455c20):
  padmode000 (FUN_10005490: six flags, [0] 0x10455c34 pad on, [1] force feedback, [2] axis codes 7 / 8 (sliders),
  [3] 9 / 10 (POV as axes), [4] background input, [5] XInput through xinputdll.dll), padsin000 (FUN_10005130),
  padexsin000 (FUN_10005320), padguid000 (the device). The DLL holds no default padsin: with none the maps stay
  empty and the pad does nothing; FFXiPadConfig.exe (FUN_101bcb60 -> FUN_101bccb0: Tools{,US,EU}\FFXiPadConfig.exe
  -game, unless a "FINAL FANTASY XI GAMEPAD Config" window is up) writes them. Ours: config gamepad (Settings > Client
  > Gamepad, on by default), gamepad_padsin / gamepad_padexsin in the registry's format (empty: FFXiPadConfig's
  XInput layout, "8,9,13,12,10,0,1,3,2,15,-1,-1,14,-33,-33,32,32,-36,-36,35,35,6,7,5,4,11,-1,-1,-1,-1,-1,-1").
- padsin: up to 32 numbers (strtok " ,"), position p to slot by 0x1034f930 (8 9 14 13 10 3 1 0 2 16 25 26 15 23 24 22
  21 19 20 18 17 6 7 5 4 12 31 32 33 34 35 36). A value under 32 is a button: XInput's virtual numbers (table
  0x10329810: 0 B, 1 X, 2 Y, 3 A, 4 / 5 / 6 / 7 d-pad right / left / up / down, 8 LB, 9 LT, 10 L3, 11 RB, 12 RT, 13 R3,
  14 Start, 15 Back), whose pad bit is 1 << slot. 32 and up is an axis on slots 17..24 (sticks) or 4..7 (the d-pad):
  code |v| - 31, 1 lX, 2 lY, 3 lZ, 4 lRx, 5 lRy, 6 lRz, 7 / 8 sliders, 9 / 10 the POV; negative inverts. With slot 31
  mapped: DAT_10455c3c = slot 17 on the movement X axis (slot 21), DAT_10455c3b = slot 4 on it; else the stick mode
  DAT_10455c3e = 0. padexsin is parsed the same into the alternate button map (0x10456048) and sets the two flags
  too; its axes are never used.
- Slots by position (role, key functions): 0 slot 8 LB (0x12, 0x15, 0x1c autorun, 0x1f, 0x99), 1 slot 9 LT (0x16,
  0x21, 0x86, 0x89, 0x9b, 0xa8, 0xaf, 0xb0..0xb3, 0xb5, 0xb6), 2 slot 14 R3 (0x10, 0x7d, 0x98, 0x9b, 0xa7), 3 slot
  13 RT (0x17, 0x20, 0x85, 0x8a, 0x9a, 0x9b, 0xa8, 0xaf, 0xb0..0xb3, 0xb5, 0xb6), 4 slot 10 L3 (0x30 lock on, 0x44
  /heal, 0x7e, 0x99, 0x9b, 0xa6), 5 slot 3 B (0x0f, 0x90, 0x92, 0x94, 0x95, 0x9c), 6 slot 1 X (0x18, 0x19, 0x25,
  0x35, 0x8d), 7 slot 0 A (0x0d, 0x0e, 0x8f, 0x91, 0x93), 8 slot 2 Y (0x11, 0x22, 0x78), 9 slot 16 Back (0x26, 0x2f,
  0x56), 10 slot 25 (held: the movement stick is the d-pad), 11 slot 26 (held: it is the camera), 12 slot 15 Start
  (0x13, 0x14), 13 / 14 slots 23 / 24 move forward / back, 15 / 16 slots 22 / 21 move left / right, 17 / 18 slots 19 /
  20 camera up / down, 19 / 20 slots 18 / 17 camera left / right, 21..24 slots 6 / 7 / 5 / 4 d-pad up / down / left
  / right (0x00..0x03, 0x27..0x2e, 0x31..0x34, 0xb0..0xb3, 0xb5, 0xb6), 25 slot 12 RB (0x1a, 0x1e, 0x24, 0x98), 26
  slot 31 (a press steps the stick mode), 27 / 28 slots 32 / 33 (0xb7 / 0xb8), 29 slot 34 (held: the alternate map),
  30 / 31 slots 35 / 36 (0xb9 / 0xba). The second word (+0x224) holds slots 32..63.
- FUN_10005a40 each frame: the pad word +0x220 held, +0x228 pressed, +0x230 released, +0x238 repeat; stick bytes
  +0x250 / +0x251 camera X / Y, +0x252 / +0x253 movement X / Y (0x80 + value). XInput branch (ours follows it):
  - buttons through the map (the alternate one, for every button but slot 34's own, while slot 34 is held);
  - thumbs as v x 127 >> 15; axis codes through jump table 0x100077fc from padsin's axis map only (code 3 writes zero,
    6 and up are skipped); then a button on a stick slot sets ±127 over the axis;
  - DAT_10455c3b zeroes the d-pad axis values, DAT_10455c3c the camera's;
  - slot 25 held: the d-pad values = the movement stick and the real d-pad bits (slots 4..7) dropped; else slot 26 or
    mode 2: the camera = the movement stick; else mode 1: the d-pad = it; the movement stick is then zero;
  - each stick axis under 42 is zeroed separately; no rescale and no clamp (the 0x25cd rescale and the clamp to 127
    are the DirectInput branch's, asm 0x10006753);
  - the d-pad from its axis values at ±64 (>= 64 right / down, <= -64 left / up);
  - repeat: +0x248 adds FUN_10014cf0's ticks; past +0x94 (16) the held bits repeat and it drops by DAT_10329990
    (2): the press, then 18 ticks and every 4 at retail's 2-tick frame (as the keys, "Input layer").
  - slot 31's press: the mode steps 1, 2, 0, skipping 1 without DAT_10455c3b and 2 without DAT_10455c3c.
- Ours: the dead zone is round (config gamepad_deadzone, 0.33 = 42 / 127; Settings > Client > Stick Dead Zone): a
  stick's two axes are zeroed together while its push is under it, where retail's per-axis zeroing snaps a stick
  within ~19 degrees of an axis onto it (the character turned in jumps). Window arrows from the d-pad repeat on the
  same 2-tick counter.
- Windows (FUN_101ab820, while one has the focus): key functions become window events (FUN_1015dd00): d-pad 0x2b /
  0x2c / 0x2d / 0x2e -> 2 / 1 / 3 / 4, 0x93 A pressed / repeat / released -> 5 / 0x1d / 0x20, 0x94 B -> 6 (0x1e /
  0x1f held-released), 0x18 X -> 7, 0x11 Y -> 8, 0x1e RB -> 0x11, 0x1f LB -> 0x15, 0x14 Start -> 0x12, 0x86 LT -> 0x0a,
  0x85 RT -> 0x0b, 0x22 -> 0x0c, 0x24 -> 0x0e, 0x25 -> 0x0f, 0x26 -> 0x10, 0x2f -> 0x13. The generic list
  (FUN_10118260) takes cursor, confirm and cancel; the rest go to the window's OnKey (vtable +0x18), and only the
  text-input windows read the others (the software keyboard keypad / keypadus FUN_101af190: RB 0x11 Enter, LB 0x15
  Backspace; msgline, comment, fep, keyselec / keypad2 / keypad3). Ours: our windows read egui keys, so confirm /
  cancel / main menu (slots 0 / 3 / 1) also send Enter / Escape / Num-, and the d-pad the arrows with a window or a
  palette up; LT / RT (0xa8) ride on the arrows as Ctrl (page), both as Alt (0xb5 / 0xb6, the bag switch).
- Ours: with a window up the pad's LB / RB send Shift+Tab / Tab (and leave the pad word, so LB's 0x1c autorun does
  not fire), and the modern tabbed windows turn their tabs with them (storage, journal, settings, job points, equip
  sets, the concierge's filters; World::key_shift is the dispatched key's Shift). Classic windows have no tabs.
- RB 0x24: outside an event (FUN_1015dce0) it opens the chat line (the chat object DAT_10662d40's vtable 0); with the
  UI hidden the screenshot state machine (DAT_10663178 state 0) takes it as Print Screen's 0x55 (FUN_101d0ab0).
  0xb7 / 0xb8 / 0xb9 / 0xba (slots 32 / 33 / 35 / 36, unbound by default): the shut-down prompt, F8's nearest
  target, /jump, /map. L3: 0x44 /heal (/sitchair, /sit on those objects), 0x30 lock on, 0x7e on the map (eases it
  back to where we stood when it opened: map::MapWin::home).
- Field d-pad (table 0x10371ee0 by FUN_101585f0 -> FUN_101587b0: the first entry whose test passes, one a frame, in
  a target prompt or with no window holding the field): 0xb0, 0xb1, 0xb3, 0xb2 (the ground cursor), 0x91, 0x27 /
  0x28 (up / down), 0x2a / 0x29 (left / right), ... FUN_101587f0: locked on (+0x5c & 3) with no prompt (+0x59) or
  party cursor (+0xc4), every command but 1 and 5 does nothing. A command's actor, when not 0, is picked
  (FUN_10157b40). The target object's +0x60 (include) is 0xffffffff and +0x64 (exclude) 0 with no prompt.
  - Up / down (FUN_10158b60): needs +0x60 & 4 and a pick. FUN_10203920 steps DAT_106643dc through the 18 slots to
    the next occupied one, wrapping; every pick of a party member sets it to that slot (FUN_10203520), and a pick
    outside the party sets it to 0 and steps nothing. Without +0x60 & 8 only our six count (FUN_10203500). Without
    0x200, landing on us steps once more (us again: nothing); with 0x200, nothing becomes us. The slot it lands on is
    not checked against +0x64 (FUN_10082fa0 only reads the id).
  - Left / right (FUN_10158c40): with a pick, the next actor that way in Tab's screen order (FUN_10083d00 /
    FUN_10083b40 with +0x60 / +0x64), never wrapping; none that way, or no pick: us with +0x60 & 0x200 (always in the
    field), else nothing.
- Macro palettes (FUN_101a2e80; the gate FUN_101a33e0: field, no event, no prompt (+0x59) or party cursor (+0xc4),
  alive, and no window with the focus but playermo / mp_pmode / a palette): LT 0x89 / RT 0x8a pressed opens mcr1pall
  / mcr2pall, or closes it when it is the one up (the other trigger swaps); held with none up, it opens at the next
  whole second of the clock (+0x14). A trigger's palette stays up after the release (+0x18) until toggled, run or
  cancelled; Ctrl / Alt (0x76 / 0x77) open theirs at the next second and close it on release unless it is a pad one.
  Ours: World::pad_palette / pad_hold; a closed gate closes the palettes *(inf: the windows that close it do)*.
- Camera (FUN_1001ee60): axes 6 / 7 (keys and stick alike) invert by 0x8b / 0x8c; free or locked, axis 6 turns
  through FUN_1001ebb0 with the same sign (locked: scaled by 6 / |eye - look|). Ours: target::step_camera's rotation
  runs opposite to camera::orbit's, so the locked call negates axis 6 (fixed 2026-11-03: locked on, the keys and the
  stick turned the camera the other way from free). The stick takes the camera rows' sense; our Camera Keys
  (Mouse/Cam.) only the keys'.
- Own facing (FUN_100a6240): retail keeps the heading as a float (-atan2 of the step, or the stick turned by the
  camera yaw) and rounds it only for the position packet. Ours draws from the float (World::my_face) while the byte
  is still ours; from the byte (1.4 degree steps) a stick's slow turn stepped.
- The ground-position cursor (Geo- spells): field +0x58 is set only by FUN_1022b850(spell) as the spell record's
  +0x44 bit 5 (dat::actions::Spell::flags 0x20); the magic list (FUN_1022c7a0) and /magic's prompt (0x1007b7a8) call
  it; the party-list cursor (FUN_10202d80) zeroes it. The cursor (field +0x10 / +0x14 / +0x18, live while +0x22 is
  set; World::ground_cursor) starts at the pick on its first move. 0xb0 / 0xb1 / 0xb2 / 0xb3 (LT or RT + d-pad up /
  down / right / left; Ctrl or Alt + the arrows) move it on the press and repeats: FUN_10159a20 dir (up +z, right +x)
  x config 0xc4 (1..100, default 10) x the frame's whole ticks (at least 1) x 0.01, turned by atan2(look - eye)
  (FUN_10159b10). Its height (FUN_10177770 -> FUN_10181210) is the highest collision face from 2 above (0.5 in zone
  0x95) to 17 below; no hit keeps it. With Ctrl / Alt held FUN_10159ba0 moves it every frame by the movement stick,
  else the camera stick. A new pick resets it (FUN_10159660), cancel ends it; /magic (0x1007b710) sends c2s 0x01A
  category 3 with the cursor less the target's position (FUN_10159cc0) as f32 x / y / z at +0x10..+0x1b. The pick's
  arrow (FUN_10159d40) stands over it, 0.5 up. Ours: a press moves 2 ticks' worth (retail's frame), the stick its
  frame's ticks; only the controller's sticks drive it (the arrows go through 0xb0..0xb3 once). FUN_100ca730 also
  places an actor's companion model (+0x1e5) at the cursor: not found what makes it, not drawn.
- Ours, modern: while the UI is hidden (0x56) the modern layer is not drawn either (retail's hide draws no window).
- Not seen live: the ground cursor (needs GEO), the stick modes and slots 25 / 26 / 34 (unbound by default), Windows.

## Gamepad: retail's controller config (2026-11-08)

- Retail has no button-assignment screen in the game. Config > Gamepad (configwi row 13, lobycwin child 13;
  FUN_101bcb60 -> FUN_101bcc30) starts Tools{,US,EU}\FFXiPadConfig.exe -game on a thread (FUN_101bccb0: the install
  folder from HKLM\SOFTWARE\PlayOnline{,US,EU}\InstallFolder), unless a "FINAL FANTASY XI GAMEPAD Config" window is
  up, and pauses the pad (FUN_10005600(1): DAT_10455c37 saved and cleared). FUN_101bce30 looks for that window every 90
  frames; once it is gone FUN_10005600(0) restores the pad and, with a device, sets DAT_10455c40, which makes
  FUN_10005a40 release and re-create the device (the registry itself is read by FUN_10002840, from FUN_10002820 and
  FUN_10016820). DLL index names: pad_registry_load, padsin_parse, padexsin_parse, padmode_parse,
  pad_pause_for_padconfig, config_gamepad_row_open, padconfig_start_thread, padconfig_launch_exe,
  padconfig_watch_window_closed.
- FFXiPadConfig.exe 1.320 (US string table 101..213, dialog 147, its XInput page): rows Select / Confirm, Cancel,
  Active Window / Window Options, Main Menu, Autorun, Macro Palette (Ctrl), Macro Palette (Alt), Logout, Hide Menus,
  Shutdown, Heal / Lock Target, Change View, Take Screenshot, Target Nearby NPC, Operate menus / camera with movement
  controls, Toggle movement, menu, and/or camera controls, Button Combination, Jump (/jump), Map (/map), and the
  Movement, Camera and Menus directional devices (each direction a button, or the device takes a stick). Two pages:
  Button Settings (padsin000) and Button Combination Settings (padexsin000, used while Button Combination, slot 34, is
  held). Options: Enable Gamepad, slider, hat switches, force feedback, XInput, gamepad when the game is inactive
  (padmode000 [0] .. [5]). Copy Assignment copies the button settings into the unassigned combination settings,
  dropping duplicates. Predefined setups A..E and XInput.
- Ours (padreg.rs): those registry values read at start on a thread, from the registry on Windows (the 32-bit view;
  US, then JP, then EU) or a Wine system.reg (the prefix the game folder is in, WINEPREFIX, ~/.wine, Steam's app
  230330, then any Steam prefix with PlayOnline installed: the user's is a non-Steam shortcut's). gamepad::settings:
  config.json's gamepad_padsin wins (the Controller window saved it), else the registry's (its padmode000 [0] off turns
  the pad off, as FUN_10002840 leaves the maps empty; [4] on reads it in the background), else the XInput layout.
- Ours (padcfg.rs, modern/padwin.rs): the Controller window, the tool's XInput page in the client, opened from the
  modern Settings window's Controller entry (now a button, not a page; its lines stay for the search). Enter or a
  click waits up to 6 s for the pad (gamepad Ctx::capture: the pad goes to the window, not the game; buttons held when
  it starts or ends do nothing until let go); a button leaves any other function it had (FUN_10005130 keeps the
  last); a stick pushed on a direction gives the device's pair of positions that axis, signed so that way goes that
  way. Saves to config.json at once.
- Not done: force feedback (padmode000 [1]; retail drives it through XInputSetState, not traced), the device choice
  (padguid000 is a DirectInput instance GUID; gilrs has none, so the pad last pressed plays), sliders and hat
  switches (DirectInput only), retail's predefined setups A..D (DirectInput pads), and the classic interface's
  Config > Gamepad row (still inert there; the Controller window is a modern one).

## Software keyboard (2026-11-03)

From the 30261006_0 decompile; ours in client/swkbd.rs (classic) and modern/keyboard.rs.

- English is one window, "menu    keypadus" (menu DAT 39542; Japanese "menu    keypad  "), 334 x 88, anchored to the
  bottom, caps from "menu    key1topu" (Japanese key1top), hand "menu    yubi" (the window's kind-6 ref). Handler
  DAT_10662dac, vtable 0x10337940: open hook FUN_101aedc0, close FUN_101af0f0, draw FUN_101af440, OnKey FUN_101af190,
  press FUN_101af860, messages FUN_101af500. Registry flags 0x10002 (Escape does not close it; the cursor to child 1
  at open), layer 7.
- Children 8..82: 75 character keys, 16 x 16, child 8 + 15 r + c at (25 + 16 c, 5 + 16 r); their sprites are not
  drawn (+0x3c = 0): FUN_101af440 draws the page's cap at the child + (1, 1), tint 0x80805020 on the cursor key,
  0x40402810 for a European cap (FUN_101aec30: sprites 0x15a..0x173, 0x177..0x18d, 0x1ae..0x1b0, 0x114, 0x132,
  0x133), else 0x80808080. Special keys, drawn as the window's children: 6 Backspace, 0x53 Config, 7 Tab, 0x55 SHIFT,
  0x56 SPACE, 0x57 Enter. Children 1..5 and 0x54 (Japanese) are state 0x10 in English.
- Pages (table 0x1037c258, 13 records of 7 dwords: characters, cap sprites, kind 1 bytes / 2 Shift-JIS pairs, child
  4's cap, single-byte flag, page after SHIFT [5], after X [6]). English uses 6..12: the page at open by the field's
  class (FUN_101af580): 0 letters 9, 1 digits 10, 3 alphanumeric 6, 4 printable 8, 2 / 5 (the chat line) 11. Page
  11: digits, a..z, `. , ' " & @ # ( ) [ ] ! ?`; page 12: A..Z, `+ - * / = $ \ % : ; ^ ~ _ | { } < >`; 11 and 12 swap,
  7 and 8 swap, 6 / 9 / 10 name themselves (SHIFT buzzes SE 0004, X does nothing). Pages 11 / 12's pairs become bytes
  through FUN_101b4450 (tables 0x1037c4a0 from 0x20, 0x1037c668 from 0xa0); a 0x85 lead (the European caps) types
  nothing. Ours copies pages 6..12 into swkbd.rs; window fields other than the chat line are taken as class 5 *(their
  classes are not mapped)*.
- Opening: only key function 0x24 (the pad's RB): FUN_101579c0, outside a narration hold or the hidden UI, calls the
  text engine's vtable 0 FUN_101b13f0: nothing unless config 0xc9 (Misc. 4 Software Keyboard: 0 Off, 1 Full, 2
  Compact, disabled in English and acting as Full) is on (the lobby skips the check), nothing while it is up; with no
  field open it opens the chat line too (vt+0x28(4, 0, 5, 0x78, ...)). So with 0xc9 off RB does nothing in the field
  (fixed 2026-11-03: ours opened the chat line).
- Placement at each open (FUN_101aedc0, absolute, not moved again): below "menu    macro" (+2) or above
  "menu    comment" (-90) when the chat line is closed, else above log window 1 (y = min(log.y1 - 32, log.y0) - 90), else
  above the chat line (inline.y0 - 122), else (32, 200). The cursor starts on child 8, the page by the class (the
  SHIFT state never survives a reopen).
- Keys (FUN_101ab820's window events, generic handler FUN_10118260, then OnKey; English): d-pad 0x2b / 0x2c / 0x2d /
  0x2e (repeat; one a frame: Up, Down, Left, Right) move by the layout links [2] Up, [3] Down, [4] Right, [5] Left
  (Up / Down wrap; the row ends lead to the special keys), SE 0001; A 0x93 presses the key, SE 0002; B 0x94 Escape,
  SE 0003; LT 0x86 / RT 0x85 caret left / right; Y 0x22 Enter; X 0x25 page [6]; RB 0x1e Space; Start 0x14 Tab; Back
  0x2f close; LB 0x1f Backspace. The keyboard types through the text engine (vt+4 = FUN_101b1800: kind 5 a byte,
  kind 3 DIK Esc / Backspace / Tab / Enter / Left / Right, kind 8 close), so every field the engine serves takes it.
  Config (0x53, FUN_101afc40): in the field with no event, SE 0002, the field closes and configwi opens.
- Closing: Back (the chat line closes with its text kept *(inf)*; a window field only loses the keyboard), the field
  closing (Enter's submit, Escape on it), Config, any physical key (WM_KEYDOWN -> FUN_101b29f0: the keyboard alone,
  the key still goes to the field), a zone change (message 8; with the chat line it comes back after the zone,
  message 4).
- Ours: what it types goes into the next frame's input as the egui events a field reads (Text, Key); while it is up
  the pad's buttons stay key functions (no egui keys for the field) and the frame's presses are consumed (Input::
  consume, FUN_101202a0: a focused window takes them; Back's slot also carries 0x56, the UI hide). Classic: drawn at
  a whole multiple of its size (about a third of the UI's width) so it reads on a large screen; the hand at the
  cursor child + the header's (14, 14) *(inf: the hand path was not traced for this window)*. Modern: a kit panel of
  48-point keys (the same pages, cursor and pad buttons; the European keys muted), centred over the chat window when it
  opens; the mouse hovers and clicks keys in both.
- Not built: the Japanese keyboards (keypad, keypad2 / keypad3 / keyselec, edit mode), the lobby's (state 0x40) path.

## Camera audit against retail (2026-11-04)

User report: odd camera behaviour, rare, in every mode but most with a locked target. Two read-only reviews of
camera.rs / target.rs against FUN_1001ee60 (line numbers in the 30261006 decompile) and the callers; each finding
checked in the decompile before the change.
- Sub-target prompts: FUN_10159440 (all.c 268934..268960) only saves the lock bits (+0x5c bits 0..1 into 2..3,
  `(u*4 ^ u) & 0xc ^ u`); the first pick (FUN_101591d0) keeps a fitting target. The lock ends only on a real target
  change (2019 FUN_10151280 -> FUN_10153040 -> FUN_10150da0(0), prompt or not); the close (FUN_10159040) sets the
  saved target back and calls FUN_10157660(saved bits). Ours cleared the lock at every prompt (no unlock hold) and set
  it back directly: the free camera ran for the whole prompt and the cone snapped back on Enter. Now a lock on the
  target stays (seen live: locked, `/ja "Provoke" <st>`, Escape: the view unchanged). `/check <st>` on an enemy still
  unlocks: with self allowed the first pick goes to us (FUN_101591d0 0x200 + an enemy), as retail.
- The tail's gate and snap are per 30 fps frame: |eye - start| > 0.01 (_DAT_10329a18, all.c 23493) and < 0.0001
  (_DAT_1032a1a8, 23563). camera::tail takes the ticks it covers (the locked branch a frame of any length, the free
  one a tick); ours ran the locked one at per-tick values per frame (5x too strict at 300 fps) and the free snap at
  twice retail's.
- Zoom: retail keeps a float focal (FUN_100152c0 / FUN_10015290) and writes config 0x49 by __ftol; the both-keys reset
  steps 25 % a frame (_DAT_10329ce4) and snaps to 350 once the step is within +-1 (_DAT_1032a3f0 / _DAT_1032961c):
  a gap under 4. Ours went through the rounded integer, so at high frame rates the reset's step rounded away, the
  reset never ended and, coming first, left the keys and wheel dead. camera::State::focal holds the float now.
- Lock height (FUN_100d6670, the target's vtable +0x3f8, from the lock callback): the posed point (vt+0x1c8) of
  +0x8a8 (init op 0xad) unless 0x80; else by the model kind (FUN_10084400): 2 / 7 with leg mode +0x878 1 or 2
  point 5 x 0.8 (_DAT_10329a34), others point 7. No race factor. The model reset sets +0x8a6 / +0x8a7 to 2 and
  +0x8a8 to 0x80 (2019 all.c 145867..145870; ours had 2). Our bones are posed only once locked, so the snapshot is
  taken again on the first posed frame (World::lock_posed).
- The Q / E follow turn sets the manual hold (DAT_10456d74 = 10, all.c 22895), so (A) cannot start path mode while
  turning, and is zeroed during the unlock hold (22893..22899).
- Drags, Q / E and the lift's dy are made in the frame whose tick collides (22841..22915 before 23490..23561); ours
  changed both drawn eyes between ticks, so the view could show inside a wall or under the floor for a tick.
  camera::collide_direct runs (A) and the tail on both at once (not while locked).
- The locked branch now steps after this frame's movement, as the free one (FUN_1001ee60 runs after the move input):
  it used the previous frame's player position.
- During the unlock hold the trail is still recorded, without the ray (all.asm 1001fefc..1001ff3f).
- First person comes before the lock (FUN_100a5e10, all.c 124126); locked, its look is the target plus the lock height
  (FUN_10020ba0, 23720..23729). FUN_10021680 has a first-person branch: face() puts the view at the head at once.
- s2c Wpos (FUN_1009ee60, 119012..119147): 0 / 1 / 3 / 5 / 6 / 7 place us, only 0 / 1 / 5 / 7 re-face the camera
  (FUN_1008f200), 0x0a only turns us (FUN_1009edd0). Ours re-faced for 3 / 6 / 0x0a and not for 7.
- Face-cam skips the mouse's axes (vt+0x340, 22841); the chase cam's hold also takes axis 7 and the mouse.
- Checked and matching: the locked geometry (near / far, cone, distance easing, ray), the spring, height memory, (A),
  path mode, chase rates, Home, shake, the lift ride, the zone-in and face() offsets, the lock release rules.
- Not done: the look-drag's warp race on X11 when the pointer can't be locked (mod.rs; Wayland and Windows fine);
  the free branch's hold and path mode not counted down while locked; retail's seated look from box 0
  (22988..22996), the vt+0xc4 look bone (22984) and the 2.5 cap's vt+0x14c gate; non-skeleton actors' look bone 5
  (FUN_100a9500).

## The pick's bones follow a model change (2026-11-03)

- The pointer pick's geometry-bone list (FUN_100cff40, once per model) stayed from the actor's old model, so a
  model with fewer bones (`!costume 814`, the 4-bone flag) panicked on the old bone numbers as soon as the pointer
  was over it. The list is now keyed by the model it was found for and found again after a change; the pick test
  also skips a bone the model lacks.

## Keys Hide the Cursor (2026-11-06)

- Retail hides the cursor on any key function press outside a drag (FUN_10125f70(0)), so walking with the keys makes
  the pointer vanish until the mouse moves. Settings > Misc. > Keys Hide the Cursor (config `keys_hide_cursor`, on by
  default) keeps that; off, key presses leave the cursor shown in both UIs (ours). The other hides are unchanged: a
  controller press, a look drag (the pointer held) and the UI hidden.

## Mouse Camera Speed setting (2026-11-05)

Ours, not retail. Config `mouse_camera_speed` (%, default 100 = the speed drags had before) scales the motion a mouse
look drag (left, middle or right button) feeds `App::look`, before the Mouse/Cam. axis inversions and the per-mode
factors (0.008 / 0.02 / 0.03 / 0.004). Shown as "Mouse Camera Speed" in Settings (25% to 200%). The controller's
camera (client/gamepad.rs) does not read it.

## Gamepad: B / Shift held is a strafe lock, not a turn to the camera (2026-11-04)

From FFXiMain.dll (Steven's unpacked copy, all_decomp.c / full_text.asm).

- Key function 0x9c (LShift, or the pad's cancel slot 3 = B) is read only by FUN_100a6240 as a held test
  (0x100a66fb, 0x100a70d9), gated by FUN_1025e070 (config 0x42 == 2: the control type, set by the controls menu
  FUN_1019b200 items 5 / 6 / 0xb = 0 / 1 / 2; default 2, FUN_10195460(0x42, 2, ...)) and the player's vt+0x330 (free).
  In types 0 / 1 it sets the flag only while the stick's X is past the dead zone, and saves no offset.
- Held: FUN_1025e090 saves the camera's offset (FUN_10015250 = the camera, DAT_104568fc +0x50; +0x44 eye minus +0x50
  look) at 0x1067a288 (a fresh press saves it as is, later frames keep its direction at the current length), and
  vt+0x344(1) (0x100a46a0) sets actor +0xfb. FUN_100a5e10 (every frame) then puts the eye at look + offset, so the
  camera keeps its world angle; FUN_1001ee60 turns off the stick / 0xa9 / 0xaa camera turns and the collision check
  while +0xfb is set; FUN_100a6240 returns before the turn to the move direction (heading param_1[0x3a] kept) and picks
  a direction-relative motion (FUN_100a80d0, param_1[0x166]). So holding B strafes / backpedals; it neither turns the
  player to the camera nor re-centres the camera. A tap does nothing visible. FUN_101252f0(1) only marks the mouse
  pointer active.
- No window check on this path (0x9c's context mask is 0xffff), so retail does the same with a window up.
- Ours: the heading no longer turns to the camera while 0x9c is held (mod.rs update_movement). The strafe / backpedal
  motions (FUN_100a80d0) follow in the next change.

## First-person tank controls (2026-11-05)

From FFXiMain.dll (Steven's unpacked copy), full_text.asm: FUN_100a6240's first-person branch (DAT_10487f80 set,
0x100a70ae..0x100a778c).

- Shared with third person: FUN_100a78d0 normalises the stick (axes 4, -5) and tiers it (> 0.9 full, > 0.05 a third,
  walk caps at a third; +0x594). Speed vt+0x1a0 (x2 riding, cap 30) / 60 x tier x the tick factor
  ([DAT_104568fc+0x2c], 60 Hz ticks over 4 frames, cap 20).
- Free (vt+0x330 true), in a moving status ({0, 1, 4, 0x1c, 0x1f} or riding, 0x100a7324) and without a /follow
  target: heading +0xe8 += 2 x X x ticks x 0.017452778 (0x100a7381; X normalised and tiered, stick right turns
  right), wrapped to +-pi, and the move goes along the new heading at once. Y forward and back at the same speed,
  backing up still facing forward. The third-person turn to the move (0x100a6f49..) does not run.
- 0x9c held (FUN_10123a70(0x3f, 0x9c, 4, -1)) with raw |axis 4| > 0.01: vt+0x344(1), X becomes the sideways move
  (0x100a728f, stick right moves right) with no turn; Y still moves, the pair renormalised. Any control type: nothing
  here reads config 0x42.
- +0x598 is only cleared when idle (0x100a7319), so FUN_100c8bb0 plays walk / run for every direction (no mv?), and
  the tier, not the step, picks the motion (FUN_100c8930): turning on the spot walks or runs in place.
- Locked on (vt+0x330 false) FUN_100a7b80 wins (0x100a769f): no tank turn. Autorun (0x100a764c): X turns the autorun
  vector and the heading by the same 2 degrees a tick.
- FUN_10021110: axes 6 / 7 look around (yaw 1.8849, pitch 1.413675, 0.25 a call, inverted by 0x8d / 0x8e) and spring
  back; eye and look ease 1 / 8 a tick. Never writes the heading. Ours already matched.
- Ours: update_movement's `tank` branch. A mouse drag's first-person look (ours) stands for the heading, and the stick's
  turn carries it along (camera::fp_turn).

## Strafing while locked on; control types 0 / 1 (2026-11-05)

From FFXiMain.dll (Steven's unpacked copy).

- Control types 0 / 1 (config 0x42; FUN_101b7ee0: 1 and 2 turn on the compact keyboard table, so 0 full keyboard, 1
  compact, 2 compact + the strafe lock) move the same in third person: FUN_100a6240 skips only the FUN_1025e070 block,
  nothing else sets +0xfb, and free movement (+0xf9 = 1) is camera-relative (FUN_100a79a0) with the heading turned to
  the move. So B does nothing for movement there. Ours already matches.
- Locked on (+0xf9 = 0, set by the lock callbacks 0x100c5440 / 0x100c5410), FUN_100a7b80 moves relative to the target
  (forward / back the distance, X orbits) facing it, in every control type: +0x598 from FUN_100a80d0 against the way
  to the target (0x100a7ef9), FUN_100a8000's speeds (back a third, sideways 0.0625 / 0.125 riding), and since vt+0x330
  is false FUN_100c8bb0 plays mvr / mvb / mvl. A sudden 2 <-> 4 flip forces 1 for +0x5b1 frames (0x100a7f23); see
  "Lock-on flip guard" (2026-11-06).
- Ours: update_movement's lock_dir and World::my_strafe now also run locked on. The quarter is read from the stick in
  the locked step's frame (forward toward the target, target::locked_step), not against each frame's way to the
  target: a monster's position jumping in melee range swung that between sideways and forward every frame, cutting
  mvr / mvl to the run and back (Steven's log, 2026-11-06).
- FUN_10084400 is the actor's model kind ([+0x70]+0xee): FUN_100c8bb0 tests == 2 (a fixed model without the mv? motions), so
  FUN_100c8bb0 (0x100c8d5e) plays the move motion (+0x7cc) for 2..4 instead. Ours: an actor drawn from one model
  id (Source::Npc(NpcLook::Model), mod.rs fixed_model) takes its walk. *(inf: kind 2 taken as such a model.)*
- Other actors: only local-player code writes +0x598 or +0xf9 / +0xfb (the base vtable 0x1032e3c8 returns 1 / 0), so
  retail never plays mv? on other players or NPCs. (FUN_1004a980 writes +0xf9 / +0xfb on some script object at
  0x1004bce3 / 0x1004bd7d, unconfirmed as an actor.)
- First person (DAT_10487f80, key 0x10): tank controls, stick X turns (heading += 2 x X x speed x 0.0174528), Y moves
  along the heading; 0x9c held with |X| > 0.01 zeroes the turn and X moves sideways (vt+0x344(1)), camera FUN_10021110;
  +0x598 not updated. Done in ours: see "First-person tank controls".

## Strafe and backpedal motions (2026-11-05)

From FFXiMain.dll (Steven's unpacked copy; 0x100c6b70 / 0x100c4390 are inside FUN_100c63d0 / FUN_100c4380).

- FUN_100a80d0(move, a point ahead on the heading), called by FUN_100a6240 only while vt+0x340 (actor +0xfb, the
  strafe lock) is set, stores the step's quarter at +0x598 (0x100a6ee9): A / B = the heading turned +/- pi/4, the signs
  of dot(A, move) and dot(B, move) give 1 forward, 2 right, 3 back, 4 left (90-degree sectors on the axes, no dead
  zone; 0 under 0.001). It never writes +0x594 (the stick magnitude, FUN_100a78d0). Idle sets +0x598 = 0; normal
  movement never computes it.
- FUN_100c8bb0 (from FUN_100c83c0) picks the walk / run as usual, then while +0xfb is set: on foot 2 'mvr ', 3 'mvb ',
  4 'mvl '; riding (status 5 or 0x55) 3 'mvb ', 2 / 4 'wlk '; FUN_10084400() == 2 takes the walk for 2..4 instead. The
  rate is the walk / run's. No fallback: a model without the motion keeps its last one (only 'id1 ' and 'df1 ' retry).
- FUN_100c63d0 (~0x100c69e9; cur 30261006): our model with +0xfb set, not riding, eases toward the heading, not the step.
- FUN_100a8000 (after FUN_100a80d0; cur 30261006): back = speed x 1/3 (vt+0x1b0) / 60 (x2 riding); sideways a fixed 0.0625 a tick
  (0.125 riding), whatever the speed or the stick. Ours: the same under the strafe lock (update_movement's step);
  the right drag (ours, not retail) takes the same speeds, so it matches B / Shift.

- Ours: World::my_strafe (motion::strafe_dir) while the strafe lock is held, and also while the right drag holds the
  facing (ours, not retail), and motion::strafe over our walk / run. The FUN_10084400 == 2 case: see "Strafing while
  locked on; control types 0 / 1".

## Lock-on flip guard (2026-11-06)

From FFXiMain.dll (Steven's unpacked copy), full_text.asm, FUN_100a7b80.

- 0x100a7edf keeps the old +0x598 (last frame's, after any forcing; the idle paths in FUN_100a6240 at 0x100a65b3 /
  0x100a6c05 / 0x100a7319 and the constructor write 0), FUN_100a80d0 gives the new quarter (0x100a7ef1), and only
  2 -> 4 or 4 -> 2 sets the signed byte +0x5b1 to 2 (0x100a7f10).
- While +0x5b1 > 0 it drops by one a call of FUN_100a7b80 and +0x598 is 1 (0x100a7f17..0x100a7f2d): forward for the
  flip frame and the next, then the real quarter. No tick factor; nothing else touches +0x5b1 but the init (0x100a8ba6).
- The facing (0x100a7f85) and FUN_100a8000 (0x100a7fd4, reads +0x598 at 0x100a801b) come after, so those two frames
  run at the forward speed and face the target. The strafe lock's block (0x100a6ee4..0x100a6ef6) has no guard.
- Ours: motion::lock_flip_guard in update_movement's lock_dir, 4 ticks for retail's two frames *(inf: 30 fps
  frames)*.

## Double click on the world (ours, 2026-11-02)

- Retail has no double click on the world: a left click picks, and a click that leaves the target as it was confirms
  it (FUN_101585f0: talk, or the action menu for a player or monster). The modern UI's mouse contract adds one
  (target::click `double`): with config `modern_ui`, a second plain left click on the same actor within 500 ms (the
  Windows default), with no key pressed between, runs Ctrl+C's FUN_10130280 instead (talk to an NPC, check anyone
  else, c2s 0x0DD) and closes the action menu the first click may have opened; with another window open it is
  refused as retail's click is (only the action menu may be up). Locked targets, the sub-target prompt, drags and
  the classic UI keep retail's rule.
- A drag is a press moved 65 sq UI px or held 25 ticks, or one that turned the camera (mouse look warps or locks the
  pointer, so its release lands where it was pressed: the look's travel counts). A right click that pans the camera
  opens no menu.

## Autorun follows the right drag's look (ours, 2026-11-07)

- Ours (modern MMOs, mouse only): while the right drag holds the facing (World::mouse_look, third person, no /follow
  or mod run), autorun's vector is the camera's forward each frame, so the character runs where it looks as with W
  held; A / D add their side as they do with W. Released, the run keeps its last way and A / D steer it 2 degrees a
  tick again (retail). Before, the run kept its old vector and the character faced the camera, running sideways.
  A run a mod starts with actions.run keeps its heading. The controller and the keys are untouched.

## Mouse camera X follows the camera keys (2026-11-08)

- FUN_10124bc0 (the mouse's camera axes, read through axis 6 / 7's second source 0x101232e0 -> +0x8c / +0x90) writes
  +0x8c = -x and +0x90 = -y, then multiplies each by -1 for 0x8b / 0x8c; FUN_1001ee60 multiplies axis 6 / 7 by -1
  for 0x8b / 0x8c again. So the retail mouse ends at -x / -y whatever the setting, and with the default (0x8b on) a
  pointer at the right edge turns the camera as the right arrow does.
- Ours applied 0x8b to the third-person drag without the leading negation (Y had it), so a drag to the right turned
  the camera as the left arrow did and the X invert setting read backwards. Both third-person branches (free and
  locked) now take -x: a drag turns as the camera keys do, and Mouse/Cam.'s X invert flips both, as Y already did.
  First person (0x8d) already matched its keys and is unchanged.

## Lock-on: the strafe quarter held at the 45 degree edge (ours, 2026-11-07)

- User report: circling a locked target with a staff, the body often pointed one way and the legs another. The log
  showed `mvr` and `run` swapping every 30 to 100 ms while moving (status 1, ratio 1): W + D (or a stick on the
  diagonal) puts the locked step exactly on the edge between quarters 1 and 2, and update_movement re-reads it from
  float vectors each frame, so noise picked a side every frame or two. A staff's `run` carries the body far from its
  `mvr` (the two-handed stance turns the torso), so the endless blend between them twisted it against the legs.
- Ours: the locked path takes motion::strafe_dir_held (the right drag's hold since lenonk/vana-client#95) before
  FUN_100a7b80's 2 <-> 4 flip guard. Test motion::tests::locked_diagonal_holds. *(Retail's FUN_100a80d0 has no hold;
  whether its keyboard diagonal flickers too is not known.)*

## Mouse picking: doors with a RID box, StreetLamp (2026-11-08)

- FFXiMain.dll (checked 2026-11-08): a door actor's setup FUN_100acba0(id) looks up the '_' RID record with its id
  (FUN_1017ad70 -> FUN_101747f0, records of 0xf4 with the 4cc @0x40) into +0x870; with none, and a name other than
  "StreetLamp", +0x874 = 1. Its pick rect FUN_100ad320: no record and +0x874 == 0 = not pickable; +0x874 == 1 the
  0.5-tall box at the door (already built); a record = the min / max of its 8 world corners (record +0x4c..+0xab,
  written by FUN_10173c10 from the unit box through S(|size|) RotY(yaw) T(pos)) through the view-projection. The pick
  FUN_10083750 then needs every corner in front (min w > 0) and takes the nearest; a door has no fine test.
- Ours: under_pointer finds the door's record in the zone's RID list by tag (zone::Region::box_corners), else the
  0.5 box unless the entity is named "StreetLamp". Test zone::tests::region_box_corners.
- The other "Not done" items of "Mouse picking in the world" and "Mouse cursor" checked 2026-11-08: the talk lock is
  in (event::talk_with refuses while World.control_lock is set, the "control lock" entry); cursor kind 1 over an
  enabled menu item is in (mouse_kind, GameUi::hover). Still open: "the hover's frame lag". FUN_10125360 runs the
  pick each frame (FUN_10126270 -> FUN_10158d90 -> FUN_10083750 with the current camera, FUN_10015250); the only lag
  found there is the pointer glide (+0x48 > 0: the drawn point moves half way to the cursor each frame), not traced
  to what starts it.

## Autorun while locked on (2026-11-10)

For lenonk/vana-client#172. Addresses are 30261006_0.

- The locked step FUN_100a7b80 (FUN_100a6240 calls it when vt+0x330 is 0) has its autorun branch, taken when
  autorun is on (DAT_10487f81) and its vector (DAT_10487f64 / +0x6c) is not zero:
  - the move input is turned by the camera's yaw (FUN_10015250 +0x24 / +0x2c), normalised and dotted with the
    normalised vector; under 0.3 (_DAT_1032b15c) autorun ends (FUN_100a6070(0)). The input does nothing else;
  - the vector keeps its length and is turned at the target every tick (FUN_100272e0 with the unit way from the target,
    scaled by -|vector|). The target is FUN_10157cf0's (the lock), else FUN_10081600's (the follow);
  - gap = horizontal distance less both radii (FUN_100aaef0 for each). gap >= |vector| x ticks (FUN_10014cf0, at
    least 1): the step is the vector; 0 <= gap < that: the unit way x |vector| x 0.3 (_DAT_1032dfa4 is -0.3, against
    the from-target way); gap < 0: the step is DAT_10487f98 (zero). Autorun stays on throughout.
  - No 0.8 / 0.1 floor in this branch (that clamp is the input branch's, _DAT_1032a378).
- With no vector yet, the normal locked step runs, and LAB_100a6d1e in FUN_100a6240 makes its result the vector, as
  unlocked. No input and no vector ends autorun (the test before FUN_10027990).
- Since the vector is rewritten every tick, the lock going off leaves autorun running along the last way to the target.
- Ours: the autorun block now runs while locked (client/mod.rs update_movement), steps straight along the vector, keeps
  a Lua mod's run to a point on its path (ours), and keeps the run at full tier.

## Middle mouse button: message 7, the item info page; Maze Tabula open points (2026-11-08)

- FFXiMain.dll (checked 2026-11-08): the mouse object DAT_104e1d4c keeps its buttons as bits 1 left, 2 right, 4
  middle (+0x5c held, +0x60 press edge, +0x58 release); key functions 0x8b / 0x8c / 0x96 read them (callbacks
  0x10120980 / 0x10120a20 / 0x10120ad0). Key function 0x18's callback (keyfn_18_19_25_cb, FUN_10121000) reads the
  pad object DAT_104e1d44 (bit 2), not the mouse: Num- / - with Ctrl or Alt and the pad, no mouse button.
- FUN_1015fa00 each frame: 0x96 release -> FUN_1015df20: not with keyboard type 2 (FUN_1025e070, config 0x42 == 2,
  where 0x96 replaces the left button in the move drag) and only with input-context flag 4 (FUN_10123e50(4)):
  FUN_1015dd00(7): nothing in cinema mode / with the UI hidden; with a focused window (FUN_1015edb0), message 7 to it
  (FUN_10118260); else (or with WM +0xb4 == 1) menuwind opens. Message 7 is the one key function 0x18 gives a window
  (prvdungp's onkey FUN_101fe290 case 7 = FUN_101fdbf0, the turn).
- The middle press bit (+0x60 & 4) turns pages beside key function 0x18: the RoE description (FUN_102326b0, already
  built) and the item info window (FUN_1013cba0 -> FUN_1013c220, also iteminfo / itemxinf's per-frame hooks).
- Ours: a middle click (a press and release without a look drag; ours drags the camera with it) runs
  `middle_release`: the layout / gardening contexts (no flag 4) and cinema mode skip it, keyboard type 2 does not
  (ours: every type looks with a middle drag, and 0x42 = 2 is the default, so the retail skip lost the click); the
  maze editor turns the carried rune (its grid focused, as before, but now wherever the pointer is); with no window
  or only the main / action menu up, the next frame gets a Num- press (the main menu opens / closes); with another
  window up nothing happens *(inf: the windows ours has take no message 7 themselves)*. Not over a modern panel
  (egui keeps its pointer; the modern maze grid has its middle click). A middle press also
  turns the item info window's page (`info_page_turn`, shared with key function 0x18). maze::pointer no longer reads
  the middle button.
- Maze Tabula open points (MODLOG "Moblin Maze Mongers: the Maze Tabula editor", Open):
  - d5 bits 4..10: the encoder FUN_101fd600 starts from a zeroed buffer and writes d5 bits 0..3 only (runes 10 / 11's
    rotation), so a client save clears them; only the R iteminfo reads them. Their meaning is server-side (not in
    the DLL); ours matches (encode leaves them 0).
  - The late 0x0D8: confirmed. FUN_1015ef60 broadcasts 0x800 through FUN_1015f3e0 when FUN_10087070(0) turns on
    (DAT_10487e48, the event running); prvdungp (flags 0x00420002, 0x400000 set) closes by FUN_1015e910, whose close
    hook FUN_101fd1d0 only closes bluinven / bluehelp. FUN_101fcfb0 (mode 0, slot >= 0, decoded) then saves at the
    event end. Ours keeps it.
  - helpwind with the grid focused: empty. The help line is the focused window's +0x3c (FUN_1011ae10); the WM window's
    ctor FUN_1012ab20 zeroes +0x36..+0x4d and no prvdungp function sets it (only prvdunsi's v04 / v08, 0xe 0x2a4).
    Ours already shows nothing.
  - Pulse / glint timing: stepped once per draw call (FUN_101fe0b0, the window's +0x10 draw), so once per rendered
    frame; ours steps at 30 a second, retail's frame rate.

## egui's zoom and quit keys off (2026-11-12)

- User report: Ctrl+0 (a macro key) changed the interface size. egui 0.37 handles Ctrl+0 / Ctrl+Plus / Ctrl+Equals /
  Ctrl+Minus as its zoom keys in Context::end_pass (gui_zoom::zoom_with_keyboard, `command` = Ctrl off macOS), and
  sets its zoom factor behind ours: Modern::ui sets the zoom for the Interface Size only when its computed value changes,
  so the size stayed wrong until the window or the setting changed. At 1920x1080 and 100 % the zoom is 1.0, so
  Ctrl+0 showed nothing there. The app's context now has `zoom_with_keyboard = false` and no `quit_shortcuts` (Ctrl+Q:
  egui consumes it for its ViewportCommand::Close, which we never act on).
- Scripted `ctrl+` keys now carry `command` as egui-winit gives them off macOS, so a driven window hits the same
  shortcuts a keyboard does. Checked at the login screen with Interface Size 125 %: before, Ctrl+0 took the form to
  100 % and Ctrl+Minus below; now neither changes it.

## Ctrl / Alt shortcuts: the common test (2026-11-17)

Addresses are 30261006_0's.

- The shortcut records (built in FUN_101ae140) run each frame in the field (FUN_101ae3e0), each through FUN_101adf20:
  the press edge, then its condition set (FUN_101ae010, the set number from the record's +0x100):
  - Set 1, A "/attack" (0x3b) and H "/heal" (0x3d): no event hold (FUN_10087070(0)), plus the common part.
  - Set 4, E Equipment (0x36), I Items (0x39), C check / talk (0x3f) and M / J / W / B (0x41 / 0x7f / 0x80 / 0x9f):
    no event hold, the UI shown, no window with flag 0x20000 (FUN_1015ecc0), plus the common part.
  - The common part: no sub-target prompt (T +0x59, +0xc4; T = DAT_1057876c), not dead (own status not 2 / 3), no
    Num+ focus (T +0x68 == 0: neither the log nor the status icons), not in Mog House layout mode (DAT_106631d4 +0x1c
    == 0).
- Ours checked M / J / W / B only for an event, death and the prompt, and A / H / E / I / C for nothing.
  - Alt+A under a forgotten prompt sent /attack. Then the battle menu opened at the engage and cancelled the prompt.
  - The cancel put back the prompt's saved target and lock: the monster that died before. It was dropped at once
    with the lock (user, 2026-11-17).
  - The prompt in that run was most likely the engaged battle menu's Switch Target (Enter on its first row) *(inf:
    from the key log)*.
- All of them now share one test (mod.rs shortcut_ok): no event, alive, no prompt (or party cursor), no Num+ focus
  (log_active, log_focus != 2), no layout; E / I / C / M / J / W / B also no 0x20000 window (World.main_open). The
  UI-shown part needs nothing: with the UI hidden no key arm runs.
- egui-winit turns Ctrl+C into a Copy event before any key event, so the Copy arm takes the same test.
- Opening a prompt is now logged with its callback and the saved target and lock.
- Seen live: Lnxcsfix with a `/ma "Cure" <st>` prompt up: Alt+A sent nothing; after Escape it sent /attack. Ctrl+C
  under the prompt checked nothing (after Escape: "examines you"); Ctrl+M over the map opened nothing (after Escape:
  the magic list).

## Closest auto-target (ours, 2026-11-26)
- Not retail: config closest_auto_target (default on, no UI yet), only while /autotarget is on (0x0B4 byte 1 bit 6
  clear). The server picks the next monster in a front cone after a kill (LSB CAttackState::UpdateTarget: the
  first attacking monster facing within 64 and 10 yalms) or, with none there, lets us go; FUN_101514a0's client pick is
  the lowest index we claimed.
- Seen in a client log: the server's pick comes as an 0x058 while engaged before the dead target is
  dropped on our side, and its let-go (status 1 -> 0) about 0.3 s before the target shows dead. So the order of
  0x058 / status / death cannot be relied on.
- client/target.rs: candidates are monsters within 30 claimed by us, a party or alliance member or our pet, or
  unclaimed and either facing one of us (0x00E facetarget) or engaged (status 1); alive, targetable, with a model;
  the nearest within 90 degrees of our heading, else the nearest behind (front_first). In a client log of a pull where
  nothing is claimed (Dynamis), every monster of the pull had claim 0 and face target 0, so without the engaged rule
  no candidate was found.
  - An 0x058 while engaged that we did not ask for (no /attack or /attackoff in the last 2 s): the server's auto-target;
    when the closest is another, c2s 0x01A category 0x0f to it instead, and the server's pick is not taken.
  - The server lets us go unasked: c2s 0x01A category 0x02 (engage) on the closest at once (its dead target showed
    dead 0.06 to 3 s after the let-go, so waiting for it missed kills).
  - Each decision logs the monsters within 30 with claim, face target, hpp, flags and the checks
    ("closest auto-target (...)").
  - FUN_101514a0's pick (engaged, no target): the closest, and the attack switched to it (0x0f).
- Not seen live yet.

## Camera: the spring rests in front of a wall (ours, 2026-11-26)
- Retail's free camera with a wall nearer than the spring's 3 behind the eye (MODLOG "Camera collision as retail"):
  the spring pushes the eye out 12.5 % of the shortfall a tick, the look -> eye ray (A) finds nothing while the eye is
  still in front of the wall, so it creeps up to the wall over a few ticks, crosses it, and (A) snaps it back to 0.5
  in front. With a wall 2 back: 1.5, 1.69, 1.85, 2.0, then 1.5 again, every few ticks: the view bounces in and out
  while standing still. Retail does the same at its 30 fps; ours ran it every 60 Hz tick.
- Ours (camera.rs `spring`): a push stops 0.5 short of what the look -> pushed eye (+0.5) ray hits, where (A) would put
  it, and never pulls in (that stays (A)'s). The eye settles there and stays. Test spring_rests_in_front_of_a_wall
  (a wall 2 back: rests at 1.5; retail's spring in the same loop still saws by more than 0.3).

## Main menu: '-' turns the page, key function 0x18's bindings (2026-11-10)

Issue lenonk/vana-client#171. Bindings read from Steven's FFXiMain.dll (30261102) through `input::Input::load`.

- On retail '-' opens the main menu on the page it was closed on and, pressed again with the menu up, turns to the
  other page and back; it never closes the menu (the issue's report of retail). Each page comes back on the row it
  last had, as its window's cursor *(inf: the two pages are two windows, each with its cursor memory, as
  `menu_mem` already models)*. The modern Command Menu has one page: there '-' still closes it (ours).
- Key function 0x18 (context mask 0x0004): slot 0 = 0x100c (flag 0x10: Ctrl or Alt held, not in Key Assignment;
  DIK 0x0c, the main row's '-'), slot 1 = 0x804a (flag 0x80: no Ctrl / Alt; DIK 0x4a, the numpad's '-'). Slot 0 is
  Key Assignment's k2 row 8, rewritten from config 0x72 (default 0x0c). Compact record 35 = {key 0x0c, rule 7 (any
  modifiers), states 4, bits 2}, and pad bit 2 is 0x18's: on Compact 1 / 2 the main row's '-' fires it too.
- So on a Full keyboard the bare main-row '-' opens nothing. egui maps both minus keys to Key::Minus; the app notes
  which one the last press was (window, gamepad menu slot, mods' keys), and test drives count as the
  numpad's. Ctrl + '-' is taken by egui's zoom before the game sees it (ours, unchanged).

## Arrows turn the camera while the target prompt is up (2026-11-10)

Issue lenonk/vana-client#195.

- Picking a spell's or ability's target left the arrows dead: the camera axes (Input::axis) need Shift whenever a
  window is active, and the magic / ability list hidden behind the prompt (and the action menu) still counts as one.
- Retail's camera axis callbacks (FUN_10124770 / FUN_101248e0, 30261102_0) skip the window gate while the 3D prompt
  is up (target object DAT_10579924 +0xc4, set by FUN_1015aa10), unless the chat line is being typed in
  (FUN_101b7260: +0xf108 is 4 / 5). The party-list cursor (+0x59) gets no such exception.
- Ours: input::Frame.prompt is set while `w.prompt` is up and no party-list cursor is, and the arrows reach the camera
  when not typing and there is no window, Shift is held, or the prompt is up. The party-list cursor's Up / Down are
  untouched.

## Shift + arrows with a window open: the camera only (2026-11-10)

Issue lenonk/vana-client#174.

- The window cursor ids 0x2b..0x2e are bound to the arrows with flag 0x20, no Shift (DAT_103619f0: 0x20c8 / 0x20d0 /
  0x20cd / 0x20cb), so Shift + arrows never move a window's cursor; with a window active they only drive the camera
  axes (FUN_1011f7b0 / FUN_1011f910, ours Input::axis).
- Ours read egui key events in the windows, not the ids: the world key dispatch now drops Shift + arrows after the
  chat line's keys (the chat line keeps them for its selection). Both UIs.
- Which windows read which ids (2019 FFXiMain, the FUN_1011ff30 calls by id): the macro palette (FUN_101a39a0) reads
  0x2b..0x2e, and layout mode (FUN_101c47d0 / FUN_101cb3a0, context 0x42) 0x31..0x34 (flag 0x80, Shift allowed; ours
  reads those as key functions, outside the dispatch). Two windows read the unflagged 0..3 (Up, Down, Right, Left), so
  Shift steps them too: "menu    itemctrl"'s quantity (FUN_101356c0, vtable 0x103288b0: Up / Down held, x10 past a
  while) and link11's colour channels (FUN_101dd4c0, vtable 0x1032eb10: Left / Right 0..15). Ours lets Shift + arrows
  through to those: the storage view's, a shop's, the Delivery Box's and synthesis's itemctrl when it has the keys,
  and a linkshell colour channel being edited. The generic windows get the cursor as window messages; which ids feed
  those was not traced id by id (the inventory's, the issue's case, matches 0x2b..0x2e).
- The modern right-click menu and list search keep Shift + Up / Down: they count as typing (text_field_open), so the
  camera's arrows are off there (Input::axis) and Shift + arrows only move their selection.
- Seen live (Lnxcsfix, classic): with the Items window open, Shift + Down twice left the cursor on the first row and
  Down moved it. A test drive cannot hold a key for the camera; the camera half was already right.

## B / Shift held (Compact 2): the body still turns to the stick, eased (2026-11-17)

<!-- dll-build: 30261102_0 -->

- Report: on retail with Keyboard Compact 2 (Config > Misc. 2, config 0x42 = 2), holding the pad's B (slot 3, key
  function 0x9c with LShift) keeps the camera's angle, and the character still turns toward the stick. Full and
  Compact 1 do nothing with B. Ours strafed: the facing stayed put and mvl / mvr / mvb played for as long as B was held.
- What 0x9c does is unchanged from "Gamepad: B / Shift held is a strafe lock" (2026-11-04): FUN_100a6240 sets actor
  +0xfb (vt+0x344(1)), saves the camera offset (FUN_1025f6a0) and returns before its turn to the move direction; the
  step's quarter +0x598 (FUN_100a80d0) and FUN_100a8000's speed are taken against the heading +0x39 / +0xe8.
- What that note missed is the turn after it. The actor update (FUN_100c63d0, 0x100c6821 .. 0x100c6c29) for our own
  actor (vt+0x304: handle 0x1047e7b0 is this), free (vt+0x330) and not riding takes the same path with or without
  +0xfb: the drawn rotation +0x61c eases 0.125 a tick (a scheduler's rate when one is set) toward the drawn step's
  direction (vt+0x1bc = +0x5fc easing 1/8 a tick toward the moved place +0x5c4) when it moved 0.01 or more, else the
  heading, and outside first person copies it to the model's +0x44. FUN_100a57f0 starts the next frame with heading =
  +0x44. So under +0xfb the heading follows the step with the drawn ease: from a stand a sideways push sidesteps for
  about 5 ticks and a backward one backpedals for about 10, then the run takes over facing the stick. Riding
  (FUN_10084350 / 70), the drawn rotation eases toward the heading instead, so a chocobo does hold its facing.
- The aim, exactly: this frame's displacement (+0x16d, FUN_100a57f0's end) when the drawn step points against it (both
  made flat unit vectors, dot < 0); else the drawn step when it went 0.01 or more (across the ground when it rises,
  in 3D when it falls) with |x| or |z| over 0.01; else the heading, so no turn. The drawn step keeps going for a while
  after a stop, as +0x5fc settles, and the turn with it. A place set from outside snaps +0x5fc (FUN_100ab830,
  FUN_1008cd90).
- Ours: World::turn_draw is +0x5fc for this turn alone (0.125 a tick toward our place, snapped when the place is set
  elsewhere). strafe_lock_turn steps it, the aim (strafe_lock_aim) and the facing's 0.125 a tick ease once per retail
  frame of the move (ground::STEP_TICKS, update_movement's step loop): the 0.01 thresholds are per frame, so at our
  frame rates (300 by default) a per-drawn-frame step never passed them backing up. The eased facing is the drawn
  yaw as well. World::my_strafe under it is the quarter against the facing before this frame's
  ease (lock_dir). The camera hold is unchanged.
- The aim's exception at 0x100c6b5f (`param_1[0x1c] && FUN_10097a40()`: the entity's +0x2a2 names an actor, the
  forced follow of s2c 0x037 @0x46) needs nothing here: our forced follow sets the facing before the strafe lock does.

## Gamepad: retail's controller choice (padguid000) and DirectInput read on Windows (2026-11-19)

<!-- dll-build: 30261102_0 -->

- Setup (FUN_100058f0 -> FUN_100083d0): DirectInput8Create into pad +0x84. With padmode000's [5] (XInput,
  DAT_10456de8) FUN_10008d90 checks the game folder's xinputdll.dll loads (+0xc9a) and returns when it does not (no
  controller at all); FUN_10008e10 takes XInputGetState_ / SetState_ / Enable_. Then EnumDevices(GAMECTRL, FUN_100057d0)
  with DIEDFL_ATTACHEDONLY | DIEDFL_FORCEFEEDBACK when padmode000's [1] is on, and again with ATTACHEDONLY alone when
  that failed or created no device. The constant force effect is made only for a device the first pass created.
- padmode000's flags (FUN_10005490): [0] DAT_10456de4 on, [1] de9 force feedback, [2] de6 sliders, [3] de5 hat,
  [4] de7 background, [5] de8 XInput. FFXiPadConfig's own defaults are 0,1,1,1,0,0 (its +0x820 .. +0x834).
- FUN_100057d0, per device: with no padguid000 (DAT_10456cc0 nil) +0xc9c = 0; an XInput device (with +0xc9a)
  sets +0xc99 and the enumeration goes on, so a later DirectInput device is created too and is the one read; any other
  is created (+0x90) and stops it (a failed CreateDevice goes on). With padguid000, every XInput device counts
  +0xc9c up (from -1, FUN_10005660 / DAT_10456df0) and the one named stops it: XInput (+0xc99) or created.
- FUN_10008ab0, the XInput test: WMI Win32_PNPEntity DeviceIDs; one with "IG_" whose VID_ / PID_ (swscanf %4X) make
  the device's guidProduct.Data1 (PID << 16 | VID). Returns 1 on a match.
- Device setup: DIDEVCAPS polled flags (2 | 8) -> +0xc98 (Poll each frame); DIPROP_BUFFERSIZE 0x140; c_dfDIJoystick2
  (0x1034b23c, the library's 164 objects); DISCL_EXCLUSIVE | FOREGROUND, or BACKGROUND with [4]; DIPROP_RANGE ±127
  by offset on 0x00 .. 0x1c; Acquire; with force feedback EnumObjects(DIDFT_AXIS) counts the FF actuators
  (FUN_100083b0, at most 2) and CreateEffect(GUID_ConstantForce, cartesian, object offsets, infinite, gain 10000,
  axes lX / lY, magnitude 0) into DAT_10456dd8.
- FUN_10005a40: a settings change (DAT_10456df0: padguid000, or [0] / [1] / [5] changed) lets the device go, sets
  +0xc9c -1 / +0xc99 0 and runs FUN_100083d0 again. No device: +0xc99 reads XInput slot +0xc9c; else, with the pad on,
  FUN_100083d0 runs again every 0x5b-th frame (+0xda4; +0xc9c not reset). A device: Poll (+0xc98), the rumble
  (FUN_10007ae0), GetDeviceState(0x110); 0x8007001E / 0x8007000C / 0x800700AA let it go, other failures read nothing.
- The DirectInput branch: buttons 0 .. 31 (rgbButtons' high bit) through padsin; axis codes (jump table 0x10007788,
  negative inverted) 1 .. 6 lX lY lZ lRx lRy lRz, 7 / 8 the sliders with [2], 9 / 10 the first hat's X / Y with [3]
  (FUN_100059c0 / FUN_10005a00, ±127 outside 22.5-degree bands). Slot 25 keeps the d-pad bits (the XInput branch
  drops them). After the per-axis 42 dead zone the movement stick past x² + y² > 0x25cd is scaled by
  (x² + y²) / max(x², y²) (ftol), then held to ±127.
- FUN_10007ae0's DirectInput branch: the same level and 5-tick hold as XInput's; m = level x 10000 >> 8; one force
  axis: direction 0, magnitude m; two: direction (m, m), magnitude ftol(sqrt(2 m²)); nothing when it and the last
  are 0; SetParameters(DIEP_START | TYPESPECIFICPARAMS | DIRECTION). WM_ACTIVATE (FUN_100087d0) acquires the device.
- FFXiPadConfig lists the attached game controllers (FUN_00404660) and writes the pick's guidInstance with
  StringFromGUID2 (FUN_0040e1e0); the game reads it with CLSIDFromString (FUN_10019060) when the pad is on.
- Ours: client/gamepad_dinput.rs, and gamepad.rs's Windows path (gilrs is not started once DirectInput is up); the
  Controller window lists DirectInput's controllers and saves config gamepad_padguid, and padmode000's [5] / [2] / [3]
  as gamepad_xinput / gamepad_sliders / gamepad_hat, each only when it is changed. Use XInput turned off waits for the
  next start, as +0xc9a stays set once the DLL loaded (the window says so). Not retail: SetupAPI's instance IDs for WMI's DeviceIDs (the
  same present devices); the IDirectInput8W interface; xinput1_3 (then 1_4 / 9_1_0) for xinputdll.dll; XInput slot
  0 when nothing is picked (an empty slot read once a second); no buffered GetDeviceData (a press and release inside one frame is lost); the round dead
  zone; a background option change also picks again; Linux and macOS list gilrs's pads and keep gilrs's UUID in
  padguid.
- Review round (2026-11-22): with nothing saved, a controller read through DirectInput plays FFXiPadConfig's Pattern A
  (menu 0x410, record 0x6ef598 that FUN_0040dfc0 applies: "console-type gamepads with 2 directional control devices
  and 16 buttons"), not the XInput layout, whose axis codes are XInput's. The tool's records are 34 dwords: padsin000
  is dwords 0..26 and 29..33, dword 27's bytes the force feedback / hat / sliders / background options, dword 28's
  byte XInput. Not retail: the game has no default per device. The rescan every 0x5b frames enumerates on a thread
  of its own (its own IDirectInput8) and the setup runs on the frame only when it found a controller the pick takes.
