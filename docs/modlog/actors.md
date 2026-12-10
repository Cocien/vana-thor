# Actors: models, motions and movement

Character and NPC models, motions, collision, doors, lifts, ships, riding, weapons, cloth.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Characters (merged from the model work; renders verified for all 8 races)
- 0x29 skeleton: u16 ?, u16 count, 30-byte bones {u8 parent, u8 term, f32 quat xyzw, f32 trans xyz}
  (parent-relative). Hume M (7072): 94 bones; 3-24 and 89-93 attach points; model front = +x.
- 0x2A mesh: offsets/counts in u16 words; flags @2 (0x80 = bone refs via table, low 7 bits 1 = cloth);
  mirror u16 @4; poly @6/len @10; bone table @12/@16; weight counts @18 {n1, n2}; bone refs @24;
  vertices @30/len @34. n1 single-bone {pos, normal} 24 B then n2 two-bone 56 B (positions pre-scaled
  by weight). Bone ref: bits 0-6 bone, 7-13 mirrored bone, 14-15 axis to negate in the mirror copy.
  Poly stream tags: 0x8010 material, 0x8000 texture name, "ST" strip, "T\0" list ({u16 idx, f32 u, v}
  per corner), "SC"/"C\0" skipped, 0xFFFF end. Stored clockwise from the front; mirror swaps winding.
- 0x2B animation: {u8 ver, u8, u16 tracks, u16 frames, f32 speed}, then 84-byte tracks {i32 bone; rot,
  trans, scale index blocks, then floats}; index n -> `frames` floats at 10 + 4n; rot index bit 31 = none.
  local_rot = anim_q * rest_q; local_trans = rest_t + anim_t.
- Motion regions: xxx0 legs (skeleton file), xxx1 upper body (skeleton+1+sub info[5]), xxx2 skirt
  (skeleton+3+max(body info[9]-1, 0)). 0x45 info chunk per part file (FUN_100ceae0).
- File ids (FFXiMain .data): skeleton per race u16 @0x10353b70; part ranges per race @0x10353ad8 ->
  9 slots x 5 {first, count}; a model id walks the ranges (FUN_100d0ef0). Table: SLOT_RANGES in
  dat/character.rs. Taru F shares the Taru M skeleton; head 0 / weapon 0 are empty dummies.

## NPCs and monsters (0x00E) (merged; 1913 of 2014 LSB model ids load)
- 0x00E handler (FFXiMain ~0x1009b055, jump table 0x1009b5d4 on byte 0x30 & 7): SubKind 0 -> model id
  u16 @0x32; SubKind 1 -> u8 face, u8 race, u16 slot ids (FUN_10099710); 7 -> chocobo (race from low
  byte). Model load switch: FUN_100d0ef0.
- Model id -> file (FUN_100c3180 type 0): <1500: 1300+id; <3000: 50295+id; <3500: 96907+id; else 98239+id.
  Self-contained files (skeleton, meshes, textures, idl0/wlk0/run0). Skeleton-less files use their 0x07
  "init" scheduler (FUN_10057000: ops 0x8d..0x95 set race..sub, 0x98 sets a base model id).
- Race tables extend to 36: 29-31 children, 32-36 chocobo colours. Poly "SC" record = 2n+12 bytes.
- Model-less NPCs (empty files, door/elevator kinds) are invisible helpers: no box, name only when targeted.

## Model size and motions (FFXiMain; merged and wired into the client)
- GraphSize = 0x00D/0x00E/0x00A u32 @0x20 bits 9-10. Scale = info[10 + GraphSize] / 100 (FUN_100212f0;
  0xFF = 1.0); info bytes copied from 0x45 chunks only where unset (first file wins). Hume/Elvaan
  95/100/105, Taru 82/87/92, Mithra 89/93/97, Galka 92/96/100; monsters 85/100/115/140.
- Client tick 1/60 s (FUN_10014000). Motion player (update 0x10019ab0): frame += ticks * speed * 0.5 *
  rate, wraps at frames, where frames is the header's key count less one (FUN_10018900; correction 2026-10-31,
  "Motion loops: the frame count is the keys less one").
- Rotation keys (FUN_10019d30 -> FUN_10018c20 -> FUN_10018d00 -> FUN_10032400): key floor(f) and the next one; if
  their dot is < 0 the next is negated, then (1 - t) a + t b. Keys flip sign freely: pugil (model 348) bone 17 does
  on nearly every frame of idl0, so a plain component lerp passed near zero there and the fins spun (fixed in
  dat/character.rs Track::sample and render/anim.rs rot_at; test npc::pugil_keys_take_the_short_way).
- Motion choice FUN_100c6b70 on status @0x1F: 1 battle stand, 2/3 "cor", 7/33 "rx1", 47 "si1", 63-83
  "ci1", 5/85 riding, fishing "fh1". Else by movement ratio s: s > 1/3 -> walk at 3s if 3s <= 1.5, else
  run at s; s > 1e-4 -> walk at 3s; else stand. Switches blend over 16 ticks (implemented: slerp/lerp of bone poses).
- Actor defaults (FUN_100c3d20 @0x100c414d): idle idl?, walk wlk?, run run?, battle btl? (? = region digit);
  engaged monsters stand in btl0 unless their scheduler overrides it (op 0x79).
- Movement ratio FUN_100c68f0: moved this frame / (ticks * SpeedBase * 0.1 / 60), x1.6 riding; smoothed
  0.25 new + 0.75 old, max 3; 0 at once below 1e-4. Speed @0x1C, SpeedBase @0x1D (x0.1 units/s).
- Our run speed comes from our Speed byte in 0x00A (50 -> 5.0 units/s), then from every 0x037: flags1 (u32 @0x2C)
  Speed bits 0..11 -> actor +0x15c, SpeedBase bits 17..24 -> +0x9c (x0.1; FUN_1009d0f0 at 0x1009d3e0). FUN_100a48d0
  doubles the speed while riding (status 5 / 0x55: FUN_10093ed0 / FUN_10093ef0), caps it at 30 units/s, x1/60 per
  tick. LSB sends MOUNT_SPEED / 2 (40) while mounted, so a chocobo runs 8.0 units/s.
- Music 212 ("Dash de Chocobo", the chocobo ride) is 44100 Hz ADPCM, 382 s, no loop point; retail's DirectSound
  buffer has no frequency control (flags 0x50080 | 0x8000), so it plays at the header rate. Checked against retail
  by the user 2026-10-26: same speed.
- Remote entities ease toward the server position at their speed; jumps over 15 units snap.

## Event motions, actor fades, PC battle motions (dat/motionfile.rs, client/actmotion.rs)

Decompile: ~/ffxi/lab/creatorwork/ghidra/all.c (and all.asm where Ghidra lost register adds); tables read
with ~/ffxi/lab/combat/q.sh. Inferred items are marked *(inf)*.

### Motion files on top of a model (the model's +0x7e4 list)
- FUN_100d22a0(file, region slot, id, kind) appends {file, kind @+0xc, id @+0x14} at the list tail
  (FUN_1002b9c0); FUN_100d2340(kind) drops every entry of a kind. Kinds seen: 0 normal upper body, 1 battle,
  2 event, 5 normal skirt.
- Lookups walk the list from its tail (FUN_1002b9a0 returns the tail, then +8 = previous): the newest file
  wins. FUN_100cb8e0 marks each region a file filled (bit in DAT_1047797c) and later files do not refill
  it, then falls back to the model's files (vtable +0x400 / +0x1dc). Schedulers: FUN_100cc440, same
  order. Client: actmotion::find / scheduler (newest file first, per chunk name).

### Event motion files (ops 0x5b / 0x66 / 0x5f, FUN_100b3570)
- 0x5b and 0x5f sub 3 / 5: bank 0, FUN_100d00a0, only for model kinds 1, 2, 7, 8 (FUN_10082d10 = actor
  +0x70 -> +0xee). File = val + 0x7d68 (< 0x200), + 0xbfef (< 0x400), + 0xdc19 (< 0x800), + 0xe95b (< 0xc00),
  else + 0x10323. Checked: #417 -> 32521 (sin0 look lklr btle btls), #416 -> 32520 (utah utan hapy),
  #872 -> 50007 (hi00..hi10). These files hold all three regions. Kind 0 is taken to be real players *(inf)*.
- 0x66 and 0x5f sub 4 / 6: bank 1, FUN_100d01b0, model kinds 0, 1, 6; val >= 0x118 only prints an error.
  Blocks of 0x46 (asm 0x100d0211..0x100d0293; the decompile drops the subtractions): v < 0x46: A = 0x7fc8 + v,
  skirt B = 0x800e + v (body info[9] == 1) or 0x8054 + v (else); 0x46..: A 0xef39 + k, B 0xef7f / 0xefc5;
  0x8c..: 0x15711 / 0x15757 / 0x1579d; 0xd2..: 0x18f5f / 0x18fa5 / 0x18feb (k = v - block start). B loads only
  when (char) body info[9] > 0 (vtable +0x3d8, byte +9).
- There is no race in the id: each val is one race's file, and a script carries the val for its actor (by
  the highest bone index: 32712..32719 Hume M (93), 32722.. Hume F (96), 32732..32745 Elvaan (98), 32760..
  Mithra, 32772.. Galka, 32727 / 32746.. Taru). Elvaan NPCs use #20 (32732: tlk0 tlk1 thk1 thk2 pas0 poi?)
  and #21 (32733: sl00 dis0 poi0).
- After loading (the op yields while FUN_100cf260 reports files loading) it calls model vtable +0x298(4cc)
  = FUN_100cce00: scheduler 4cc from the actor's files (FUN_100cc440), else from DAT 0 (FUN_10071510).
  Subs 5 / 6 also pass val@0x10 to vtable +0x2a8 (a scheduler speed *(inf)*; not applied).
- Op 0x53 (FUN_100b3170 -> vtable +0x2a0 = FUN_10083650) is busy while the CMoSchedularTask of that 4cc
  exists (FUN_10056060), i.e. for the scheduler's header length. 0x5f sub 7 asks vtable +0x2ac instead
  (handled as the same wait *(inf)*).
- Unbinding an event actor (FUN_100bb750) drops kind 2 (event files), restores the idle +0x1a0 from +0x1a4
  and clears +0x7d8. 0x5f sub 2 (FUN_100b3870) also drops kind 2.

### Scheduler op 0x05 (motion) and what ends it
- FUN_10057000 case 5 -> FUN_100cb8e0(4cc, f32 @0x10 speed, rate, byte @0x1e & 0x7f, (float) u16 @0x18,
  (float) u16 @0x1c, ...) -> FUN_100cb500 -> FUN_10019830 -> motion queue FUN_10019ed0. Byte @0x1e is the
  play count (motion +0x2c, counted down at each wrap by FUN_10019ab0; 0 = loop for ever). u16 @0x18 is the
  blend-in ticks *(inf from its use as +0x14 and 1 / ticks at +0x18)*; u16 @0x1c is not traced.
- tlk0 (Hume M, 32712): ta1? count 1 for 53 ticks, then ta2? count 0 (loop); header length 306. thk1: th1?
  then a th2? loop. pas0 / dis0: one counted motion.
- When a counted motion ends with nothing queued after it, vtable +0x1fc(1) sets model +0x79c; queueing a
  region-0 motion clears it (vtable +0x1fc(0)). FUN_100c6380 brings the status motion back only when +0x79c
  is set or the wanted name differs from +0x7d8 (model[0x1f6]). So a looping event motion (ta2?) holds after
  its scheduler until the status motion changes, or until +0x7d8 is cleared to four spaces: op 0x5e / 0x6b
  (FUN_100b53b0 sets +0x1a0 / +0x7c8 and clears +0x7d8), the engage states, event unbind. Scripts follow
  talk motions with set_idle_motion 'idl0' for this.
- Client: Play (actmotion.rs) runs the op-05 motions at their start ticks, is busy for the header length,
  and holds a count-0 last motion until the status motion changes or an idle op cuts it.

### Actor alpha (op 0x6c, FUN_100b5800; DAT 0 kesu)
- First call: start = model colour (vtable +0x2c) high byte, target u8 val@5, frames val@7 (0 -> 1), step =
  (target - start) / frames. Each frame: frames -= ticks; while >= 0, alpha += ticks * step and the colour
  (vtable +0x30) = alpha << 24 | rgb, yield; then the target exactly, and the op advances.
- Client: Actor.alpha (0x80 = opaque) goes into the vertex alpha and the actor pipeline alpha-blends
  (SRCALPHA / INVSRCALPHA *(inf)*: the actor pass's D3D blend states were not traced). kesu fades over 90
  ticks (DAT 0 op 0x29) instead of a hide. Actors an event faded are made opaque when it ends *(inf)*.

### PC battle motions (FUN_100cf650 / FUN_100cf900, FUN_100d0dc0 / FUN_100d0d00)
- Actor state machine (around 0x10089e00, state byte +0x1b8): status +0x16c == 1 loads the battle files
  (FUN_100cf650, or FUN_100cf900 with dual wield +0x8b5) and calls vtable +0x160; state 1 plays scheduler
  "in N"; state 2 vtable +0x31c(1, 0) (weapon to the hand *(inf)*); state 3 waits for status != 1, plays
  "bntg", reloads the normal files (FUN_100cf450); state 6 plays "klbt", "out N", "hwat", vtable
  +0x31c(0, 0); state 7 waits while "waot" plays, then FUN_100d2340(1) drops the battle files and plays
  "res0"; state 8 "res2". N = main weapon info[4] (+0x87c; FUN_100d0e60 / FUN_100d0e80).
- While engaged FUN_100d0dc0(race, 0) = table 0x10352334[race] + main info[3] (+0x87b): upper-body file
  9672 Hume M, 12848 Hume F, 16024 Elvaan M, 19200 Elvaan F, 22376 Taru, 25776 Mithra, 28952 Galka
  (skeleton + 2600). Skirt: FUN_100d0d00(race, 1, 0) = 0x10352348[race * 2 + max(body info[9] - 1, 0)] +
  info[3]: 9800 / 9928, 12976 / 13104, 16152 / 16280, 19328 / 19456, 22504 / 22632, 25904 / 26032,
  29080 / 29208. Dual wield loads 0x103523a4 (40815..) + info[3] and 0x1035236c (40431..) + sub info[3]
  (+0x88a) with skirts 0x103523b8 / 0x10352380 instead (done 2026-10-27: "Dual wield" below).
- Weapon motion set = main weapon file 0x45 info[3] (FUN_100cea10 case 6): 8392 (main 0) 10 = hand-to-hand,
  8393 (main 1) 2, 8394 / 8395 3, 8396 / 8397 1, 8400 4, 8410 5. A battle file holds btl0/1, wlk1, run1,
  at00..at21, dfm1 / dbm1, gdm1, the swing schedulers ati0..2 atf0 atb0 atr0 atl0, "in 0" / "out0", atk0;
  its skirt file btl2, at02.., dfi6 dbi6.
- Correction to the combat entry: actor +0xf8 is not "PC type". It is set each frame the actor moved more
  than a threshold (store at 0x100a4248). FUN_100d46f0: standing -> a random "ati?" (as monsters), moving ->
  "atf?" / "atr?" / "atb?" / "atl?" by the move direction +0x598 (FUN_100a6760: 2 right, 3 back, 4 left,
  else f), first match. Reactions likewise: dfi / dbi standing, dfm / dbm moving (upper body only). atf0
  plays amb? (upper body), so the legs keep running.
- LSB keeps look.main when the main weapon is unequipped (charutils UnequipItem, SLOT_MAIN case), so
  Lnxtest (Onion Sword removed, fighting hand-to-hand) still shows main model 1 and gets the sword set 9674.

### Verified
- Unit tests against the DATs: dat::motionfile (bank 0 / 1 ids, Elvaan bones, battle files and their
  schedulers, the sword ati0 plan), client::actmotion (tlk0 plan, loop hold and cut, fade steps), dat::sched
  (count / blend fields).
- char-shot --motions: Hume M ta2 (talk), btl / at0 from 9682 + 9810, Elvaan th1 (hand on chin) from
  32741 + 32811, all posed correctly (scratchpad mo/sheet1.png, mo/elv_th1.png).
- Live (Lnxtest, zone 230): talking to Luthiaque (0x10e6021, event 0x292) loads 32732 + 32872 and plays
  tlk0: the arm goes out during the line and back to idle after (mo/crop_t7.png from t7_1..t7_7).
- Live (zone 101): engaging a Wild Rabbit loads [9674, 9930]; Lnxtest holds the fists-up battle stance and
  runs in it while chasing, combat lines print (mo/sheet_b1a.png, mo/crop_b1.png). The swings were not
  caught clearly (Lnxtest kept moving, so the upper-body atf0 applies). That run ended when the Thunderbolt
  eGPU dropped off the bus (hardware, 09:32:34).
- Live again (zone 101, Tunnel Worm, killed): standing swings show as a wind-up and a full-body lunge between
  battle-stance frames, then after the kill the disengage drops back to the idle pose (mo/crop_b3.png:
  b3_15 / b3_16 / b3_20 swings, b3_21 / b3_25 stance, b3_41..45 idle; mo/sheet_b3.png).

### Weapons and motion lookup (traced by a sub-agent, 2026-10-22)
- Motion lookup FUN_100cb500: chunks matching the name's first 3 letters (FUN_10073300(.., 0x2b, name & 0xffffff,
  0xffffff)), each played in the region its 4th character names (atoi of chunk name +0x23, regions 0..6), one per
  region (bitmask DAT_1047797c). "idl0" plays idl0, idl1 and idl2. Ours matched the exact 4cc first, so an event
  `idle 'idl0'` posed the legs only and every upper bone fell back to the rest pose (Trion's sword carry bones
  83 / 95 rest at the model origin: the sword lay on the floor). Fixed in actmotion::find / find_animations.
- Weapon meshes are named wepN (N 0..9) and rigidly skinned to one carry bone (PC Elvaan main 1, file 14745: wep0 ->
  bone 77 = skeleton point 112 = main info[6] 0x70); points 112..125 are carry bones, 126 (bone 66) / 127 (bone 52)
  the hand grips *(inf: which is which hand)*. Motions key the carry bones (the sheathed place).
- Visibility: each mesh object has 4 hide bytes at +0xc and draws only while all are 0 (draw loop all.c 29167).
  Scheduler op 0x75 (case at 0x1005ae64): u32 @8 1 hide / 0 show on byte 0 of every wepN, N = i16 @0xc; duration
  short @6 x speed runs FUN_100609b0 (hide at once, show at the end if @8 == 0). Op 0xa3 the same on byte 1; for
  N 0 / 1 FUN_100d3d90 / 3f30 play the "!w01" / "!w11" and "!w02" / "!w12" effect schedulers. FUN_100d3cc0 / 3e90.
- FUN_1008ad70 plays a model's "init" scheduler once loaded. Trion (model 64, file 1364, its 99-bone elv_
  skeleton): init = op 0x3b -> "wof4" = op 0x75 N 4 hide, so in retail his sword and scabbard are hidden; event 0x1f4
  never plays "won4". Ours follows init's 0x3b calls for 0x75 / 0xa3 and seeds those hide bytes on the actor
  (Character::init_hidden; test trion_init_hides_the_sword); the runtime `init` then owns them.
- Draw / sheathe: vtable +0x31c = FUN_100a30c0(bool, slot) sets model +0x83c + slot (+0x320 reads both; override
  pair +0x83e via +0x324 / +0x328, scheduler ops 0xa7 / 0xa8, timed FUN_10060e50). FUN_10029320 (pose setup) remaps
  when drawn: bone(point 127) -> bone(main info[6], +0x87e), bone(point 126) -> bone(sub info[6], +0x888);
  FUN_100339b0 pass 0 skips the carry subtree, pass 1 sets world[carry] = world[grip] and re-chains
  its children. Default sheathed (model reset all.c 145748 clears +0x31c / +0x324; init all.c 146831 sets +0x31c(1, 0)
  only for engaged or flagged actors). Done 2026-11-01 ("Drawn weapons ride the grips").
- Track scale channels are posed since 2026-11-01 (see "Motion scale and the root turn").

### Open
- the bntg / klbt / hwat / res0 schedulers, dual-wield files,
  multi-hit swing letters, the move direction for atr / atb / atl (moving always picks f).
- Scheduler ops other than 0x05 in motion schedulers (sounds 0x57 / 0x0a, 0x20 / 0x2f / 0x59).
- The actor pass's real blend states for faded actors.
- Test-drive tools added: zone-path ZONE --from x,y,z --to x,z (A* with the client's walk collision),
  play --chase (walk to the target while engaged), char-shot --motions ID...

### 0x00E update mask (LSB entity_update.cpp)
- Bits: 0x01 position, 0x02 claim, 0x04 HP, 0x08 name, 0x10 model, 0x20 despawn. Fields outside the set bits are zero.
- 0x1C speed / 0x1D animation speed come only with 0x01. 0x1E HP% and 0x1F status (animation) only with 0x04. 0x20 status is always written.
- The look at 0x30 is written on every update, but spawns set 0x10 only for equipped/chocobo looks (mask 0x57). Monsters and plain-model NPCs spawn with 0x0F, so the client reads the model from any non-despawn update.
- 3520 LSB NPCs use model 50 (0x32), 182 model 52: stub meshes a few millimetres tall, i.e. invisible helpers. They count as having a model for Talk (FUN_1007aac0), but their name plates show only while targeted.

### Keymap (DAT_103619f0, tested by FUN_1011ff30)
- Three u16 bindings per key function id at 0x103619f0 + id * 6. Low byte = DirectInput key, high byte = modifiers:
  0x01 Shift, 0x02 Ctrl, 0x04 Alt, 0x08 Ctrl+Alt, 0x10 (Ctrl or Alt) and gate DAT_103612e4 (1 at load, cleared by text-entry windows), 0x20 no Shift, 0x40 (u16 0x4000) not while typing, 0x80 neither Ctrl nor Alt.
- Shortcuts registered by FUN_101a5e80(id, handler, command, n), all bound to letter + flag 0x10 (Ctrl or Alt):
  E 0x36, R 0x37, T 0x38 /tell, I 0x39, P 0x3a /party, A 0x3b /attack, S 0x3c, H 0x3d /heal, L 0x3e /linkshell, C 0x3f, M 0x41, J 0x7f, W 0x80, B 0x9f, U 0xad /unity, X 0xae /linkshell2; 0x81 /shoot <t>, 0x82 /help.
- 0x3b (LAB_101a6700) sends the command text through FUN_1007f6d0, like typing /attack (toggles engage).
- 0x3f (LAB_101a6770) calls FUN_10130280(0, 1, 0): talk when the target is an NPC (+0x13c bit 0x400), otherwise check (rate limited).
- Handlers:
  - Mode 1 (run the command): A `/attack`, H `/heal` (LAB_101a6720; c2s 0x0E8 Mode u32 @4, 0 toggle).
  - Mode 2 (LAB_101a64c0, allowed while typing): S/T/P/L/U/X open the input as "%s%s" of `/say ` .. `/linkshell2 ` and the typed text. FUN_101a6550 first strips leading spaces and a channel command from table 0x1036ec68 (/say /s /tell /t /shout /sh /party /p /linkshell /l /linkshell2 /l2 /unity /u), plus the name after /tell.
  - R (LAB_101a6820): "/tell <name> <text>" from the tell history FUN_10186c50(i); pressing it again while typing takes the next name.
  - Mode 4: E equipment (FUN_1012ec60), I items (FUN_101e9f10), C check/talk, M magic (FUN_10221370(0,1,0x100)), J/W/B ability lists FUN_10218df0(1 / 3 or 0x14 with Monstrosity / 2).
- Implemented: all except M/J/W/B (no magic or ability windows yet). Movement keys are not taken while Ctrl or Alt is held (flag 0x80).
- Chat: c2s 0x0B5 {Kind, 0, Str} with kind 0 say, 1 shout, 4 party, 5 linkshell, 0x1a yell, 0x1b linkshell 2, 0x21 unity; c2s 0x0B6 tell {2 bytes 0, name[15], text}. s2c 0x017 kind 3 is a tell. The log's punctuation ("(Name)", "<Name>", "Name>>") is inferred.

### Input layer (client/input.rs)
- Tables read from FFXiMain at start: bindings 0x103619f0 (0xb4 ids x 3 u16), context masks 0x103612e8, compact records
  0x103623c8 (42, until zero bits), k1 rows 0x1036e0a8 (28 rows of record indices, 0xff ends), k2 rows 0x1036e190 (28 x 5
  ids, 0xffff ends). Pad callback bits per id are code, so they are a table in input.rs.
- Key state FUN_10005520 (object FUN_10005210): a key going down gets held | press | repeat (bits 4 | 2 | 1) and counter 0;
  held, the frame bits clear (& 0xf4) and the counter adds ftol(FUN_10014000()) (whole ticks, at least 1); past input
  +0x94 = 16 it sets repeat and drops to 16 - 2.0 (_DAT_1031e800). Up: 0, or release (8) after a hold. Retail's frame was 2
  ticks, so a held key repeats after 18 ticks, then every 4. Ours counts in 2-tick frames whatever the frame rate *(inf: at
  60 fps retail repeats every 3 ticks; 30 fps was its normal rate)*. A press and release inside one frame still presses.
- Typing: Enter / NumEnter / Esc presses are cleared before key functions (FUN_101aa930 takes them).
- FUN_1011ff30: fails when DAT_104cf22c (FUN_101202a0, cleared each frame by FUN_10120290) and mode != 4, when the mask
  misses DAT_10362678, or mask & 0x41 while typing; then pad callback 0, then the three bindings with their flags
  (FUN_101201c0 Ctrl = 0x1d / 0x9d held, FUN_101201f0 Alt = 0x38 / 0xb8, FUN_10120220 Shift *(inf: 0x2a / 0x36)*; flag 0x10
  also needs DAT_103612e4, cleared only by Key Assignment). Bindings on 0x1d / 0x2a / 0x38 answer only in mode 4.
- FUN_1011f850: with typing and NumLock (toggle bit 0x10 of DIK 0x45) the numpad digits fail. Ours takes NumLock from the
  last numpad digit's logical key (winit has no toggle state).
- Pad (DAT_104cf334): +0x220 held, +0x228 edge, +0x238 press-or-repeat, +0x230 release. Compact bits (FUN_1011fbc0) OR into
  held; newly held bits set edge and repeat; an up / down edge drops 0x30 (left / right). No edge and something held: +0x248
  adds the ticks, the first such frame only arms (+0xda8), then past 16 repeat |= held and 14. Callback modes 2 / 3 keep only
  their bit in the edges (FUN_1011da00).
- Compact record rule (FUN_1011fbc0, rewritten): no Ctrl / Alt: rule 0, 7, 4 with Shift, 8 without; else rule 1 Ctrl only,
  2 Alt only, 7, or 0 when the key is no k2 row's key (FUN_101953b0). State mask & (6 - window active) == mask.
- Key Assignment: FUN_10195590 sets slot 0 of each k2 row's ids to 0x10 << 8 | key (FUN_1011fb40, 0 clears), then
  FUN_10195940 the k1 rows' record keys (FUN_1011fb10), then with keyboard type 2 FUN_10195910 sets 0xaa / 0xa9 to
  0x80 << 8 | k1 row 28 / 29 (FUN_1011fb70).
- Wired so far: 0x44 (Num*, compact H) and 0x78 (Num+, Ctrl / Alt + F, compact F; mode 0). Drives tap keys (egui events,
  act:numpad* / numpad+, act:dik:XX; act:down:XX / act:up:XX hold).
- Axes (FUN_1011fe30, Input::axis): the larger of the raw keys (FUN_1011f300 -> FUN_10120550: n1 Num6 +1 / Num4 -1, n2
  Num8 -1 / Num2 +1, n3 Right / Left, n4 Down +1 / Up -1) and the pad bytes (b - 0x80) / 128 that FUN_1011fbc0 writes from
  the compact records (+0x252 D 0xff / A 0, +0x253 W 0 / S 0xff, +0x250 L 0xff / J 0, +0x251 I 0 / K 0xff; the later
  record wins). Typing: numpad movement only with NumLock off, arrows never; in a window or outside the field the arrows
  need Shift (FUN_1011f7b0 / FUN_1011f910).

From the research notes:
- Addresses: 2019 FFXiMain.
- Key test modes (FUN_1011f850): 0 press-or-repeat, 1 press edge, 2 press-or-repeat and consume, 3 press edge and
  consume, 4 held, 5 never matches a key (the mouse releases 0x8b / 0x8c / 0x96). Mode 1 does not consume: two ids on
  one key both see a press (Num* = 0x44 and 0x30). Pad callbacks 0x10361e28 and axis callbacks 0x10361450, two per id.
- Typing = FUN_101adbd0 (input +0xf108 is 4 / 5): ids with mask 0xffff / 0x0001 / 0x0040 are dead while typing, ids
  with 0x003e work. The Keymap's gate DAT_103612e4 is 0 only while Key Assignment (k1assign / k2assign) is open, not
  in text-entry windows.
- A hit on 0x8b / 0x8c / 0x96 sets "last device = mouse" (FUN_10122370(1)), any other hit "keyboard" (0), except 0x76
  / 0x77 / 0x89 / 0x8a.
- Contexts DAT_10362678 (FUN_1011fba0): 0xffff the field; 0x42 Mog House layout and some item windows; 0x26 the map
  (FUN_101e6510); 0x3e a family of item / delivery windows (FUN_101eb6f0 ... *(inf: which)*), restored on close. Mask
  bit 0x01 = the default context only, 0x40 = layout mode only.
- Compact keyboard (config 0x42: 0 Full, 1 Compact 1, 2 Compact 2; default 2): FUN_1011fbc0 runs only with type 1 / 2
  (FUN_101afe20), not while typing, in game state 0x40 or with k1assign / k2assign open. Records of 0x10 bytes {key,
  modifier rule, state mask, u64 bits} are virtual pad buttons: rule 0 any (not with Ctrl / Alt on a k2 key), 1 Ctrl,
  2 Alt, 4 Shift alone, 8 no modifier, 7 always; state 4 always, 6 the field (no window), 5 a window active.
- Default compact records: W / S / A / D the left stick (0x800000 / 0x1000000 / 0x400000 / 0x200000) -> movement; I /
  K / J / L the right stick (0x80000 / 0x100000 / 0x40000 / 0x20000) in the field or with Shift in a window -> camera,
  else the d-pad (0x40 / 0x80 / 0x20 / 0x10) -> 0x2b..0x2e, 0x00..0x03, 0x31..0x34; Y 1 -> 0x0e 0x0d 0x8f 0x91 0x93; N
  8 -> 0x0f 0x90 0x92 0x94 0x95 0x9c; V 0x4000 -> 0x10 0x7d 0xa7; R 0x100 -> 0x1c 0x12 0x15 0x1f; H 0x400 -> 0x44 /
  0x30 0x7e 0xa6; F 4 -> 0x11 0x22 0x78; Z 0x20000000 -> 0x45; rule 7: - 2 -> 0x18 0x19 0x25 0x35 0x8d, , / .
  0x10000000 / 0x8000000 -> 0x50 0xa5 / 0x4f 0xa4, [ 0x40000000 -> 0x55, ] 0x10000 -> 0x56 0x26 0x2f. Q / E
  (0x80000000 / bit 32) are read by no callback *(inf: unused)*. k1 rows 8..11 and 14..17 (Move Camera, Menu / Target
  Cursor) are unassigned by default.
- k1 = Key Assignment "Movement" (config 0x4a..0x69); k2 = "Commands" (0x6a..0x89), slot 0 of these ids with flag
  0x10: Attack 0x3b, Items 0x39, Magic 0x41, Abilities 0x7f, Weapon Skills 0x80, Pet 0x9f, Confirm 0x0e 0x42 0x8f 0x91
  0x93, Cancel 0x0f 0x90 0x92 0x94 0x95, Main Menu 0x18, Select Window 0x78 0x11, Hide 0x56, Screenshot 0x55, Walk
  0x45, Zoom In 0x4f 0xa4, Zoom Out 0x50 0xa5, Ranged 0x81, Call For Help 0x82, Equipment 0x36, Change View 0x40 0x10,
  Heal 0x3d, Check 0x3f, /say 0x3c, /party 0x3a, /tell 0x38, /linkshell 0x3e, Reply 0x37, /unity 0xad, /linkshell2
  0xae. k2 refuses digits and numpad keys; German / French override some defaults.
- Not key functions: Space (WM_CHAR, FUN_101ab630) opens the chat line in the field; '/' (VK 0xBF, FUN_101aa930 ->
  FUN_101ac1a0) opens it holding "/" (numpad / is 0x45); with keyboard type 0 any letter, digit or OEM key opens it
  and is typed (FUN_101ac1b0); Shift+Num6 / Num4 drive axis 5 in the lobby only.
- Game modes: field = *DAT_10444110 == 0x60; event hold = FUN_10085990(0); sub-target prompt = DAT_10565d34 +0x59 /
  +0xc4; UI hidden = menu manager +0xb4 == 1 (FUN_10159d30 / FUN_101573f0); window active = FUN_101584c0.
- Ids by default key ([C|A] = Ctrl or Alt + key):
  - Movement and camera: axes 4 / 5 (Num4 / 6, Num8 / 2 raw; compact A / D, W / S), axes 6 / 7 (arrows raw; compact J
    / L, I / K); 0x10 Num5 / V [C|A] first person; 0x1c Num7 autorun; 0x45 Num/ / Z [C|A] walk; 0x4f / 0x50 PageUp /
    PageDown, Num9 / Num3, . / , [C|A] zoom; 0x51 Home recentre; 0x9c LShift held, strafe lock (type 2); 0xa9 /
    0xaa Q / E turn (type 2); 0xa4 / 0xa5 the zoom axis (map zoom); 0x35 LShift, a list's Shift selection
    (FUN_10188060, FUN_101a70d0) *(inf)*; 0x83 the lobby free camera *(inf: debug)*; 0xa0..0xa3 fallback move axes,
    never bound.
  - Targeting (table 0x10366088, FUN_10151d20 -> FUN_10151ee0 -> FUN_10151f20): 0x91 Enter / NumEnter / Y [C|A]; 0x92
    Esc / N [C|A]; 0x84 / 0x97 Tab, Num0 and with Shift; 0x46 F1, 0x47..0x4b F2..F6, 0x4c F7, 0x4d F8, 0xab Ctrl+F8,
    0xac Alt+F8, 0x4e F9, 0x52 F10, 0x53 / 0x54 F11 / F12; 0xb0..0xb3 Ctrl|Alt + arrows, the sub-target cursor;
    0x27..0x2a the pad d-pad only; 0x8b / 0x8c (mode 5) mouse left / right release.
  - Windows: 0x93 / 0x94 confirm / cancel (context 0x3e); 0x2b..0x2e the cursor, with repeat; 0x18 Num- / - [C|A];
    0x11 next tab and 0x78 the focus cycle (Num+ / F [C|A]); 0x95 Esc unfocuses the log; 0xa8 the page modifier; 0xaf
    the full log's Ctrl / Alt; 0x14 (Pause in context 0x02), 0x1e, 0x1f, 0x22, 0x24..0x26, 0x2f, 0x85, 0x86 pad /
    compact only (window messages 0x12, 0x11, 0x15, 0xc, 0xe, 0xf, 0x10, 0x13, 0xb, 0xa).
  - UI and the rest: 0x56 Scroll Lock / ] [C|A] hide UI, 0x0f Esc shows it again; 0x55 Print Screen / [ [C|A]
    screenshot; 0x13 Pause, the log-out prompt; 0x44 then 0x30 on Num* (heal, lock-on); 0x76 / 0x77 Ctrl / Alt held,
    the palettes; 0x6c..0x75 Ctrl+0..9, 0x62..0x6b Alt+0..9, 0x58..0x61 Shift+Ctrl|Alt+0..9 (macro sets); 0x89 / 0x8a
    pad palette toggles; 0x0e fishing (Enter / Y); 0x0f events and fishing; 0x8b 0x8c 0x96 the mouse buttons; 0x9b
    Shift+Ctrl+Alt+D and 0xa6 D, lobby hooks *(inf: debug)*; 0x00..0x03 arrows in list windows (Up with Esc held a
    debug toggle FUN_10077000 *(inf)*).
  - Layout (context 0x42) and map (0x26): 0x31..0x34 arrows; 0x8d / 0x8e rotate (Num- / none); 0x8f / 0x90 place /
    cancel; 0xa7 Num5 / V the layout camera; 0x7d Num5 / V centre on the marker; 0x7e Num* centre on us; 0x9a LAlt
    double scroll speed; 0x79 0x7a 0x9d 0x9e the map scroll axes.
  - No user found: 0x08..0x0d, 0x12, 0x15..0x17, 0x19..0x1b, 0x1d, 0x20, 0x21, 0x23, 0x40 (Ctrl|Alt+V), 0x42 / 0x43
    (Ctrl|Alt+Y / Enter), 0x57, 0x7b, 0x87, 0x88 (Num/), 0x98 (Shift+Ctrl+Alt+R), 0x99 (Shift+Ctrl+Alt+B). Num. (DIK
    0x53 / 0xd3) is bound nowhere.

### Movement keys (FUN_100a48d0; client mod.rs update_movement)
- Speed FUN_100a5f60: |v| > 0.9 full, 0.05..0.9 a third, below nothing; walk (player +0xfa) caps at a third. Speed
  = vt+0x1a0 (max 30, _DAT_1031ee48) x 1/60 a tick.
- Walk 0x45 (Num/, Ctrl / Alt + Z, compact Z) toggles DAT_10565d34 +0x50 (FUN_10151910); drawn with the walk motion
  (ratio 1/3, FUN_100c6b70).
- Autorun 0x1c (Num7, compact R): FUN_100a4700 toggles DAT_10475579 and zeroes the vector DAT_1047555c. While on and the
  vector is zero the move input becomes it (LAB_100a53ae); X input rotates it by 2 x X x ticks x 0.0174528 (local_9c =
  DAT_10443fe4 +0x2c x _DAT_1031f864, asm ~0x100a5360) and the move follows it; no input and |vector| <= 0.001 ends it,
  so Num7 standing still does nothing. With Q / E turning while on, forward is forced and the turn acts as X input.
  Forced off in statuses 2, 3, 6, 7, 0x21, 0x26..0x2c, 0x2f, 0x30, 0x32..0x35, 0x38..0x53 and events.
- Autorun's cancel by input (the vector already set, /follow's too; off ends /follow, group 9 0x41): the input turned
  by the camera yaw against the vector. Free camera FUN_100a6030: dot < 0 and |cross y| < 0.4 (_DAT_10322dd0 /
  _DAT_10322d70 = -0.4 / 0.4: within 23.6 degrees of straight back, e.g. Num2 / S / the stick down with the camera
  behind). Locked FUN_100a6210: dot of the normalized pair < 0.3 (_DAT_1031ffcc). First person (FUN_100a48d0):
  < -0.5 (_DAT_1031f240). The frame it ends does not move (the cleared vector is copied into the move). Ours had none
  until 2026-11-05.
- /follow's stop (FUN_100a79a0, free camera, cur 30261006): the autorun vector is the unit direction to the target;
  when the horizontal distance less both radii (FUN_100aaef0) is under 0 the step is DAT_10487f8c instead *(inf:
  zero)*, so you stand just behind the target and the follow stays on. Ours did not stop (ran onto the target) until
  2026-11-02. Live (Lnxcsfix following the bot Shanri, Mhaura): stopped 0.81 short and stood. Standing exactly on the
  target there is no direction and the follow ends (retail's |vector| <= 0.001 test).
- Q / E (0xaa / 0xa9, keyboard type 2, free camera, X input 0, camera axes idle): player yaw += ticks x 0.0174528 x
  1.57075 x (E - Q) (_DAT_10322260 = 1.57075; 94 degrees a second); the camera turns with it (FUN_1001d4c0).
- Strafe lock 0x9c (LShift / pad B held, control type 2, free): the camera keeps its offset and the heading stays, so the
  stick strafes; camera axes and Q / E off (cur 30261006: FUN_100a6240 sets vt+0x344(1) under FUN_1025e070 and keeps
  the camera offset, FUN_1025e090).
- The heading (actor +0xe4 rotation, vt+0x1c0 FUN_100a3350) is set at once to the move vector's direction (FUN_100a48d0
  end, -atan2), the move vector being the input turned by the camera's forward (camera +0x24 / +0x2c, FUN_100a6030).
  What is drawn eases: FUN_100c4390 (vt+0x330, player +0xf9 set) takes the step's direction when the actor moved 0.01
  or more this frame (else the heading) and eases actor +0x61c (+0x187 dwords) 0.125 a tick toward it (a scheduler's
  rate instead when one is set, vt+0x13c x _DAT_10326194); moving and not first person, +0x44 (the model's rotation,
  first person's yaw) is copied from it. Ours: World::my_draw_yaw, powf per tick (2026-11-02).
- The chase's hold (2019 0x1001ec85) tests [ESP+0x20] / [ESP+0x24] with EBP still pushed (1001e1d9 .. 1001f96f): axis 6
  (Q / E folded in) and axis 7 after their inversions, so camera input holds it, never the move keys. With chase on
  (0x91 = 1) a forward + left run turns the camera about 1 rad/s (ours measured 58.7 deg/s, a 4.7 radius at 4.8 / s);
  spring alone about 0.3..0.6 rad/s.
- The mouse camera: mode 5 (DAT_104cf33c +0x4d, entered on a button held and dragged over 8 px in the field) makes
  axes 6 / 7 the pointer's offset from the drag's start, (x - +0x38) / (screen w x _DAT_1031f20c) and likewise y
  (FUN_10122600 / FUN_10122590, clamped -1..1), read by FUN_1011f300 cases 3 / 4 under axis 6 / 7's sources
  (FUN_1011f7b0 / FUN_1011f910); then the camera inverts them as the keys (0x8b / 0x8c, first person 0x8d / 0x8e). Down
  is positive: with 0x8c on (the default) dragging down raises the eye (y down). Ours had the third-person sign the
  other way (fixed 2026-11-02, the free and locked drags). First person: by the decompile a positive axis 7 turns the
  look (5, 0.25, 0) about Z by +pitch, below the eye, which ours matched; the user reports retail's first-person mouse
  Y the other way (2026-11-02), so ours now follows that *(inf: our reading of the Z rotation's sense or of the mode-5
  axis in first person is off somewhere)*. Screen-edge panning (FUN_10120fc0, 0x8f = 0) feeds the same
  axes while a window is up or outside the field.
- Ours (user, 2026-11-02; not retail): Mouse/Cam. (conf7) gets a sixth group, Camera Keys, under First-Person Camera:
  rows Y Axis / X Axis (retail's captions), options Same (the camera rows above, keys and mouse alike, as retail),
  Normal, Inverted for the camera keys alone in both views; the mouse keeps the rows above. Classic: virtual children
  110..115 (configui Act::CamKeys), the frame 60 taller, the group drawn as the page's (465's bullet at 20, heading and
  row captions at 33, 64-px buttons from x 78, 68 apart, rows at 262 / 282, markers 412); First Person's X row Down
  reaches it, Up from Mouse Control. Modern: the same controls on its Mouse/Cam. page. Kept in config.json
  cam_keys_x / cam_keys_y. Retail's Key Assignment cannot bind the arrow
  keys (FUN_101a7c20's table holds only character keys; arrows, Enter and the modifiers are passed over in silence).

### Free camera (FUN_1001e030 free branch; client/camera.rs; traced by a sub-agent from all.c 22024..22887)
- State: eye (camera +0x44) and look (+0x50) only; +0x48 is the eye's y. One state serves the free, locked and first
  person views (ours: World::cam). Per frame the free branch loops ftol(ticks) whole ticks; ours steps 1-tick states
  with an accumulator and draws between the last two.
- Look eases 0.25 a tick toward the player's position minus 0.6 (_DAT_1031e8a0) x model height (bounds span, at most
  2.5 with vt+0x14c). Ours uses the posed model's top *(inf: bounds)*.
- Axis 6: the eye turns about the look by ticks x v x 0.0279244 (_DAT_1031f25c; FUN_1001dd80, angle atan2(dz, dx), the
  opposite sense to our yaw); axis 7: eye.y += ticks x v x 0.1066667 (_DAT_1031f254). Config 0x8b / 0x8c invert. Input
  sets the manual hold DAT_1044445c = 10; the unlock hold _DAT_10444464 (20) blocks input and the spring.
- Spring per tick: d = |look - eye|; d > 100: eye += unit x (d - 100) x 0.5; d >= 6 (_DAT_1031f258): eye += (look -
  eye) x (d - 6) x 0.012 (_DAT_1031f234); d < 3 (_DAT_1031eba8): pushed out by (3 - d) x 0.125 and horizontally to 3
  (_DAT_1031f22c), hold 10. Rest anywhere 3..6. Height memory: eye above the look and the gap shrinking (uphill), the
  eye keeps the previous gap (_DAT_10444460).
- Chase (config 0x91): after camera / turn input wait (hold 4) until the player has moved 0.5; then while the eye is
  -0.5 < dot < 0.99 off the player's back, eye.xz += (look + d behind - eye) x 0.025 a tick.
- Zoom: 0x4f / 0x50 held change focal by ticks x 6 (242..900), saved as config 0x49; both held ease to 350 by 25 % a
  frame (DAT_1044446c). Type 2: FUN_10253af0 *(inf: wheel)* zooms too. Ours: the wheel zooms 12 a notch (user's choice:
  FOV, not distance). Later ours had the wheel scale the eye's distance (0.5..3); a scaled spring trailed further back
  and a forward + left run swung in a wider arc than retail's, whose zoom (the focal length) leaves the path alone
  (user, live, 2026-11-02). Since 2026-11-02 the wheel zooms the focal length again, as the keys, and the eye is at
  retail's distance (user: "keep the eye at the same distance behind the character as retail does"). Only a Lua mod
  (render.set_camera) scales the distance, and then only the drawn eye: view() draws it at look + (eye - look) x the
  scale, 0.5 short of what the look -> drawn eye ray hits (in at once, out 20 % a tick), the camera itself at retail's
  distances.
- Home 0x51: 8 frames (ours 16 ticks) of eye += (3 behind the player at look height - eye) x 0.125 a tick, until the
  camera's yaw is within 0.05 of the player's.
- Collision: ray look -> eye puts the eye 0.5 in front of a hit; 0.17 clear of the floor (FUN_1017a310, within 10) and
  ceiling; a sweep from the frame's start eye stops 0.2 short (never through walls); side rays at +-0.17 along the
  camera's X. Ours: no ceiling, no side rays, no path mode (DAT_10444458: the camera retraces the look's path when the
  view keeps being blocked *(inf)*).
- First person (DAT_10475578, 0x10: Num5, Ctrl / Alt + V, compact V; SE 0014): eye 0.5 behind the actor on its facing
  at 0.91 x joint 12's height (max 2; resting and seated: joint 6); the view where the stick points, eased 0.25 a frame,
  max 1.413675 rad pitch / 1.8849 yaw off the body; look = eye + R(yaw, pitch)(5, 0.25, 0); eye and look ease 0.125 a
  tick; focal 280; hold 8. Our model fades out at 0.0625 a tick (actor +0x167 -= ticks x _DAT_1031f860, FUN at
  all.c ~146770) *(inf: back in at the same rate)*.
- Strafe lock (0x9c): the eye = look + the offset stored when Shift / B went down (FUN_100a5e10); no axes or spring.
- Ours, not retail: face() (zone-in, event end, drives) puts the eye 5 back and 1 up, in front of what the look -> eye
  ray hits *(inf)*; the sweep is skipped when the look cannot see the start eye. Without both an eye placed inside the
  hill behind a zone-in point stayed underground for good (the sweep undid every move out).
- Gone from ours: the yaw / pitch / distance orbit, the release camera and its hand-over. Mouse drag (not retail) turns
  the eye 0.008 rad / px and raises it 0.03 / px, with the manual hold.

### Installed DAT packs (2026-10-21)
- AshenbubsHD Prime (November 2021) and remapster-dats-pack 1.2 are installed over the game DATs. 32482 originals (6.1 GB) are in `~/ffxi/dat-backup/original` (same ROM*/dir/file layout); `~/ffxi/dat-backup/manifest.tsv` lists every file (replaced / added); `restore_originals.py` beside it undoes the install.
- 1591 pack files are at paths this install's VTABLE/FTABLE never reference (newer retail content), so nothing loads them until the game files are updated.
- Neither pack touches the UI, font or message files (39541, 6950 are original). Zone 101 (ROM/0/121.DAT) and character models are pack files; all tests and offscreen renders pass on them.

## Player movement collision (2026-10-21)

Correction: FUN_100954f0 is not player movement (it is a small state machine around FUN_1012a090 /
FUN_101c27d0). The player moves in FUN_100a48d0 (input to a move vector) and CXiCollisionActor's update
FUN_100a3560 (vtable 0x10322970 slot 0x20). Other actors (vt+0x304 false) only take the floor ray below.

### MZB collision data (loader FUN_10161130, cell links FUN_10160dc0)
- Table at u32 @8: [0] geometry count, [1] geometry offset, [2] cell-list count, [3] cell lists, [4] grid,
  [5] object records, [6] object count. Object records are 0xc0 bytes (0x80 when the version byte < 0x1a; all
  zones checked are 0x1b): world matrix @0, inverse @0x40, normal matrix 3x3 @0x80, flags @0xa4 (bit 0 mirrored:
  triangles run v0 v2 v1; bit 1 resolved after the others), @0xa8 offset, 4 bytes @0xac, float @0xb0, y range
  @0xb4 / @0xb8, id @0xbc.
- Cell list head: count & 0x7ff, 0x2000 = list switched off (skipped), x @14..22, row @23..31. The grid is 4-unit
  cells centred on the origin: cell = trunc((x + 2w) / 4), row = trunc((z + 2h) / 4), w = byte @0xc x 10
  (checked on zone 101: 94.5 % of entries meet their cell, 0.5 % with z flipped; the rest sit in a neighbour).
- Triangle = v0 & 0x7fff, v1 & 0x3fff, v2 & 0x3fff, normal & 0x7fff. Bit 15 of the four words = a 4-bit surface
  type (FUN_101621a0; zone 101 has 0, 1, 2, 5, 7, 8, 9; 230 adds 6). Type 9 is tested in FUN_1017a6d0 and types
  8 / 9 with status 33 (resting), so they look like water *(inf)*; DAT_1036b2c8 flags types 2, 3, 4, 8 and 9.
  No type changes movement: the sweep never reads it. Bit 14 of v1 is set by the loader for triangles with a
  zero-length edge, and the sweep skips those.
- Stored normals are unit (normal matrix applied), y < 0 faces up, and every triangle in 100 / 101 / 230 has
  cross(v1 - v0, v2 - v0) . n < 0 (after the mirror swap). The parser now keeps normals, types, objects,
  entries and per-cell lists (dat/collision.rs). The previous parser dropped all of these and used & 0x3fff for v0.

### The sweep (FUN_1017ab10 -> FUN_101679c0 -> FUN_10167b10 -> FUN_101671b0 / FUN_101682c0 / FUN_10168500)
- A sphere, radius 0.5 (0.25 = r^2 at +0x3412c), centred 0.5 above the feet. The move from S to E (both lifted
  0.5; E.y += 0.001 when level) gets a frame: z along the move, x = up x dir (up = -Y, or +Z for a vertical move).
- Candidates (FUN_101671b0): faces of the ±1 cells around S, row by row, each list's flag-2-clear entries first.
  An entry's y range must meet [min y - 0.5, max y + 0.5], and the face's bounds in the move frame must meet the
  box |x| < r, |y| < r, -r < z < len + r. At most 0x3fc; a face listed in several cells comes up again.
- March (FUN_101682c0): t = 0, then +0.15 (r x 0.3) up to len. At each point P on the straight line, every
  candidate goes through FUN_10168500; the march stops at the first wall. On the first pass faces whose normal
  points along the move are skipped. Then up to four rounds with all faces at the result; if it still moves on
  the fourth, the move is refused (output = start). Moves of 4 units or more are cut into 1 + floor(len / 4)
  parts, and the first part that touches a floor ends there (FUN_101679c0, _DAT_1032af88 = -0.25).
- FUN_10168500, per face: foot F = P projected on the plane; it counts when F is inside (FUN_101688a0, per axis
  against n, 1e-4) or the sphere reaches an edge (FUN_10168af0), and |F - P|^2 <= 0.249.
  - |n.y| > 0.708 (_DAT_1032af84, about 45 degrees) is floor or ceiling: if it is the nearest so far and some
    vertex is below P.y - 0.3 (not wholly above head height), a face with n.y < 0 sets the result's y to F.y - 0.5
    and marks floor contact. This is the step-up and slope following: the centre rises to 0.5 above the nearest
    point of the plane, so on slopes the feet ride a little above the surface (0.27 at 40 degrees).
  - Otherwise a wall, if it is the nearest so far and reaches above the centre (some vertex above P.y - 0.002):
    when P is on the normal's side, the result = P + d sqrt(0.25 - |F - P|^2) along d = (P - F) / |P - F|, with
    the y part x 0.2 (_DAT_1031f20c). Walls whose top is below the centre are ignored: that is the step limit,
    about 0.5. A riser of 0.5 .. 1.0 can still be climbed when its top face comes later in the same pass than
    the riser (the floor fix then sets y after the wall push): it depends on face order.
- No slide along a wall beyond that push: the march stops where the wall is touched.

### A frame of FUN_100a3560 (player) and FUN_100a48d0
- Input: move = direction x speed / 60 x frame ticks. On the ground (+0x5e0) it runs along the ground normal's plane at
  the same length, n x ((v x n)), and loses any downward part (asm 0x100a53f9..0x100a54b6): uphill it climbs at full
  length, i.e. horizontal speed x cos(slope); downhill horizontal speed x cos(slope) and gravity does the rest.
- Grounded at the start of the frame: fall speed (+0xf4) = 0. Grounded and not moving: nothing happens.
- Sweep from the old position to old + move (grounded = its floor contact), then gravity (asm 0x100a3803):
  g = 0.0408333 (_DAT_10322d74) x the frame's ticks (FUN_10014000, at least 1.0), lowered to the frame's horizontal
  travel when that is between 0.01 (_DAT_1031e888) and g; speed += g, at most 1.0; the first frame of the actor caps it
  at 0.4 (+0x5f4). Sweep straight down by the whole speed (not scaled again); grounded = its floor contact. At retail's
  30 fps (2 ticks a frame) a grounded player probes 0.0817 down each frame, enough to reach a slope after a floor fix.
  Correction: an earlier note had the speed per frame converted as ticks / 2, which scaled the fall twice.
- Floor ray FUN_1017a5d0 mode 0 (FUN_10162470 / FUN_10162d20): from 0.5 above the feet down to 40 below, any face, both
  sides, nearest to the start. No face: the frame is undone and the fall speed zeroed. A face with |n.y| > 0.7 becomes the
  ground normal (FUN_100a8df0); its surface info goes to vt+0x214 / 0x21c. A face more than 0.4 below the feet reports type 0.
- Mode 1 (FUN_10163b70, front faces only) from y - 2.0 (+0x16c; 1.5 in zone 149) down 40 snaps the other actors. FUN_1017a400
  (+0x170 = 2.0, 0.5 in zone 149) is the snap in the remote-actor notes.
- Not done: the actor-body boxes (XiModelActor via FUN_10166760 when DAT_1061dc74 is set), moving platforms
  (FUN_1017a660 -> FUN_1016f800) and the object id skip (+4 vs +0xbc).

### Ours (client/ground.rs)
- walk_player(from, to, ticks) is one frame of the above, with the body state kept in the Ground; a position other than
  the last result starts a new body. mod.rs runs it in fixed retail frames (ground::STEP_TICKS = 2) while we could fall
  (also without input, not in events) and draws the player between the last two steps (drawn_pos), so the physics is
  retail's at any frame rate. The old per-tick scaling probed 0.0004 down a frame at 300 fps and the player bounced
  on every slope (test stays_grounded_on_a_slope). Downhill at run speed one step in three is still in the air (the
  ground move never goes down; retail's rule, asm 0x100a5474: t.y = 0 when t.y > 0, not renormalized), a 10 Hz
  wobble of about 0.02.
- Not retail: the player is drawn through 3-step averages of the physics results (drawn_between_steps). Retail draws
  the collision position each frame (FUN_100a3560 copies +0x5c4 to +0x34 / +0xc4 / +0xd4), so the downhill bob and
  step-ups show there too. The average is exact on a steady slope (one step, 33 ms, late) and cancels the 3-step bob.
  Live hill run in East Ronfaure (41, 201) -> (41, 140) and back: drawn y jerk max 0.051 -> 0.0086, camera look
  0.067 -> 0.0023 (FFXI_TRACE_MOVE now logs the player and camera; scratchpad live/camtrace.py).
- Free camera look point (FUN_1001e030, loop after LAB_1001e5b7): eases toward the head 0.25 of the gap a tick (whole
  ticks, at least one a frame); ours applies it per tick with powf *(inf)*. The eye's distance spring (6 / 100 / 3,
  _DAT_1031f258 / _DAT_1031f234 / _DAT_1031eba8) is not done: our eye is still the yaw / pitch / distance orbit.
- walk(from, to, _) (zone-path, A*) runs the same frames at run speed until it gets there or stops gaining.
- floor() / settle() now take every face (retail's rays do not filter by slope); the old |n.y| >= 0.3 rule, the 1.2 climb
  and resolve_walls are gone.
- Tests on real data: east_ronfaure_hillsides_block (49-64 degree slopes south of the San d'Oria gate, 11 units high:
  walk and 300 held frames gain < 0.8), southern_san_doria_stairs_and_ramps (stairs at (-22, -36), 0.25 risers, -0.25 to
  -3, at full speed; a 39 degree ramp at (80.9, 3, 58) up and down), dat::collision east_ronfaure_mesh, plus synthetic
  step (0.45 climbs, 1.2 blocks), slope (40 walks, 50 blocks) and ledge-fall tests.
- At (80.9, 3, 59) the ramp blocks: the start sits on a seam between two halves of the ramp (some face along z = 59).
  Not checked against retail.
- Live (lnxtest01 / Lnxtest, driven goto runs): East Ronfaure, holding forward 15 s into a 54 degree stone buttress
  outside the San d'Oria walls (foot (95.9, -60, 244), top -64.5) stops at its foot, y -60.0 *(inf: the old |n.y| >= 0.3 rule took these faces as floor)*;
  Southern San d'Oria, the stairs at (22, -36) climbed from -0.25 to the landing at -3.0 at (14.1, -36), then the
  wall. Zoning 101 -> 230 through z2t2z6e1 also went through the new walk. Frame-by-frame heights were not logged live.

## Doors (2026-10-22)

From the door spec (scratchpad doors_spec/SPEC.md).
- 0x00E SubKind 2 (u16 @0x30 & 7, handler 0x1009cb37): actor kind 3, door id = u32 @0x34 (every update, LSB
  door_id), animation u8 @0x1F -> +0x16c. First model init FUN_1008f740 makes an XiDoorActor (vtable 0x1032fd58,
  plate draw empty: no name plate) and FUN_100acba0(id): RID record by id, collision closed, door group by id (zone
  slot then sub-area slot), schedulers from the folder named id: open / clos (with a group), else evst / eved.
- State in force (+0x170) = +0x16c, or the event's +0x174 (ops 0x4c 8, 0x4d 9, 0x4f val + 0x12, 0x8e 0x2d, 0x8f
  0x2e) while the actor is bound and an event runs. FUN_1008c6c0 on a change: 8 / 0x1a / 0x1d open + collision off;
  0x2d open, collision unchanged; 9 / 0x1b / 0x1e / 0x2e close + collision on (at the start of the swing). First sight:
  into / intc (ints / inte) when present, else the animated open for an open state (230 has none, so a door spawning
  open swings open).
- Door groups (FUN_1017a950): placements with MZB u32 @0x34 = an id whose low byte is '_' or '@', record order, at
  most 4 parts; the name plays no part. Drawn with the high LOD slot.
- Scheduler ops 0x0d (rotate, FUN_100439c0) / 0x0c (translate, FUN_10043bb0), actor1 a door: target vec @8, part
  u32 @0x14, duration i16 @6 x speed; linear from the part's current value, exact at the end; angles wrapped to
  [-3.1415, 3.1415]. Part world = base * T(t) * Rx(a.x) * Ry(a.y) * Rz(a.z) (column vectors), pivot at the model's
  origin. 230 doors: both leaves +-1.3962 rad about Y over 70 ticks, sounds 9021 / 9022 (op 0x0b at the door).
- Collision: each '_' RID record becomes a 12-triangle box (FUN_10171930: S(|size|) RotY(yaw) T(pos), corners,
  normals and triangles in the spec), object flags bit 1, linked into the cells under it (FUN_10167ad0; one cell, or
  every 4-unit cell when size.x or size.z > 7). FUN_1017ac40 sets list bit 0x2000 (skipped by every walk) while open.
- Ours: Collision::add_door_boxes (Object.door), Ground::set_door / live (open doors' boxes skipped in heights,
  rays and the sweep), ZoneGeometry::door_parts and Instance.band.z (part slot), a GPU part table (render PARTS,
  PartGpu: rotation and translation from / to / (start tick, ticks)) composed in vs_main against u.area_info.y (the
  tick clock), ZoneRenderer::move_part (the CPU keeps a copy to know a part's current value when a new op starts),
  fx DoorMove from ops 0x0c / 0x0d, Effects::door_scheduler (folder by id, zone then sub-area library), client/doors.rs
  (state table, first sight, changes, event overrides), door entities in the fx placement table (their sounds), and
  talk() treats a door as having a model.
- Not done: the y + id generator intensity (FUN_100acd30; none in 230), solid doors during a sub-area load
  (FUN_10176dd0), elevators ('@' groups, kind 4, mv?? schedulers, op 0x1d), ships (kind 5).

## Head look toward the target (2026-10-22)

From the targeting spec section 3 (FUN_100d5b10, FUN_1002a140, FUN_1002ac60, FUN_1002b140).
- Who: the local player looks at its target; every other actor at its face target, 0x00E / 0x00D
  (u32 @0x18 >> 17) & 0x7fff with the position (actor +0x1f8; LSB facetarget). No client-side "look at the player".
  LSB sets facetarget (m_TargID) only for players (their c2s 0x015 target) and NPC look-ats (zone LookAt, event
  look-ats): a monster's battle target never reaches it, so on LSB monsters send 0 (seen 2026-11-02, a Provoked
  Snipper attacking us). Lua mods read it as an entity's target_index.
  Looker status 0, 5, 0x2f, 0x30, 0x55 or 0x3f..0x53 only; target type +0xee not 3 / 4 / 5 (ours: not a door); aim
  at the target's point 3, 1.2 higher (y - 1.2) when it is hidden. Event looks (ops 0x1e / 0x4a / 0x79) win.
- Weight K+0xbc ramps 0.04 a frame (30 fps: 0.02 a tick, inf), fading with no target, a target at local x < -0.1 or
  nearer than 0.3 across; at 0 the look point K+0xb0 goes 20 ahead, in world space. The look direction about P3
  eases 1/32 a tick, keeping its distance. Ours runs both twice as fast (user's call: retail is too slow).
- Turn: d = normalize(P4 - P3) (point 4: a body point, bone 0 except the Taru's head bone 6); per bone (point 3's,
  then point 7's) the look direction is clamped to a tangent ellipse in LookAt(0, d, +y): |X| <= a, |Y| <= b at
  depth c, limits from the skeleton at the end of the point table + 0x48 + 12 i; every PC skeleton head
  (0.24, 0.16, 0.5), neck (0.16, 0.06, 0.5). Q_i = arc(d, dir_i) x weight; the residual goes on to the neck. The neck
  turns by Q7, the head by Q7 Q3 (locals turned against the pre-look neck). One bone (head) when riding or sitting
  (status 5, 0x55, 0x2f, 0x30, 0x3f..0x53); point 4 a unit higher on a chocobo / mount.
- Ours: client/actmotion.rs Look (world point), render/anim.rs look_clamp and the two-bone turn in pose_actors
  (test head_look_limits: side look gives neck 17.7, head 43.4 deg). Not done: scheduler op 0x89 suppression, the
  +0x120 bit 5 freeze, the event rate scale E+0xe0.

## Spawn-in: 'spop' (2026-10-23)

From scratchpad spawnin/SPEC.md (the 0x00E handler is FUN_1009b550, pushed at 0x1009443c; not a function in all.c).
- 0x00E (and 0x00D) mask 0x04, u32 @0x28 bit 2 -> actor +0x12c bit 23 (LSB PetNewFlag; trusts always, pets on their
  first spawn, mobs with specialSpawnAnimation). Only FUN_1008f740 reads it: the model is made by FUN_100c56e0(pos,
  actor, 'spop'), whose colour starts at 0x00808080 (alpha 0) unless +0xee is 0 (PetFlag @0x28 bit 6). FUN_100d1070
  runs model +0x8c4 ('spop') through vtable +0x298 (FUN_100cee40: the actor's files, then DAT 0) once every file is
  in, retrying each frame. Trusts carry their 'spop' (Kupipi: in DAT 99909, running file 3721's main: sound,
  16 generators, the fade); DAT 0's runs file 0xaf0 + 0x268 = 3416: op 0x29 alpha 0, ops 0x59 / 0x07 / 0x2e motion
  locks 80 ticks, a doll, sound 7088, ds00 / ln00 / gp00, op 0x29 fade to 0x80 over 40 ticks from t 31.
- Op 0x29 (FUN_1005f6c0 / FUN_1005f820): the real actor's (doll unwrapped) model colour from its current value to
  u32 @8 over dur * speed ticks, linear per byte; dur 0 = at once. 'kesu' is this op (wait 90, dur 90 to alpha 0);
  our hand-made 90-tick kesu fade is gone.
- Effects on a hidden actor: the test is +0xb2 bit 1 (server hide bits), not alpha; a spop actor at alpha 0 still
  takes its generators.
- Despawn (mask 0x20): the client plays nothing; the fade is the server's earlier 0x038 'kesu'.
- Not done: ops 0x07 / 0x59 / 0x2e motion locks (model +0x80 / +0xfc counters, actor +0x11c).

## Emotes: s2c 0x05A (2026-10-23)

From scratchpad emote/SPEC.md. Handler LAB_100a06e0 (not a function in all.c; all.asm ~172896): caster @4, target @8
(0 none), indices @0xc / @0xe, emote u16 @0x10, Param @0x12, Mode @0x16, five trust ids @0x18 / indices @0x2c.
Dropped for emote 0x61+, a caster / target not in the actor table, or a caster on the block list.
- Motion (FUN_100a0b90, op 0x6e's wrapper FUN_100a0b60 passes val >> 8 as Param): sitting (0x2f) / seated
  (0x3f..0x53) only emotes 4..9, 13, 37 move (tables 0x1035b7b8 / 0x1035b6f0: 64.. / 232..); else table 0x1035b880
  with the forms salute Param + 2 (nation), /hurray 0x48 + the main weapon's motion class (item record byte 0x28; 6
  bare-handed), /bell Param + 0x68, /jobemote (Param & 1) + 0x88 + (Param >> 1) * 8, /aim 0xe0 + the ranged class
  (Param 0xffff fails: group 9 0x66 in mode 0x79 instead of the line). Skipped (not queued) while the caster emotes,
  isn't idle / sitting / seated, or Mode 1. The pet copies it; trusts copy unless config 0x99 bit 9.
- Line: file 7025 (base slot 0x62, dialog format), entry emote * 2 with a target, + 1 without; 7f 90 / 91 [his/her]
  of the caster / target (0x00D u32 @0x20 bit 15 = male; no operand byte), 7f 88 the article. Mode 7 for our
  untargeted emote, else 0x0f (both config 0x20's colour); not with Mode 2 or the Emotes filter (config 0x32 bit 3).
- Ours: the above but the block list, pet / trust copies, /aim's ranged class (0), our gender from the race (inf).

## Actor collision and lifts (2026-10-24)

Build 30261006_0; more detail at the end of this entry.
- Actor collision: only XiModelActor boxes (Mog House furniture) join the player's sweep (FUN_1016e930, gate
  DAT_106631d4 = the Mog House object and FUN_101d5fe0). Characters (CXiSkeletonActor) are not in that sweep: they
  have their test, see "Character bump" (that pass missed it). Corrects "actor-body boxes" in "Player movement
  collision". The furniture boxes (FUN_1016d580) wait for the furniture (since done: "Mog House furniture").
- Lifts: the only moving platforms, vertical only (RID '@' records in zones 9, 141, 143, 149 and 237; ships are their
  zones). The record: +0x30 bits 4..7 the surface type, +0x34 / +0x36 i16 floors (pos.y + v / 256), in memory the
  height +0xdc (the box centre until a lift actor exists). The lift NPC (0x00E SubKind 3, XiLiftActor) carries the
  id @0x34, the move start @0x38 (Vana'diel-epoch seconds) and end start + u16 @0x3c on every update; animation - 10
  is the floor. At first sight the height goes to floor 0 and `mv0<floor>` plays; a state change (10..17) waits for
  the start time, then `mv<old><new>`. Op 0x1d (FUN_10057fb0): from the height now to the floor (the scheduler's
  name byte 3) linearly by the packet's end time (its duration @6 is unused); FUN_100c3920 sets each part's world
  y and the box height. FUN_100a4ed0 (every collision actor, every frame, events and standing still too): a box
  holding the frame's start or end (inclusive; the face test is world-space dead code) sets the feet's y to the
  height, grounded, normal (0, -1, 0), its surface, riding (+0x5e2), and skips the no-floor undo. Riding: the camera
  eye follows the height change with a 10-tick hold (FUN_1001ee60), the walk / run speed is horizontal, the map is
  refused with group 7 0x61 (FUN_101f9a50). c2s 0x015 stays absolute.
- Ours: client/lifts.rs (shafts from the RID, lift actors, the moves on the zone's tick clock, the GPU parts through
  base * T(t)), Ground::step's ride query, the drawn y on a lift, other characters at the height, footsteps with the
  shaft's surface, camera::ride, the map refusal. Live (Lnxcsfix, Metalworks '@6l0' / '@6l1'): first sight mv00, then
  mv01 / mv10 every 18 s over 480 ticks, the character riding on the planks with the camera; /map refused. Tests
  lifts::metalworks_shaft, ground::rides_a_lift.
- Not done: the zone-in fade's wait for a lift actor while standing in a shaft (FUN_1008abe0 state 4); the camera's
  look point; LSB's Metalworks door data (below) not checked against the doors.

From the research notes:
- Actor classes (descriptors {name, size, parent}, walked by FUN_1002c8f0): CXiActor 0x1032cf7c <- CXiAtelActor
  0x1032d44c <- CXiControlActor 0x1032df68 <- CXiCollisionActor 0x1032db30 <- CXiSkeletonActor 0x10330ebc (0xa0c
  bytes: every character). XiModelActor 0x10330684 (0x794), XiFurnitureActor 0x10330690 and XiDoorActor 0x1032fd4c
  derive from CXiControlActor; XiLiftActor 0x10330278 (0x600) from CXiAtelActor; CXiDollActor 0x1032f910 from CXiActor
  (the actor iterator FUN_10085240 / FUN_10085270 skips dolls).
- The sweep's actor boxes (FUN_1016e930): model actors with pos.y >= -0.1 within 4 (xz) of the start. FUN_101d5fe0 is
  true (boxes skipped) while byte +0x40db1 bit 4 is clear; the zone load clears it and the Mog House entry sets it for
  map 0x121..0x123 or +0x40d82 != 0 *(inf: the rent-a-rooms have no furniture collision)*. The docks' ships (kind 5,
  model id + 0x791c) are XiModelActors too, never blocking outside the Mog House. FUN_100a6240 (move input) tests no
  actor but the /follow target.
- The RID '@' record in memory (0xf4 bytes, FUN_10173c10): the inverse matrix +0 (T(-pos) RotY(-yaw) S(1 / |size|)),
  corners +0x4c, the id +0x40, centre +0xac, floors +0xb8 / +0xbc, the height +0xdc, surface +0xec. '@' records get no
  collision box (FUN_10171930 runs for '_' only).
- Every '@' record in zones 0..299 (floor 0 y / floor 1 y, surface): zone 9 Pso'Xja @090..@09a, 11 lifts, surface 5
  (e.g. @090 at (300, 13.416, -60), 8 x 50 x 8, 32.147 / -0.334); 141 Fort Ghelsba @3x0 -28.007 / -52.186, 7; 143
  Palborough @3z0 1.028 / -32.117, 6; 149 Davoi @450 (yaw 0.3299) -1.969 / -9.168, 7; 237 Metalworks @6l0 (-55.979,
  -13.1, -12.021) and @6l1 (-56.006, -13.1, 12.014), 1.962 / -9.983, 0. The box is the whole shaft (@6l0 y
  -28.84..2.64); in the MZB the lift model sits at one floor (Metalworks `liftallb`, its floor face at -9.98) and
  `liftbaseb` (y 2.58) is the shaft bottom.
- Schedulers sit in a folder named by the id, e.g. 237 `wt_b/even/@6l0`: `mv00` / `mv11` (10 ticks, op 0x1d only),
  `mv01` / `mv10` (op 0x02 generator g000 / g001, op 0x1d with i16 @6 = 480, wait 480); Ghelsba / Pso'Xja add op 0x1e,
  Palborough / Davoi op 0x0b (a sound at the lift). The op's i16 @6 (480 Metalworks, 200 Davoi, 400 Ghelsba, 720
  Pso'Xja @093) goes into a time object nothing reads.
- The lift actor (FUN_1008f740 kind 4): FUN_100c3a60(id) sets +0x5f0 = id and +0x5c4 = the '@' door group
  (FUN_1017ad90; without a group nothing else happens), then +0x5d0 / +0x5d4 the floors, the parts' bounds widened for
  culling (FUN_101710d0), +0x5ec = floor 0, +0x5f4 the scheduler folder; FUN_100c3cf0 plays `mv<old><new>`;
  DAT_10482f45 = 1 (reset at zone load). SubKind 3 and 4 copy @0x34 / @0x38 / @0x3c into +0xf8 / +0x184 / +0x180 on
  every update. A state change (FUN_1008b460) sets +0x5fc = end x 60 ticks. Op 0x1d's task (vtable 0x1032b95c, update
  FUN_100600f0): remaining = max(0, +0x5fc - now x 60) ticks, linear from the height now; a move started at or after
  its end snaps.
- Riding (FUN_100a4ed0, for every CXiCollisionActor through CXiSkeletonActor vtable 0x10330f40 slot 0x20 =
  FUN_100c63d0): the lift test (LAB_100a5512) runs after the move and the floor ray; a hit sets the ground normal (0,
  -1, 0) (vt+0x20c), the surface (vt+0x214), +0x5e0 = 1 (grounded) and +0x5e2. FUN_10176620 takes the first matching
  '@' record in list order; its six-face test (table 0x10376bc0, FUN_101768a0) gets the world-space old position and
  delta, so it is dead for real lifts *(inf: a retail bug; the zone-line twin FUN_10175910 passes local coordinates,
  the sub-area one FUN_101760f0 has the same bug)*.
- Other uses of riding (+0x5e2, getter FUN_100a46f0 = vt+0x19c): the camera (FUN_1001ee60, all.c 22907..22915) adds
  the player's y change to eye.y (the last y in DAT_10456d9c) and sets the hold DAT_10456d74 = 10; the look point
  eases as usual. The entity update FUN_1008cd90 skips its snap (drawn vs server more than 12 apart, _DAT_1032d6b8 =
  144) for a riding model. The motion speed (FUN_100c8930) is horizontal.
- LSB's Metalworks data (the open check): LSB's NPC "@6l0" (door_id 0x306c3640) stands at z +12.0 with doors `_6lv` /
  `_6lu` (z +12) and animation 10 = "Top", while the client's RID '@6l0' is the z -12 shaft, where animation 10 is
  floor 0, the lower floor (y 1.962, FUN_100c3bc0). If doors open on the other shaft or at the wrong floor, check
  LSB's data against a capture first. c2s 0x015 carries no lift field; LSB's elevator handler moves only the platform
  NPC and the doors.
- Not lifts: Port Bastok's drawbridge (`_6ke`, `_6ks`, `_6kt`) is a door group; no ship zone has an '@' record.

## Lifts: the zone-in wait (2026-10-24)

- FUN_1008abe0 state 1: standing in a lift shaft with no lift actor yet (DAT_10482f45), the zone-in fade waits for one.
  Ours the same, giving up after 10 s *(not retail: retail waits)*. Live (Lnxcsfix logged in inside Metalworks @6l0):
  zone-in 37.58, the lifts first seen 40.82, then the fade; standing on the planks.

## Character bump (2026-10-24)

FFXiMain 30261006_0; more detail at the end of this entry.
- FUN_100a8770 (old FUN_100a6e00): called at the end of the local player's move input FUN_100a6240 (old FUN_100a48d0)
  in both camera modes, with no input too, before the delta is applied and before the MZB sweep; only the local
  player. Off when our GmLevel (+0x128 bits 11..13; 0x037 @0x28 bits 29..31) >= 3. The nearest eligible actor (3D,
  squared distance < 64) to pos + delta; contact when distance - R(me) - R(it) < 0, R = 0.8 x the horizontal offset of
  skeleton point 44 (bone 0 + (0, 0, -r): Hume / Elvaan / Mithra 0.32, Taru 0.24, Galka 0.64; FUN_100aaef0). First
  contact with an actor holds the move for 30 ticks (+0x5ac, minus the frame ticks; +0x5b0 flag; +0x5a0 handle);
  then you pass through while you overlap it; a frame with no contact clears it (letting go restarts it). No slide,
  no push; the input tier stays, so the player runs in place.
- Eligible: main body actors of kind 0/1/2/6/7/8 (not doors, lifts or ships), +0xb2 == 0 (drawn, not culled), not
  +0xa4 1..4 / 0x54 *(inf: mount get-on / off)*, status not 2 / 3, look[0] not 0x32..0x3b (SubKind 0 marker models),
  +0x59c >= 1 (faded in), not event op 0xab 0x0b-flagged (+0x120 bit 6; 0x0c clears), and PCs (id < 0x01000000) only
  while +0x5ae > 0: FUN_100a57f0 sets it to 1800 ticks when the actor moved > 0.02 in a frame or its status is not 0 /
  0x21 / 0x2f / 0x3f..0x53. So players idle for 30 s are never solid (the user's "no collision with players"); NPCs,
  monsters, trusts and pets always count.
- Ours: client/bump.rs (hold, radius from the rest pose *(inf: retail reads the current pose)*, active_tick,
  eligible, blocks), called once per 2-tick physics step (retail's 30 fps frame) unless in an event. Not done: event
  op 0xab subs 0x0b / 0x0c (op 0xab is R12), the +0xa4 states. Live (Tuxedo, GM 0, Northern San d'Oria, walking into
  Elesca): 16 held steps (30 -> 0, 0.5 s) at gap -0.062, then through to the other side. Test bump::hold_then_pass.

- Event op 0xab subs 0x0b / 0x0c (FUN_100bac90) set / clear the event actor entity +0x120 bit 6, the bump test 3 flag:
  ours e.no_bump from the VM generic Effect::Op (the actor is the VM own NPC). The other subs bits have no known
  reader yet (R12).

From the research notes:
- FUN_100a6240 skips the test on its forced-follow path (entity +0x2a2) and in an event that forbids movement
  (DAT_104568fc+8 set and FUN_100964f0() == 0 return before any move). Frame order: FUN_100c63d0 (actor frame) ->
  FUN_100a4ed0 -> FUN_100a57f0 -> FUN_100a5ec0 -> FUN_100a6240 (bump, then the delta into +0xd4) -> the MZB sweep
  FUN_10181a10 (+0x5c4 to +0xd4). Knockback runs in FUN_100a4ed0, not through the test; autorun, /follow and locked-on
  movement go through it.
- No eligible actor within 8 units leaves the hold state as it is; an eligible one at gap >= 0 resets it (+0x5a0 none,
  +0x5ac 0, +0x5b0 0). Ties on distance keep the earlier actor (list FUN_10085240 / FUN_10085270, dolls skipped). The
  +0x5a0 handle (+0x5a4 entity index, +0x5a8 server id; FUN_100814f0 / FUN_10081550) resolves only while the entity
  exists with a model (+0x120 bit 9), so a despawned blocker does not match and the next contact holds again. The
  countdown takes (i16) trunc(frame ticks) (FUN_10014cf0, at least 1).
- Eligibility, in test order (asm 0x100a87cc..0x100a88c3): not self; the main body only (FUN_10085490: not one of
  +0xa4..+0xd0, the mount and sub-models); vt+0x128 (FUN_10084a80 = entity +0x120 bit 6; called nowhere else); kind
  +0xee (FUN_10084400); +0xb2 == 0; vt+0x34c (FUN_100827a0: +0xa4 not 1..4) and vt+0x358 (FUN_100827f0: +0xa4 != 0x54)
  *(inf: mount get-on / get-off stages; FUN_100d4800 uses the same pair to place the rider point)*; status +0x170
  (FUN_10084390); look slot 0 (FUN_10084480(0) = entity +0xfc; models 50..59 are the 2-bone `toum` / `yuka` markers,
  files 1350..1357, radius 0); +0x59c, which rises 1/32 a tick once the model is ready (vt+0x1e4 == 1), about 0.53 s
  after spawn; the id test (FUN_1008e140).
- 0x00E SubKind (u8 @0x30 & 7) to kind +0xee: 0 -> 2; 1 -> 1 (0 with +0x12c bit 30, the PetFlag); 2 door -> 3; 3 lift
  -> 4; 4 ship -> 5; 5 misc (Fomors) -> 6; 6 "automaton" (trolls, lamia, mamool) -> 7; 7 chocobo -> 8. PCs (0x00D,
  FUN_1009afe0) -> 0 (2 when look +0x10 is 0xffff). Kinds do not tell PCs from NPCs; the id test does. +0xfc stays 0
  for SubKinds 5 / 6.
- Entity-less actors read zero defaults (kind DAT_1047d610, status DAT_1047d60c) and pass those tests; model actors
  (vt+0x1c8 = FUN_10082120) have radius 0 *(not traced: whether one reaches +0x59c >= 1)*.
- Active timer: FUN_100a57f0 runs every frame for every collision actor; moved = a 3D move > 0.02 (_DAT_1032b7b4) this
  frame; the status test is FUN_10084330 -> FUN_10095790; then +0x5ae -= trunc(frame ticks), floored at 0. +0x5ae is
  read only there and by the bump test.
- Radius FUN_100aaef0: p = vt+0x1c8(0x2c) (FUN_100d4800), skeleton point 44 in the current pose through FUN_1002c3e0
  -> FUN_1002a750 -> FUN_100351f0 (the 26-byte point table after the bones, no bounds check), in world space with the
  actor's scale, minus the actor position; the rider (-1.3) and chair (-0.5) y tweaks leave x / z alone. 0.8 =
  _DAT_10329a34.
- Every skeleton has 128 points; of 1210 model files (1300..2799) 1186 put point 44 on bone 0, 19 on bone 52 (e.g.
  Elvaan M 13424: 0.399 at rest; these sway a little with motion), a few on bones 1, 2 or 71. Rest R: orc 0.80, goblin
  0.64, rabbit 0.32, mandragora 0.16, adamantoise / behemoth 4.05 / 4.08; 330 of 1210 (`toum`, `lion`, `tyun`, `tent`
  ...) 0. Median 0.40, 90th percentile 1.12.
- Our GM level also comes in a 0x00D about ourselves: u8 @0x23 & 7 (asm 0x1009a554).

## Lift ride: the camera eye follows the drawn height every frame (2026-10-24)

- Reported by the user: dark bars flickering across the screen, only on an elevator (Metalworks '@6l0' / '@6l1').
- Cause (ours, not retail): the rider's y (world.pos.y) only changes in the physics step loop (STEP_TICKS 2, 30 Hz),
  and camera::ride (FUN_1001ee60's eye.y += the player's y change) used that stepped change, while the drawn feet
  (draw_pos.y = the shaft height now), the look point (drawn_pos) and the lift's parts (GPU move against the same
  clock) moved every frame. The eye jumped about 0.052 units every fifth frame at ~144 fps (a 7 s, 480-tick ride of
  11.945 units) and the cage bars in front of the camera jittered against it at 30 Hz.
- Fix: the eye rides by the change of the drawn height (h - last frame's h), every frame. FFXI_TRACE_MOVE now also
  traces while riding. Measured over two rides: (eye.y - drawn.y) frame-to-frame change mean 0.0228 -> 0.00025, the
  largest within a ride 0.0001 (was 0.052).
- Screenshots during a ride are not a fair test of motion: each `shot:` stalls the client ~0.37 s at 2560 x 1366, and
  the physics then catches up several steps at once.

## The near-camera character fade (2026-10-25)

- FUN_100cd040 every frame for every skeleton actor: P = posed attach point 12 (the head point first person uses),
  E = the eye; h = horizontal distance; with P above E the height is ignored, with the eye more than 0.5 above P no
  fade; alpha x 0 within 0.2, x (h - 0.2) / 0.3 to 0.5 (radii from a model's 0x5e chunk for a few large models: not
  kept). Nothing pushes the camera out of a character; it fades instead. The player in first person keeps its fade.
- Draw FUN_100cbde0: k = model alpha x that fade, drawn as 1 from 0.8 up, else 1.25 k; then the first-person fade;
  under 0.0001 not drawn. So a model faded to 0x40 by op 0x6c / kesu now draws at 0.625 as retail (ours drew 0.5).
- Ours: client/mod.rs near_camera_fade; the rest pose of point 12 screens actors first (0.5 + 2 x scale), a CPU pose
  only for an actor that close; actors under 0.0001 leave the draw list (they wrote depth before). Seen live in the
  Mog House walking toward the camera into the wall: the character goes see-through, then away.

From the research notes:
- FUN_100cd040 [FUN_100cb000], called from the actor update FUN_100c63d0 at 0x100c7d8d; the result goes to actor
  +0x664. alpha0 = the model colour's alpha byte +0x663 / 128 (vt+0x44, FUN_100a2ee0).
- Radii R 0.5, r 0.2. size = FUN_100aaef0 (0.8 x point 44's horizontal offset, bump::radius) x 1.2; when size > 0.5
  and +0x85c (the model's first kind 0x5e chunk) != 0: R = size, r = size - 0.4. No PC skeleton has a 0x5e chunk; a
  96-byte one is in garu 1321, cait 1328, carv 2091, ramu 2098, prom 2371, kusa 2777 (of 173 models sampled). Its
  meaning was not traced.
- After the cylinder (not done): vt+0x260 (actor +0x8ac bit 0) sets 0; in first person the actor whose entity
  FUN_10096250 names on the player sets 0 (not traced further); while the local player is fishing (status 6,
  0x26..0x2b, 0x32..0x35 or FUN_10093fa0) other characters (entity +0x1d0 & 0xffffff1f) within 2.5 of the player fade:
  0 within 1, x (d - 1) x 2/3 up to 2.5; entity +0x130 bit 18 sets 0.5; then the Conflict team flag (+0xb2 bit 0x20)
  and party highlight calls; capped at 1.0. In the update, entity +0x12c bit 26 (an 0x00E flag, not traced) forces
  +0x664 = 1.0; +0x59c == 0 hides the actor (+0xb0 = 1, +0xb2 |= 1).
- Draw (FUN_100cbde0 at 0x100cbef6): vertex colour = (ftol(128 k) << 24) | (+0x660 & 0xffffff). No easing: the fade
  follows the eye frame by frame; with the defaults the drawn alpha is 0 at h <= 0.2 and 1.0 from h 0.44.

## Riding: the chocobo / mount under the rider (2026-10-25)

- Fields: 0x00D mask 0x04 ChocoboIndex u32 @0x20 bits 5..7 (asm 0x1009a1e7), the mount id u32 @0x44 bits 4..11
  (asm 0x1009aa8d -> entity +0x1db), CustomProperties @0x34 / @0x38; 0x037 ChocoboIndex u32 @0x28 bits 13..15 and the
  mount id u8 @0x5B; 0x067 type 2 CustomProperties @0x18 / @0x1C for ourselves. net::Ride, Entity::ride, World::my_ride.
- The animal (FUN_1008f740) is a second actor, id = the rider's | 0x4000_0000 (ride::ANIMAL; never an entity, a
  target or a pick), made once the rider's PC model is in: status 5 with ChocoboIndex 0 / 1 file 39275 (39276 in the
  [S] zones 80..99, 136, 137 outside an event), ChocoboIndex 2..4 a race 32..36 look from CustomProperties
  (FUN_1009ab60: colour cp0 >> 9 & 7, beak & 7, talons >> 3 & 7, tail >> 6 & 7, body 7; cp1 bit 0 the Noble Chocobo
  0x20 / 3 3 3 1 3; nothing while the race is not 32..36), status 0x55 file 102705 + mount id - 1 (none with id 0).
  It loads as Source::File through npc::load_file_model and stands at the rider's place (status 0, the rider's
  ratio), names chi / wlk / run, mounts at info[15] / 100 (Actor::rate_scale), size info[10 + rider info[13]] / 100 x
  the rider's scale (FUN_100cf210).
- A mount file's 0x45 `moun` chunk (16 bytes: yaw by race column 0..7, then the variant digit) is kept apart from
  `info` (102716 Moogle and 102740 Phuabo have it first); dat::character::MountInfo. The yaw byte is **unsigned**
  (FUN_100222b0: `(uint)byte x 0.024591723`, 0xff none), so Morbol 0xec is +332.5 degrees, not -28.
- The rider (FUN_100d2800, FUN_100c8bb0): riding files `DAT_1035f5ac[race] + v` (u16: 38603 38603 38699 38795 38891
  38987 38987 39083 39179) and, with a skirt set, `DAT_1035f5c0[race * 2 + (skirt 1 ? 0 : 1)] + v` (u16 38635 38667
  ...), v 0 chocobo, 3 chocobo in the [S] zones, 5 mount, as actmotion::Kind::Ride; names chi / wlk / run, on a mount
  the first letter the variant digit (FUN_100c83c0: "6hi", "3un"); wep0..wep8 byte 0 hidden on a mount.
- Placement (FUN_100c9330): the rider draws at pos + v, v = the mount's saddle point (0x2f + race, 0x30 for race 0)
  - the rider's point 0x6b, both read back from the GPU pose relative to their roots (keys bit 62, ride::points; one
  frame late as retail), and its facing turned by the yaw offset. Nothing on a chocobo (the riding motion lifts it).
- Live (Lnxcsfix, Hume M, West Ronfaure): /mount Chocobo drew the chocobo with the rider (files [38603]), standing and
  running; /mount Raptor files [38608], offset (-0.128, 0.383, -0.110) = 0.17 forward and 0.38 down as the frame-0 CPU
  check (0.17, 0.38, 0); from the side the rider sits on the raptor's back.
- Transitions (FUN_1008b460, ride::Phase): on a mount the rider waits hidden (state 0xe) until the mount's model is
  in or 150 updates pass, then its load fade restarts; leaving (states 0xf / 0x10) a mount's rider goes to colour
  0x00808080, `coff` starts on both (the rider's from its riding files, kept on until it ends), they unlink (no offset,
  the rider's names back) and the animal stays where it stood; the applied status stays 5 / 0x55 meanwhile
  (ride::applied); when the rider's `coff` ends the animal is deleted, the riding files go and the weapons come back.
- The load fade (+0x59c, FUN_100c63d0 asm 0x100c7676): every new actor starts at 0 and gains 1/32 a tick once its
  model is in (a rider's once its animal is); the draw alpha takes it after the 0.8 rule (asm 0x100cbf27: k >= 0.8 -> 1
  else 1.25 k, then x +0x59c). Actor::appear; it applies to every actor, not only riders.
- Scheduler op 0x6e (FUN_10057fb0 -> FUN_100aad40): actor1 moves itself along its facing ((1, 0, 0) through its
  rotation) for u16 @6 ticks at f32 @8 x 1/60 a tick; Effects::self_moves, used for the leaving animal only.
- Plate (FUN_100d4560): the drawn position with the mount offset; a mount's lift by the linked mount's variant: 0 / 6
  (or unlinked) -1.3, else -0.5, but the Buffalo (0x1d) {0 .5 .5 .5 1.1 -.7 -.7 .5 .05} and the Craklaw (0x25)
  {0 .4 .4 .4 .4 -.8 -.8 .4 .4} by race (asm 0x100d464d.., the tables replace the -0.5).
- Camera (FUN_1001ee60 asm 0x1001f3e7): riding, look y = feet - 0.6 x (riding box y1 - y0, raw model units) + the
  mount's info[14] / 100, no 2.5 cap. First person (FUN_10020ba0): 0.91 x (point 5 - point 1) + 1.6 x the animal's
  size, at most 2.
- Event op 0x7e (FUN_100b8b80): subs 1 / 3 / 6 / 7 set the event status 5 / 0x55 and the animal (1 file 39275, 3 / 6 a
  chocobo look race val@6 + 0x20, body @8, head @10, feet @12, hands @14, legs @16 for 6, 7 mount val@6 + 1), 8 also
  clears it; sub 2 stays on the op until actor@2's animal has its model (only while it is getting one). Op 0xac sub 1
  no longer skips 5 / 0x55. Bound actors ride by their event status.
- Live: raptor mount: rider and raptor fade in together; /dismount: the raptor runs off and fades while the rider fades
  in on foot (coff 38608 / 102706); the chocobo's: the rider climbs off (ch1) and stands beside it. Moogle (key item
  3083, variant 3): saddle point 0x30 is on bone 19 (the pom-pom stalk, bone 17 the head) at 2.89 up, so the rider sits
  on top of the pom-pom, as the data says.
- Not done: the ground tilt of info[0] 1 / 2 models (FUN_100d54c0), op 0x6e for other actors, the riding `cdam`
  (started from outside FFXiMain, inf), the local player's wait for its stand motion before `coff` (FUN_100d65b0),
  (op 0xab 3 / 4 done since, below).
- Op 0xab (FUN_100bac90) subs 3 / 4: 3 sets the event actor's +0x120 bit 2, which keeps op 0x7e and the door ops (not
  0xac 1: corrected 2026-11-15) from writing its event status; 4 stays on the op (the frame ends) while that status is 0 and the riding transition
  (+0x1bc) still runs, then clears the bit. Ours: EventState::status_lock; the wait while a bound actor still has a
  ride (riding or leaving).

From the research notes:
- Statuses: entity +0x16c the server's, +0x170 applied (FUN_1008e9a0 copies it once the transition machine settles),
  +0x174 the event's. The 2019 build has the same riding code; only entity offsets differ (applied +0x16c, mount id
  +0x1d7, motion names +0x1a0 / +0x1a4).
- Entity: ChocoboIndex at +0x120 bits 24..26 (FUN_10097a20 only stores it); the chocobo look at +0x250 (race) and 9
  u16 from +0x252; +0x120 bit 10 = the second actor exists (entity +0xa4), bits 11..12 its type (0 chocobo / mount, 1
  fishing rod, 2 chair); stand / walk / run names +0x1a4 / +0x1b0 / +0x1b4 -> actor +0x7c8 / +0x7cc / +0x7d0
  (FUN_1008a2f0). Actor +0x768 links rider and animal both ways.
- 0x00D @0x44 bits 0..3 go to +0x13c bits 24..27 (LSB GateId). 0x00E: ChocoboIndex u32 @0x20 >> 5 & 7, u8 @0x24 ->
  +0x1db unless +0x12c bit 30 (then +0x294) (inferred: a riding NPC; LSB never sends it). Our ChocoboIndex at zone-in
  comes from DAT_104dfd98 + 0x40dae & 7 (inferred: the 0x00A copy); the mount id with the first 0x037.
- LSB: the mount id is m_mountId (the mount list index + 1, list d_msg 55681); status 5 for ids 0 (chocobo) and 34
  (Noble Chocobo), else 0x55; ChocoboIndex 1 rental, 2 personal (CustomProperties[0] = the raised chocobo's bits), 4
  noble (CustomProperties[1] = 1), other mounts (id % 8) + 1 (ignored by the client for 0x55). It keeps a mount across
  zones that allow mounts, so a zone-in can come with 5 / 0x55 already set.
- FUN_1008f740 gates: status 5 with a personal chocobo whose look race is outside 0x20..0x24 -> no model yet; 0x55
  with mount id 0 -> return before anything (the rider is never drawn). Kind = DAT_1035b4d0[ChocoboIndex] = [1, 2, 3,
  4, 3, 0, 61, 62] (2019 lacks row 4, the noble chocobo), a mount 0x54; kinds 3 / 4 are race-built (FUN_100a4430,
  0xa34 bytes, vtable 0x1032d710; skeletons DAT_1035f410: races 32..36 -> 55295, 55329, 55363, 55397, 55431), the
  rest FUN_100c59b0 (0xa0c bytes). Kind tests: vt +0x34c 1..4, +0x354 3..4, +0x358 0x54, +0x360 5..0x24 (rods),
  +0x36c 0x3d..0x51 (chairs). Kinds 1 / 2 and 3 / 4 load the same files; no other difference found.
- A status that no longer matches the type bits removes the animal (FUN_10092870: riding files off by FUN_100d44b0(7
  / 8 / 9), the animal deleted, links cleared); FUN_10092900 (zone-out, despawn) does the same. The custom look
  (FUN_1009ab40) runs only with status != 0x55 and ChocoboIndex 2..4; FUN_1009ab30 clears it on dismount. LSB colours:
  0 yellow, 1 black, 2 blue, 3 red, 4 green.
- Size: the chocobo's info[10..13] = 64 7d 64 64, so Elvaan and Galka (rider info[13] = 1) ride a 1.25 chocobo. The
  draw uses +0x754 unless an event scale (+0x110) or the per-axis overrides +0x758..+0x760 are set.
- Sync (FUN_100c8ed0 chocobo, FUN_100c9330 mount): each frame the rider's positions (+0x34 / +0xc4 / +0x5c4 / +0x5fc /
  +0x9d8), rotations (+0x44 / +0xe4 / +0x61c), floor area, light blocks (+0x388) and event scale go to the animal, so
  it stands at the entity's place and facing, never offset. Drawn position +0x678 = pos + +0x60c, rotation +0x688 =
  rot + +0x62c.
- Points: the rider's 0x6b is on bone 25 at (0, 0.15, 0.02); the raptor's (102706) saddles are on bone 2: (0.17,
  0.33, 0) Hume / Elvaan, (0.35, 0.32, 0) Taru, (0.35, 0.35, 0) Mithra, (0.20, 0.33, 0) Galka; the chocobo skeleton
  has them all at bone 0, (0, 0, 0). FUN_100d4800's status lift applies only to bone-0 points. The frame-0 CPU check:
  Hume M on the raptor ('6hi0' / '6hi1', raptor size 0.85): saddle 0x30 at (0.11, -1.47, 0) x 0.85, so v = (0.17,
  0.38, 0); on the chocobo the riding motion alone lifts the hip point 0x6b from 0.90 to 1.63 up.
- Variant digits (Hume M poses, all facing +x): 6 the chocobo straddle (hip 1.63 up); 5 standing (Magic Pot,
  Levitus); 3 seated, legs forward together; 2 seated low, legs forward; 1 seated low; 4 lying prone, head forward; 7
  kneeling on one knee.
- Not checked against retail footage: the surprising yaws (Tiger 0x40 for Hume F, Elvaan F and Mithra, with variant 3:
  side-saddle; Crawler 0x7f for everyone; Buffalo 0x7f for all but Galka; Morbol 0x30 / 0xec).
- Motions: the local player's ratio is x 1.25 while riding (double at 0x10331370); backing up (strafe state +0x598 =
  3) 'mvb', sideways 'wlk'. A rider's switch starts the base name on the animal (FUN_100cd920, a 16-tick blend or
  FUN_100d4b20); when the animal lacks it the rider's +0x7d8 is cleared so the switch retries. The riding files come
  in per-race blocks of six: +0 chocobo, +1 / +2 fishing, +3 chocobo [S], +4 chairs, +5 mount.
- Transition: state 0 for 0x55 hides byte 0 of wep0..wep8 (FUN_100d60c0(0)), sets rider +0xb2 |= 0x40 and counter
  +0x1cc = 0; state 0xe counts to 0x96 (or jumps there once the animal is loaded), then +0x59c = 0 and bit 6 cleared
  the next frame. Leaving 0x55, FUN_1008c6c0 runs FUN_100d5ef0(0) (every wepN byte 0 cleared) and FUN_100d60e0(2, 0)
  (wep2 hidden again).
- coff: the rider on a chocobo (38603) 180 ticks: holds 0x2f / 0x2e / 0x59, `ch1?` 104 then `ch2?` 76; on a mount
  (38608) 80: the holds, `idl?`, op 0x29 colour to 0x80808080 over 80; the chocobo (39275) 174: `ch1?` 100, `run?` x 2,
  op 0x6e (72 ticks, 12.0), op 0x29 to 0x80808000 over 24; the raptor 74: `run?` x 2, op 0x6e (72, 10.0), the fade
  over 24.
- cdam: the riding files and animals carry it (rider `chd?` + `bb1?`; animal `dam?`, `vdam` sounds, a fade); nothing
  in FFXiMain names it (inferred: a DAT 0 scheduler starts it).
- Draw: a mount kind skips the occlusion query and the 1-in-N frame skip (DAT_10456c00); a rider at 0x55 is never
  frame-skipped. The shadow mode DAT_1045b77a is 3 for a rider with a linked animal (inferred).
- Files: every mount file has chi0 / wlk0 / run0 / mvb0 / dam0, schedulers cdam / vdam / coff, sounds dam1..4; the
  chocobo 39275 also ch10 / chh0, chor, generators chov / fmrk / cho1 / cho0 and sound 8077; none has `init`.

## Ground tilt (2026-10-25)

- FUN_100cbde0: models of leg mode (0x45 info byte 0, `cib[0]`) 1 or 2, and every dead actor (status 2 / 3, PCs too),
  draw through FUN_100d54c0 instead of the Euler rotation (unless the event no-ground bits; not checked by ours). Leg
  mode 1: beetle, crawler, spider, pugil, leech, slime, sandworm ...; 2: tiger, sheep, coeurl, dhalmel, behemoth,
  adamantoise, morbol ... and the mounts Tiger, Byakko, Sheep, Morbol, Crawler, Beetle, Warmachine, Hippogryph, Coeurl,
  Raaz, Adamantoise, Dhalmel, Buffalo, Wivre (a riding animal takes its rider's status: box 1).
- FUN_100d54c0: the ground normal (+0x160, y < 0 up; only faces with |y| > 0.7 replace it) clamped to 30 degrees from
  up (0x103313a4 cos 30, a pi / 6 quaternion), blended with up by last call's weight w (+0x828), eased 0.1875 a drawn
  frame into +0x82c (ours per tick: 1 - 0.8125^(ticks / 2)); the frame keeps the Euler model Z: X = down x Z, Y = down,
  Z = X x down. The next w: 1 for a status box ratio (b2 - b3) / (b4 - b5) in 0.6..1.4, else |fall line . long axis
  x scale| (a long body pitches up a slope and stays upright across it). Starts w 0, e up. client/tilt.rs; checked
  against the reference vectors (0, 3.711, 6.744, 9.218 degrees on a 20-degree slope; 30 on 60).
- The normal: ours the player's walk normal (Ground::player_normal), else the face under the position each frame (the
  rider's for its animal) *(retail probes a far moving actor only every 121 frames)*. Quadrupeds with info[0] ==
  info[2] == 2 (behemoth, adamantoise, morbol, treant, wyrms ...) then take FUN_100a4d10's pitch-only normal: the
  front feet points 10 / 11 and rear 8 / 9 (last drawn frame's CPU pose), their midpoints snapped,
  N = normalize(d x (d x up)) facing up (tilt::feet_normal: d = (-2, 0.5, 0) gives (-0.2425, -0.9701, 0)).
  These models follow FUN_100a4ed0's probe gate (tilt::feet_gate): each frame while moving (more than 1e-7) and
  either at view depth <= 10.0 or bound to the event (+0x120 bit 7; bits 7 / 8 are tested only inside the moving
  branch), on the first update (+0x5ec), else when the counter +0x5f0 (from rand() % 120, ours dealt by id) passes
  120, i.e. every 121st frame, moving or not; their normal holds between probes. The probe reads last frame's drawn
  pose, so the model poses on the CPU on any frame before one that can probe: within view depth 12.0
  (`tilt::FEET_POSE`, a margin past 10.0 so a model coming into range was posed the frame before), bound, or the
  frame before a counter probe; the counter's seed is a random 0..0x7fff, as rand(). A riding animal is left
  out and takes its rider's normal *(inf: vt+0x360 only clears the moving branch; whether the animal class answers
  vt+0x3fc for the counter branch is not traced)*.
  *(Not modelled: the probe also runs on attach sync (+0x5e1, FUN_100ca730's copy), on +0x120 bit 8 (took part),
  and while not grounded (+0x5e0 == 0, the last snap missed) even standing still.)*
  The tilted frame goes to the pose, attach_point and the effects (actor_frame).
- Op 0xd8 (the plain path, FUN_100843b0): D3DX Scale . RotZ(z) . RotY(yaw) . RotX(x), i.e. glam T Rx(x) Ry(yaw) Rz(z):
  z about the model's Z, x about the world X after the yaw, both positive. Ours had z then x in the model frame with
  negated signs (inferred, never seen); plain_frame now follows the decompile.
- Live: the Tiger mount (key item 3074, file 102707, leg mode 2) on the East Ronfaure hill at (41, 170) follows the
  slope with the rider upright on its saddle.

From the research notes:
- FUN_100cbde0 builds the world matrix (actor +0x998) at both of its sites (the drawn path, and the one for
  occlusion-culled or alpha < 1e-4 actors): Scale, then the explicit matrix +0x5f8 when set (lift and door parts,
  FUN_100600f0), else the tilt (FUN_100d54c0, t = 0x3e400000 = 0.1875) when FUN_10084640() == 0 and (signed MI[0] > 0
  and != 3, or status 2 / 3), else RotX . RotY . RotZ of +0x61c plus the +0x62c offset (the rider's mount yaw), with
  op 0xd8 on the drawn path; row 3 = +0x5fc + +0x60c. FUN_10084640 = entity +0x128 bit 14 | +0x120 bit 21 | +0x120 bit
  20 (bit 21: op 0x33 / op 0x59 sub 5, cleared each frame outside events by FUN_1008cd90, which sets it for statuses
  0x1a / 0x1b / 0x1d / 0x1e *(inferred: transport)*; bit 20 set by FUN_100ab9a0; +0x128 bit 14 not traced).
- Leg modes over every NPC model id: 0 (859), 1 (51), 2 (166), 3 (296), 0xff (362, -1 signed). Leg mode 1 families:
  beet, blac, coel, craw, eys, kpd, kumo, name, para, pois, sand, shel, slim, utub; 2: adam, alex, arij, arma, basi,
  beas, behe, bigp, blil, buff, buta, came, cer, chim, crys, d_dr, ele, gold, hell, hopp, hora, hydr, inos, kiri,
  krak, laff, mand, mant, moru, muka, odin, ogre, omeg, owm, pil, qr, ryu_, seiu, shad, shee, ston, tige, tren, uni,
  utur, ware, zuu. The feet normal (MI[2] == 2 too): adam, behe, buff / buta, moru, tren, cer, hydr, ryu_, shad, zuu,
  ele, basi, crys, d_dr, alex, blil, arij.
- Mounts that do not tilt: chocobos, Raptor / Red Raptor, crabs, Fenrir, Goobbue, Doll, Iron Giant, Ixion / Alicorn,
  Craklaw (leg mode 0); bomb, Moogle, Magic Pot, Tulfaire, Xzomit, Spectral Chair, Spheroid, Omega, Levitus, Phuabo
  (3). A mount never takes the feet normal (it never probes, and its rider is a PC).
- FUN_100d54c0 runs once a drawn frame for each actor on the draw list (FUN_100cbd60 guards double draws with +0x8d4 /
  +0x8e8); an actor culled before the list is not stepped and its eased normal freezes. The model must be loaded
  (FUN_1002b5a0).
- The ground normal: vt+0x210 = FUN_100a4590 reads +0x160; vt+0x20c = FUN_100aa820 takes a normal only with |n.y| >
  0.7 (0x1032d698 / 0x1032e838: faces steeper than 45.57 degrees never replace it); initial (0, -1, 0, 1)
  (FUN_100a89e0, FUN_100a4c20). It is the MZB face's stored normal whichever side the ray hit (FUN_101693b0 stores
  -(face normal) x the object matrix, the probe negates it again). FUN_100d59a0 negates vt+0x210 for down: the sign
  MODLOG "Emission op 0x8e" marked inferred is right.
- Who probes (FUN_100a4ed0, from FUN_100c63d0 every frame; skipped while FUN_100a57f0 is nonzero): attached kinds
  never (mounts, rods +0x360, chairs +0x36c, +0x378). A probe runs when not grounded, moved more than 1e-7, or on the
  first update (+0x5ec): our player and pushed actors through the sweep and the floor ray; others only with an attach
  sync (+0x5e1), a view depth +0xbc <= 10.0 (0x10329cec), the first update or an event, by the mode-1 snap. Without a
  probe a counter +0x5f0 (starting at rand() % 120) runs a mode-0 probe on the 121st frame. A lift box sets (0, -1, 0,
  1) (FUN_10181560, DAT_1035bb7c). A mount animal copies its rider's normal each frame (FUN_100c8ed0 / FUN_100c9330).
- The feet normal (FUN_100a4d10; vt+0x3fc = FUN_100d6760: MI[0] == 2 and MI[2] == 2), after a probe hit: points 10 /
  11 (front) and 8 / 9 (rear) through vt+0x1c4 (posed, last drawn frame; tiger 1608: 10 / 11 at x +0.71, 8 / 9 at x
  -0.56), each midpoint snapped (mode 1); a miss or equal x and z changes nothing; N = normalize(d x (d x up)) with d
  = rear - front, flipped to face up, set through FUN_100aa820.
- FUN_100d54c0's constants: 0x103313a4 cos 30, 0x3f060a92 pi / 6, 0x103313a0 1.4, 0x10329a30 0.6. The clamp turns up
  30 degrees about up x n (a zero axis gives up). The frame always uses +0x61c as X, Y, Z (not +0x62c). The next
  weight: g = normalize(nc x normalize(up x nc)) (the fall line); box = vt+0x3c8(0) (FUN_100cfad0 -> FUN_100cfb40, the
  status box: 0 / 4 / 7 / 0x1c / 0x1f box 0; 2 / 3 box 2; 1, 5, 6, 0x26..0x2b, 0x32..0x35, 0x38..0x3e, 0x55 box 1;
  others 0; no box DAT_1048a390); ratio = (b2 - b3) / (b4 - b5) = width / length (b2 / b3 span the posed Z, b4 / b5
  the X); 0.6 < ratio < 1.4 -> w = 1, else w = |g . v M| with v the long axis ((0, 0, 1) for ratio >= 1 or NaN, else
  (1, 0, 0)) and M carrying the scale.
- So w can pass 1 with the scale: a long box facing up a 20-degree slope settles at 22.9 degrees at scale 1.15 and
  27.4 at 1.4, and past 30 on steeper slopes (34.1 / 40.2), since the clamp acts on n, not on the blend. One frame of
  lag (w comes after the matrix). Initial w 0, e up (FUN_100c5d60); e is never reset, so a model that tilts only when
  dead eases from upright at death. Flat ground with any yaw gives exactly RotY(yaw).
- Box ratios: mounts (box 1) Tiger 0.65, Crawler 0.86, Beetle 0.80, Morbol 0.88, Warmachine 0.85, Raaz 0.81,
  Adamantoise / Wivre 0.62 -> w = 1; Sheep 0.47, Hippogryph 0.33, Coeurl 0.44, Dhalmel 0.37, Buffalo 0.55 -> the long
  axis. Dead actors (box 2): PCs 0.67..0.80, most monsters 0.7..0.95 -> w = 1.
- Easing at 30 fps on a 20-degree slope (w = 1 from the second call): 0, 3.71, 6.74, 9.22, 11.23, 12.87, 14.21, 15.29,
  16.18, 16.89, 17.47, 17.95 ... 19.97 at frame 40 (half-way in 3.3 frames, 90 % in 11). Per tick 0.098612 (3.703
  after 2 ticks); per tick and per frame differ by under 0.04 degrees.
- Reference vectors: a 60-degree slope converges to 30.000 and never passes it with w = 1; tiger box 0 [-2.52, 0,
  0.94, -0.81, 2.51, -3.07] on 20 degrees: facing uphill w 0.940 -> 20.0, across w 0 (stays 0.0), at 45 degrees ->
  14.33, uphill at scale 1.15 -> 22.88; tiger mount box 1 [-3.76, 0, 1.89, -2.41, 3.53, -3.07] (ratio 0.65) across ->
  20.0 (roll); feet front (1, -0.5, 0), rear (-1, 0, 0) -> (-0.2425, -0.9701, 0), equal x and z -> none.
- Side finding: FUN_100c63d0's frustum box (c:148617..148650) and FUN_100cfc10's pick box take x from b2 / b3 and z
  from b4 / b5, turned 90 degrees against long bodies; ours copies that (not checked against footage).
- Open: the writers of +0x128 bit 14 and +0x120 bit 20, and what statuses 0x1a / 0x1b / 0x1d / 0x1e are; whether
  vt+0x1c4's bone matrices include the tilted +0x998 *(inferred: likely)*; the across-slope no-roll of long bodies and
  the scale overshoot, not seen in footage.

## The bone-0 drop, the wade point 0x35, the wading ripple, op 0x99 (2026-10-25)

- CXiSkeletonActor vtable +0x1c4 = FUN_100d4560: after the point, a record on bone 0 (also k >= 0x80, no skeleton)
  gets y += size x d by the applied status: 0x55 by the linked mount's variant k (FUN_10022340: moun[8 + t(race)]):
  -1.3 unlinked or k 0 / 6, the Buffalo (mount id entity +0x1db = 0x1d) and the Craklaw (0x25) by race
  {0 .5 .5 .5 1.1 -.7 -.7 .5 .05} / {0 .4 .4 .4 .4 -.8 -.8 .4 .4}, else -0.5; status 5 -1.3; chairs 0x3f..0x53 -0.5; the
  mount / chocobo / chair actors (actor +0xa4 kinds 0x54 / 1..4 / 0x3d..0x51) none. size = vtable +0x110 (entity
  +0x204, op 0x99 / event op 0xb6 0xf / 0x17) else +0x75c else +0x754 (ours Actor.scale). It reaches every point
  through FUN_1003ba20 (plain k, 0x30, 0x31..0x33, the 0x36..0x3c remap, the dolls), not 0x34 / 0x35. Ours:
  ride::drop_for / bone0_drop for the plate (plate_lift gone), FxActors::point (the drop as world y through the
  actor's rotation) and attach_point. About a third of all generators resolve a bone-0 point.
- Point 0x35 = actor +0x64c, raw (no op-0x7b offset, no drop). Its only writer is the footstep function FUN_100d4bc0
  [2019 FUN_100d2970] each update in statuses 0 / 1 / 4 / 0x1c / 0x1f / 5 / 0x55 with the model in: the position
  (+0x5fc, no mount offset), y the floor's water height (actor +0x178) when the floor's surface type (+0x174) is 9 and
  the leg mode is not 3 (with the footstep effects option on). The height comes with the floor hit (FUN_10168f40):
  the collision object's flags bits 6..25 signed, / 256 (East Ronfaure's river -7 / -17 / -27 ... -58, 0.25..0.5
  over its beds; some type-9 objects carry 0, which retail takes too). Within 30 of the eye on water it starts the
  footstep folder's (`fses`, or `fser` in rain / squall / thunder outside cover) `i900` wading ripple once on
  (actor, actor) (+0x9e8 / +0x808, endless; its `ai90` distortion child); off water it goes with its elements. The
  folder is the one the last near frame found (+0x800).
- Scheduler op 0x99 (FUN_10084980): actor1's entity scale +0x204 = f32 @8 (7 `init` schedulers: models 1771..1775,
  2060, 52474 draw at 1.25 / 1.5).
- Ours: dat::collision::water_of, Ground::wade, footsteps::wade (World::wades, every frame for the placed actors),
  Effects::wade, Actors::wade (who_point 0x35), Effects::entity_scales -> Actor::event_scale. Live (Lnxcsfix in the
  East Ronfaure river): the ripple started on arrival, the 0900 / w900 splashes on the water surface.
- Tests bone0_drops, point_drop_is_world_y, water_heights, east_ronfaure_water, wade_on_type9, wade_point,
  wading_ripple.

From the research notes:
- FUN_100d4560 (asm 0x100d456d..0x100d47d9): the record's bone is FUN_1002c5c0(k, 0) -> FUN_1002a9b0 (word 0 of point
  record k, table + 4 + 26 k, skeleton entry 0; 0 also for k >= 0x80, no point table, no skeleton). The status is
  FUN_10084390 (entity +0x170, the applied status, held at 5 / 0x55 while `coff` runs); the kinds vt+0x34c / +0x358 /
  +0x36c (FUN_100827a0 / 7f0 / 860) test actor +0xa4. Race FUN_10084420 (vt+0x3bc for a custom look, else entity
  +0xef); the variant FUN_10022340 on the mount's info block (+0x878): moun[8 + t(race)], t = DAT_1032a41c [0, 0, 1,
  2, 3, 4, 5, 6, 7], 0xff -> 0. Mount id FUN_10084720 = the mount entity's +0x1db (LSB m_mountId; 0x1d Buffalo, file
  102733; 0x25 Craklaw, 102741). A status-0x55 rider's point off bone 0 gets d = 0.
- Actor +0xa4, the kind (set once by the constructor FUN_100c59b0): 0 a main actor, 1..4 chocobo, 5..0x24 fishing rod,
  0x3d..0x51 chair, 0x54 mount. +0x768 is link slot 0 (rider <-> its second actor; 0x25..0x34 use slot 1, 0x35..0x3c
  slots 2..9, 0x52 / 0x53 slots 10 / 11), cleared at the dismount's unlink (FUN_1008b460 state 0xf) and at removal
  (FUN_10092870). +0x75c the y size override (-1.0 except rods, chairs and the vt+0x394 kind); +0x754 the size (a main
  actor's info[10 + GraphSize] / 100, an animal's from its rider's).
- d by mount (status 0x55, linked), -1.3 for every race: quest raptor 1, Raptor 2, Crab 4, Red Crab 5, Sheep 7, Fenrir
  10, Beetle 11, Xzomit 16, Hippogryph 17, Coeurl 21, Raaz 23, Wivre 30, Red Raptor 31, Noble Chocobo 34 (an empty file:
  k 0), Ixion 35, Alicorn 38, Bubble Crab 39; -0.5 for every race: Morbol 8, Moogle 12, Magic Pot 13, Spectral Chair
  18, Goobbue 22, Levitus 24, Adamantoise 25, Doll 27, Iron Giant 32, Phuabo 36; by race 1..8: Tiger 3 (-1.3 -.5 -1.3
  -.5 -.5 -.5 -.5 -1.3), Bomb 6 / Golden Bomb 28 / Spheroid 19 (-1.3 x 6, -.5 -.5), Crawler 9 (-1.3, -.5 x 7),
  Tulfaire 14 (-1.3 -1.3 -1.3 -.5 -1.3 -1.3 -1.3 -.5), Warmachine 15 (-.5 -1.3 -.5 -1.3 -.5 -.5 -1.3 -.5), Omega 20 /
  Dhalmel 26 (-1.3 x 7, -.5), Byakko 33 (-1.3 x 4, -.5 -.5, -1.3 -1.3).
- PC bone-0 records (Hume M 7072, small differences by race): 0, 2, 4, 0xc..0x15, 0x17, 0x19, 0x27, 0x29, 0x2a, 0x2c,
  0x2e, 0x2f, most of 0x30..0x5e, 0x6c..0x6f; not 1, 3, 5..0xb, 0x66..0x6b, 0x7e, 0x7f. Hume M: 2 (0, -2, 0), 0xc (0,
  -1.81, 0), 0xd..0x14 the body ring at y -1.1, 0x15 (0, -1.24, -0.04), 0x17 (0.08, -1.2, -1.2). Modes 9 / 0xa (vt+0x1d0
  = FUN_100d49d0) have no drop; doll creation (FUN_100abea0, vt+0x1c4(i) for i < 0x30) stores the dropped points. By
  point: 0x15 43623 generators, 0 34592, 0x31 31735, 0x17 5849, 0x30 3555 (120018 of 335704 in 7414 files).
- Point 0x35's users: 7278 generators in 306 files, all mode 1 in the zones' fses/fefs and fser/fefr: 0900 / w900
  (attach 0x04400351, the water step splash, template 'asi2') with their rings a901 a902 a904 / b901 b902 b904, i900
  and ai90 (0x04000351), a801 / b801 (children of the surface-8 dust 0800 / w800). No spell, ability or mob file uses
  0x35 (0x34: 10401 generators, the other surfaces' dust).
- i900 (zone 101's file 201, f_ro/fses/fefs): attach mode 1 point 0x35, life 0, not auto-start; generator ops 11
  (0x3fd), 0a (32, 0, 0); template 'asi1', rotation x pi / 2, scale 0.6, growth op 0x12 0.008, colour 0x2e3232, op 0x2d
  'ka01', op 0x44 'ai90' (the 'dist' template, velocity y 0.004, op 0x72 -0.05, op 0x32 0.04).
- The ripple's start (FUN_100d64d0) sets +0x9e8 even when the folder +0x800 is 0, so an actor already in water on its
  first near frame gets no ripple until the flag clears (retail quirk). The stop (FUN_100d6550) runs at any distance;
  FUN_100543a0 -> FUN_100538e0 destroys the elements at once.
- The type and the water come from FUN_100a4ed0 (the gravity / floor step; not for the animal, rod and chair kinds)
  after FUN_101814d0, and every 121 updates for the actors it skipped: FUN_10181a60 -> FUN_10168f40 (r[0] = coll
  +0x34148, r[1] = coll +0x3414c / 256, r[6] covered, r[7] map key, r[0xd] area); a lift (FUN_10181560) sets only the
  type (record +0xec). The riding sync copies both from the rider to the animal. The object flags' other bits: 0
  mirrored, 1 resolved late, 2 covered, 3..5 and 26..27 the map key.
- Water data: zone 101 objects 0x03fe4000 -7.0, 0x03fbc000 -17.0, 0x03f6d340 -36.69921875, 0x03f18000 -58.0, and 0 over
  a bed at -6.5; zone 232 0x00006640 1.59765625. Windurst 238..240: every type-9 object has 0 over beds at y 2..3; zone
  230 has 16 such faces at -0.9, Bastok Mines (234) 24 objects. Type 9 is about 1.6 % of the faces of zones 0..11 and
  6 % of the towns' (230..241).

## Ship voyages: the moving world (2026-10-25)

- The ship stands still, the world moves: a voyage zone DAT holds the world MZB (header byte 0x1c = 2, scene slot
  type 3, no collision) and the ship MZB (byte 0 = 0, the grid). FUN_1017b510 draws a type-3 slot's instances through
  V while the voyage runs (FUN_1017c9c0: world = inst x V, the LOD distance from V(inst position), the culling with V
  view proj). Ours: Placement.world, Instance band.w = 1, Uniforms.voyage, vs_main `model = voyage * model` and the
  LOD origin through V. Actors, camera, collision, the ship's effects never see V. Collision reads the MZB's
  offset at @8 only now (FUN_10179430; the old "skip zeros" fallback could have read a world MZB).
- Time (0x00A only): ShipStart u32 @0x78, the length u16 @0x7c (LSB's ShipEnd), reverse u32 @0x24 bit 26, route
  (u32 @0x28 >> 19) & 3; FUN_10094190 starts a voyage only with both ends non-zero: t = (now - start) / length, rate
  1 / (length x 60) a tick; route, reverse set, hold cleared. Nothing resets it: a zone-in without ship data keeps
  t / rate / route (retail's initial rate 1/54000). Each frame of a loaded zone (FUN_10178b30): V = inverse(pose at
  max(t, 0)), then t += ticks x rate, past 1 back to 0; held (event op 0xb4 0xd, 0xe releases) or without a path: V
  identity, t still. Ours steps by the real ticks (retail counts at least one a frame). client/voyage.rs.
- The path (FUN_10055040 / FUN_10055780 / FUN_10055160): the type-6 chunk `c00<route>`, else `c000` (by presence);
  u32 @0x10 & 0xff keys of 0x30 from @0x20 (A @+0, B @+0x10); two CMoSplines (fx/spline.rs's); pose = RotY(pi/2 -
  atan2 of B - A (A - B reversed)) at A(u), u = t or 1 - t; V its rigid inverse. fx/voyage.rs.
- The sun / moon (modes 0xe / 0xf, FUN_1003be10): their point (eye - dir x 1000 / 900) turned by V's rotation, the
  eye included; voyage-mode generators (0x14 / 0x15) take V (its rotation) as their matrix at the start
  (FUN_100531d0), so those without op 0x11 sit right too.
- zone-shot --voyage T[r] renders a ship zone at t T. Tests: ship_data_parse, voyage start / step / wrap / hold, the
  reference paths and poses (files 101, 147, 320, 326), world slot counts, route fallback, the sun at t 0.5.
- Live (Lnxcsfix, !pos onto zone 220 while LSB's Selbina leg ran): ship data and `c000` (18 keys) at t 0.059; on deck
  Mhaura's coast receded over 35 s while the deck and sails stayed. LSB never sends a route (the barge's and
  Manaclipper's other legs show c000) and has no data for the pirates' run (227 / 228). Not done: ship actors (0x00E
  SubKind 4: the pirate ship, the port-side ships; MODLOG "Doors").

From the research notes:
- State besides the globals in client/voyage.rs: V in DAT_10631ed0 (read by FUN_101773f0 -> FUN_1003be10 modes 0x14 /
  0x15 / 0xe / 0xf) and zone +0x38e1c (the renderer's copy; identity in FUN_1017b1e0 at unload and in the ctor);
  zone +0x158 = V applied (FUN_10178b30; read only by FUN_1017b510, asm 0x1017c23c); zone +0x3959c the path holder
  (vtable 0x1032b6d8: +4 resource, +8 t, +0xc spline A's chord total, 0 = none, +0x10 reverse, +0x14 CMoPathObject).
  The asm has no other writers.
- 0x00A (asm 0x100fb3a7..0x100fb3e8): +0x40dcc start, +0x40dd0 start + duration, +0x40db2 bit 5 reverse, byte +0x40db3
  route. t = (now - start) x 60 / ((end - start) x 60), now = FUN_101039e0 (the synced clock, whole seconds). Then
  FUN_1018b3a0 -> FUN_1018b500 -> FUN_10178df0 loads the zone, the path last, so the new route picks the path. A
  negative t (now < start) keeps rising; the frame's pose uses max(t, 0) from before the frame's step.
- The `c00N` fallback is by name only: a `c00N` with one key is taken and gives no path (chord 0, V identity).
  Single-key `c00N` chunks in `effe` / `weat` folders of other zone DATs (170, 222, 600, 700, 702..706, ...) are effect
  paths (FUN_10055a60, also called from 0x1003d4b2).
- Key word bits 19 / 20 (FUN_10055780) put the camera (eye, target) in as key 0 / add one more key: clear in every
  voyage path. A third CMoSpline over (c0 @+0xc, c1 @+0x1c, key index) is built and evaluated (FUN_10055a60), never
  used by the pose; c0 = 350, c1 = 0 throughout. Key bytes +0x20..+0x2f are unread. Airship paths sit at y -51.7..-75.4.
- Exactly 15 DATs have a type-3 slot (scan of every zone and sub-area scene file; the other 640 MZBs are type 1, none
  type 2): zones 1, 3, 46, 47, 58, 59, 60, 220, 221, 223..228, world MZB first, ship second. The ship MZBs hold the
  ship's doors and the groups `ent0` / `shaf` (the engine, drawn by the ship's mode-0 generators); the airships' hold
  `sky_ship`, a dome that stays with the ship.
- Paths (keys / spline A chord): zone 1 c000 57 / 2530.348, c001 60 / 2136.954, c002 41 / 2202.018, c003 28 /
  1665.571; zone 3 c000..c003 39 / 57 / 21 / 26; 46 / 47 (one path) 27; 58 36; 59 33; 60 26; 220 / 227 18; 221 / 228
  19; 223 9; 224 16; 225 9; 226 11. Only zones 1 and 3 have four.
- Their routes *(inf, from the endpoints against the docks)*: zone 1 c000 / c001 South -> Central landing (two
  variants), c002 South -> North, c003 North -> Central, Central -> South a reversed c000 / c001; zone 3 c000 / c001
  the Bibiki Bay tours (they end where they start), c002 Bibiki -> Purgonorgo, c003 back. Which variant retail sends
  for each run is unknown (no captures).
- The flagged draw: zone +0x38edc = V x view x proj (else +0x38fdc = view x proj) culls the spatial tree's nodes
  (FUN_1017c8b0, FUN_10181bb0) and the instances; FUN_1017de20 does the same for the shader path (+0x3949c == 2);
  blended instances are queued with the flag and drawn after the loop; the inverse world is computed on the fly.
- Not touched by V: sky and clear colours, fog, area environments, actors and shadows, camera, collision, the ship's
  generators (mode 0), weather particles (camera-relative), sounds other than those of mode-0x14 effects, and the light
  direction of scenery and actors (FUN_10187720 env +0x24.., FUN_10188ca0): as the ship turns, the sun disk travels
  round while the deck's light keeps its direction *(as coded)*.
- Mode-0x14 generators: zone 1 282 (weather, the landing lights `effe/ship/lw04..09`), 3 229, 46 / 47 118, 58 / 59 43 /
  41, 226 3; mode 0x15 only in zone 1 (15 clouds and star domes, op 0x11 0x3fe: rotation only). The Selbina / Mhaura
  ships have none: only the scenery and the sun / moon show the voyage there.
- Sun / moon: the point (FUN_10187720) is rotated whole, eye included, a parallax of a few degrees on a deck *(as
  coded; neither this nor the unrotated light compared with retail footage)*. Every sun / moon generator has op 0x11
  (0x3ff / 0x3fd); lens flares (CMoLfdElem) take their parent's translation.
- LSB: 0x00A only, flags4 always 0x0100 (no route bits: zone 1's and 3's other legs play c000); nothing during the
  ride; outside every leg's window nothing is sent (the stale state stays). At start + duration DisembarkAll starts
  event 255 (zone 220: 7357 "We are now docking in Selbina.", a fade); t reaches 1 then, so a zone change later than a
  frame shows the wrap, the world back at its start pose under the fade *(as coded)*. Durations: the boats 944 / 945 s
  of 1152, Nashmau 704 / 706, the airships 263..293 of 864, the barge 266..840 of 3456, the Manaclipper 426..588 of
  1728. The Ashu Talif (60) and the pirates' run (227 / 228) have no leg.

## Motion regions: a region the new motion lacks keeps playing (2026-10-25)

- Seven region queues per model (motion object *(model + 0x674), +0x24 + 0x14 r): 0 legs / whole body, 1 upper body,
  2 skirt, 3 eyes, 4 mouth, 5 / 6 overlays. FUN_100cb8e0 [30261006: FUN_100cd920] -> FUN_100cb500 [FUN_100cd540]
  appends an entry only to the regions the motion has a chunk for (fill mask DAT_1047797c); the others keep theirs and
  go on advancing (FUN_100195b0 -> FUN_1001a3c0 -> FUN_10019ab0 [FUN_1001a8e0]). The one exception (asm
  0x100cbc85..0x100cbcd3): when the new motion fills region 0, regions 0..2 it does not fill that hold a finished
  counted entry (FUN_1001a530: entry +0x2c < 0) are emptied (FUN_1001a310). Same function for status motions
  (FUN_100c6380 [FUN_100c83c0], loop, blend 16), scheduler op 0x05 and one-shots.
- Pose (FUN_100195f0 [FUN_1001a420]): regions 4 down to 0, the first to write a bone keeps it (flag 0x40 in
  DAT_1044c710): a higher region wins. A track with bit 31 in its rotation index claims no bone in regions 1..4
  (FUN_10018d00; ours drops those tracks, dat/character.rs).
- A status rate change on the same motion sets the new rate on every region's newest entry (asm 0x100c6452..
  0x100c648d).
- The Bumblebee (model 273, file 1573): idl1 / btl1 key the wings (12 bones), but wlk0 / run0 hold them folded and
  there is no wlk1 / run1: moving, retail keeps idl1 flapping in region 1; ours folded them (one motion name, the last
  track winning). Its at00 / at10 / at20 are region 0 only: btl1 keeps the wings through a swing.
- Ours: Actor.keep (regions 0..2: the motion still playing where the current one has no chunk, its ticks, once), set at
  each motion change, the finished-counted clear included; kept regions advance at the status rate *(inf: every
  frame)*, add their chunks (not under a one-shot, whose status motion layer covers them), the list is sorted by
  region (stable, newer last in a region) so higher regions win, and the blend's old pose takes the kept regions live.
  Not done: FUN_10019ed0 carries the old entry's frame into a status motion's start frame (ours starts at 0).

## Attach points before an actor's GPU model is built (2026-10-25)

- A trust's 'spop' (Valaineral's runs 3721's main: every generator attaches to a doll at point 0x2b, the torso) dolls
  the actor as soon as its files are in. Our attach points read last frame's bones, else the rest pose, and the rest
  pose was only made in the draw loop after the GPU model's build, which takes several frames: the doll copied no
  points and the sparkles stood at the feet. The rest pose is now made when the model is assigned (FxActors::point
  falls back to it at once). Retail makes the skeleton with the model.

## The weapon draw while running (2026-10-26)

- The user: engaging while running, no draw motion played, the weapon was in the hand at once and the player stopped
  for about a second.
- Retail (actor state machine, all.c 108770): state 1 waits for the battle files (FUN_100d12d0), then starts "in N"
  and clears +0x7d8; state 2, the next frame, vtable +0x31c(1, 0): the weapon goes to the hand at once (the draw
  motion covers it). Mithra dagger "in 0" (25784): ops 0x2f / 0x2e (facing and move locks, 72 ticks: the stop is
  retail), 0x07 (no reactions, +0x80, 72), 0x1f (status hold, 72), 0x05 `ina?` 72 ticks, `sinr` (the weapon file's
  sound) at 36.
- Ours cut `ina` short: the play kept the run as its base, op 0x2e's stop changed the status motion to `btl`, and
  Play::over ended the draw after a few frames. Op 0x07's +0x80 hold (FUN_100c83c0 skips the status motion re-pick)
  should have kept it, but the scheduler's other ops run in a quiet task (actmotion plays the motions) and holds were
  skipped there. Now ops 0x20 / 0x1f / 0x59 / 0x07 / 0x08 apply in quiet tasks too.
- The quiet task also started up to 0.4 s after the motion (the effects side loaded the battle file separately);
  the draw now waits for both loads (Effects::libs_ready), as state 1 does.
- Live (Lnxcsfix, Mithra with a dagger, engaging while running): `ina` plays to its end and the holds start with it.

## The ranged weapon mesh and the shot motion (2026-10-26)

- The user: on a ranged attack the motion was right but the crossbow invisible. Ours left the range slot's mesh out
  of the model (only its class byte was read).
- DAT 0: `hwpc` (every PC's `init`) is op 0x75 hide wep2; `hwso` (shooting, from `calg` / `shlg`) shows wep2 and,
  while engaged, hides wep0 / wep1; `hwat` (melee) shows wep0 / wep1 and hides wep2. The crossbow file (25573)
  `lgin` / `kalg` / `lgot` are sounds only.
- FUN_100c83c0 runs every frame: when the status motion's name changes or vtable +0x200 is set (a counted motion
  ended), the status motion restarts and, for PCs / monsters / trusts / bound actors, wep0 / wep1 are shown and wep2
  hidden. So the weapon goes when the shot's `gu2` (count 1) ends.
- Ours: the range parts are part of the model with wep2 hidden from the start (Character::init_hidden, as hwpc
  leaves it); the end of a scheduler play whose last motion is counted restarts the status motion (a status start:
  wepfx::status_start). Category 2 (the ranged finish) no longer turns the attacker's file motions off (only melee
  swings are client/combat.rs's): `shlg` -> op 0x77 -> `ls03` plays `gu2`, which before never played (the aim
  `gu1` held until the next status change).
- char-shot takes `--range`. Live (Lnxcsfix, Crossbow +1 / Acid Bolt, Giddeus): gu0 / gu1 with the crossbow raised,
  gu2 fires, idle after with the crossbow gone.

## Dual wield (2026-10-27)

- User report: Nine (Mithra NIN/THF, a Wakizashi in each hand: main and sub model 310) swung twice but the second blade
  was not in her hand. Engaged, we loaded the one-weapon battle files, whose motions leave the sub weapon's bones at the
  hip: the blade stuck out sideways behind her while the left hand swung empty.
- FUN_100cd3e0 (+0x8b5): a sub-slot model is a weapon (dual wield) unless its id (low 12 bits) is in a shield range
  [0, 0x3f], [0x75, 0x8f], [0x1d7, 0x1ff], [0x280, 0x2bf]. FUN_100cea10 case 7 then takes the sub file's info[3] (@0x33)
  as +0x88a and zeroes +0x87d (the upper-body file pick, skeleton + 1 + it); a shield keeps info[5] there.
- Engaging (state 0 -> 1 at 0x10089f46 in the old build): +0x8b5 picks FUN_100cf900 over FUN_100cf650. It loads the
  race base file FUN_100d0d00(race, 0, 0) (as the one-weapon loader), then FUN_100d0dc0(race, 1 / 2): table 0x103523a4
  + main info[3] and 0x1035236c + sub info[3], then FUN_100d0d00(race, 1, 1 / 2): skirts 0x103523b8 / 0x10352380
  [race * 2 + max(skirt - 1, 0)] + the same sets; a set of -1 skips its file. Tables (u16 x 9 / x 18, unchanged in
  30261006_0 at 0x1035d754..): dual main 40815 40815 42095 43375 44655 45935 45935 47215 48495, dual sub 40431 40431
  41711 42991 44271 45551 45551 46831 48111; skirts in dat/motionfile.rs. Mithra, set 3, skirt 2: 47218 / 46834 /
  47474 / 47090. The main file holds ati4 / ati5, atf0.., "in 0" / "out0", in10 / ot10; the sub file bti4 / bti5,
  btf0 btb0 btr0 btl0, in20 / ot20.
- The swing (FUN_100d4600 -> FUN_100d46f0): the hit's record (FUN_10185ea0: the action's records of 0x34, +8 the
  0x2c-byte result FUN_10185a20 parsed, its u16 @4 kind and @6 animation) picks the scheduler's first letter: kind 1
  with animation 1 (LSB LEFT_ATTACK, the off hand) 'b', 2 'c', 3 'd' (kicks), 4 the fixed "ls05" (a throw), then the
  'a' set. With +0x8b5 a 'b' scheduler calls the model's vtable +0x250(1) *(not traced: no effect seen; the after-image
  comes from the scheduler's file)*.
- Ours: dat/motionfile.rs dual_wield / battle_files (PcMotion.dual = the sub's info[3]), dat/character.rs (the upper
  file pick zeroed), combat::swing_hand (start_attack gets the round's record). Test dual_wield_files. Live
  (Lnxcsfix NIN 30, two Wakizashi, a Wild Rabbit in West Ronfaure): battle files [47218, 46834, 47346, 46962], both
  blades in hand, records "kind 1 anim 0" then "kind 1 anim 1" played ati5 then bti4; out0 sheathed both at the hips.
- /equip (FUN_1007b390) looks an item up with FUN_101efff0(.., 1, 1) -> FUN_101f0060: the first flag skips items whose
  +8 (LockFlg: equipped, bazaar) is set, the second items an /equip took under 2 s ago (FUN_101efee0 marks, six slots,
  FUN_101eff30 checks; the clock DAT_10492e10+0xc counts whole seconds of timeGetTime), so `/equip main` then
  `/equip sub` on a pair takes both. FUN_1007b1c0 first: the slot already wears an item of that name: nothing. Ours
  matched the first by name, the one in the main hand, and refused 7 0x8e. Fixed (textcmd::find_free).

## Dual wield: the draw and sheathe (scheduler op 0x84) (2026-10-27)

- User report: with a weapon in each hand neither the draw nor the sheathe played. The dual main file's "in 0" /
  "out0" (Mithra 47218) hold no motion: ops 0x07, 0x2f, 0x2e, 0x1f (wait 6), then two op 0x84 (waits 0x22, 0x20);
  "out0" calls "waot" (op 0x03) first.
- Op 0x84 (case at 0x10059ae3 in the old build, FUN_10057000): names "in10" / "ot10" / "in20" / "ot20" indexed by
  u16 @8 | u16 @10 * 2 (@8 sheathe, @10 the sub hand), the last byte replaced by '0' + the hand's digit: ECX = actor
  + 0x878, FUN_1005d300 +0x87c (main weapon info[4]) or FUN_1005d310 +0x87f (sub weapon info[4], set by FUN_100ceae0
  case 7 from the sub model's info @0x34); below 0 taken as 0. FUN_100cc440(.., 7, name, -1, 0, 0) then
  FUN_1004d400(0): a plain child scheduler on the actor's files.
- So "in 0" draws the main hand ("in1N": motion i0c?, sound sinr) at tick 6 and the sub ("in2N" in the sub file:
  i1c?) at 40; "out0" sheathes the sub ("ot2N": o0c?) first, then the main ("ot1N": o1c?). One-weapon "in N" / "out N"
  hold their motions themselves (no 0x84).
- Ours: PcMotion.sub_draw (sub info[4]), dat::motionfile::hand_name / hand_scheduler, dat::sched::hand_calls;
  actmotion::start merges each called hand scheduler's motions from its tick; the effects engine runs op 0x84 as a
  plain child on actor1, quiet as its parent (the hand schedulers' sounds; a child playing its motion replaced the
  merged play, and the battle files left before the second hand's sheathe). Test dual_wield_files. Live (Lnxcsfix NIN
  30, two Wakizashi, a Wild Rabbit in West Ronfaure): engaged i0c then i1c, disengaged o0c then o1c.

## Remote actors keep their level (2026-10-28)

User report: in multi-level zones (Crawlers' Nest) monsters and trusts are drawn a level above or below where they
fight, and cannot be seen or targeted.
- Correction: FUN_100c4390's 0.125-a-tick ease is the facing (+0x61c.., wrapped at +-3.1415 by _DAT_1031eba0 /
  _DAT_1031eb9c), not the position. The actor is drawn at the entity's slide: FUN_1008dfb0 and FUN_10091220 copy
  entity +4 to actor +0x34 every frame. Our 0.125 position ease is gone.
- FUN_1008b680: an actor with +0x120 bit 0x200 starts the frame's slide from its drawn position (+4 = actor +0x34),
  moves it (goal +0x24 - start) / remaining ticks a tick, or onto the goal when none remain; then if
  |goal - start|^2 > 144 (_DAT_103224e8) FUN_100911f0 copies the goal and its direction into the slide.
- FUN_1008dfb0: a grounded actor is snapped by FUN_1017a400 from the slide (+2 above it down 52, _DAT_1036b2bc = 50;
  else from 2 below up 15; FUN_10162590 takes every face, both sides, nearest to the start), and the result goes to both
  the slide y (+8) and the goal y (+0x28). The 0x00E handler does not snap the goal; only a new actor is snapped
  (FUN_10091220). So after one frame the goal stands on the actor's floor, and a goal sent on another level is more
  than 12 away and taken at once.
- Ours before: the goal was snapped at receipt from LSB's height, the drawn position eased and snapped independently,
  and the slide's y was forced to the goal's every frame, so the 12-unit check never saw a height gap. An actor that
  once landed on the wrong level never came back: the eased y never got within 2 of the right floor. LSB's navmesh
  height can be more than 2 under the collision floor: Crawlers' Nest region c_196 at (57, -25): LSB -36.06, floor
  -38.08, the snap from LSB's height finds -10.61, 27 below.
- Now mod.rs slide_frame (test ground::remote_actor_keeps_its_level on zone 197): the slide from the drawn spot, the
  snap on the slide with the goal's height set from it, drawn at the slide. A goal at c_196's bad spot keeps a
  walking actor on its floor; an actor drawn below comes back when the next goal arrives.
- Knockback and op 0x7a pins: the slide goes on from the pushed / pinned spot, as retail's slide starts from the
  actor's position; with no slide time left the actor goes to the goal at once *(inf: LSB sends no position after a
  push)*.
- Probe: ground test snap_points (FLOOR_ZONE, FLOOR_POINTS: a TSV of id, name, x, y, z), fed LSB's region vertices
  (data/zones/<zone>/regions.yaml; spawns now live in data/zones/<zone>/mobs.yaml, mostly as regions, not in
  mob_spawn_points). Crawlers' Nest: 89 of 8392 vertices more than 1 off, most 1..2 at region edges against walls
  (a sloped wall face within 2 above), three on the wrong level.
- Live: Lnxcsfix in c_196 with Worker Crawlers about, no "floor:" diagnostic lines. The user's Nine run predates the
  diagnostic.

## Remote actors over holes in the floor (2026-10-28, not retail)

User report: in Garlaige Citadel, monsters and trusts fight from a level below around the holes in the floor.
- LSB's navmesh (navmeshes/<Zone>.nav, Detour with 32-bit refs, stored as x, -y, -z; reader
  ~/ffxi/lab/scratch/floors/navpts.py) crosses the rims of the pits. In Garlaige, 42 of its 10,787 points have no
  collision face within 3 of their height; 22 of them drop more than 8, most 12..20 (e.g. (-299.9, -0.2, 251): the
  floor under it is 19.75). Collision lists switched off in the file (0x2000): none in zone 200. LSB's collision
  (ximeshes/<Zone>.ximesh: zlib, cells of block / placement pairs, a 3x3 column-major matrix and a translation; reader
  ~/ffxi/lab/scratch/floors/ximesh_at.py) has the same faces there as ours to the hundredth, so the holes are real
  and only LSB's navmesh crosses them.
- Retail's snap (part 1 above) drops an actor there, and one that stops over the rim to fight gets no goal that
  would bring it back. SE's servers never put an actor over a hole; LSB's do.
- Ours: slide_frame keeps the server's height along the slide, unsnapped (Entity.raw_y, the same linear slide as
  the position toward the sent height). A snap more than 8 under it stands the actor on the floor nearest that
  height within 3 (Ground::nearest), else holds it at that height. Test ground::remote_actor_stays_out_of_holes.
- Drops of 3..8 stay retail: in Crawlers' Nest 168 of 184 are navmesh points in the air over the floor just below,
  16 lie between two floors. Crawlers' Nest's navmesh has 27 points dropping more than 8, 5 of them 8..12 (which
  the 12-unit jump never brings back).
- The "floor:" diagnostic now compares with that height along the slide.

## A play start keeps the old motion's other regions (Shantotto II's orbs, 2026-10-28)

- FUN_100cb500: a new motion takes only the regions it has chunks for; the others go on with what they play. Ours
  moved the playing motion to `prev` when a scheduler or emote play started (actmotion::start / play_op), so the next
  pose saw no old motion and kept none of its regions. Over idle (Shantotto II's `idl` keys her orbs' bones 102..107
  in region 1) a region-0 spell motion then left region 1 to the status motion under the play only, and once the play
  ended into `run` (region 0 only) region 1 had nothing: the orbs stood still until she stood. Ours now takes the old
  motion from `prev` when the current one was just emptied. Live (Lnxcsfix /wave over `idl`): `wav keeps [None, None,
  Some("idl")]`, none before.
- The orbs' permanent freeze in the first report was the slot-keyed clones (see "Clones belong to their task by uid").
  Her orb generators are unaffected by "Generator clones go with their last element": element life 40 against an
  interval of 20.

## Ship actors: 0x00E SubKind 4, the XiModelActor (2026-10-29)

The boats and airships seen from the docks, the overhead airships, the pirate ship, the barge, the Manaclipper. Done
since "Ship voyages: the moving world" listed them as not done.
- 0x00E SubKind 4 (asm 0x1009cc43): kind 5, ship id u32 @0x34 (+0xf8; another id rebuilds the model), start u32 @0x38
  (+0x184, Vana'diel-epoch seconds); u16 @0x3c unused. The 0x00E position and heading reach the model actor only at
  its creation; server positions never move it afterwards (FUN_10092c20 skips kind 5). Ours: net.rs `ship`, Entity
  `ship` / `ship_rebuild`.
- The model (FUN_100c41f0 / FUN_100c4410): file id + 0x791c (ids 0..21 = 31004..31025), or the furniture table when
  the state is 0x37 at creation (props); MMB `fune`, else `_fun` (alpha tested), else the first; ids 0, 1, 2, 5, 6 keep
  their model generators off (entity +0x130 bit 1); the first 4 draws are skipped; on `fune` / `_fun` the heading
  eases 1/8 a tick toward its target (ours continuously, the same at 60 fps). Drawn as furniture (lit as the zone,
  'l_01' only, area 0), no shadow, no collision, no distance cull. Matrix T * Rx * Ry * Rz (FUN_100c4b50).
- States 0x12..0x19 play `seq0`..`seq7` (DAT_1032d42c) the frame they arrive (FUN_1008b460 returns 1 for kind 5):
  FUN_10097a80 / FUN_100c4730 kill the actor's running sequence (task +0x143, its drives with it) and start the new
  one; elapsed = now x 60 - start x 60 below 600 ticks plays from the first op, else the scheduler is caught up
  (FUN_100575a0: ops come due in turn, each told how long ago; generators still alive start part-way, sub-schedulers
  0x09 / 0x57 are caught up themselves, 0x1e / 0x26 / 0x27 / 0x3f run as normal, the rest is skipped). Bound to an
  event (op 0x4f), the start is now. Quiet under event op 0xab 5.
- Ops 0x26 / 0x27 (CMoPathDriveActorTask, fx/drive.rs): the Vtx spline over the op's duration, easing curves 0..4
  (FUN_10055ad0), flags @0x10 abs / face / forward, yaw0 @0x18; a new one kills the actor's drives; a child of its
  scheduler (it dies with it, before its step, so a backward drive never reaches its u = 1.0 end); the heading from
  the second frame (snap once, then the target when the step is >= 0.1; ours samples every 2 ticks). Ops 0xa9 / 0xaa
  (CMoActorRotationDriveTask): degrees, mode 0 holds, else linear. A drive made this frame places its actor without
  running its time *(inf: retail's first update is the frame after)*. A start's wait for its file is added to its skip
  (not the frame it was asked in).
- Ours: client/ships.rs (loads, the model actor, states, poses after each effects tick into the renderer's
  model_actors: own buffers and textures, drawn after the furniture), fx/drive.rs, fx/tasks.rs (start_sequence /
  kill_sequence, step_drives, fast_forward), FxActors (matrix, rotation, files, hidden, every point the position).
  Tests: the drive against the worked examples below (Selbina `seq0` from the staging point and caught up 1500
  ticks, Port Jeuno's descent with yaw / pitch, the pirate ship's leaving), the easing curves, the 22 ship files'
  MMBs.
- Live (Lnxcsfix, Port Jeuno): zoned in with the Bastok berth's `seq2` 7260 ticks old, caught up and drawn at the
  berth; LSB's state changes 0x15 / 0x18 / 0x19 / 0x12 played as they came; the San d'Oria airship slid into its
  berth with its wake and docked with its door at the pier, then backed out on `seq1`. Selbina: the ferry made at
  the staging point mid-departure (state 0x13, 54000 ticks: caught up, ended), its arrival `seq0` started at the
  stamp; not seen on screen (the test camera sat behind the pier).
- Correction to "0x00E SubKind 5 / 6 and event op 0xb6 0x11": op 0xb6 0x11 swaps the model of a SubKind 4 prop (an
  XiModelActor, state 0x37), not of a SubKind 5 / 6 actor (those are skeleton actors). Not done yet.

From the research notes:
- XiModelActor: vtable 0x10330aa0, class 0x10330684, 0x794 bytes (CXiControlActor ctor FUN_100a89e0). Overrides: vt
  +0x1bc position +0x734, +0x1c0 rotation +0x744, +0x1c4 the position for every point, +0x1d0 the matrix (the point
  ignored), +0x20 the frame FUN_100c47f0, +0x288 the draw FUN_100c4c20, +0x27c the screen point of pos + (+0x754).
- 0x00E SubKind 4 (jump table 0x1009ce88 on u8 @0x30 & 7): a SubKind 0 race byte (+0xef) or model id (+0xfc) is
  cleared (rebuild / look changed); +0xee = 5; the shared SubKind 3 / 4 tail (0x1009ccc9, every update): +0xf8 id,
  +0x184 start, +0x180 = start + u16 @0x3c (read only by the lift path of FUN_1008b460), +0x128 |= 8 (no gauge, no
  plate). +0x120 bit 0 makes FUN_10095dd0 destroy the model (FUN_10092900). The animation byte @0x1F is the state.
  The entity's position goes on following the server (FUN_1008cd90); FUN_10092c20 / FUN_100929d0 / FUN_10092b20
  push it into the actor only for kinds 0 / 1 / 2 / 6 / 7 / 8.
- Creation (FUN_1008f740 kind 5): kinds 3..5 are made outside the per-frame model budget (FUN_10096200 returns 0), so
  the first frame; +0x170 = +0x16c; ids 0, 1, 2, 5, 6 (DAT_1035d648, the five airship docks) FUN_100849e0(1); then
  FUN_10097a80(+0x184 x 60). The 0x37 test reads the state at creation only.
- FUN_100c4410: FUN_100c4290 (+0xb4 = file; a folder root runs FUN_10085060); `fune` / `_fun` found by name over the
  whole file (file 16 has `su00` before `fune`); only the generic branch auto-starts the file's schedulers
  (FUN_100c46b0) and plays 'init' once (FUN_100c47f0); +0x764..+0x76c = 0 (no collision box).
- Ship files: 0..2 (31004..31006) the nation airships at home, seq0 / seq1; 3, 4 the Mhaura / Selbina boats (folders
  mode, even, se, hune, effe); 5 Kazham; 6 Port Jeuno seq0..seq7 (0 / 1 San d'Oria berth, 2 / 3 Bastok, 4 / 5
  Windurst, 6 / 7 Kazham); 7..12 the overhead airships (`_fun`, 45 s linear flights, a `prop` folder); 13, 14 the
  pirate ships (paths `come`, `side`, `away`); 15 Norg; 16 the barge (seq0..seq7, bak5, op 0xa9); 17 the
  Manaclipper (seq0..seq3); 18, 19 event ships with no seqN (goup, atck, strt, ...); 20 Whitegate / Nashmau
  (seq0..seq5); 21 Arrapago. Their op 0x27s use flags 1, 3, 9, 0xb and curves 0, 1, 2, 4 only.
- State table DAT_1032d42c: 0x37 -> `noid` (none), 0x1a -> 0, which FUN_10072290 takes as the first scheduler (as
  coded). The state in force is +0x174 while bound to a running event (FUN_100bcdd0 copies +0x170 for kinds 3 / 4 / 5
  / 8; op 0x4f FUN_100b69b0 sets val + 0x12 unless +0x120 bit 2). FUN_100c4730 kills the actor's +0x143 tasks
  (restarting the walk after each), then FUN_10056c70 (from the first op) or FUN_10056b20(actor, elapsed); a
  scheduler finished inside the skip leaves no task, the ship staying where its last path left it (or at its
  creation place).
- The fast-forward FUN_100575a0 (task +0x98 the wait, +0x94 elapsed, +0x88 the op): op 0x02 with a world mode (0 /
  0xe / 0xf / 0x14) that is static or a looping sound (SeSep +0x3c bit 31) starts as a world piece (FUN_100531d0);
  else, with a world mode or neither actor hidden: an auto (0x1000) generator's clones on the pair go first
  (FUN_10053a00(gen, a1, a2, 1, 0)), then a clone starts when static or life (i16 @0x22) + dur >= over, owned by the
  task unless world, clone +0xd0 = dur (+1 when 0), +0xd8 bits 14..27 = ftol(over). Ops 0x03 / 0x73 only resolve;
  0x09 / 0x57 / 0x85 fast-forward their sub-scheduler (FUN_10056b20 / FUN_10056ef0); 0x1e / 0x26 / 0x27 / 0x3f run
  with DAT_1047bf14 = over (only the path drive reads it).
- Op 0x26 / 0x27 (case asm 0x1005c954..0x1005cae8, ctor FUN_1005e890, update FUN_1005e9c0 / FUN_1005eef0; 10 words):
  +4 wait, +6 duration (x speed, FUN_1005e5b0), +8 the 4cc of a type-0x3e Vtx, +0xc its handle (FUN_10052870), +0x10
  flags (bit 0 abs, bits 1..2 face (bit 1 set: no pitch), bit 3 fwd, 4..7 unused), +0x14 curve 0..4, or > 6 the 4cc
  of a type-0x19 KeyFrame (cached at +0x20), clamped to 5, +0x18 f32 yaw0. 0x26 drives actor1 (FUN_10062770), 0x27
  actor2 (FUN_100627d0). It first kills every CMoPathDriveActorTask on that actor (FUN_1005e310 / FUN_1005e0e0) and
  needs the Vtx resolved (FUN_1004e3b0) and actor vt +0x178 *(inferred: "can be driven")*; the task (0xb0 bytes,
  vtable 0x1032b9a4) is a child of the scheduler task (FUN_10074790).
- Its update: left -= ticks; while left >= 0: u = left / total (1 -> 0), fwd: 1 - u; f = the curve, or the KeyFrame;
  apply; else, if it ever ran a frame, apply(path(1.0)) (literal 1.0, whatever fwd), then it ends. Apply: with face
  and started: d = p - prev, h = sqrt(dx^2 + dz^2), yaw = wrap(yaw0 - atan2(dz, dx)), pitch = atan2(dy, h) (with face
  bit 1 set an uninitialised local in retail; no file uses it; ours keeps the pitch *(inferred)*), no turn when h <
  0.1; abs: +0xd4 = p (FUN_100a57c0); relative: +0xd4 = position + (p - prev) once started; the first turn snaps
  +0x744 / +0xe4 / +0x44, later ones set the target +0xe4 only. Curves (FUN_10055ad0): 0 u, 1 sin(u pi/2), 2 1 -
  cos(u pi/2), 3 u <= 0.5 ? 0.5 sin(u pi) : 1 - 0.5 sin(u pi), 4 (1 - cos(u pi)) / 2, 5 without a KeyFrame u.
  Forward = (cos yaw, 0, -sin yaw); the bow is +x *(inferred)*. The spline in this build: FUN_10063c30 ->
  FUN_10063b80 (lazy build), FUN_100635b0, FUN_10063a60 / FUN_10063890.
- Op 0xa9 / 0xaa (ctor FUN_1005fa20, update FUN_1005fb30; 6 words): f32 @8 / @0xc / @0x10 the target in degrees (x
  pi/180, _DAT_1032a9f4), byte @0x14 mode, i16 @6 duration; the start = vt +0x1c0. Mode 0: every frame rot = target
  into +0x44, +0xe4 and +0x744, the time never running down (it holds until its scheduler ends); else left -= ticks, k
  = left >= 0 ? 1 - left / total : 1, rot = start + (target - start) k per component (no wrap) into +0xe4 / +0x44 (the
  model eases after it), ending below 0. The barge holds mode 0 before it side-steps into a berth (seq0 at t 1040: y
  -90; seq2 / seq4 -135; seq5 90; seq6 45).
- The frame FUN_100c47f0: +0x734 = +0xd4; `fune` / `_fun`: ceil(ticks) steps of +0x744 += (+0xe4 - +0x744) / 8 (y
  wrapped); else 'init' once, then +0x744 = +0xe4; +0x34 = +0x734 unless DAT_104568fc +9, +0x103 or +0x104. Draw and
  attach matrix: RotZ, RotY, RotX post-multiplied, then the translation (FUN_10027d10 / FUN_10027cf0).
- Lifetime: a task's destructor (FUN_100747c0 -> FUN_10074ad0) unlinks it and deletes its children (FUN_10074890).
  Every backward drive in the ship files is replaced by the next op 0x27 exactly at its end, or its scheduler ends
  then (Selbina `path` 0..1800 / `pat2` at 1800; Jeuno `pts0` 0..1600; `pts2` 900..2200), so at 30 fps the u = 1.0
  snap is never reached. So: a scheduler's ops step before its drives each tick, drives die with their scheduler in
  the same tick, and a starting drive kills the actor's running drives first.
- Worked examples (2-tick frames): Selbina `seq0` (2400 ticks; `path` 0..1800 abs, face, backward, curve 2, then
  `pat2` 1800..2400 abs, forward, curve 4): t 0 (-401.468, 0, -123.873) (the staging point), t 300 (-295.153, 0,
  -116.229) yaw target / drawn -0.0980 / -0.0958, t 900 (-111.317, 0, -100.308), t 1500 (-4.737, 0, -100), t 1800
  (9.295, 0, -100), t 2400 (9.295, 0, -69.775) (the dock). Started 1500 ticks late: `path` has 300 left, `sglp` (life
  1200 + 60 < 1500) does not start, `sgcm` starts 300 ticks old, `smv0` completes inside the skip, the task waits 90
  on `sst1`. Port Jeuno `seq0` (`pts0`): t 200 (-254.825, -25.673, 356.751) yaw 0.5498 pitch +0.188, t 1600 (-68,
  10.45, 117). The pirate ship's `seq1` ends at (-150, 0, -1000), its heading unchanged.
- Draw: FUN_100c4c20 -> FUN_101844c0(record +0x5c8, +0x770): the record zeroed each frame, only the model (+0x5e0),
  the matrix (+0x608) and +0x69c set; lit as area 0 *(inferred)*; fog on; ALPHATEST GREATER 0x60 only for `_fun` /
  '_' models; CULL CCW. No distance test *(inferred: nothing writes +0x8c)*. Boarding is the door NPC's event
  (Selbina `_6ww`, Port Jeuno `_6us`..`_6uv`) and a zone change.
- Effects and sounds (the file's generators, mode 1 or 9): boats `hune` g000..g003, g03a (wake, smoke; all but g000
  auto), stopped and started by `sst0` / `sst1` / `smv0`; airships `prop` mov1..6 / sla* / slb* / stp*, `hiku`,
  `splt`, started by the sequences (main, mai1, move, quit, estp, esla, eslb, emov, slob, sloa, stop). Sounds in `se  `:
  `sggo` (a departure's start), `sgcm` (late in an arrival), `sglp` (a 1200-tick loop under way); SeSeps 8209..8211
  (boats), 8161..8163 (the Jeuno airship), 2195 (overhead); horn or engine not identified *(inferred from the names)*.
- Events (op 0x4f on the bound ship, so it starts "now"): Selbina / Mhaura 200 (wait 30, 0x4f #1, wait 2300, op 0x22
  1); Whitegate 200 / 203 (#1 / #3); Nashmau 200 (#5); the nation airships 700 / 71 / 10002 / 10000 (a camera
  scheduler on the ship, #1); Port Jeuno 10010..10013 (`sshp` on self, #1 / #3 / #5 / #7); the barge 14 / 40 / 16;
  the Manaclipper 14 / 16. Arrivals use the zone actor's event (Selbina 202). No dock zone DAT has ops 0x26 / 0x27 /
  0xa9 / 0xaa.
- LSB: stamps are phase starts (arriving: its animation and start; docked / closing: the arrival's again, no state
  change; departing: its animation and start); `place` positions are ignored once the model exists; hides by status
  Disappear; ships are alwaysRelevant; the clock is Unix time - 1009810800. Ids by zone: 236 Port Bastok 0, 240 Port
  Windurst 1, 232 Port San d'Oria 2, 249 Mhaura 3, 248 Selbina 4, 250 Kazham 5, 246 Port Jeuno 6, 101 / 107 / 115 / 120
  / 105 / 110 the overhead flights 7..12, 227 / 228 the pirates 13 / 14, 252 Norg 15, 2 Carpenters' Landing 16, 4
  Bibiki Bay 17, 32 Sea Lion's Den 18, 31 Monarch Linn 19, 50 Whitegate and 53 Nashmau 20, 54 Arrapago Reef 21. About
  140 more look-type-ship NPCs carry animation 55 (the props), most cutscene_only.
- SubKind 5 / 6 share only FUN_100c51c0(type, id) (type 0 the NPC table: < 1500 1300 + id, < 3000 50295 + id, < 3500
  96907 + id, else 98239 + id; 1 FUN_100c5260; 2 the furniture table; 3 / 4 FUN_100c5280 / FUN_100c5270). The skeleton
  model switch on +0xee: kind 2 takes the furniture table with entity +0x130 bit 21, else the NPC table; kind 6 loads
  NPC model +0x10e & 0xfff and, with a race (+0xef), goes on into the PC race path; kind 7 is no case *(not traced)*.
- Open: whether a new task first updates in the frame it is made; vt +0x178 and the default speed 1.0
  (FUN_10057270) assumed; the far plane; the lighting area; the 10-second no-skip window as coded, not observed; +0x130
  bit 21's writer.

## Actor culling: every +0xb2 reason hides the model and the plate (2026-10-29)

- Retail (below; MODLOG "Tab candidates"): an actor with +0xb2 bit 0 set is not drawn at all.
  The update queues no draw entry, the list walk FUN_10082d70 skips vt+0x288, and the queued callback re-checks.
  The reasons: no skeleton box, wholly behind the near plane, past the draw distance, not faded in, off the viewport,
  or failing FUN_1006c280's occlusion test.
- The name plate goes too: FUN_100819d0 (the plate's draw test) returns 1 only when u16 +0xb2 == 0 (and the names
  flag); our plate likewise, and none in first person (vt+0x304 with DAT_10475578).
- Ours before: only the draw distance (far_out) hid the model; the rest only kept Tab off (World::visible).
- Now:
  - the actor draw list and the refraction list drop a skinned character not in `visible`;
  - its plate goes the same way (doors by their 0.6 cube test);
  - ours is never culled by these tests;
  - actors without a skeleton (props, ships, furniture) are drawn as before.
  - The occlusion test keeps running on culled actors (their queries come from tests 1-5), so they come back when
    the scene depth behind them clears; a result is a frame or two late (retail tests every 4th frame).
- Seen live in Port Bastok: NPCs in view drawn with their names through a camera turn (Gwinar at a distance), no pop.

From the research notes:
- The draw distance test in the actor update FUN_100c63d0 (asm 0x100c7d12..0x100c7d66): when u16 +0xb2 == 0 and an env
  is loaded, D_a = FUN_1018b8f0(E, 1) (the scenery's value at any setting) against the farthest skeleton box corner's
  view depth (-min z_view, stored to +0x8c); deeper -> +0xb0 = 1, +0xb2 |= 1. Exempt (bit cleared, +0x8c = +0xbc =
  0.1): our actor (vt+0x304) while DAT_10487f80 is set *(inferred: first person)*, or a stack flag not identified.
- The draw entry is queued only when u16 +0xb2 == 0 (+0x8d0 = 0x100cbd90, +0x8d4 = self, key +0x8c8 = depth x 512 +
  +0x8ec, inserted into DAT_1047bc94 by FUN_100553c0); else +0x8d4 = 0. FUN_10082d70 calls vt+0x288 (FUN_100cbd60 ->
  FUN_100cbde0) only for u16 +0xb2 == 0 and +0x8c >= 0 (else it sets +0xb0 / +0xb2 bit 0); the queued callback
  re-checks both; FUN_100cbde0 marks the actor culled and returns when FUN_1002b5a0 yields nothing *(inferred: no
  skeleton)*.

## /sitchair: the chair under the sitter (2026-10-29)

- Ours had the seated pose and no chair. Now client/chair.rs: the chair is the sitter's second actor (id CHAIR 0x8000_0000 |
  sitter; retail entity +0xa4, kind status - 2), file 100507 + (status - 0x3f) (chairs 0..12 = statuses 0x3f..0x4b;
  13..20 have no file: no chair), for PCs only (ActIndex <= 0x6ff, no NpcPetFlag / Flags3 bit 25; FUN_1008f740).
- At the sitter's place and facing, untilted (FUN_100caf90); its motion pick 'ci1' (its `ci10` is static); its
  `init` on load (invisible 4 ticks, fade in over 86); per-axis scale (Actor::axes; FUN_100cf210): height the sitter's
  size relative to medium, facing / side 1.0, Mithra 0.90 deep, Galka 1.20 deep with its side relative.
- The sitter: the chair motion files (tag 9, ride::motion_files(pc, 4)) while seated; `chi0` once they are in (state
  0x17 -> 0x18); wep0..8 hidden while seated (again after a model rebuild). A status leaving the chair starts the
  stand-up (state 0x19): `chi2` on the sitter and the chair (it fades out after 90 ticks), the weapons shown with wep2
  hidden, the new status held 186 ticks (chair::holding beside combat::held); then the chair goes and ours sends one
  more c2s 0x113 {2, 0} (LAB_1008c376). A chair -> chair change keeps the first chair (below). Shadows: our chair a
  silhouette, others' none; no bone-0 drop for the chair.
- /sitchair (FUN_1007c390): status gate 0x50 and SendResRdy; "on" 1 / "off" 2 / a number 0..20 as mode 0; nothing while
  sitting down, "on" while seated, "off" while standing. A toggle or "off" while seated starts our stand-up and is sent as
  {2, 0} *(not retail: retail sends {0, n}; LSB 0x113_sitchair.cpp takes a toggle with another chair id as a move to
  that chair, so "/sitchair" in chair 1 put us on the stool, seen live)*. The movement stand-up's "/sitchair off" now
  goes as mode 2 (it went as a toggle of chair 0 before).
- Live (Lnxcsfix, Mithra, East Ronfaure): `!addkeyitem 2826`, /sitchair 1 (the imperial chair fades in, chi0, seated
  on it), /sitchair (chi2 on both, standing, chair gone), /sitchair 0 (the stool), /sitchair off.
- LSB facts (not patched): chair 12's key item check uses 2837, the real one is 3343; its "sitting" checks stop at
  chair 10; the toggle-with-another-id case above. Others' chairs need a second player (not seen live).
- Not done: trusts ignoring chair / sit / heal statuses in 0x00E (asm 0x1009c148).

From the research notes:
- c2s 0x113 (size 0xc): u32 mode @4, u32 chair @8. LSB sets status 63 + n (the same status again stands) and wants
  key item 63 + n + 0xACA for chairs > 0.
- Chair status predicate FUN_10095790 (0x3f..0x53; actor side FUN_10084330). Kind = DAT_1035b3ec[applied status]
  (asm 0x10090cef), predicate vtable +0x36c = FUN_10082860 (0x3d..0x51). File: FUN_100d2f60's +0x36c branch,
  FUN_100c51c0(3, kind - 0x3d) -> FUN_100c5280 = n + 0x1889b, a self-contained model (FUN_100d0d70). A sitter race
  9..0x1c only logs an error and goes on.
- Chair files (all 13 alike): skeleton `chai` (3 bones, the root turned 90 degrees about Y, bone 2 at 0.507 up), one
  mesh, motions `idl0` / `ci10` (2 frames, no tracks: it never animates), schedulers `init` / `chi2`, info 0x45
  `00 00 00 ff ff ff 64 64 64 64 64 5a 87 78 ff ff` (leg mode 0: no ground tilt), a type-1 `sit_` chunk; no sounds,
  no generators.
- FUN_1008f740's first pass for an entity (+0x120 bit 9 clear) applies +0x16c directly, so a player already seated
  when it comes into range starts in the chair status. The chair is made (asm 0x10090ca9..0x10090d13) when the
  applied status is a chair, there is no second actor (+0x120 bit 10) and the sitter's model is loaded
  (FUN_100d12d0); gate FUN_1008e130 (ActIndex <= 0x6ff), +0x12c bit 30 (NpcPetFlag) and bit 31 (u32 @0x28 bit 25)
  clear; passing: FUN_100d2bc0(4), +0x120 bits 11..12 = 2 (chair type). A failed gate still builds an actor with a
  leftover kind and no type bits, deleted next frame *(inferred: it draws nothing)*. FUN_100c59b0 links the pair
  through +0x768; FUN_100c5d60 resets the per-axis scales +0x758 / +0x75c / +0x760 to -1.
- Deletion FUN_10092870 (also from FUN_10092900: despawn, zone-out, model rebuild): type 2 -> FUN_100d44b0(9) drops
  the tag-9 motion files; the chair deleted, both links and +0x400 cleared.
- FUN_100d0d70 -> FUN_100d0fc0: kinds 0x25..0x34 (vt +0x378, the Indi auras) and chairs (vt +0x36c) run their
  `init` (vtable +0x298 on themselves). Chair `init` (length 90): op 0x29 colour 0 at once (advance 4), op 0x29 to
  0x80808080 over 86. The chair's `chi2` (length 168): op 0x01 wait 90, op 0x29 to 0x00808080 over 78.
- The sitter's chair motion files (FUN_100d2bc0(4), tag 9, the riding tables' slot 4; skipped for entity type +0xee
  2): Hume M / F 38607 / 38703, Elvaan M / F 38799 / 38895, Taru 38991, Mithra 39087, Galka 39183 (motions
  `ci00`..`ci21`, schedulers `chi0`..`chi2`); the skirt files (`ci02 ci12 ci22`) 32 and 64 past each.
- Names: FUN_1008a160's base +0x1a0 = 'ci1 '; FUN_1008a1a0 in a chair status sets the stand bases +0x1a4 / +0x1a8 /
  +0x1ac to 'ci1 ' when the gate passes, else 'si1 '. FUN_100c8bb0 picks 'ci1 ' (no gate) unless DAT_104568fc +9 is
  set and actor +0x79c (vt +0x200) clear *(inferred: an event pose flag)*.
- The machine (FUN_1008b460, state entity +0x1bc; FUN_1008e9a0 runs it each frame and keeps +0x170 while it returns
  0; it returns 0 at the top while the busy hold +0x11c is set):
  - state 0 with a chair applied: -> 0x17; ActIndex <= 0x6ff hides byte 0 of wep0..8 (FUN_100d60c0(0)).
  - 0x17: once FUN_100d12d0 (the chair files in): FUN_1008a1a0, then FUN_1008c450(0, gate failed) from
    "chi0sit0chi2sit2" (`chi0`, else `sit0`) -> 0x18.
  - 0x18: while the server status is a chair, return 1. A chair -> chair change is applied but the chair actor stays
    the first one: the type check tests only "a chair". Else -> 0x19 (zoning, FUN_10087060 = DAT_10487e48
    *(inferred)*: straight to the stand-up).
  - 0x19 (LAB_1008c2b5): `chi2` / `sit2` on the sitter; gate passed: `chi2` on a linked chair, FUN_100d5ef0(0) shows
    wep0..8, FUN_100d60e0(2, 0) hides wep2 -> 0x1a.
  - 0x1a (held 186 ticks by `chi2`'s op 0x1f): applied no longer a chair -> state 0; still a chair -> LAB_1008c376,
    return 1. LAB_1008c376 runs "/sitchair off" (0x1035bb04) for our entity.
- Sitter schedulers (38607): `chi0` (312): op 0x1f busy hold d 230, 0x07 no reactions 230, 0x2e move lock 230, 0xb5
  no blink 200, op 0x05 `ci0?` 200, then `ci1?` 112. `chi2` (186): ops 0x1f / 0x2e / 0x07 d 186, op 0x05 `ci2?`
  186. `chi1` (`ci1?` 112) is named by no code.
- /sitchair's mode is FUN_10079170 ("on" 1, "off" 2, else 0 with chair = atoi, 0 outside 0..20; on / off send
  chair 0); mode 0 or 2 while seated in state 0x18 sets 0x19 locally and sends; in 0x19 / 0x1a only mode 2 is sent.
  In 0x19 with the server still seated LAB_1008c376 re-runs "/sitchair off" every frame until the status arrives
  *(the send queue may merge them; not traced)*; ours sends once. The movement stand-up is FUN_10157fa0 (config
  0x46).
- Placement (FUN_100c63d0 -> FUN_100caf90 each frame): the sitter's drawn base +0x5fc (before any +0x60c offset),
  rotation +0x61c, floor and lighting state (five 0x68-byte light blocks at +0x388), event scale (vt +0x204 ->
  +0x208) and +0xb2 bit 4 (the layout-mode hide) are copied to the chair; nothing is written to the sitter. The chair
  runs its motion pick (FUN_100c83c0, 'ci1 '); the sitter's motion switches are not pushed to it.
- Scale (FUN_100cf210, asm 0x100cf599..0x100cf615): +0x754 = S.info[10 + GraphSize] / S.info[11] (S the sitter);
  k = FUN_10022170(race): Mithra 0, Galka 2, else none; +0x758 = chair.info[11 + k] / 100, +0x760 = chair.info[10 +
  k] / 100, 1.0 without k. Both bytes are read signed (MOVSX), so Galka's info[12] 0x87 is -1.21 and its side falls
  back to the relative size *(read from asm, not seen; looks like a retail bug)*. Draw (FUN_100cbde0 asm
  0x100cc6b4..0x100cc7f5): an event scale >= 0 wins on every axis, else each axis when >= 0, else +0x754; +0x75c is
  never set for a chair.
- A model made while seated hides wep0..8 by FUN_1008c480 instead of its `init`.
- The open trust item: an 0x00E entity with u8 @0x28 bit 0 (TrustFlag) ignores server statuses 0x21, 0x2f and
  0x3f..0x53 (+0x16c not written; asm 0x1009c148..0x1009c16d).
- Event binding (FUN_100bcdd0, FUN_100bd1a0): a bound PC-type entity (+0xee 0 / 2 / 6 / 7) gets event status 0 even
  seated; only +0xee 1 keeps 0x2f / chairs / 0x30 *(so a cutscene stands a seated PC up; not traced further)*. A
  model-id / costume switch (FUN_10095e90) waits while seated.
- *Inferred*: whether retail's other hides (+0xb2 bits 1 / 5) reach the chair (only bit 4 is copied); +0x12c bit
  31's meaning (LSB leaves Flags3 bit 25 unknown).

## A status motion the model lacks: what plays goes on (2026-10-30)
- User report: in the Altar Room (152) Verena (event 0x2710, model 79) and Hooknox (event 0x2e, model 85) glided
  across the floor. Their opening moves are fast (op 0x32 set_speed #23 / #40: 2.3 / 4.0 u/s, ratio 0.58 / 1.0 against
  0.8 x +0x16c 5.0), so FUN_100c6b70 picks the run (`run?`, model +0x7d0, set by FUN_100c3d20 for every NPC), and
  neither model has one. Ours fell back to the idle (frames_of's chain), so the body moved in its standing pose.
- FUN_100c6380: FUN_100cb8e0 fails for a motion the model lacks; +0x1f6 (the status motion playing) and its rate stay,
  so what plays goes on (only "id1 " -> "idl " and "df1 " -> "dft0" are tried in its place). The ratio eases in
  (x 0.25 a tick), so these bodies start in the walk below 1/2 and keep walking at that rate through the run.
- Ours now keeps the current motion (and rate) when the status pick is missing from the model. Live (Lnxcsfix, !cs 46
  and !cs 10000 in the Altar Room): Hooknox idl -> wlk at ratio 0.25 and walks to his stop; Verena idl -> wlk at
  0.14, then sits. Event-bound actors now log their motion changes at info (target motion_event), as ours do.

## Motion loops: the frame count is the keys less one (2026-10-31)

- User report: running motions jerk very slightly at the point where they loop, "almost like it's missing a single
  frame" (the right elbow from behind, the feet looking down).
- The motion chunk (0x2B) header is u8 version, u8 converted, u16 tracks, u16 keys, f32 speed; each keyed channel
  holds `keys` floats (the blocks sit exactly `keys` apart). In the run and walk cycles the last key repeats the
  first (Hume, Mithra and Tarutaru race files: |last - first| = 0).
- FUN_10018900, the motion resource's loader ("Mo2 Version Error"), decrements the count at +0x34 by one while the
  converted byte (+0x31) is 0, then sets that byte: every motion chunk checked (3,776) has it 0. The player
  (FUN_10019ab0) wraps the frame at that count (or a positive override at +0x38; the start paths seen pass 0), and
  the key fetch (FUN_10018d00) reads keys floor(f) and floor(f) + 1 with no clamp. So a cycle of n keys loops over
  n - 1 intervals, its last one running into the closing key.
- Ours kept the key count as the frame count and wrapped at it, clamping to the last key: the closing key (equal to
  key 0) held for one whole interval at every loop, 4 ticks (67 ms) of a still pose per run cycle at rate 1.
- Now dat::character::parse_animation stores the frame count as the game does (keys - 1 while the converted byte is
  0) and still reads `keys` floats per channel; motion::loop_frame wraps at it without a clamp; one-shots end and
  hold at frame `frames` (the last key); motion lengths (frames / (speed x 0.5)) are one frame shorter, as retail's.
  Test motion::loop_tests::run_cycle_has_no_hitch (Mithra run0: every 60 Hz step moves the pose; it fails on the
  old wrap with "held pose at frame 12").

## Scheduler children and motions on the actor a doll stands for (2026-11-01)

- Cases 3 / 0x73 (all.c 64862..64891) start the child on FUN_100617c0 / FUN_10061820 (all.c 72892): actor1 / actor2
  walked through CXiDollActor to the actor it stands for. Cases 5 and 0x28 act on FUN_100617c0's actor too. Ours
  passed the doll on, and 0x05 / 0x28 took `t.a1.id()`, None for a doll, so no motion played. Event files: 37 calls
  (31 with actor1 a doll); battle effect files 1,140 calls in 954 files, 68 0x05 and 53 0x28 with actor1 a doll. Now
  Effects::doll_of on those.

## Motion scale and the root turn (2026-11-01)

- Found on the CoP opening (zone 184 event 0x25): Bahamut (model 1473, file 2773, skeleton `baha`) flies by `hou0`
  in motion file 32603 (DAT 499): op 0x05 `ba0?` for 378 ticks, then `ba1?` for 95 with a 30-tick blend. `ba00`
  (190 keys) keys bone 1 at scale 0.5 on every key and moves it about 22 units along its flight; we ignored scale,
  so he was drawn twice his size around the camera paths x000..x003. Retail frames (the user's recording, 4:08..4:24)
  match ours shot for shot with scale applied.
- Bone records (FUN_10018d00 writes 10 channels per bone into 13-float records at DAT_1044c718, stride 0x34): quat
  @0, translation @0x10, local scale @0x1c, accumulated scale @0x28. Every record starts as identity, zero,
  (1, 1, 1) (DAT_10345f04); region blends lerp translation and scale (FUN_10026870) as well as the rotation.
- FUN_10033800: rotation = motion x rest (FUN_10031d30, Hamilton product, the same order as ours), translation =
  rest + motion; bone 0's translation then goes through D3DX RotationY(0x4096cbe4 = 3 pi / 2) as a row vector:
  (x, y, z) -> (-z, y, x). Asm 100338e6..10033918.
- FUN_100339b0 pass 0: accumulated scale S(0) = s(0), S(i) = S(parent) x s(i) per axis; bone i's matrix = rotation
  with translation t(i) x S(parent) per axis, times the parent's matrix (no scale in it yet). Pass 2 (called last
  by FUN_10029320): matrix(i) = Scaling(S(i)) x matrix(i), so vertices and attach points scale in the bone's
  frame. Column form: T(i) = T(p) + Q(p) (S(p) x t(i)), Q(i) = Q(p) q(i), vertex = Q(i) (S(i) x v) + T(i).
- How common: a scan of every DAT (scratch cop/scalescan.py) finds 467,935 tracks with a scale other than 1 in 130,895
  motions, 143,090 of them uneven per axis, and some at 0 on an axis (`wz70` bone 31: (1, 0, 0)), so scale is a
  general mechanism, not a special case.
- Ours: dat::character::BoneXf (q, t, s; `at(off)` for points), pose() and skin(); render/anim.rs poses with scale
  (scratch 6 vec4 per bone, track words 14..19); the pose region is 3 vec4 per bone (quat, translation, scale;
  render/mod.rs POSE_PER_BONE), read by vs_skinned / the shine wrap (zone.wgsl) and render/points.rs. Attach
  frames (FxActors::frame) take the scale too. Normals turn only (our shader normalises them) *(inf: retail's fixed
  function lighting may see a scaled normal)*.
- Op 0x5b with name bytes 00 fe fe fe (npc137's first thread in 184): retail passes any name but 0 / 'xxxx' to
  SetAction; no motion of that name exists in DAT 499, so nothing plays in either client.

## Drawn weapons ride the grips (FUN_100339b0 pass 1), and event maps close at the event's end (2026-11-01)

- User report: Nine (Mithra THF/NIN, daggers main 430 / sub 379) dropped her weapons running while engaged. Her
  daggers are skinned to bones 97 / 99, children of the carry bones 96 / 98 (rest on the ground: (0, 0.993, 0.061)
  under bone 2). The engaged `btl1` keys 96 / 98 into the hands, but `run1` of her battle file 47223 keys them at
  identity, so they fell to the ground. Not new: the build before the scale change renders the same.
- FUN_10029320 (asm 10029320..1002943f): drawn = vtable +0x320 != 0 (or the +0x328 overrides, not in ours). The
  +0x878 block (vtable +0x3d8): byte 6 = +0x87e main info[6], byte 0x10 = +0x888 sub info[6] (FUN_100ceae0 cases 6 / 7
  copy 0x45 chunk byte 6 of each weapon's part file). Pairs (FUN_10029b90: a point's bone, 0 past 0x7f):
  carry bone(point main info[6]) <- grip bone(point 127); carry bone(point sub info[6]) <- grip bone(point 126);
  a grip bone 0 means no pair.
- FUN_100339b0 pass 0 with the pairs: the grip's local scale x= the carry's local scale; the carry's flag (DAT_1044c310)
  cleared, so its descendants are skipped (the carry itself is computed). Pass 1 (asm 10033ab3..10033b9b): matrix
  [carry] = matrix[grip] (FUN_10026bc0), then every bone still flagged 0 is chained from its parent in order. Pass 2
  scales all as before (the carry keeps its accumulated scale).
- Ours: Character::grips (dat/character.rs load_character), pose_held (CPU), job words 29 / 30 (carry | grip << 16)
  and the compute pass's pass 1 (render/anim.rs chain / emit), used while Actor::drawn (state 2 after "in N" until
  the sheathe). Nine: carry 96 on grip 78, 98 on grip 63; run1 frame 4 the carries at 1.01 / 0.92 high instead of
  -0.05 (test drawn_weapons_ride_the_grips, CPU and GPU). char-shot --held renders it.
- Event maps: the ship's route map (zone 220 event 0x400: 0x89, a message, 0x8a, end) was left up after an Escape
  aborted the event before its message opened, and a mode-1 map ignores Escape, so nothing could close it. FUN_100ac9c0
  (the event's end) closes an open event map (DAT_10476cde != 0: FUN_101f14c0(1)); ours only forgot map_open. Now
  the end pushes Cmd::CloseEvent.

## Airships: a server pose held until the path lets go (2026-11-02)

- User report: Port Jeuno's airships stood off their berth (doors misaligned, the deck edge over the pier) until they
  snapped in about 2 minutes after docking, just before leaving. 487af5f applied a ship's position update only when
  it came with no path drive running. LSB sends the dock pose as the docked phase begins: 26 s into the San d'Oria,
  Bastok and Windurst arrivals (file 31010 `pts0` / `ptt0` / `ptu0` end at 1600 ticks = 26.7 s) and 45 s into
  Kazham's (`ptv0`, 2700 ticks = 45.0 s). Each came while the path still ran, was passed over, and the next update
  came only with the closing phase.
- Decompile: FUN_100c47f0 (the model actor's frame) starts with FUN_100a57f0. Its FUN_10086e90 sets +0xc4 = +0x34
  every frame, and with +0x88 bit 0 clear +0xe4 = +0x44, so an undriven model actor holds its pose there.
  FUN_100c4050 (XiModelActor's set-rotation: +0x744, +0x44, entity +0x34 and FUN_100929a0) is called only from
  FUN_101cdf50 (Mog House layout quarter turns). The pushes FUN_10092c20 / FUN_100929d0 / FUN_10092b20 skip kind 5.
  So the call that puts a server pose on a ship is still not found *(inf)*.
- Ours *(inf)*: an update that comes mid-drive is held (ModelActor::held) and applied once Effects::driving is false.
  Mhaura's ferry now turns as `pat1` ends (40 s) instead of at the 41 s update, which looks the same.
- Checked against every LSB transport (ship ids from npcs.yaml door_id, drive ends from the files): each departure
  path ends after its hide (Port Jeuno 36.7 / 49 s vs 33 / 46 s; Bastok 40 vs 37; Windurst 33.3 vs 29; San d'Oria
  38.3 vs 35; Kazham 41.7 vs 38; Mhaura / Selbina 40 vs 38; Whitegate / Nashmau 40 vs 37; manaclipper 45 / 53.3 vs
  41 / 49), so a held staging pose lands while the ship is hidden. The barge's held moves go to its hidden place
  (0, 100, 0), and the pirate ship's paths end on LSB's (30, 0, 0) and (150, 0, -1000), so only its heading turns
  (about 0.06). The airship arrivals in Port Bastok (30 vs 29 s), Port San d'Oria (25 vs 23), Port Windurst (41.7 vs
  40) and Kazham (41.7 vs 40) were passed over the same way.
- Live (Lnxcsfix at the San d'Oria berth): Kazham's docked update came at 44.4 s and was applied at 45.0 s (yaw
  1.665 -> 1.571 at (-4, 10.45, 117)); San d'Oria's came at 25.6 s and was applied at 26.4 s (1.493 -> 1.571 at
  (-68, 10.45, 117)). Seen fixed by the user.

## Riding: a dismount while autorunning (2026-11-03)

- FUN_1008b460 going to state 0xf (the ride ended) calls FUN_100a6070(0) for our actor when +0xee is not 3 / 4 / 5
  (read as the status, inferred): autorun (DAT_10487f81) and /follow end, "Follow canceled." when one ran. State 0xf
  then waits for the stand (FUN_100d65b0(0)) as before. Ours skipped the FUN_100a6070 call, so with autorun or /follow
  the stand never came and the dismount waited until the player stopped them. A held key: see below.
- Live (Lnxcsfix, West Ronfaure, chocobo): /dismount while autorunning played `coff` 0.57 s after the command
  (standing: 0.44 s); before, only when autorun was switched off. A mount took 0.53 s running and 0.82 s standing
  (the next 400 ms datagram and the server's update); the first mount of a session waits for the chocobo's model
  (retail's state 0xe hides only a mount's rider, cVar7, so a chocobo's rider shows without the bird meanwhile).
- A held key (2026-11-14): FUN_1008b3a0, the local walk's gate (FUN_100964f0 in FUN_100a6240), refuses the walk in
  ride states 0xf and 0x10 too (also 1, 2, 4..8, 0x14..0x1a), so the bird stops, the stand plays and `coff` follows
  with the key still down; the walk resumes when `coff` ends. Ours: ride::dismounting (Phase::Stopping / Leaving)
  joins the walk lock, not behind the move_lock option. Live (Lnxcsfix, chocobo, W held): `coff` 0.21 s after
  /dismount, the run on foot right after it.

## The bump needs the load fade finished, and has no event test (2026-11-03)

**+0x59c is the actor's load fade.** It starts at 0, rises by frame ticks x 1/32 to 1.0 while the model object
reports ready, and falls by ticks x 1/16 to 0 once the actor is going away (vt+0x36c). The draw multiplies by it, and
`FUN_100a8898`'s bump test requires **+0x59c >= 1.0**: an actor is solid only once it has faded in, about half a
second after its files land, not while it fades in or out. Ours is `Actor::appear`, which the bump now checks.

**The bump itself has no event test.** `FUN_100a8770` is called from the player's move step `FUN_100a6240` after
the delta is built, and reads no event state; its gates are the GM level, the per-actor eligibility and the fade
above. What stops it during an event is the move step itself, which returns before any movement when `FUN_100964f0`
("can move") is false — no player, entity +0x12c bit 5, the talk watch, statuses 0 / 2 / 7 / 10 / 0x1c in the icon
list, the zone-in not finished, fishing, and so on. The forced-follow path at the top of that function moves the
player without the bump, and a script-driven walk never goes through it at all.

Our `!in_event` gate on the bump call stands in for that early return, since our movement is already blocked in the
same situations. Not built: the leaving half of the fade (ticks x 1/16 down), which needs a despawn state our client
does not keep - actors are dropped when they go.

## Cloth: wind gusts and the cloth simulation (2026-11-03)

- Retail's cloth is a particle simulation, not a sway (all from the DLL, FFXiMain 30261006_0). A 0x2A mesh with flags
  & 0x7f == 1 is the cloth class (FUN_10029f70; fix-up FUN_10022470 converts the offsets only). Its header after the
  vertex block: pins u16 @0x2a / @0x2c (the first pins of the one-bone / two-bone vertex blocks follow the skin, the
  rest are free particles), edges @0x2e (u32 words; u16 words @0x32 in all, group 1 @0x34, group 2 @0x36; 8 bytes an
  edge: u16 a, u16 b, f32 rest, bit 0x8000 = that end stays put), stiffness k1 / k2 f32 @0x38 / @0x3c, damping
  @0x40, gravity @0x44, inertia @0x48, sphere indices @0x4c (u32 words, u16 count @0x50). One particle a vertex in
  file order; mirrored cloth draws nothing (FUN_10023010; no retail cloth chunk is mirrored). 36 cloth chunks in 27
  files, all whole-model files with their skeleton (no PC gear): e.g. 2114 (ROM/7/95, skeleton "flag", 4 bones),
  1367 (ROM/3/41, "e_de": hf_b 50 + 22 particles, 10 + 6 pinned, k 0.68, damping 0.85, gravity 0.10, inertia 0.05,
  8 spheres), 1571 ("giga"), 53005 ("teo-", 119 bones, six cloth meshes).
- The step (FUN_10023290, from the cloth draw 0x10025030 -> FUN_100224d0): the instance's first step snaps every
  particle to the skin (reset byte +0x3c, set only by the constructor FUN_10025010). Later: pinned particles = the
  skin (world bone matrices), free ones cur += (0.75 - inertia) x move, prev += 0.75 x move (model +0x34 = the actor's
  world move this frame, 0 under 0.01, FUN_100c63d0). FUN_10023700: vel = (cur - prev) x damping, prev = cur, cur +=
  vel, cur.y += gravity x 0.1; unless actor byte +0x17c, w = normal + wind (if |w|^2 < 0.01, wind - normal), cur +=
  w x strength x 0.1. Then 4 passes over group 1 (k1) then group 2 (k2): d = B - A, if |d| > 1e-4, d x= (rest - |d|)
  k / |d|, A -= d, B += d (free ends only). Then FUN_10023bd0: each edge takes the last of the mesh's spheres whose
  centre (skeleton sphere {s16 bone, f32 radius, offset}: 64 slots of 0x12 bytes at the end of the point table
  + 0x6c, FUN_10035290, unused ones 0xCD fill; checked on the files above) is within |a - c|^2 <= 1.5 r^2 of its first particle; each sphere sweeps from last step's centre in
  steps of r against its edges both ways (FUN_10024020 / FUN_10024410), pushing the outside particles out. Last,
  normals (FUN_10024900): (0, 1, 0) plus every triangle's cross(v2 - v0, v1 - v0), colour-only lists and strips too,
  normalised; the wind uses the last step's. Particles are world positions (the bone matrices carry the actor's
  world transform), so the wind blows along world -x.
- Wind (DAT_1065cb04, FUN_10187050): direction (-1, 0, 0) for good, strength +0x134, gust base +0x138 = 4, spread
  +0x13c = 10. FUN_10188a50 every frame, in play too: timer -= frame ticks; below 0 the state flips and timer =
  rand() % 60 (x 1.2 when gusting); gusting strength = (rand() % spread + base) x 0.0025 each frame, calm -0.01 a
  frame down to 0.
- Op 0x97 (FUN_100ba0c0, `97 AA AA BB BB`): base = val@1, spread = val@3; the first in an event saves the old pair
  (FUN_100ba040), the event's end puts it back (FUN_100ae3f0 -> FUN_100ba080); the event's start (FUN_100aed00)
  clears the saved flag without restoring. Retail divides by the spread: 0 would crash it (ours treats it as 1).
- An unused sphere slot (0xCD fill: bone -12851, radius -4.3e8) makes retail read a bone matrix from before the
  table, so whether it takes edges in the 1.5 r^2 test depends on that memory. 1367 lists slot 1 last: if it took
  every edge the cape would never collide and sinks into the robe; ours skips unused slots, and the cape drapes over
  the king's back. An index past the 64 slots (1373 lists 16184) is skipped too.
- Actor +0x17c (no wind): FUN_100a4ed0 sets it from the ground hit at the actor's build and ground re-probes: the
  floor's MZB object flags bit 2 (map collision +0x34150 = (flags >> 2) & 1), the "covered" bit that also stops
  weather. Ours checks the floor under the actor at each step.
- Off screen (the frustum test fails) every particle just moves with the actor (FUN_100231f0). Other actors' steps
  skip frames by the animation frame-skip option (config 64, DAT_10457460); ours never skips.
- Ours: client/cloth.rs. Retail steps once a frame at its 30 fps with no time step; ours steps cloth and gusts on a
  30 Hz clock (at most one step a frame), and between steps the particles ride along with the actor. The CPU poses
  the bones for the step (character::pose, without the head look); pinned vertices still draw GPU-skinned, free ones
  from the simulation. The particles go to the GPU after the bones in the actor's pose region (two vec4s each, model
  space; SkinVertex.cloth points at them; up to 1024 an actor), and all cloth vertices now take the simulation's
  normals (before, cloth had none). A sphere's first sweep starts at its current centre: retail's last-centre
  buffer (instance +0x48) comes from the pool allocator (FUN_10028930) uncleared, so its first sweep starts from
  leftover memory.
- `vana-client cloth-shot --file 2114 --out-dir DIR` prints a model file's cloth headers and its skeleton's spheres,
  then draws it standing in stock and 0x97-sized gusts and walking. Checked on 2114, 1366, 1367, 1373, 1571, 1688,
  51795 and 53005 (banners and capes hang down and flutter, nothing blows up). Model id = file - 1300 below file
  2800, 1500 + (file - 51795) from 51795: in game `!costume 814` (flag), 1500 (banner), 67 (King Destin), 2710
  (Teodor), 271 (Gigas), 388 (Leshy, also mobs on Nyzul Isle).

## Costume: the trade and command refusal (2026-11-03)

Checked in Steven's unpacked FFXiMain.dll (sha256 8097dbf8..., 2026-11-03); notes in
`docs/re/notes/2026-11-03-modlog-gaps-batch1.md` §7, `-batch3.md` §1 and `-batch4.md` §1 / §4.
- s2c 0x037 @0x44 (u16) is our costume id (an NPC model id). A new id sets actor +0x120 bit 4 (pending,
  FUN_1008cce0). Once a frame FUN_10095e90 puts a pending costume on (bit 5) unless the actor is bound to the event
  (+0x120 bit 7), or takes it off for id 0. While on, statuses 2, 3, 5, 6, 7, 0x21, 0x26..0x2c, 0x2f, 0x30,
  0x32..0x35, 0x38..0x53 and 0x55 take it off and leave it pending again; they never stop it going on.
- FUN_101cc0d0's mask 0x40 refuses with group 7 line 0xb1 while bit 5 is on, checked after 0x04 and before 0x08.
- Ours: `client/costume.rs` keeps the id and the two bits for our character; `gate_line` checks 0x40 in that
  place (trade, the storage moogles' gate 0x44, every command passing 0x40). "Bound" is our character among the running
  event's bound actors. Reset at zone-in. The costume model itself is not drawn.

## Costumes: drawn as the NPC model, ours and other players' (2026-11-03)

- Retail (docs/re/notes/2026-11-03-modlog-gaps-batch4.md §4, 2026-11-03-modlog-gaps-batch5-build.md §6): FUN_10095e90
  runs for every actor. Another character's costume comes from s2c 0x00D u16 @0x30 (ours from 0x037 @0x44). When it
  goes on the model is freed and reloaded as FUN_100d2f60 case 2: FUN_100c51c0(0, +0x166), the NPC model table, the
  whole body. It comes off with id 0, while bound to an event, or in one of the listed statuses; then the look is
  rebuilt.
- Ours had the state for us only (the refusal, PR #136). Now `costume::step_all` steps ours and every other character's
  (`World::costumes`) each frame. A costume going on keeps the actor's look aside (`World::costume_base`) and loads
  `Source::Npc(Model(id))`; looks that arrive meanwhile are kept aside too; coming off loads the look kept. Costumes
  reset with the actor table at zone-in.
- *(inf, as retail)* In one of the statuses that take a costume off it goes back on the next frame, so it flips each
  frame while the status lasts; models are cached, so this only swaps them.
- Not done: +0x130 bit 21 (the Mog House furniture-item actor's type-2 table).

## Faded actors: drawn offscreen, blended as one quad (2026-11-03)

- Retail (docs/re/notes/2026-11-03-modlog-gaps-batch3.md §4): a translucent actor (draw alpha < 1) is drawn opaque,
  alpha-tested and with z written, into a helper target cleared to 0 (FUN_1002b6e0 with FUN_1001d240), then that
  target goes over the scene as one viewport quad, SRCALPHA / INVSRCALPHA, z off, point sampled, at the actor's alpha
  (FUN_1001d3b0). So a faded model never shows its back faces or overlapping parts through itself. Translucent
  actors are drawn back to front (DAT_1047bc94).
- Ours blended each triangle in the main pass. Now `ZoneRenderer::render` leaves GPU-skinned actors with alpha < 1 out
  of its pass and `render_faded` draws them farthest first: an offscreen pass (`skin_solid_pipeline`, `fs_actor_solid`:
  the actor's colour at alpha 1, its shine too) on the scene depth, then the composite (`faded_pipeline`, `vs_faded` /
  `fs_faded`: the texel, alpha = target alpha x fade). `prepare_faded` makes the target at the scene size each frame;
  callers that don't (the select screen, shot tools) keep the old blend. At most 64 a frame; more fall back.
- *(inf)* The target's alpha where drawn is taken as 1 (retail's MODULATE4X saturates above the 0x45 alpha test).
- Not done: CPU-posed actors (no skeleton on the GPU path) still blend per triangle; the DAT_104566e8+0x18 second-target
  path and the +0x9c effects are not traced. `flash-shot` writes faded_40.png for a live look. Test zone_pipes_build.
- Ours (2026-11-04): both passes run only inside the actor's rect, its skeleton box's screen rect as the culling
  computes it (`box_on_screen`, `ActorGpu::screen`) grown by a quarter of its size and 8 px; without one the whole
  target. The offscreen target is no longer cleared whole: the composite reads only the rect, so a zero-fill draw
  (`fs_faded_clear`) under the same scissor clears that part. Retail's full-viewport clear and blend per actor cost
  dozens of full-screen passes a frame for a crowd fading in at 1440p and up. Test faded_rect_grows_and_clamps; seen
  live: Lnxcsfix under Invisible draws whole and faded.

- Ours (2026-11-12): the world composites its faded actors among the effects, not right after the opaque actors.
  Their offscreen pass writes the scene depth (the actor hides its back parts), so anything drawn after it
  behind the actor failed the depth test: effects, refracting actors and ground shadows behind a faded character
  vanished and only the scenery showed through (user's report: a trust standing behind the camera in Qufim).
  Retail's translucent actors go through the sorted transparent list (DAT_1047bc94) with the effects. Ours:
  `ZoneRenderer::defer_faded` leaves them out of the zone render; `faded_pending` gives them with their sort keys (view
  depth, as the elements' `bias - z` and the trails'); `EffectsGpu::draw_with_breaks` walks the elements back to
  front and, before the first element nearer than each actor, ends its pass, composites that actor
  (`render_faded_one`) and goes on; the ones nearer than every element follow. Effects behind a faded actor show
  through it and effects in front stay over it. Test breaks_interleave_by_depth. The op 0x10 crossfade snapshot and
  the select / shot tools still draw them at once. The refracting actors (ops 0x48 / 0x49) are in the same walk:
  `draw_scene` only lists them, `draw_effects` sorts faded and refracting actors together by `ActorGpu::sort_key`
  and draws each at its break (`render_refraction_at`, its uniform slot), so a refracting actor in front of a
  faded one is drawn after it, and its scene copy holds the effects behind it.

## GroundFlag and HackMove stop the ground snap and tilt (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch6.md item 14): the two unknown bits are LSB's
  server flags.
  - +0x120 bit 20 GroundFlag: s2c 0x00D / 0x00E u32 @0x18 bit 15, s2c 0x037 u32 @0x28 bit 2, at zone-in char
    +0x40dac bit 13, and a locally made actor sets it.
  - +0x128 bit 14 HackMove: s2c 0x00D u32 @0x20 bit 27, s2c 0x037 u32 @0x2c bit 12, at zone-in char +0x40de4 bit 0.
  - FUN_10084640 is HackMove | +0x120 bit 21 | GroundFlag. When it holds, the model gets no ground tilt
    (FUN_100cbde0), and the event snaps (ops 0x36 / 0x37 / 0xba and the walks) leave the height alone.
- Ours: net.rs parses no_snap on the entity (0x00D / 0x00E) and on our plate (0x037). client/event.rs's ground
  hook returns None for such an actor, so every event snap site skips it, and client/mod.rs skips the ground tilt.
- Not built: the zone-in sources (char +0x40dac bit 13 / +0x40de4 bit 0) are not mapped to 0x00A fields. LSB sends
  0x00D / 0x037 right after zone-in, so the flags arrive a frame or two later.

## 0x5b / 0x66: a cached motion file costs one call (2026-11-03)

`FUN_100b5210(kind, yield_after, with_speed)` (op 0x5b -> kind 0, op 0x66 -> kind 1) does the request and the test in
one pass:

1. Both actors are checked against their server ids and need +0x120 bits 9 and 7; otherwise the op skips.
2. If the per-kind "requested" flag (body [+0x260] + 0x160 + kind) is 0, the file is requested on actor 1's drawobj
   and the flag is set to 1 — **and the same call carries on**.
3. `FUN_100d12d0(drawobj)`, "all of the model's files are in", decides: false yields without advancing, and the next
   frame re-runs only this test, so no second request goes out.
4. True starts the scheduler (drawobj vt+0x298), clears the flag, advances and yields once.

So a resident file costs one call, not two; an uncached one costs 1 + the load frames, and the wait is on the model's
whole file set rather than the one file. Ours kept the op waiting a frame even for a file already in
`MotionFiles`, because `Busy::MotionLoad` only asked whether the actor had a pending motion. It now asks whether that
pending motion's files are still loading, which is the same test in the same call. The thread's state byte is the
requested flag, so a waiting op still does not re-request.
- Ours: because the VM can run two ticks in one drawn frame (30 fps) and an actor has one pending-motion slot, the
  ready test (Busy::MotionLoad) also starts the motion at once (actmotion::start_pending), as retail's call does,
  rather than leaving it for actmotion::update after the VM, where a second 0x5b / 0x66 could replace it.

## Motions: a new one starts at the old one's phase (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch5.md item 9; MODLOG's FUN_10019ed0 is an older
  build, this build's enqueue is FUN_1001ad00): when a motion is queued into a region that already holds one, its
  start frame is not 0. With lengths in frames / speed:
  - k = 1 / oldLength, pos = (old entry's current position) x k x newLength + k x newLength x newSpeed x 0.5 x rate
    x blend, taken modulo newLength;
  - start frame = newSpeed x pos.
  Then the old entry starts its fade-out. So a walk becoming a run (or idle becoming walk) picks up at the same
  fraction of the cycle, pushed on by half the blend, and the feet stay in step.
- Ours: client/mod.rs sets Actor::ticks from the previous motion's clock by that formula instead of 0 (our tick is
  twice retail's frames / speed unit: a frame is ticks x speed x 0.5). A one-shot still starts at 0.
- Not built: retail does this per region. Ours has one clock for the actor's status motion, so a motion that keys
  only some regions carries the same phase into all of them.

## The near-camera fade's tail: fishing, and the half-alpha bit (2026-11-03)

`FUN_100cd040` applies four more steps to the cylinder's fade, in this order:

1. **vt+0x260** (`FUN_100a47b0`, drawobj +0x8ac bit 0) would zero it, but its setter and clearer (vt+0x258 / vt+0x25c)
   have no callers anywhere and the actor init clears bits 0..2, so **this test never fires in this build**. Not
   built on purpose.
2. **First person**: the character the player's entity +0x2a2 names is hidden. +0x2a2 is the forced-follow target,
   written only by s2c 0x037 u16 @0x46, and the player's move step walks us toward it. Ours has no forced follow, so
   there is nothing to hide; left for whenever that lands.
3. **Fishing** (`FUN_100956c0(0xff)`: statuses 6, 0x26..0x2b, 0x32..0x35 and 0x38..0x3e), for a character entity
   other than ours while we have a drawobj (our rod, chair, mount and aura actors have no entity, so they keep their fade): by the horizontal
   distance d to the player, d < 1.0 hides it and 1.0 <= d < 2.5 multiplies the fade by (d - 1) x 2/3.
4. **Entity +0x130 bit 18** draws it at **0.5**, over anything the steps above said. The bit comes from s2c 0x00E
   u32 @0x28 bit 31 and our 0x037 clears it.

The op 0xa4 no-fade bit (+0x12c bit 26) is applied by the caller after the whole function, tail included: the
actor update stores FUN_100cd040's result in model +0x664 (0x100c7d92), then sets +0x664 = 1.0 when the entity has
bit 26 (0x100c7dc0..0x100c7dd5). So an event's no-fade actor is never faded by fishing or by bit 18. The player in
first person skips FUN_100cd040, tail included (0x100c7d83).
Then the result is capped at 1. Steps 3 and 4 are `near_fade_tail`, with the bit carried on `Entity::half_fade`.
The team-outline and party-highlight flags that follow in the same function change no alpha.

## Dual wield: the off-hand flag as scheduler value 0x3b (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch5.md item 8): the swing pick FUN_100d6850 calls
  vt+0x250 on every swing: 1 when the model is dual wielding (+0x8b5) and the chosen scheduler's name starts with
  'b', else 0. That writes drawobj +0x840 bit 6.
- Its only reader is FUN_10062900, the scheduler system-value reader, as value 0x3b (0x3a is the sub-animation,
  0x3c the entity's +0x124 bits 8..11). So a scheduler in the swing's files can branch on "this swing is the
  off-hand one", e.g. to put a trail on the other hand. The flag stays until the next swing clears it.
- Ours: Actor::off_hand is set at each swing in client/combat.rs, and fx/tasks.rs answers system value 0x3b from it
  through the new Actors::off_hand hook.
- Which scheduler files test 0x3b was not scanned, so nothing visible is expected to change yet.

## Trusts ignore rest statuses in 0x00E (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch6.md item 7), the 0x00E handler's mask 4 block at
  0x1009c118..0x1009c16d: after HP% (@0x1e), the server status @0x1f goes to actor +0x16c unless the status is held by
  event op 0xab 1 / 2 (+0x120 bit 1), or the actor is a trust (u8 @0x28 bit 0) and the status is healing 0x21,
  sitting 0x2f or a chair 0x3f..0x53 (FUN_10095790). Then the old status stays. 0x00D (PCs) has no such rule.
- Ours took every status: client/mod.rs now skips those three for a trust's 0x00E (Marks.trust) as for a held status.

## InvisFlag's model colour and the actor hold count (2026-11-04)

- FUN_100973f0's colour part runs only while the actor's +0x84 is 0. InvisFlag (+0x128 bit 6): our model to
  0x27808080, another PC's to 0x00808080, and +0x128 bit 7 set. Without it: bit 7 set -> cleared and 0x80808080; then
  any colour whose alpha byte is not 0 -> 0x80808080 (actor vtable +0x2c reads it, +0x30 sets it).
- Actor +0x84 counts holds *(the name inferred)*: FUN_10057d60, a scheduler task's setup, holds its actor1 and actor2
  through actor vtable +0x168 (FUN_10083390, +1); FUN_10062830 / FUN_10062880 move the hold when a task's actor1 / 2
  changes; +0x16c (FUN_100833a0, -1) releases. CXiDollActor (vtable 0x1032f938) passes both to its source actor
  (FUN_100abfe0 / FUN_100ac010) and deletes itself once +0x68, +0x6c and +0x84 are all 0. So a PC's colour is left
  alone while any task runs on it, and put back by FUN_100973f0 once none does.
- The Invisible spell (file 3298, scheduler tgt0) drives its target's colour to 0x27808080 over 36 ticks (op 0x2a).
  Ours took InvisFlag into account at the draw only (a cap at 0x27 / 0), so that colour stayed after the flag
  cleared: Nine stayed translucent after Invisible wore off (user, 2026-11-04). wepfx::colour now makes FUN_100973f0's
  writes (fx Effects::holds for +0x84: a running task with the actor, or a doll of it, as actor1 or actor2) and the
  draw has no separate cap; the drawn alpha goes through FUN_100cbde0 (0x27 -> 0.38). The party member at 0x27 with
  its plate stays (the user's call, 2026-10-25).
- Seen live: Lnxcsfix as WHM 75 cast Invisible on herself: translucent, no plate; `!deleffect invisible`: opaque,
  plate back.

## Drawn weapons: the carry follows the draw motion until it ends (2026-11-04, inferred)

- User report (2026-11-03 / 04): the staff draw and sheathe "completely broken". Live (Lnxcsfix, Mithra, Holly Staff
  model 290): from the draw's first frame the staff hung beside her, pinned to the grip, for about 0.9 s while she
  reached over her shoulder, then her hands met it.
- The motions: Mithra staff `ini1` keys the carry (bone 87) and the grip (78, under the hand 73); until its catch
  (frames 14..16 of 18) the grip holds still in front while the carry goes from the back over the head, then both
  stay together. Single dagger `ina1` (file 25784): the hand reaches the hip sheath and the carry meets the grip at
  frame 5. Dual wield `i0c` (47218): the main carry meets its grip about frame 6, the sub stays at the hip for `i1c`.
  So every draw motion brings the carry to the grip itself by its catch.
- Retail by our reading pins at the draw's start (state 2, vtable +0x31c(1, 0); "Drawn weapons ride the grips"), which
  would float the staff as we did; something not found must hold the pin. Ours *(inf)*: actmotion::draw_pins takes,
  per drawn carry bone, the tick the draw play's motions that key it end; the carry rides its grip (pose_held and
  the compute pass's words 29 / 30) only from then. A carry no motion keys is pinned at once, as before.
- The sheathe is unchanged: "out N" unpins at its start, and the motion takes the staff from the hands over the head
  to the back (live, same staff). Seen live after the change: the staff comes off her back over her head into her
  hands.

## Motions: flagged tracks in a legs chunk still write the bone (2026-11-05)

- `FUN_10019b30` (one layer's tracks onto the pose, through `FUN_10019a50` from the layer's vtable +0x38,
  `FUN_1001ab60`): when a track's rotation index has bit 31 set, a chunk of region 1..4 sets the bone to identity
  and leaves it unmarked, so another region or layer can still write it. A region 0 (legs) chunk masks the flag
  off and uses the track like any other, constants included, and marks the bone as written.
- So a gesture's legs chunk resets the bones it flags. The Taru event motions (file 32752: th10, wav0, tlk0, poi0, ...)
  flag bones 0, 2, 72, 73, 77 and 82, and the Taru idle `idl0` keys bone 2 with a hip sway. We dropped every
  flagged track, so the idle under a gesture kept moving bone 2, and the NPC's feet slid about 3 cm on the
  idle's 2-second cycle (Kupipi's trust intro, Wetata). Retail footage of the same scene shows the feet still.
- Client: `parse_animation` keeps flagged tracks in chunks whose name ends in `0`. It masks bit 31 off every
  channel index there, and still skips flagged tracks in other regions. Test:
  `legs_chunk_flagged_tracks_cover_the_idle`.

## /heal: sitting down and standing up (2026-11-05)

From FFXiMain.dll (Steven's unpacked copy, all_decomp.c) and the Hume M skeleton file 7072 (ROM/27/82).

- FUN_1008b460 (the entity's transition machine, run from FUN_1008e9a0 before and after the applied status +0x170
  takes the server's +0x16c): state 0 with an applied status of 0x21 or 7 goes to state 7. State 7 waits for
  FUN_100d12d0 (the model ready) and for no `waot` on the actor (vt+0x2a0), then drops the actor's kind-1 files
  (FUN_100d44b0(1); not ported), starts scheduler `res0` (vt+0x298) and goes to state 8. It does not test the
  status, so `res0` plays even when healing ended while it waited (`res2` follows from state 8). State 8 starts `res2` once the applied status is no longer 0x21 / 7 and goes back to state 0.
- FUN_1008b3a0 (read by FUN_100964f0, the local walk's gate in FUN_100a6240) refuses movement in states 7 and 8, and
  FUN_100a5ec0 skips the walk while op 0x2e holds the actor (vt+0x310).
- The schedulers (7072): `res0` 145 ticks: op 0x1f 145, op 0x07 145, op 0x2e 145, `rx0` for 52 ticks, then `rx1` 93.
  `res2` 56 ticks: op 0x1f 56, op 0x2e 56, op 0x07 56, `rx2` 56. `res1` is `rx1` alone. So standing up from a rest
  takes 56 ticks (0.93 s) in which the character cannot walk.
- Ours (client/rest.rs): we never played `res0` / `res2`, only the status motion `rx1`; the server's status 0 let the
  walk start at once, and the walk's motion replaced the blend back to standing. Now each actor runs states 7 / 8 per
  frame (`res0` once its model is in, `res2` on leaving healing) through actmotion::start plus the scheduler's holds in
  fx, as synth.rs does for `res0` / `res2`. Our walk (keys, pad, autorun, follow, click-to-move) stays held for
  `res2`'s 56 ticks from the frame it starts, under the same `move_lock` rule as op 0x2e (the scheduler's op 0x2e
  starts a frame later); only when `res2` played (a body without it, a Monstrosity monster, has no hold).

## A changed look without the blink (2026-11-07)

client/mod.rs (Actor::next). Ours, not retail, by the user's choice: retail rebuilds an actor whose look changes
(FUN_10092900), and while it is rebuilt the character is not there: it blinks, and anyone targeting it loses the
target, which ends a spell cast on it (the reason DressUp's blinking option and BlinkMeNot hold looks still). Ours blinked
too: the new model's GPU copy goes up a part a frame under the copy budget (render `skinned_actor`), and the actor was
not drawn, its name plate not shown and it was out of World::visible (target cycling, the sub-target cursor, the mouse)
until it was up.
- Now an actor already drawn keeps its old model (character and GPU copy) while the new one loads and goes up
  (Actor::next); the swap is one frame. A newer look before that replaces the pending one.
- Our main target never dropped for it anyway (held by server id; the drop rule, FUN_10152c70, reads the hidden bit,
  status and distance). Live: Nine (the user) healed Lnxcsfix while she swapped her hat every 2 s; a swap 1.2 s into
  the cast, the heal landed. Per-frame shots of two hat swaps: no frame without her (before: two).

## Released trust keeps standing (2026-11-06)

From FFXiMain.dll (Steven's unpacked copy), full_text.asm.

- FUN_100c8bb0 picks the status motion: status 2 / 3 go to 0x100c8c36. Offline (`*(DAT_104568fc + 9)` 0) it is
  `cor`; online (set to 1 at 0x10011e2d / 0x10011e5e / 0x10011f11) it is `cor` only when vtable +0x200 says so,
  else actor +0x7d8.
- FUN_1008c6c0 writes `"    "` to +0x7d8 right after running a death scheduler (0x1008cb4f, also 0x1008ca9d /
  0x1008cacc), so the status pick adds nothing and the scheduler's motions are what show: `dead` / `?ead` lay the
  body down themselves (`ded`, then `cor0`), `sdep` (a trust, +0x12c bit 22, or +0x12f bit 0) has no such motions.
- LSB releases a trust by sending it status 3 (Death) before the despawn, so ours fell into the corpse pose.
- Ours: actmotion::status_motion stands (status 0) for a `sdep` entity in status 2 / 3 *(inf: vtable +0x200 not
  identified; the blank name is taken as "keep the stand")*.

## Released trust keeps standing: the drawn motion (2026-11-07)

Follow-up to "Released trust keeps standing (2026-11-06)": that change only reached actmotion::status_motion, but
the drawn status motion is picked again in the render loop (choose_strafed with the actor's place status), which
still gave `cor`. Both now go through actmotion::sdep_stand.

## Model sub-animation: `init` alone sees an NPC's sub-state (2026-11-07)

- FUN_1008c480 (asm 0x1008c598..0x1008c5fe), statuses other than 6 / 0x32 / 0x38 / 0x22 / 0x3f..0x53: saves the
  model's sub-animation (vtable +0xa4, +0x8a5), sets it to the wanted one (entity +0x124 bits 1..3), starts `init`
  (a new task steps at once, so `init` and what it starts with op 0x57 read the wanted value as var 0x3a), then sets
  +0x8a5 back to the saved value (vtable +0xa8).
- FUN_1008ef60 sets +0x8a5 for a wanted value below 4, and for 4 and up only on an actor that passes the +0x120 /
  +0x130 tests below; for any other NPC spawned in a sub-state (LSB sends 4 | animationsub) the model's stays 0
  after `init`.
- FUN_1008ef60's sub-state path (4 and up) and its `ini<n>` starts take an actor with the monster bit (+0x120 bit 13)
  or +0x130 bit 2 (0x00E u32 @0x28 bit 26, asm 0x1009c5a2), not monsters only. Each change first copies the applied
  value into +0x124 bits 8..11: scheduler var 0x3c (FUN_10062900; 8 as is, else & 3).
- Synergy furnace (model 2348, file 52643; LSB animationsub 5 in every town): `init` -> `mse0` waits a tick, then
  picks by var 0x3a `ids0` (closed: wepN hidden by op 0xa3 for 300 ticks, idle set 0 `idl0`), `ids1` (open: shown,
  idle set 1 `1dl0`) or `ids2` / `ids3` (active, looping glows). The frame `init` starts, FUN_1008ef60 sets +0x8a5 to
  5 and runs `ini1` -> `mse1` (var 0x3c 8: `ids1`), so retail shows the open idle. Both stop the model's 52 auto-start
  crafting generators through `0kil`. Ours now does the same (lenonk/vana-client#96: the open idle is what retail
  shows for LSB's data).
- Review fixes:
  - Order: FUN_1008c480 runs before FUN_1008ef60, so ef60 finds `init` running. A monster or flagged NPC first seen
    with sub-state 4 (SUB[4] is `init`) started `init` twice in ours (monsters before this change too); the queued
    one now counts as running.
  - On status 0x22 `init` is a plain start, still before ef60: it reads the model's value (0 for a new actor),
    not the wanted one ef60 sets the same frame.
  - +0x124 starts at 0x880 (FUN_1008a350): bits 8..11 = 8, so var 0x3c reads 8 for an actor ef60 never changed. Var
    0x3c takes this path only for an actor with an entity (model +0x70); others read the variable as any other.
  - Ef60's below-4 path excludes +0xee 6 / 7 (SubKind 5 / 6): those take the flagged path whatever the sub-state.
  - The wanted value reaches the tasks `init`'s first step runs at once (kept over a file retry), not the ones it
    creates to step later (ops 0x30, 0x5c, 0x76 / 0x77, 0x84), which step after +0x8a5 is back.

## Swings while strafing: by the move's quarter (2026-11-07)

- User report: attacking with a staff while holding only A or D (or Num4 / Num6) locked on, the upper body swung one
  way and the legs another. The log showed `mvr -> amf ... keeps [mvr, None, mvr]`: the forward moving swing `atf?`
  (whose `amf1` keys only the upper body) over the strafing legs.
- FUN_100d46f0 (old build; moving branch): with vt+0x330 false (the facing held: locked on, the strafe lock) the
  moving swing's third letter is from +0x598: 2 'r', 3 'b', 4 'l', else 'f'; with it true always 'f'. The battle files
  carry `atr?` / `atl?` / `atb?` with `amr1` / `aml1` / `amb1`.
- Ours: combat::swing_patterns takes the quarter (World::my_strafe for us, 0 for others: retail writes +0x598 only for
  the local player). Test combat::tests::moving_swing_by_quarter.
- Ours (user, 2026-11-07): retail picks the moving swing once, so reversing mid-swing left it on the old side over the
  new legs. Our character's playing `am?` now turns with the quarter at the same frame (actmotion::Play::rename_current,
  the one-shot too); other actors and retail's pick at the swing's start are unchanged.
- Dual wield (user, 2026-11-08: "the same problem dual wield swords that I did with a staff"): its moving swings are
  `ar?` (main hand, `at??` schedulers) and `al?` (off hand, `bt??`), and the turn above matched only `am?`, so a
  reversal mid-swing left `arr` over `mvl` legs. Ours: combat::turned_swing turns any `a??` moving swing whose
  scheduler is a moving one (third letter f / r / b / l), back and forth. Test combat::tests::moving_swing_turns.
- Audit against the current build (30261006_0), from the user's log of RDM / NIN locked on: FUN_100c8bb0 plays
  mvr / mvb / mvl when vt+0x340 (the strafe lock) is set or vt+0x330 is false (locked on), as lenonk/vana-client#62 has
  it; FUN_100d6940 picks the standing swing by +0xf8 and the moving one's letter by +0x598 (2 r, 3 b, 4 l, else f),
  as ours. mvr / mvl themselves turn the body part way toward the step (seen in npc-shot), so a strafe swing's torso
  (`a?r1`, the upper body only) faces the target over legs running to the side by design.

## Swings while strafing: the legs go on under the swing (2026-11-09)

- User report (Steven): locked on and engaged, swinging while strafing left / right showed the wrong legs: they
  stepped the wrong way and twitched, after several fixes to which quarter and which swing letter is picked.
- The quarter and letters were right (FUN_100d6940 in 30261006_0: vt+0x330 false, +0x598 2 'r', 3 'b', 4 'l', else
  'f'). The legs were not: the moving swings key only the upper body (`amr1` / `aml1` / `amf1` / `amb1` in the battle
  files, e.g. 9672..9683 for Hume M), so the legs are region 0's status motion (`mvr0` / `mvl0` from the model), which
  FUN_100cb500 leaves playing. Ours drew them on a second clock (`base_ticks`) that was never in step with the motion's
  clock: each swing's start blended the legs from one point of the step to another over 16 ticks (a step backwards), and
  each swing's end blended them in from the rest pose (the old motion had no leg chunks to blend from).
- +0x80: the swing schedulers start with op 0x59 (FUN_10062650 -> actor vt+0x160, `inc [ecx+0x80]`; vt+0x164 drops it
  at the task's end) for 58..66 ticks of their 68 (hit + 30). While it is up FUN_100c83c0 returns before the pick
  (`param_1[0x20] != 0`), so retail's legs stay the motion the swing started over, whatever the move does meanwhile.
  Ours re-picked them every frame under a one-shot.
- Ours now: the status motion's clock is the motion's while it plays alone, so a one-shot's other regions go on in
  step; under a held one-shot (and its motion lingering past its end while held) the status motion keeps its name and
  rate; back to that motion, the regions the one-shot had no chunk for do not blend and the motion goes on at the same
  tick, as do the regions neither of two back-to-back swings keys; a status motion changed under a one-shot starts at
  the old one's fraction of its cycle (motion::cycle_sync, FUN_1001ad00) *(inf: its blend in those regions is not
  modelled)*.
- Dropped: the mid-swing turn of our moving swing (combat::turned_swing, Play::rename_current, 2026-11-07 / 08). It
  covered for the legs re-picked mid-swing; retail picks the swing once and keeps the legs under it, so they match.

## Covered mesh parts: hair under hats, lower legs in boots (2026-11-12)
- Every 0x2A mesh material (0x8010 record) has a part number: byte @15 low nibble. Equipment is 0; faces use 1..4
  (Hume F face 2, file 10258: 1 = 103 triangles, 3 = 32, 4 = 225; the ponytail and upper hair are in 1..3), hands 5,
  lower legs 6 (every legs file seen), feet 7.
- FUN_1002cb80 (load): a part-4 material with u16 @30 set becomes part 8, and the mesh is marked as holding face parts
  (+0x69) when any material record is 1..4 (strip or not). FUN_1002dc10 (draw, asm 0x1002e0bb): with +0x69 set and
  u16 @30 set the part is 8, whatever its nibble. parse_polys follows the draw rule (it covers the load one): in a mesh
  with a face-part record, every material with u16 @30 set is part 8.
- FUN_1002dc10 (asm 0x1002dfa4..0x1002e073): the mesh's header byte 3 (chunk object +0x33) sets hide flags on the
  draw context's byte array +0xa8 + part: 2 -> 1; 3 -> 1, 2; 4 -> 1, 2, 3; 5 -> 1, 2, 3, 4, 8; 6 -> 1, 2, 3, 8;
  0x12 -> 5; 0x22 -> 7; 0x32 -> 6; any other value nothing. A material whose part flag is set draws nothing (the cloth
  path reads the same array, asm 0x1002266f).
- Values seen (Hume F): headgear 0..5 and 0x11 (helm 230 = 4, hoods 22 / 30 = 5), bodies 0 / 0x11 / 0x12 and a
  hood mesh at 4 (robes 3 / 10), legs 0x21 / 0x22, feet 0x31 / 0x32.
- The array is the model object's (class 0x1032a75c, embedded in the actor at +0x674: FUN_100c52a0 and the other
  actor constructors call its constructor FUN_1002b4b0). FUN_1002a140 draws the model's meshes in list order (FUN_10029eb0
  appends, so in load order) and hands each the same object. Only that constructor clears the 9 bytes (and the +0xb8
  built flag); the draw only sets them. So in retail the flags gather over the actor's life: from the second frame on
  every mesh's flags apply to every mesh, and gear taken off keeps its parts hidden until the actor is made again.
- Ours: Group.part, MeshPart.hides (dat/character.rs hidden_parts); Character::hide_covered drops the covered groups
  once in load_character, npc::load_model and load_file_model. A look change reloads the model, so ours shows the parts
  again at once when the gear comes off (a deliberate difference from retail's leftover flags).
- Test covered_parts_are_dropped: helm 230 (4), head 22 (5), body 3 (hood 4 + sleeves 0x12), body 17 (0x12), legs 3
  (0x22), feet 8 (0x32), each dropping exactly its parts. Jump tables read from the DLL (0x1002f0f8 index bytes,
  0x1002f0d4 targets) match the cases above.
- Seen offscreen before / after (char-shot): Hume F with eight hats and helms (the ponytail gone, the short hair kept);
  hoods 22 / 30 and hooded robes 3 / 10 (all hair gone); legs 323 with feet 110 and 8 (the hose's knee plates inside
  the boots); legs 3 / 10 with feet 8 (their knee plates are part 6, hidden by the 0x32 feet). Body 17 / 18 sleeves
  change no pixel (the hidden wrists sit inside the sleeve). Live: Lnxcsfix with helm 230, hose 323, boots 110, front
  and side.

## Two-frame motion chunks: retail's 30 fps step (2026-11-14)

- FUN_1001a8e0 (a queue entry's frame step): a chunk of 2 frames whose speed x 0.5 is 0.5 steps a whole frame per
  call (frame += 1.0), every other chunk ticks x speed x 0.5 x rate. Retail calls it once a drawn frame at its 30 fps,
  so such a loop swaps its two keys every 2 ticks: the wings of bees and hornets (model 272 / 273, skeleton k_be,
  `idl1`: 2 frames, speed 1, 12 tracks; `idl0` the body, 12 frames at 0.3) beat at 15 Hz.
- Ours called it once a rendered frame: at 144 fps the keys swapped every frame and read as two still, ghosted
  wings (user: Temple Bees and Davoi Hornets "don't flap"), and the beat changed with the frame rate. Now the whole
  step comes every 2 ticks of elapsed time (motionq Entry::flip) *(inf: retail's frame is 2 ticks at 30 fps)*. Test
  two_frame_chunk_steps_every_two_ticks.

## InvisFlag cleared under a held actor (2026-11-17)

- FUN_100973f0 gates only two writes on the hold count (+0x84 == 0): the InvisFlag colour (0x27808080 / 0x00808080
  with +0x128 bit 7 set) and the last step (a colour with alpha left back to 0x80808080). With InvisFlag clear, the
  bit 7 check (cleared, colour 0x80808080) runs before the hold test, so the flag's colour is undone even while a
  task holds the actor.
- Ours returned for all of it while held. A weapon aura's loop (Excalibur, file 65916: `!in1` -> `auon` -> `lop0`,
  never ending) starts again the moment InvisFlag clears and holds the actor, so `!hide` off left Nine translucent
  for good (user, 2026-11-17). wepfx::colour now follows the order above.
- Seen live: Lnxcsfix as RDM 99 with Excalibur 119 III: `!hide` translucent (after a bot's Cure tasks on her ended),
  `!hide` again solid with the aura, `!hide status` 0.

## A scheduler motion that follows a counted one takes over its pose (2026-11-17)

- User report: at the end of a trust cast a Mithra holds both hands out in front. Ours dropped them to her sides for
  a moment, then raised them again.
- The cast's scheduler (Nine's log, spell 922):
  - `ms0` (count 8, 150 ticks);
  - then `ms1` (hands out, count 1), stretched over its op's 80 ticks, out blend 0;
  - then `ms2` (count 1, 100 ticks, blend in 20), started at the tick `ms1` ends.
- Ours, in the same frame:
  - saw `ms1`'s counted end first and brought the status motion back (blend in 0: a snap to idle);
  - then queued `ms2`, which blended in over 20 ticks from that idle pose.
- Retail: a counted end with nothing queued after it sets model +0x79c (vtable +0x1fc(1)), and queueing a region-0
  motion clears it (vtable +0x1fc(0)). FUN_100c6380 brings the status motion back only while it is set (section
  "Event motions, actor fades, PC battle motions"). So `ms2`, queued as `ms1` ends, keeps the status motion out, and blends from `ms1`'s last pose.
- Ours now collects the frame's op-0x05 starts (the swing's one-shot and the play's) before the status test. A
  counted end counts only when none starts that frame.
- Seen live (Lnxcsfix, Mithra, Lehko Habhoka in West Ronfaure, side view, a shot every 0.15 s): `ms1 -> ms2`, the
  hands out throughout. Nine's log: 14 of her 15 trust casts went `ms1 -> idl -> ms2` before.

## An attack that ends a ride: the motions read the held status (2026-11-19)

- LSB takes an attack (c2s 0x01A category 2) while mounted: DelStatusEffectSilent(Mounted), then Engage, so our status
  goes 5 -> 1 in one update with no 0 between.
- The ride machine (FUN_1008b460) holds the applied status +0x170 at the riding one through the stand (state 0xf) and
  `coff` (0x10), and the status motion picker FUN_100c8bb0 reads its status through FUN_10084390, which returns that
  +0x170. Ours read the raw status in actmotion (status_motion_posed and status()): with the walk held for the stand
  (ride::dismounting), an engaged rider picked battle motions and loaded the battle files, so the riding stand `?hi`
  could be late or never come. The user's run (a gear-swapping DRK holding forward) swapped riding and battle files
  back and forth for the whole fight: the chocobo stayed and the walk stayed held.
- Now both take ride::applied: the riding stand plays the frame the input stops, `coff` runs, and the engage (battle
  files, the draw "in N") starts once the ride has ended *(inferred: retail's engage states of the same machine wait
  the same way)*. Seen live (Lnxcsfix on a chocobo in West Ronfaure, numpad 8 held, Ctrl+A on a Forest Hare): `chi`
  and `coff` in the same frame, battle files 3.1 s later when `coff` ended, walking and hitting the hare after the
  draw.

## Carrier statuses 0x1a..0x1f, GroundMode, and the feet points (2026-11-10)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 136 ("Ground tilt: writers of +0x128 bit 14 and +0x120 bit 20; statuses 0x1a / 0x1b / 0x1d / 0x1e;
whether vt+0x1c4's bones include +0x998; long bodies' no-roll and scale overshoot"). The functions named below have
the same addresses in 30261006_0.

- Already answered: the writers of +0x128 bit 14 (HackMove) and +0x120 bit 20 (GroundFlag), MODLOG "GroundFlag and
  HackMove stop the ground snap and tilt".
- Statuses 0x1a..0x1f are a carrier and its riders, two sets (FUN_1008cd90, the entity update, called for index 0 up
  by FUN_10096640 through FUN_1008e9a0):
  - state in force (+0x170) 0x1a / 0x1b (set A) or 0x1d / 0x1e (set B): when the entity has a model that is an
    XiDoorActor (FUN_1002c8f0 on 0x10330d4c; lifts and ships are not), p = its part 0 translation (drawobj +0x624,
    what scheduler op 0x0c moves, FUN_10043d00 -> FUN_100acea0); step = p - last p, last p = p, in globals
    (A DAT_10486bb8 / DAT_10486bc8, B DAT_10486b98 / DAT_10486ba8) that nothing else writes or clears; +0x120 bit 21
    is set. For any other actor p is an unset stack vector. These are also the door states that open (0x1a / 0x1d)
    and close (0x1b / 0x1e), MODLOG "Doors".
  - bound actors (+0x120 bit 7) return before the rider part. Any other actor in status 0x1c (set A) or 0x1f (set B),
    after its slide step: position += the set's step, bit 21 set, the model placed at once (FUN_10092c20), and the
    server place +0x24 and the move start +0x44 = the new position. This runs with and without a model.
  - bit 21 is cleared at the top of the update for unbound actors, so it holds exactly while the status does.
- FUN_100983f0 (c2s 0x015) returns at once while our status in force is 0x1c or 0x1f: no position goes out. Its
  byte @0x15: bit 0 = +0x124 bit 18 (TargetMode), bit 1 = +0x124 bit 19 (RunMode), bit 2 GroundMode = +0x128 bit 14
  | +0x120 bit 21 | +0x120 bit 20, the three bits FUN_10084640 tests. @0x18 = FUN_100dc120() (TimeNow).
- FUN_10084640 itself is called only by FUN_100cbde0 (both tilt sites).
- Who sets the statuses: only the server's status byte (0x00D / 0x00E @0x1f, 0x037). Census
  `dat::event::status_census::event_status_census` over every zone's event code: op 0x4f (+0x174 = val + 0x12) is
  used 22 times with 0x12, 0x13, 0x15, 0x17, 0x19 only; op 0xac sub 1 with 0, 1, 2, 6, 0x22, 0x26, 0x27, 0x29, 0x2b,
  0x2f, 0x42, 0x44; op 0xac sub 0 (+0x16c) never; no operand is a variable. LSB names none of 0x1a..0x1f in a
  script or table.
- Event status ops: 0x4c / 0x4d / 0x4f / 0x8e / 0x8f write +0x174 on whatever actor runs them and skip while its
  +0x120 bit 2 is set; op 0xac sub 1 has no such test (asm 0x100bb1ee..0x100bb215).
- vt+0x1c4 on the skeleton classes (FUN_100d4560 -> FUN_1002c400 -> FUN_1002a780) reads the model's bone matrices
  (model +0x14 + bone x 0x40) and needs model +0x30 bit 4. FUN_100cbde0 poses them with FUN_1002c2d0(root = actor
  +0x998), the matrix the tilt wrote. So the feet points of FUN_100a4d10 are the last drawn pose on the last drawn
  world matrix, tilt included; before the first pose the call fails.
- Ours:
  - client/carrier.rs: `Carriers` (the two sets, the frame's publishes by index so an actor before its carrier
    still takes last frame's step), `carrier::update` after `doors::update`, the step added to riders in the entity
    loop after the slide (also after a push or an op 0x6e step) with the slide goal moved along, and to our own
    position. A carrier that is not a door publishes nothing (retail: undefined).
  - *(Open, for lenonk: retail's floor ray also meets door models (FUN_1017a660), so a rider stands on its carrier;
    ours has no door-model floors, so a rider's floor snap and our gravity follow the static floor and take back a
    rising carrier's lift. An earlier workaround (skip the floor and gravity while carried) was not retail and is
    gone; door floors are not built.)*
  - bit 21 from these statuses stops the ground tilt and the event ground snaps (`carrier::no_ground`).
  - c2s 0x015: GroundMode is sent (HackMove, GroundFlag, op 0x33's bit, the carrier statuses); no 0x015 while our
    status in force is 0x1c / 0x1f. LSB reads neither.
  - the door status ops (lock honoured) and op 0xac sub 1 (no lock test) already shared the one +0x174 field here;
    the event ground snap of a bound actor reads whichever of the two wrote last.
  - the feet normal uses the posed points of the last drawn frame through that frame's matrix (`Actor.feet`); such
    models (info[0] == info[2] == 2) pose on the CPU when they probe (the probe gate, FUN_100a4ed0, is in MODLOG
    "Ground tilt"). Before: the rest pose through this frame's untilted matrix.
- Not built: TargetMode / RunMode (+0x124 bits 18 / 19, writers not traced) and TimeNow in c2s 0x015; FUN_100ae3f0's
  copy of +0x174 into +0x16c / +0x170 at the event's end for entities with +0x138 bit 31 (op 0xac sub 2).
- Still open (footage only): the across-slope no-roll of long bodies and the scale overshoot.
- Not checked live: no server sends these statuses (LSB never does), and no server ran in this session.

## Cloth on the GPU (2026-11-10)

Issue lenonk/vana-client#155 (its rendering item). MODLOG "Cloth" has the retail facts; this changes where ours runs.

- render/cloth.rs: each model's cloth sheets (the ones SkinMesh numbers, the same MAX_CLOTH rule) go up once:
  per sheet a record (counts, pins, damping, gravity, inertia, k1 / k2, its first particle), every particle's skin
  influences, the edges, the triangles and its spheres resolved from the skeleton (an index past the table is no
  sphere, an unused slot takes no edges, as before).
- Each actor keeps its particles (cur, prev, normal), its spheres' last centres and two scratch tables in a shared
  state buffer, a separate range (a clone of the model's ActorGpu starts without one); the buffer grows by a GPU
  copy and a freed range is reused.
- A compute pass after the bones are posed: one invocation a sheet runs client/cloth.rs's loops in the same serial
  order (FUN_10023290's reset snap or skin and carry, FUN_10023700's Verlet and four constraint passes,
  FUN_10023bd0's owners and sweeps, FUN_10024900's normals), reading this frame's bones from the pose region; off
  screen FUN_100231f0's carry. A second dispatch writes the particles into the pose region in model space (with the
  ride since the last step), where vs_skinned already read them. Nothing goes up per actor per frame but the job.
- The step now skins the pinned particles with the bones as drawn (the GPU pose, head look included); the CPU step
  posed them again without the head look. The CPU posing for cloth, its simulation and the per-frame particle
  upload are gone. The client keeps only the 30 Hz tick and where the model stood (cloth::Track).
- client/cloth.rs's Cloth stays as the reference (and cloth-shot's). Tests on model 1367 (King Destin's cape, 8
  spheres, standing in the wind then walking): each GPU step from the CPU's state matches it to f32 rounding (about
  2e-6) on every step but two; on those two a CPU nudged by 1e-6 departs from itself by as much (a particle the last
  sweep left on a sphere's surface sits on the next inside / outside test). Run separately the two stay within
  0.035 units.
- Ours: the sweep loop stops after 4096 sub-steps (one a radius; no sane sphere reaches it).
- Seen live (Lnxcsfix, `!costume 67`): the cape hangs, swings out walking and settles.

## Riding: op 0x6e on any actor, and what was left of the riding row (2026-11-10)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 135 ("Riding: ground tilt of info[0] 1 / 2 models (FUN_100d54c0); op 0x6e for other actors; the
riding `cdam`; the local player's wait for the stand motion before `coff`"). Three of the four parts were built or
closed after the row was written; the fourth is built here. The functions named below have the same addresses in
30261006_0.

- Already built: the ground tilt (MODLOG "Ground tilt", client/tilt.rs; the no-ground bits in "GroundFlag and
  HackMove stop the ground snap and tilt"); the local player's wait for the stand (MODLOG "Actor flow ... the dismount
  stand", ride Phase::Stopping; "Riding: a dismount while autorunning").
- `cdam`, closed by census: the 4cc is in 64 files, all riding files (38603.., 39246) and animals (39275 / 39276,
  55296, 55432, 102705..102768); `coff` in the same plus texture bytes. No event file and no code names either, so
  s2c 0x038 is the only way in, and it addresses actor1's own model (entity +0xa0), never the animal (+0xa4). LSB
  sends neither name and has no NPC or monster on a mount model (ids 4466..4529). The rider's `cdam` through 0x038
  already plays (holds 45, `chd?`, `bb1?`); the animals' `cdam` cannot start.
- Op 0x6e (FUN_10057fb0 -> FUN_100aad40) is not tied to animals: it sets actor1's +0x101, +0x118 = ticks, +0x11c =
  speed and +0x120 = RotY(the facing now) (1, 0, 0) x speed for any actor. FUN_100a57f0 (the movement update of
  every collision actor) then calls FUN_100aadf0 each frame:
  - another actor: only without +0x103 / +0x104 and without a running push (+0x102 goes first, except on the
    attached kinds, which take no push); the step is added to the drawn position (+0xc4 = +0x34 each frame through
    FUN_10086e90) and written to +0xd4;
  - our own player, free: the step first, then the input's move (FUN_100a5ec0) on top; in the locked branch
    (DAT_10457aac + 8) the step replaces the input for statuses 0 / 1 / 4 / 0x1c / 0x1f.
- FUN_100aadf0: t = the frame's ticks (at least 1); +0x118 -= t; while it stays above 0 the position gains +0x120
  once per started tick of t; the frame that brings it to 0 or below gains it once per started tick of the
  overshoot only and clears +0x101. So at 2 ticks a frame a run of n ticks moves n - 2 for an even n and n for an
  odd one (71: 35 x 2 + 1): the animals' `coff` (72 ticks, 12.0 / 10.0) covers 70 ticks, 14.0 / 11.67 units, not
  14.4 / 12.0. Ours (`ride::self_step`) runs that count on retail's 2-tick frame whatever our frame rate, so the
  distances are retail's, and draws each retail frame's way spread over our frames during the next 2 ticks; the
  leaving animal uses the same step.
- Ours: `ride::self_move` keeps the leaving animal's run and puts any other actor in `World::self_moves`
  (`ride::SelfMove`). The entity loop moves such an actor after the push branch: no slide, no turn, snapped to the
  floor when grounded, its motion ratio from the way moved; our own player moves through the walking collision before
  the input. Test `client::ride::tests::self_step_counts_retail_frames`. *(inf: what retail does with the goal
  (+0x24 / +0x44) when +0x101 clears is not traced. `ride::self_settle` keeps another actor where it was moved unless
  a slide was under way when the op started or a new server position came in meanwhile; without it the slide would
  jump back to the old goal at once, where retail at most walks back through FUN_100c63d0's chase. Test
  `client::ride::tests::self_move_settles_goal`. Nor traced: whether the floor snap and the motion ratio from the way
  moved match FUN_100c63d0's path while +0x101 holds.)*
- Not built: our own ratio freeze (FUN_100c8930) and the locked branch's rule; +0x103 / +0x104 are not traced. No
  retail data reaches any of it: op 0x6e is only in the animals' `coff` / `cdam` (102 schedulers).
- Not checked live: no server ran in this session. The animal's run after a dismount is 0.4 units shorter than
  before.

## Ship actors: the six open points, a new task's first frame, the far plane (2026-11-10)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 137 ("Ship actors: whether a new task first updates in its frame; vt +0x178 and the default speed
1.0 assumed; the far plane; the lighting area; the 10-second no-skip window; +0x130 bit 21's writer"). Addresses
are 30261102_0; the functions named in MODLOG "Ship actors" kept theirs, apart from the furniture draw
(FUN_101844c0 -> FUN_10185a90).

- A new task's first frame. The task list (manager DAT_1047e2f0) walks with a next pointer at +0xd5c
  (FUN_10074c30). The base constructor FUN_10074790 links a new task straight after the running one and sets that
  pointer to it (FUN_100750b0, 0x100750ff), so the walk runs it next, in the frame it was made. The path drive's
  update FUN_1005e9c0 (vtable 0x1032c9a4 +0x20) takes the frame's ticks off first, so a drive is one frame into its
  time on the frame it starts. Ours placed it without running its time (`fresh`); that is gone.
- A new scheduler's first step. FUN_10056c70 / FUN_10056b20 end in FUN_100748c0, which calls the task's whole
  update (vtable 0x1032c860 +0x20 = FUN_10057e10) with itself as the running task. That update takes the frame's
  ticks off the countdown before the first op, and the carry comes off the first wait that is not 0. So every wait
  after a start is one frame shorter than the file says, and the same holds for a sub-scheduler an op starts. Ours
  already does this: the task walk on retail frames gives a new task's first update the walk's ticks
  (`Effects::first_update`).
- With both, a ship's sequence and its first drive count the same clock from the frame they start. A drive the next
  op 0x26 / 0x27 replaces still dies 2 ticks before its end, as before.
- The op's order (0x1005ca07..0x1005ca78): the actor's path drives are deleted first, then the Vtx must resolve
  (FUN_1004e3b0), then the actor's vt +0x178. Ours checked the path first; an op whose path is missing now still ends
  the running drive. The drive's time is `__ftol(duration x speed)` (0x1005cad3): whole ticks. The constructor's
  eleventh argument (flags & 0xf0) is not stored; +0xac is always 1.
- vt +0x178 (FUN_10081fb0) sets actor +0x88 bit 0 and answers whether it was clear; vt +0x17c (FUN_10081fd0) clears
  it from the drive's destructor (FUN_1005f2c0). The op is the only caller of +0x178 and the destructor the only
  caller of +0x17c, and the op has just deleted every path drive on the actor, so the test always passes. The bit is
  "a path drive holds this actor" (ours: `Effects::driving`). A rotation drive (0xa9 / 0xaa) does not take it.
- The default speed. FUN_10057270 -> FUN_100573e0(resource, n, ...): n 0 gives +0x9c = 1.0, n 1 gives 1.0 and sets
  +0x141, any other n gives n / header +0x7c. A ship's start passes 0 on both paths (FUN_10056c70(actor, actor, 0,
  0), FUN_10056b20 -> FUN_10056ce0(actor, actor, 0, 0)). A sub-scheduler copies its parent's +0x9c. So 1.0 stands.
- The 10-second window (FUN_10097a80 / FUN_100c4730, 0x100c47ab..0x100c47cf). now = FUN_10103b30() x 60 and start
  = +0x184 x 60, both 32-bit products that wrap; a start product of 0 is taken as now; elapsed = now - start, compared
  signed (`jl` at 0x100c47ba). Below 600, which includes a start still to come, the sequence plays from its first op;
  from 600 up it is caught up. Ours used 64-bit numbers: `ships::skip_ticks` now does the same arithmetic (a start
  more than 2^31 ticks old wraps negative and plays from the first op).
- The far plane. The model actor's draw depth +0x8c is set to 1.0 when its file is set (FUN_100c4290 -> FUN_10085000)
  and nothing else writes it, so the actor draw loop (FUN_10082d70: no draw below 0 or with +0xb2 set) always draws
  it: no distance test. The projection's far plane is 65535 (camera +0x2e0, FUN_100153d0; the only other writer,
  FUN_10015430, has no caller). Ours' far plane was its own 20000, past every draw distance; `render::FAR` is now
  retail's 65535. The ships need the room: Selbina's ferry (file 31008) sails to x = 1983, about 1,975 units from its
  berth. Test `path_reach_census` prints each ship file's path bounds.
- The lighting area. FUN_10185a90 reads the light, ambient and fog through FUN_1018cf70 / FUN_1018cfb0 /
  FUN_1018cff0 with ECX = DAT_1065dcbc and an area argument of 0, which skips the area lookup (FUN_10189f90).
  DAT_1065dcbc is the first environment record, made once (FUN_1018c700). The light is set 0 of FUN_1018a270
  (the scenery's, +0x14c / +0x16c). So "area 0, lit as the scenery" was right.
- +0x130 bit 21. The only writer is the CXiSklFurnitureActor constructor (FUN_100ab360: +0x130 |= 0x200008, already
  in MODLOG "Mog House"). The setter FUN_10083360 has no call, jump or pointer anywhere in the DLL. Readers:
  FUN_10083340 (the model switch's furniture table, FUN_100d2f60 case 2) and FUN_10098210 (not a target). Ours
  builds these actors already (skinned furniture), so nothing is left of "Not done: +0x130 bit 21".
- A prop's 'init' (FUN_100c47f0, re-read): the first update after the file is set only snaps the heading (+0x779
  clear). From the second, the generic MMB branch goes through 'init' once: played when +0xb2 is 0, passed over for
  good when the model is hidden then (+0x77a is set either way). FUN_100c4290 clears both flags, so a model swap (op
  0xb6 0x11) goes through it again. Ours played 'init' at creation whatever the hide; `ships::apply` now follows
  retail (`ModelActor.updated`, `.init`).

Traced, not built (new queue row 160):

- A scheduler dies two frames after its end op runs: the op only clears +0x88; the next update finds +0x88 clear and
  the countdown 0 and sets +0x145 (FUN_10057c20); the update after that deletes the task, and its children with it.
  Ours ends a task in the step that reaches its end.
- A path drive whose time runs out while it is alive applies path(1.0), whatever its direction (FUN_1005e9c0,
  0x1005ea0b). For a drive without flag bit 3 (parameter 1 -> 0) that is its starting point. Read literally, with the
  two-frame lag above, the 14 ship sequences whose backward drive lasts exactly to the sequence's end would put the
  ship back at the path's far end one frame after it arrives (31005 seq1; 31010 seq0 / seq2 / seq4 / seq6 and seq1 /
  seq3 / seq5; 31011..31016 seq0; 31017 / 31018 seq1), and 31010 seq7's `ptv2` ends 60 ticks before its sequence
  under any reading. Retail airships are not seen to jump away as they dock, so a step of this reading is missing.
  Ours keeps ending the drive with its sequence. This needs a debugger on the retail client or retail footage of an
  airship's last frames at a Port Jeuno berth.
- The same next-pointer rule makes the entity loop's task (FUN_100106c0 -> FUN_10096640) run a second time in a frame
  where it starts a scheduler whose first step makes a task: the scheduler is linked before the running task
  (FUN_10075120), the new task after the scheduler, and the walk's next pointer is left on the new task, whose next
  is the entity loop again. Not built, not seen.

Tests: `ships::tests::skips`; the ship drive tests in `fx::tasks::auto_tests` moved to the new frame numbers (frame k
is sequence time 2 (k + 1); the pirate ship's `come` now reaches its path's end, (-150, 0, -1000)).
Not checked live.

## Motions: the model's region queues (2026-11-11)

<!-- dll-build: 30261102_0 -->

Queue rows 4 and 9 of the modlog-gaps queue (the mouth's 8-tick fade; the phase carry per region). Checked in game
on an LSB server: run start / stop, swings and hit reactions, strafing while engaged, emotes, death and raise,
engage / disengage. Not yet checked: an NPC's line closing (row 4), guard / parry, blend smoothness.

- Retail keeps seven queues per model, one per body region, each a list of weighted entries (FUN_1001ad00 queues,
  FUN_1001a3e0 ticks, FUN_1001a420 poses). Ours had one status-motion clock, a whole-pose cross-fade (`prev`, `keep`,
  `under`) and a single overlay slot. Now `Actor::q` (crate::motionq) is those queues and the pose block
  (client/mod.rs pose_actors) only feeds it; the posers (render/anim.rs on the GPU, dat::character::pose_layers on
  the CPU) take the queues' entries as layers.
- Row 9: a motion queued with the carry (the status motion, FUN_100c83c0) starts in each region at the phase of
  that region's last entry, plus half the blend at the new rate. A motion that keys only some regions no longer
  takes one phase into all of them. The formula is the binary's: old frame x old speed / old frames, so only a true
  fraction of the cycle at speed 1.
- Row 4: op 0x23's close, unbind and op 0x7c call `Actor::mouth_off` (FUN_100ce160): every motion in region 4 runs
  8 more ticks, then goes. A playing entry keeps its weight for those ticks; one still blending in keeps rising.
- The blend between entries of a region is retail's: the newer entry's weight runs 0 -> 1 over its blend-in and it
  is laid over the older ones bone by bone (rotation by a straight lerp toward the nearer of q / -q, FUN_10033220);
  the older entry is dropped when its out timer ends. A fourth entry in a region cuts the oldest within a tick.
  Higher regions win a bone (4 down to 0); regions 5 and 6 are posed apart and blended over by the region's weight.
- What changed with it, each as the binary has it:
  - Scheduler op 0x05 motions (swings, deaths, event and emote motions) start at their op's start frame, not at
    a carried phase; the op's out length (u16 @0x1c) and half (top nibble of byte @0x1f: first or second half of
    the frames) are read. Op 0x28 queues the status motion with its blend-in (f32 @8), a planned play's too, and
    past the +0x80 hold (its handler calls FUN_100cd920 directly, 0x1005b0c8..0x1005b12e).
  - A counted motion's end raises the model's flag (+0x79c) from the queue itself; FUN_100c83c0 then queues the
    status motion again in all its regions, from frame 0, blended in over the counted motion's out length. So
    after a moving swing (which keys the upper body only) the leg cycle starts over through that blend; before,
    ours left the legs in step.
  - A status motion whose name changes while a counted motion plays, with no +0x80 hold, is queued over it.
  - Reactions (ops 0x25 / 0x21) go to overlay region 5; a moving guard or parry too; a standing guard or parry is
    a counted motion in its chunks' regions. Several can overlap (the queue holds them).
  - A spoken line's mouth is the entity's face motion (one chunk by its whole name) in region 4, in over 8 ticks;
    without it `mou6` plays as an overlay in region 6, in over 16 and out over 8. A blink is `eye3` in region 3.
  - Event op 0xd3 fades regions 3 and 6 only (FUN_100ce070: queues +0x60 / +0x9c of the queues at model +0x24,
    0x14 a region); ours ended the actor's scheduler motions. This supersedes "Event op 0xd3: end the actor's
    motions" (2026-11-02) in MODLOG.md, which read +0x60 / +0x9c as both motion lists.
  - A PC look whose body has no skirt set (info[9] == 0) queues no region 2 chunk (FUN_100cd540).
  - A bone a region 1..4 chunk names without keying (rot index bit 31) goes back toward the rest pose by the
    entry's weight over an older entry of that region that keyed it (FUN_10019ee0).
  - A blend of 0 counts as 1 tick (0x1001ad77) in the new entry, the phase carry and the old entry's fade.
  - The motion link (event op 0xae 5, FUN_100cb400) holds each region's newest entry to the leader's.
- Ours, marked in the code: a dead actor's corpse motion waits for the death motion's end only while a motion of
  ours is running; a held actor with nothing queued still takes its status motion (not the fishing rod); with
  nothing playing at all the model's idle stands in for a status motion it lacks. The queues go on over a look
  change only on the same skeleton with shared model tracks. FUN_100cd540's `jmp*` pass (region 1 from `run1`)
  is not modelled.
- Performance: one pose per actor on the GPU instead of two during a cross-fade (scratch halved); animations are
  found by index instead of a pointer search per layer per frame.
- Tests: motionq (queue rows, fades, counted ends, overlay weights), render::anim (GPU against the CPU poser with
  a mid-blend and an overlay), `queue_frames` (ignored; writes PNGs of a walk-to-run blend and a mouth cut-off).

## Actors are drawn at the actor update's eased place, and turn along it (2026-11-18)

<!-- dll-build: 30261102_0 -->

- Report: with B held (Compact 2) the body turned toward the stick roughly, with single frames where it swung sideways
  and back; retail turns a little more each frame.
- The actor update is FUN_100c63d0 (the earlier fragments' FUN_100c5d60 is the actor's reset in this build). For an
  actor that is not on a lift (vt+0x19c, +0x5e2 from FUN_100a4ed0), riding only with a mount actor (below) and without
  the forced-move flags +0x101..+0x104, it eases the drawn position +0x5fc (vt+0x1bc) 0.125 a tick (_DAT_1032b3bc, its
  loop once per whole tick of FUN_10014cf0, at least one) toward the collision position +0x5c4 that FUN_100a4ed0 walks
  (0x100c6591); on a lift it takes the position as it is. The step +0x5fc moved is the turn's aim (2026-11-17), and the
  update adds it to +0x5fc after the attach block (+0x7a4). The skeleton is posed at +0x678 / +0x688, copies of +0x5fc /
  +0x61c made at the end of the update (FUN_100d4560 -> FUN_1002c3e0), and the camera follows vt+0x1bc. So retail draws
  us trailing a steady run by 0.875^2 / (1 - 0.875^2) frames of the move (about half a yalm running) and glides onto the
  spot after a stop.
- The turn is the same code with or without the strafe lock: free (vt+0x330, +0xf9), not riding under it, the drawn
  rotation +0x61c eases 0.125 a tick toward the aim (the drawn step, or this frame's displacement when the drawn step
  points against it), else toward the heading +0x39; when it aimed, +0x44 takes it (not in first person, DAT_10489130),
  which FUN_100a57f0 makes the heading next frame. Free, FUN_100a6240 then turns the heading to the move, so the body
  follows the drawn path round a corner rather than snapping to the stick; standing, the heading is what the body last
  aimed at.
- The strafe lock's quarter (FUN_100a6240 0x100a6e57 -> FUN_100a80d0): the point one unit along the heading +0xe8 from
  +0x5fc, less the collision position +0xd4 (FUN_100a57c0, the last frame's walk), normalised and split at +-45 degrees
  (0x3f490e56) against the move. That is the heading less how far the model trails, taken each frame before its move.
- Ours: World::turn_draw is +0x5fc for all our drawing now (update_movement's step loop, strafe_lock_turn), snapped on a
  lift, a place set from outside (zone-in, keep_pose, a scheduler's pin) and before the first frame; draw_pos runs from
  the last retail frame's +0x5fc to this one's over the frame. The free third-person turn (World::turn_rot, with or
  without B) is the actor update's per retail frame, drawn between the last two frames the same way; strafe_lock_quarter
  is the quarter. Locked on, first person, under the right drag's facing, the forced follow, events and a pin keep the
  ease toward the heading as before.
- Remote actors: all three skeleton actor vtables (0x1032e710, 0x10331f40, 0x103323e8) have FUN_100c63d0 at slot 0x20
  and vt+0x1bc = FUN_100a4740 (+0x5fc), so NPCs and other players ease the same way. Their collision position comes from
  the entity slide (+4 -> +0x34, FUN_1008f740; +0x34 -> +0xc4, FUN_10086e90; +0xc4 -> +0xd4, FUN_100a57c0; ground snap
  -> +0x5c4, FUN_100a4ed0). The drawn place is set to it (FUN_10092c20 / FUN_100929d0 / FUN_10092f90 write +0x34,
  +0x5fc, +0x5c4, +0xd4, +0xc4) by FUN_100929a0, which FUN_1008cd90 calls for a slide jump over 12 (_DAT_1032e6b8, 144 =
  12 squared) and the place setters (FUN_100ab830 / 100ab880 / 100c3ff0 / 100c4050) and zone-in (FUN_100ae3f0) call;
  every frame for a status 0x1c or 0x1f rider; and by the push (+0x102) and self-move (+0x101). Not ours, the turn aims
  only at the drawn step (no displacement test). Ours: Entity::drawn (ease_drawn), snapped for the cases above, a lift,
  a fresh spawn and a place set from outside; base_place poses at it; the facing aims through drawn_aim at 0.01 a retail
  frame. Doors, lifts and ship models are not skeleton actors and are not eased.
- Remote actors, review round: the drawn step (fStack_26c) also feeds the walk / run motion (FUN_100c83c0 ->
  FUN_100c8930 takes its length for an actor not ours, vt+0x304 == 0), so one gliding to a stop keeps its feet moving.
  A jump over 12 and a 0x1c / 0x1f rider have +0x5fc set before the update (FUN_100929a0 / FUN_10092c20 in
  FUN_1008cd90): their drawn step is 0 (no turn toward the jump or the carrier's move, no motion); a lift keeps the
  whole step. Name plates and target arrows of actors not ours sit at the drawn place too (+0x678 follows +0x5fc), as
  ours already did.
- Riding (status 5 / 0x55, FUN_10084350 / 70 on the entity's +0x170): FUN_1008f740 builds the mount as a second actor
  (entity +0xa4, FUN_100c59b0 / FUN_100d7240), and for a chocobo (kind DAT_1035c4d0[colour], 0..0x3e) or a mount (id + 5
  under 0x25) puts it at the rider's +0x768 (slot 0). With +0x768 set, 0x100c655c goes on to the same ease (0x100c6591);
  only without it (no mount actor yet) does the drawn place stay (step 0, DAT_1035e710). The turn aims at the drawn step
  riding too; only our own actor riding under the strafe lock (vt+0x340, +0xfb) eases toward the heading instead.
  Statuses 0x1c and 0x1f are both snapped every frame (FUN_1008cd90 calls FUN_10092c20 in both branches). At the end of
  our own update while riding, FUN_100c8280 tests the segment from (1.1, -1, 0) to (0.8, -1, 0) in the drawn frame
  (+0x61c / +0x620 / +0x624 rotation, +0x5fc place) against the zone (FUN_10182b60 -> FUN_1016a980) and on a hit moves
  +0x5fc by the hit less the start in x and z, so the mount's head stops at a wall. Ours: the rider's drawn place is
  turn_draw as walking (drawn_between_steps removed), the free turn runs riding unless B is held, rider_nose is
  FUN_100c8280 (yaw only: our drawn rotation has no x / z part), remote riders ease like walkers.
- Flagged for lenonk: (1) Retail's FUN_1008cd90 skips the over-12 jump for an actor on a lift (vt+0x19c); ours still
  jumps there. (2) The rider's step-0 case (no mount actor at +0x768 yet) is not ported: ours always has the mount. (3)
  Drawing between retail frames (position and rotation) is ours: retail draws once per frame of its own; remote actors
  ease continuously per tick (0.875^ticks) rather than once per whole tick.
- Checked against retail after testing (twitch on turning round with B held, the body turning sideways at a wall):
  - A wall: retail's per-face push (FUN_101708f0, called from FUN_1016ff00 via FUN_101706b0's 0.15 march) moves the
    sphere out by sqrt(0.25 - d^2) along the face normal, not to the surface; running head-on into a wall lands 0.17
    back off it every other frame, ours too. The turn's displacement test then aims at the move (into the wall), so
    head-on the body keeps facing the wall. Off square, the drawn step slides along the wall and the body turns toward
    it (3 degrees off turns it about 10, 30 off faces along the wall), the same rule as above. No difference from the
    DLL was found in the collision, the drawn place or the turn.
  - Turning round with B held: per retail frame the first frame of a reversal aims at the move (dot < 0), so the body
    turns 42 degrees, then about 32, 25, ... one way only; the quarter (FUN_100a80d0: heading plus +0x5fc less +0xd4,
    DAT_1035cbdc = (1, 0, 0)) goes 3, 4 (or 2) for about five frames, then 1, so the motion goes mvb, mvl / mvr, run.
  - Ours, for testing in game: FFXI_DRAW_30HZ draws our model at the last retail frame (no drawing between frames);
    FFXI_TRACE_MOVE logs each retail frame's view and stick angles, quarter, positions, drawn step, aim and rotation.
- Movement Rate (Settings, not retail; config `move_rate`, 30 by default): 60 runs our own actor update once per tick
  instead of once per two, as retail does when played at 60 frames a second with an fps add-on (FUN_10014cf0 runs the
  update once per whole tick it is given). A trace of retail at 60 showed the B-held reversal turning 16 to 21 degrees
  a frame and sideways steps of 0.0625 a frame; at 30 the same logic turns up to 42 degrees a frame. The step's speeds,
  the walls and falls, and the drawn place and rotation's 0.125-a-tick ease all take the frame's ticks; remote actors
  already ran per tick.

## SleepFlag and the unload marks: a marked actor's model is freed and made again (2026-11-19)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 166 ("s2c 0x037 Flags0 bits 1 and 3 on our own actor (+0x120 bits 18 and 22, FUN_1009d0f0
0x1009d1d6..); what reads bit 22"). Decompiled with Ghidra; FUN_1008e4d0, FUN_10098210, the writes in FUN_1009d0f0 and
FUN_10094190 and every reader search below checked in Rizin.

- Writers of +0x120 bit 18 (LSB's SleepFlag) and bit 22 (CliPosInitFlag): our own 0x037 (FUN_1009d0f0, Flags0 bits 1
  and 3 at 0x1009d19c / 0x1009d1d7), the zone-in (FUN_10094190 at 0x10094aa3 / 0x10094b18 from the character data
  +0x40e5c bit 12 and +0x40e5e bit 3, which FUN_100faf90 fills from the 0x00A's Flags1 u32 @0x20 bits 2 and 8), and for
  other actors 0x00D (FUN_10099ae0) and 0x00E (FUN_1009b550) from u32 @0x20 bits 2 and 8. The zone-in also writes
  the hide bit 14 (0x00A Flags1 bit 1 -> +0x40e5c bit 11, 0x10094a7f).
- **Bit 22 has no reader.** Searched: `test` / `and` with any mask holding bit 22 and `shr 0x16` / `bt 0x16` in every
  function that touches +0x120 (48 functions with such a mask: only the four writers above and clear masks), and byte
  reads of +0x122 (two in the whole DLL: FUN_1008e4d0's bit 16 test at 0x1008e559 and an unrelated object's +0x122 in
  FUN_101ae860). Nothing to build for it.
- **Bit 18 has two readers.**
  - FUN_1008e4d0 (the per-actor hide pass), its tail at 0x1008e686: for an actor that has not taken part in an event
    (+0x120 bit 8 clear), is not bound to the running one (bit 7 with DAT_104819a5) and is not event-reserved (+0x138
    bit 31), `+0x120 & 0x44000` (the hide bit 14 or the sleep bit 18) sets the unload mark, bit 23, ahead of the
    event's own filter. FUN_10095900 then frees the model of a marked actor (FUN_10092900) unless it is a door, lift
    or ship (FUN_10096200), was made by the client (+0x130 bit 3), is bound or took part (FUN_100961d0: bits 7 / 8)
    or is in use (+0xf2 above 0). The same test earlier in the function (0x1008e52e, for an actor already hidden by
    bits 14 / 15) sets the same mark and changes nothing by itself.
  - FUN_10098210 (may this actor be followed / shown on the compass; callers FUN_1007e190, FUN_100a6240 and
    FUN_102219c0, none for our own actor): no with bit 18. The compass had it already (radar::shown).
  - The event bind (FUN_100bd1a0 -> FUN_1008e4b0) copies bits 14 / 15 only into the script's hide flag, so an asleep
    actor an event binds is loaded and drawn again.
- Ours read the bit for the compass only: an asleep actor without the hide bit was drawn. Now
  `event::unloads` takes it (other actors: `Entity::flags` bit 2; ours: `net::SelfPlate::asleep`), so the model, its
  plate and its targeting go like an event-filtered actor's, and come back when an event binds it.
- Our own hide and sleep bits now also come from the 0x00A at the zone-in (`net::zone_in_plate`, Flags1 bits 1 / 2),
  not only from the first 0x037; `event::self_hidden` reads `SelfPlate::hide`.
- **Unload marks free the model.** Ours only stopped the draw for every mark (the hide bit outside an event, the
  event's filter, /hidetrust), so an actor popped back whole. Retail: FUN_10095900 calls FUN_10092900 on a marked
  actor (the model actor deleted, +0x120 bit 9 clear, what rode with it gone) and makes no model while the mark
  stays; the frame the mark is gone FUN_1008f740 makes a new one (+0x170 = +0x16c, colour 0x80808080, the load fade
  from 0, the status motion from its start). Now `event::unload_models`, once a frame ahead of the model loader:
  a newly marked actor's model goes (`free_model`: with it the riding animal, the chair and seat, the Geomancy aura and
  the fishing rod, and the effects on them), `World::unloaded` keeps the look each comes back with, the loader leaves
  a newer look there instead of loading it, and the look is asked for again when the mark goes. An NPC the server
  sends hidden loads no model until it is shown or an event takes it. The marks are taken once a frame
  (`World::unload_marks`) and the hide pass reads them. A model made again (`remake_model`, op 0xab 0x11 and the
  event model swaps) starts from the look before the mods' changes, as the loader applies them.
- Our own actor keeps its entry while marked: the camera, the bump radius and the sun shadow read it, where retail
  reads the actor object rather than its model. It is not drawn, what ran on it and rode with it goes at the mark's
  start, and when the mark goes it comes back as a new model does: its `init` again, its load fade from 0.
- An event's start waits for those models: the start's walk (FUN_100aeea0) sets bit 8 on each bound actor, which ends
  its mark, and waits for its bit 9. The event check runs ahead of the marks as in retail's frame (FUN_10096640
  calls FUN_100aea40 at 0x10096714, before FUN_1008e9a0 -> FUN_1008e4d0 and FUN_10095900; `event::ready` before
  `unload_models`), so the actors a pending event binds take part before its filter could mark them: an event start
  never frees the NPC talked to or, under Mode & 0x02, the player, for a frame. `has_model` is false for a freed model, so a server-hidden actor an event binds
  (our own in a city opening) is loaded before the event begins, as before behind the script's hide flag.
- Still not built: FUN_10095900 spares an actor in use (+0xf2 above 0; the count is taken and given back through
  the model actor's vtable +0x170 / +0x174 by FUN_100abdf0 / FUN_100abe10, themselves vtable entries of an effect
  class; which effects hold it was not traced) and the client-made actors (+0x130 bit 3, none of which are entities
  here). FUN_1008e4d0's rider filter (our +0x130 bit 11 with a riding +0x1ff: other riders' models marked) has no
  counterpart yet.
- Unit tests: `server_bits_unload`, `unload_frees_and_reloads`, `unload_frees_once`, `self_hide_and_sleep_flags`,
  `zone_in_flags`. Not
  checked live.
