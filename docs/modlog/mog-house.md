# The Mog House

The room, its door, moogle menus, furniture, layout mode, mannequins, gardening.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## The Mog House (MYROOM) (2026-10-22)

From the Mog House spec (scratchpad moghouse_spec/SPEC.md).
- 0x00A handler LAB_100facf0: MapNumber @0x42 gets + 0x1bc when >= 0x100; LoginState @0x80 1 = MYROOM. Zone load
  FUN_10094190 loads the scene by map number (FUN_1018b3a0 -> FUN_10178df0, file = n + 100 below 600, else
  + 0x144f7): MyroomMapNumber @0xaa in the Mog House, else the adjusted MapNumber; never ZoneNo (so zone 256 Western
  Adoulin is scene 0x2bc, file 83891, not 356, the Jeuno Mog House). NPC names, events and dialogue keep ZoneNo. No
  sub-area in the Mog House. Floor = (u8 @0xa8 >> 1) & 3; MyRoomExitBit @0xae (LSB: the exit quest's mhflag bit,
  Adoulin always 9).
- Rooms: 0x121 / 0x122 / 0x123 nation houses (files 389 / 390 / 391, bare; furniture comes from items), 0x100..0x102 /
  0x120 rent-a-rooms, 0x124 Adoulin, 214 / 745 / 199 / 219 Whitegate and the [S] cities, 0x267..0x26a 2F, 0x2d4 Mog
  Garden map, 0x2d9 Feretory. Each RID holds one record, `_720`, the door; no zone lines.
- Music: slot 6 = 0x7e chosen before everything while in the Mog House (not map 0x2d4). Zone-in camera
  (FUN_10021680 / FUN_10096640): (-4, -2, 0) in the player's frame, (-3, -1.5, 0) in the Mog House.
- The door: a client-only actor (FUN_101d2cc0; id 0x1000000, index 0x900, kind 3 so an XiDoorActor, no name plate)
  "Door: Back to Town" at RID `_720`. LAB_101d6040: with an exit bit the menu "mogdoor" (title group 9 0x45, rows
  child n + 0x14: 0xb8 stay, 0x46 / 0xf1 area entered from, 0x125 change floors (dim unless 2F unlocked: s2c 0x067
  @0x27 bit 0, not parsed), 0xb9 select an area: the list DAT_1037ec30[bit] in the same window, zone names); without
  one the prompt group 0xc 0x2f "Exit your Mog House?" (0x2e in an exit-list city). A choice sends c2s 0x05E RectID
  'zmrq', MyRoomExitBit @0x16 (FUN_10097bc0: on 1F only the house's bit), MyRoomExitMode @0x17 (0, 1..4, 0x7d /
  0x7e floors, 0x7f Mog Garden), sent when the door's open swing ends ("The Mog House door swings open").
- Zone 230 group 0xc is now loaded with the lobby message groups.
- Scene changes within one zone number (city <-> Mog House) reload the scene; until it is in, nothing settles,
  falls or fades in on the old ground (World::in_scene).
- Not done: furniture (Mog Safe / Mog Safe 2 items with exdata installed bit; s2c 0x020 exdata), s2c 0x02E and the
  myroom / mogext moogle menus, 2F unlock and owner from s2c 0x067.

## Moogle menus: s2c 0x02E, "menu    myroom", "menu    mogext", the storage menus (2026-10-23; spec: scratchpad moogle/SPEC.md of that session)

- s2c 0x02E (handler 0x100a15f0, header only) sets a pending flag; FUN_10097af0 opens once no event runs
  (FUN_101d6110): myroom in the Mog House (its open hook FUN_10145180 shuts it unless the house is ours: 0x067 @0x20
  owner 0), mogext elsewhere; nothing when a window with registry flag 0x20000 is up (the flag is dropped). Also event
  op 0x85 (not wired yet) and main menu row 12 in the Mog House (FUN_10140400 case 0xc: myroom, SE 0002; disabled when
  visiting, help 0xe 0x29 / 0x2a).
- myroom (16, 208), 7 rows (FUN_10145460): 1 Storage -> "menu    storage"; 2 Delivery Box, 3 Change Jobs, 7 Remodel
  (not done); 4 Gardening / 5 Layout run /garden / /layout and close it; 6 Open / Close Mog House: c2s 0x0CB {1 | 2,
  0, 0}, the label windowps 606 / 607 (pending) / 608, title 0x93 / 0x94, help 0x29a / 0x29b. Gates on Enter: synthesis
  (0x4e) and the 3 s job-change cooldown (not tracked). Row states (FUN_10145240): 4 off with the moogle away; 5..7
  only in the nation house (has_floors) or the Mog Garden (map 0x2d4): open -> only 6; else 5 / 7 with the moogle
  there and not the garden, 7 also with Safe 2; pending -> none. 0x067 kind 2 @0x24 (open to visitors) parsed now.
- mogext (16, 272), 3 rows (FUN_10145760): Storage -> "menu    storage2", Delivery Box, Change Jobs (not done); it
  remembers our spot and closes, with what it opened (the storage view included), past 6 yalms in x / z (FUN_10145680).
- storage (16, 80) 15 rows / storage2 (16, 96) 14 rows (no Storage) (FUN_10145e70): Mog Safe, Safe 2, Storage,
  Locker -> FUN_101dae10; Satchel, Sack, Case, Wardrobe, Wardrobe 2..8 -> FUN_101daf70; nomad 0 in storage, 1 in
  storage2 (Storage itself 0). Disabled at open (FUN_10145ca0): Satchel < 30, Sack size 0, Mog Safe (storage only)
  with the moogle away, Safe 2 without the 2F flag, Wardrobes 2..8 size 0. A 0 from FUN_101dae10 plays SE 0004.
- The openers' nomad path: FUN_101dae10 with nomad in a MogZoneFlag zone opens at once at the moogle and nomad (no
  moogle-away / visiting checks, no line); FUN_101daf70 in our Mog House says the moogle's line, else nomad +
  MogZoneFlag opens at the moogle and nomad. Bank +0x71 (nomad) takes Storage out of itmstora and the Alt cycle.
- The moogle's line FUN_100a1860(n): system message n (file 7031) as "<moogle> : text": 0x2e "I'll look after your
  items, kupo!" when a storage view opens in the Mog House, 0x32 for Change Jobs. Ours names the nearest entity called
  Moogle (retail finds it by model 0x52 / 0x3d5 / 0x58a / 0x939).
- Live (Lnxcsfix, into the Mog House by Southern San d'Oria's zmr0zmr1 rect, main menu row 12): myroom with Remodel
  dim, the storage menu with Safe 2 and the Satchel dim, Mog Safe opened (0/50) with the moogle's line, Escape back to
  the storage menu. Talking to the moogle (0x02E) was not tried: Tab found no moogle in view.

- Event op 0x85 (FUN_100b9120, 1 byte): FUN_101d6110(0), the moogle menu as s2c 0x02E opens it (myroom). Wired now;
  the sweep is unchanged (1450 finished, 0 faults).

- Riding action menu (FUN_1012b4b0): status 5 (chocobo) or 0x55 (mount) takes the odd layout of table 0x1036f390
  (1 = Chat, Dig, Dismount; 3 / 5 as listed), not for the NPC layout. Dig (keytops3 0x26) only on a chocobo; Dismount
  (0x27) asks group 0xe 0x4d "Dismount?" (FUN_10210e30, Yes / No side by side, default No), Yes runs /dismount. /dig
  (id 0x37, flags 0x41, FUN_1007aaf0) on a chocobo: c2s 0x01A category 0x11 (LSB ChocoboDig); its place checks
  (refusal index 8 = group 7 0x4a) are left to the server (inferred). Live (West Ronfaure, on a chocobo): the menu
  showed Chat / Dig / Dismount, Dismount -> Yes dismounted (category 0x12, the music back).

## The Mog House door and the visibility cull (2026-10-24)

- The client-made "Door: Back to Town" (entity +0x12c bit 17, set only by FUN_101d2cc0; vtable +0x148) is never culled
  (tabcull spec step 6). Ours had made World::visible a candidate rule (3cef4a5) but never put the door in it: it has
  no model and door 0, so Tab and the mouse skipped it and nobody could leave the Mog House. Now always visible, and
  the mouse pick gives it the doors' 0.5-tall box (FUN_100ad320; it is an XiDoorActor, kind 3). Confirmed by the user.
  Since 2026-12-03 it has door `_720`, so the pick uses that RID box ("The Mog House door swings open").
- Test tool: `act:goto:X,Z` adds a walk waypoint (as --goto) from a script.

## Mog House furniture (2026-10-25)

- The scan (FUN_101d2af0 / FUN_101d2b10, every frame): containers 1 and 9, slots 1..0x50, item types 10 / 12 / 14
  with exdata[1] bit 6 (installed) and exdata[1] & 3 == the floor (0x00A (u8 @0xa8 >> 1) & 3). Only in a furnished
  room (FUN_100f9650 = myroom::has_floors: a nation house 0x121..0x123 or any 2F); none in zone 280. Exdata: [0] plant
  stage, [4] plant kind, [6] column (or the wall slot), [7] level in 0.1 units, [8] row, [9] rotation.
- The model: file 32922 (0x809a) chunk 0x59 'furn', 1024 x {u16 flags (1 wall, 2 surface, 4 on a surface, 8 pot),
  u16 model, u8 size x, u8 size z, u16 height in 0.01} by item id (id - 0xc00 from 0xe00); file = model + 0x809f
  below 0x100, + 0xc7ef below 0x200, + 0xe75b for 0xe00..0xfff (FUN_101cce00); model == item id in this build
  (Simple Bed 2 -> 32929, Desk 21 -> 32948, Moogle Bed 0xe9f -> 62970). Chunk 0x5b 'mode': plant models by kind 1..8
  and stage 0..11 (999 none). dat::furniture.
- The place (FUN_101cdd90 / FUN_101cdf50): 0.6-unit cells from origin column 10, row 12 (13 on 2F): x = (col - 10)
  x 0.6 + w x 0.3, y = -level x 0.1, z = (row - 12) x 0.6 + d x 0.3 (w, d the footprint, swapped for odd rotations),
  yaw = rot x pi / 2 (D3DX RotationY, as an MZB placement); wall pieces take a slot table (1F 5 slots, x +-6.5, San
  d'Oria's +-6.2325; 2F 92 slots). A pot's plant is 0.3 above it. client/furniture.rs.
- The drawing (XiFurnitureActor, FUN_100c4410): the file's first MMB, static, no fade. Ours: each file its
  geometry (MMB and texture names repeat across files) with a placement per piece, drawn with the scenery pass
  (render set_furniture, textures after the zone's; a '_' name gets the alpha test as retail's +0x770), loaded on a
  thread whenever the scanned set changes. Lit as scenery with no area plus the zone light 'l_01' (MODLOG "Mog House
  furniture: the l_01 light").
- Effects: each piece is an actor to the effect system (id 0x04000000 | an index down from 0x3ff, its file, its
  matrix): the file's auto model generators start (FUN_10085060), and a file with an 'init' scheduler runs it once.
- Live (Lnxcsfix in the San d'Oria house, char_inventory rows with the exdata): Simple Bed, Desk with the Porcelain
  Flowerpot on it (level 5), Fire Lamp with its flame (g000 / g001), the fish aquarium (sak1 / sak2 / sakc / awa1),
  the Clockwork Egg ('init' started), the Imperial Standard in wall slot 3; the 2F-only Oak Table left out.
- Collision (FUN_1016e930 / FUN_1016d580): every piece standing on the floor (pos.y >= -0.1) within 4 units (xz) of
  the sweep start adds a 12-triangle box: footprint size x 0.6 by size z x 0.6 (turned with the piece), top at local
  y -1.0, bottom height x 0.01 / 2 below the origin, table 0x103769c8 with its (2, 6, 5) triangle, normals 0x10376a28.
  Camera (FUN_1016b1d0): after the zone mesh, every piece's mesh triangles (plants too) while config 0x99 bit 6 is
  clear (/furcc on). Ground::set_furniture. Live: walking at the Simple Bed stops at its edge.
- Skinned furniture (models 0x108..0x12b: statues, Yovra Replica, campfires; FUN_100ab2f0 kind 2,
  CXiSklFurnitureActor): an actor (id after the MMB pieces') loading the same file formula through Source::File,
  standing at the piece's place and idling. Live: the Prishe Statue (277) on its pedestal. Its 'pop0' / 'init' are
  not started *(inf: retail plays them as a server NPC's)*.
- Since done: mannequins (client/mannequin.rs) and layout mode; the item-gated zone NPC is never spawned by LSB ("Mog
  House: the item-gated NPC").

From the research notes:
- The scan's caller is the myroom update FUN_101d4a20 (game mode 0x60, DAT_106631d0 == 0, zone != 280); myroom is
  DAT_106631d4 ("YkMyroom"). A listed piece on another floor only sets its "has" bit (FUN_101d4ba0). Objects (0xf4
  bytes, "YkFurniture") sit at myroom +0x4c [2][0x51] by (container == 9, slot). Exdata is read at creation and on a
  layout cancel (FUN_101ccf50(6)) only: retail never re-reads a moved position. FUN_101d5120 -> FUN_101d5140(1), (9)
  frees an object whose record is gone or whose installed bit went clear (FUN_101ce7a0 returns 0). No wait on 0x01D:
  each container's pieces appear once its 0x020s are in (inferred).
- Exdata besides the above: [1] bit 7 is LSB's dried pot bit (not read); [10..21] the signature; mannequins [10..17]
  storage slots, [18] race, [19] pose. Any non-zero [0] on an installed piece makes FUN_101d3cc0 / FUN_101ce170 prompt
  (group 0xc 0x35).
- Object: +4 layout state, +5 slot, +6 floor, +8 item, +0xa type, +0xc storage slots, +0x10 container, +0x14 / +0x18 /
  +0x1c / +0x20 x / level / z / rot, +0x54 / +0x56 / +0x5a entity index (furniture / skeleton / mannequin), +0x64 the
  plant, +0x6c / +0x70 the pieces stacked on it, +0xf0 the 'furn' entry. Every actor gets +0xc0 = 2 (not targetable;
  layout mode sets 1). In an unfurnished room the actor is hidden (+0xb2 bit 3) and object +0x30 hides it again once its
  file is in. The furnished bit is +0x40db0 bit 12, set at zone load; FUN_101d5fe0 (clear) gates the hiding, the sweep,
  the camera ray, layout mode and the item-gated NPCs.
- 'furn' flags (FUN_101cebe0 / cebf0 / cec00 / cec10). Over the 869 used entries: 0 x495, 1 x55, 2 x94, 4 x215, 0xc x10;
  LSB's placement enum (Floor / Surface / Wall / OnTable) matches. Furniture ids are all in 1..0x1ff or 0xe00..0xfff, so
  the - 0xc00 fold never collides. FUN_101cce00 gives 0 for 0x200..0xdff and 0x809f from 0x1000.
- Checked entries (item: flags, size, height -> file): 2 Simple Bed 0, 4x6, 70 -> 32929; 21 Desk 2, 3x3, 50 -> 32948; 24
  Oak Table 2, 3x4, 100; 216 Porcelain Flowerpot 0xc, 1x1, 100 -> 33143; 120 Aquarium 4, 3x1, 120 -> 33047; 207 Fire
  Lamp 4, 2x1, 50 -> 33134; 197 Clockwork Egg 4, 1x1, 80 -> 33124; 129 Imperial Standard 1, 1x1, 60 -> 33056; 0xe9f
  Moogle Bed 0, 3x6 -> 62970 (index 0x29f); 264 Stuffed Chocobo -> 51447 (skeleton 'hina'); 277 Prishe Statue -> 51460.
  Of 869 entries 606 have a file; 24 are skinned (exactly 264..299); 105 first MMBs start with '_'; 93 files have auto
  model generators; 12 have 'init'.
- Plants ('mode': u32 count 8, 8 offsets to {u32 12, 12 x u32 model}): kind 1 fruit, 2 herb, 3 grain, 4 vegetable, 5
  cactus, 6 tree cuttings, 7 saplings, 8 wildgrass. Stages 0..1 have none; stages 2..4, 5..8, 9, 10, 11 take the kind's
  five models in turn: 1 231..235, 2 241..245, 3 226..230, 4 236..240, 5 171..175, 6 161..165, 7 166..170, 8 156..160
  (231 -> 33158). The plant is a plain XiModelActor without entity, rebuilt when exdata[0] changes.
- Grid (FUN_101cce60): 1F 0..20 x 0..24, 2F 0..20 x 0..26; cells 8 bytes in a 20 x 26 array. 1F cells x 6..13, z 0..17
  are blocked (0x80): the walkway from the door to the moogle. A surface piece writes its height into its cells; LSB's
  c2s 0x0FA y = height / 10. Origins DAT_1037d7b4. World matrix as an MZB placement (FUN_100c4b50 / FUN_100c4c20).
- Wall slots (FUN_101cce90): 1F 0x1037d9c8 (San d'Oria 0x1037da18), rotations 0x1037d960: slot 0 (6.5, -3, 4.55) rot 1,
  1 (6.5, -3, -4.8) 1, 2 (-6.5, -3, -4.8) 3, 3 (-6.5, -3, 0) 3, 4 (-6.5, -3, 4.55) 3. 2F 0x1037da68 (rotations
  0x1037d968, layout moves 0x1037d7f0); every row repeats y -5.6 / -3.2 / -2.5 / -1.8: slots 0..35 x -6.2, z +-6.2,
  +-5.15, +-4.1, +-1, 0, rot 3; 36..47 x -4 / 0 / 4, z 8, rot 0; 48..83 x 6.2, as 0..35, rot 1; 84..91 x +-4, z -8, rot
  2.
- Rooms: furnished 0x121..0x123 (1F) and 0x267..0x26a (2F styles); not: rent-a-rooms 0x100..0x102 / 0x120, Adoulin
  0x124, Whitegate and [S] (214 / 745 / 199 / 219), the Feretory 0x2d9. Geometry check: the 1F grid spans x +-6.0, z
  +-7.2 on the y 0 floor; 289's wall at x 6.1..6.3 (its +-6.2325 slots), 290 / 291 a y -1.0 ledge to x 6.5; 2F (615) x
  +-6, z +-7.8, walls by 6.3 and z 8.
- XiFurnitureActor (FUN_100c3ec0, vtable 0x103306a0, 0x794 bytes, base XiModelActor): entity (FUN_1008a120) "Furniture",
  +0xee = 3, +0x120 |= 0x200, +0x130 |= 8 (/hidetrust's destroy spares it). MMB 'fune' / '_fun' would take the ship path
  (none in furniture). FUN_100c46b0 also starts type-7 schedulers marked self-starting (none in the sampled files,
  inferred). Draw FUN_101844c0: lighting on, fog, material +0x3913c, no blending, alpha test GREATER 0x60 only with '_',
  CULLMODE CCW. The colour method (vt +0x30) is the empty FUN_10081d30: layout tints do nothing to MMB pieces. 'init'
  plays once (+0x77a = 1 after) from the update FUN_100c47f0, on the second update or later with the file in and +0xb2
  == 0; a piece hidden then never plays it.
- CXiSklFurnitureActor (vtable 0x1032ecb0, 0xcbc bytes, FUN_100ab360): entity +0xee = 2, +0x12c |= 0x400, +0x130 |=
  0x200008; no box and no camera mesh. FUN_10085060 starts type-5 generators with flag 0x1000 and attach mode 1, 2, 4,
  5, 7..0xc or 0x10..0x13, only while vt +0x124 == 0 and +0xb2 bit 1 is clear.
- Visiting: LSB sends only the owner's installed furnishings, as containers 1 / 9 numbered from slot 1; 0x067 @0x20 is
  the owner, @0x27 bit 0 2F unlocked. A floor change is a rezone (new 0x00A).
- Test places (1F Bastok unless named): Simple Bed col 0 row 0 rot 0 -> (-4.8, 0, -5.4) yaw 0, rot 1 -> (-4.2, 0, -6.0)
  yaw pi / 2; the pot col 17 row 5 level 5 -> (4.5, -0.5, -3.9); 2F col 10 row 13 1x1 -> (0.3, 0, 0.3); wall slot 3 ->
  (-6.5, -3, 0), on 0x121 (-6.2325, -3, 0); 2F slot 40 -> (0, -5.6, 8). Plants: (1, 2) 231, (1, 0) none, (8, 11) 160.

## Mog House layout mode, part 1: entering, selecting, the camera (2026-10-25)

Ours: client/layout.rs (more detail at the end of this entry).
- `/layout` (id 0x7f, FUN_1007e630; myroom row 5 runs it): own house (7 0xbc visiting), status gate 0x44, the
  job-change cooldown, a furnished room (7 0x47), not open to visitors or asked to be (SE 0004), the moogle home
  (7 0x48), then the moogle's line 0x36 and FUN_101d3380(1): the action menu, target, main menu and the moogle's
  menus close, the first installed piece of this floor (containers 1 then 9) is selected, the player is hidden
  (event::hidden) and parked at (0, 0, 0) / 2F (0, 0, -9); input context 0x42 (movement off as in an event); title
  slot 0 "Layout" (0xd 4), help slot 0 (0xe 0xe).
- Select mode keys (FUN_101d4d90): 0x31..0x34 (press or repeat) pick with FUN_101d5710 (layout::pick, SE 0001),
  0xa7 (Num5) turns the view 0 / 1 / 2, 0x0f (Escape) leaves (SE 0003). Leaving: the player back at the centre, the
  normal camera behind them, c2s 0x0FA all zero, the moogle's menu again. An event starting leaves too; a zone change
  drops the mode and the view.
- The camera FUN_101d4080 every frame (layout::camera_step), focal 250; the cursor anc_l at the selected piece's origin,
  a frame every 3 ticks, tint 0x80808080.
- Live (Lnxcsfix in its San d'Oria house via chars.moghouse = 5, five installed test pieces): /layout selected the bed,
  Right the desk with its pot, Num5 the three views, Escape back with the moogle's menu. Rows removed after.
- Not yet: Enter's windows (rmlo1 / rmlo2 / rmlo4, bankmenu, the furniture list), holding and moving, the grid
  overlay, c2s 0x0FA / 0x0FB for moves and removals, the link-999 ceiling hidden in view 0, the 7 0x50 refusal.

From the research notes:
- Myroom object DAT_106631d4: +0x1c mode, +0x1e previous mode, +0x24 view, +0x48 object count, +0x4c objects [2][0x51]
  (containers 1 / 9 by slot), +0x7e4 "holding", +0x7e6 the selected piece's entity index, +0x7f4 saved focal, +0x818
  cursor frames, +0x858 / +0x859 / +0x85a cursor tick / frame / count.
- Other entries: s2c 0x02E or event op 0x85 while in layout mode open rmlo1 instead of myroom (FUN_101d6110(0));
  closing the mannequin's equipment screen re-enters with FUN_101d3380(1, slot, container), the mannequin selected.
  The Mog Safe storage view has no Place / Remove row.
- The /layout gate in order: zone flag 0x100 (FUN_101cc070), a Mog House scene (FUN_100f9680), visiting -> 7 0xbc,
  the myroom object, status gate 0x44, the job-change cooldown, the window manager busy (FUN_10160c80, +0xae), the
  emote or mount list open (Err), not furnished (session +0x40db1 bit 0x10) -> 7 0x47, an Open Mog House request
  pending (myroom window +0x16) or open to visitors -> SE 0004, the moogle away (FUN_10097b40) -> 7 0x48.
- FUN_101d3380(mode, slot, container): returns for mode > 4; a mode != 0 also needs FUN_10097b40, no event and the
  player actor; ends with +0x1e = +0x1c, +0x1c = mode. Mode 1: every object state 1 (actor +0xc0 = 1), the door
  actor +0xc0 = 2, cursor sprites from lib slot 6, target system DAT_1057876c +0x74 |= 0x10 (reader not found), the
  lock released (FUN_10157660(0)). Mode 0: objects state 0 (+0xc0 = 2), door +0xc0 = 1, context 0xffff, the myroom
  menu reopened when not open (also after a typed /layout), the all-zero 0x0FA only when the mode was 1; an
  unfurnished room plays the moogle-return animation (FUN_101d55d0(1)) instead.
- FUN_101d4d90 on a mode change (except 0 -> 2): to non-zero, FUN_100842d0 (inferred: the player camera off), player
  +0xb2 |= 0x10 (not drawn), the position DAT_1037eba8[floor], focal saved (+0x7f4 = camera +0x2f4) and set from
  DAT_1037eb94[mode] (1: 250, 3: 350, 4: 300); to 0, FUN_10084210 (the camera behind the player, focal config 0x49),
  then the saved focal and one FUN_101d4080(0) step.
- The camera FUN_101d4080: B = DAT_1037ebc8[floor] = {4, 7, 5} 1F, {4, 9, 6} 2F. L = the selection (else the origin),
  L.y = sel.y - 0.3 in views 1 / 2, else -0.3; L.x / L.z clamped to +-B[0] / +-B[2]. Eye target: view 0 (L.x, -5.0,
  L.z - 0.1), 1 (0.7 L.x, -4.5, max(L.z - 4, -5.2)), 2 (0.7 L.x, -4.5, min(L.z + 4, 5.2)). Look and eye ease 0.3 a
  frame; view 0 then keeps the eye B[1] from the look (FUN_1001ecb0). The axis reads are passed but unused: no manual
  camera. The view resets per house visit (myroom ctor, asm 0x101d2d8d).
- Pick FUN_101d5710: view 2 negates dx / dz. A wall piece's point moves its height toward the room (d = -pos.y; rot 0
  z += d, 1 x += d, 2 z -= d, 3 x -= d). Extents: half the turned footprint (0 when pieces stand on it). From a floor
  piece, one within |rel.x| + |rel.z| < 0.1 is taken at once. Right needs rel.x > ex and |rel.x| >= |rel.z| (the
  others likewise; two keys pass only exact diagonals). The nearest floor piece wins over the nearest overall when
  their squared distances differ by < 0.1. SE 0001 even when nothing changes.
- Link 999 (FUN_1017a590): byte +8 of every instance whose MZB record +0x50 is 999 (instances start at 2; 0 = not
  drawn, inferred). 389 / 390 / 391 have one each (m_san01_b / m_bas01_b / m_win01_b, the ceiling, y -7.40); 2F
  83806 none.
- Blocked in mode 1: flag-0x10 text commands -> 7 0x50 (FUN_10081230; /lastsynth FUN_1007f990); the main menu
  (FUN_1015ee40), the macro bar / palette (FUN_101a33e0), window shortcut keys (FUN_101adf20 -> FUN_101ae010) and
  FUN_101585f0 need mode 0. Key masks: 0x31..0x34, 0x8d..0x90, 0xa7 have 0x40 (dead in any other context and while
  typing); 0x0f 0xffff; 0x8b 0x3e.
- Not traced: what reads target system +0x74 bit 4 and myroom +0x7e4. The 0x8b click is only "Enter": no picking by
  pointer.

## Mog House layout mode, part 2: the rmlo windows, moving, turning, removing (2026-10-25)

Ours: client/layout.rs (more detail at the end of this entry).
- Enter / a click (0x8f / 0x8b) in select mode opens rmlo2 on the selection (rmlo4 for a mannequin, rmlo1 with no
  piece; rmlo1 also at entry with none), SE 0002; the windows take Up / Down / Enter / Escape (context 0x3e while
  one or a prompt is up). Dim rows (FUN_101f44f0 / 4540 / 45d0): Clear All while Storage (container 2) holds anything;
  Clear away when Storage's free slots are fewer than the storage slots the piece and those on it give (item DAT
  +0x10, extra 0xd14 *(inf: FUN_101ce130 sums item info +0x2a)*); Enter on a dim row buzzes.
- Move holds the piece (FUN_101d37e0) with the pieces on a surface; its keys (FUN_101ce360): Enter places it when it
  fits (Grid::fits) and sends c2s 0x0FA for it and every piece on it (SE 8060), else SE 0004; Escape (0x90) puts it
  back or drops a new one (SE 0003); the arrows in the order Left, Right, Up, Down through /layoutctrl's flip
  (config 0xc1, layout::remap) move it a cell or to the next wall slot (SE 8058), carrying the pieces on it; Num- (0x8d)
  / 0x8e turn it (SE 8059; a wall piece's turn changes only its rotation).
- The held piece is drawn where it is held: furniture::changed applies layout::overrides (exdata[1] / [6..9]), so the
  furniture set reloads on each move *(ours; retail moves the object's matrix)*. A confirmed move writes the item
  record at once as the server will (retail never re-reads it; s2c 0x0FA's handler is a no-op).
- Clear away (FUN_101d3c40): c2s 0x0FB for the piece and those on it; a pot with a plant (exdata[0] != 0) asks first,
  "Dispose of what is currently growing?" (0xc 0x35). Clear All: "Clear away all furniture?" (0xe 0x267), then the
  plant prompt when any pot grows something, then 0x0FB for every piece of this floor. Quit (rmlo1 row 3) leaves.
- Live (Lnxcsfix, its house, five test pieces): rmlo2, Move, Right, Up, Num-, Enter sent 0x0FA 02 00 01 01 00 00 00
  02 03 (the bed at column 0 row 2 turned 3; the server wrote it); rmlo2 row 2 sent 0x0FB 02 00 01 01 (the bed back in
  the Safe). Rows removed after.
- Not yet: Place (bankmenu and the furniture list), the mannequin's equipment row, the grid overlay, the link-999
  ceiling in view 0. Known: each furniture reload adds its textures to the GPU again (31 -> 75 over five moves): the
  held piece should move its instance matrix instead.

From the research notes:
- Object states (FUN_101ce1e0): 0 off (+0xc0 = 2), 1 select (+0xc0 = 1), 2 held (its cells and those of the pieces on
  it freed; +0x7e4 = 1), 3 plant view (+0xc0 = 2), 4 mannequin view (re-placed at y -0.001).
- Windows (rows 88 x 16 at (21, 5 + 16 (n - 1)), cursor anc_s; open stores +0x14 = 0x42 and sets context 0x3e, close
  restores it; element 0 strings are -1, so the title bar keeps "Layout"): rmlo1 DAT_10663784 (vt 0x1033a6d0), (16,
  240) 112 x 56, windowps 52 / 53 (dim 526) / 59, help 0xe 409 / 410 / 411; rmlo2 DAT_10663788 (0x10338290), (16, 224)
  112 x 72, 55 / 56 (525) / 52 / 53 (526), help 412 / 413 / 409 / 414; rmlo4 DAT_1066378c (0x10338248), (16, 208) 112
  x 88, 547 (548) / 55 / 56 (525) / 52 / 53 (526), help 604 / 412 / 413 / 409 / 414; bankmenu DAT_106631e4
  (0x10338540), (384, 48) 112 x 42, windowps 65 / 769 (770). rmlo3 is in the DAT but nothing opens it. Dim rows:
  FUN_101f44f0 / FUN_101f4540 / FUN_101f45d0 (Storage = container 2 view DAT_10666e34; "holds anything" = count > 1,
  inferred). Enter: FUN_101f4750 / FUN_101f47f0 / FUN_101f48e0; rmlo4's Clear away does not close it.
- Held keys (FUN_101ce360): every arrow that is down runs FUN_101cd0a0 once, in the order Left, Right, Up, Down; the
  last call decides the sound. 0x8e (rot + 1) has no default keyboard binding (inferred: pad only). A floor piece's
  turn re-centres by FUN_101cd150(w0 / 2 - w1 / 2, d0 / 2 - d1 / 2) (integer halves) and moves the pieces on it
  without turning them (they may end off the top; each still sends its 0x0FA). A wall piece's turn changes only +0x20
  (sent in 0x0FA); the next move resets it from ROT.
- /layoutctrl (FUN_101cd060): config 0xc1 != 1 and look.z <= eye.z -> dir = {2, 3, 0, 1}[dir]; type 2 never remaps;
  with the layout camera only view 2 flips (inferred: +x is screen right looking toward +z).
- Moves (FUN_101cd0a0 / FUN_101cd150): bounds DAT_1037d7d4 = {x0 0, x1 20, z0 0, z1 24} 1F, {0, 20, 0, 26} 2F; x =
  max(x, x0), x = x1 - w when x + w >= x1 (z likewise); unchanged -> no sound. A surface (flag 2) carries its pieces;
  a stackable (flag 4) takes level = cell height / 10 of the last footprint cell with one. No overlap test until
  Enter. Wall moves: MOVE (PTR_DAT_10337de4: 0x1037d7dc 1F, 0x1037d7f0 2F) and ROT (PTR_DAT_10337dec: 0x1037d960,
  0x1037d968), always "moved" (SE 8058). 2F ROT: slots 0..35 3, 36..47 0, 48..83 1, 84..91 2.
- Grid (FUN_101cecf0): 20 x 26 cells of 8 bytes, index x * 26 + z: [0] / [1] floor / top piece slot, [2] / [3] their
  containers, [4] flags (bit 0 floor free, bit 1 top free once bit 0 is clear, 0x80 blocked), [6..7] u16 surface
  height (0.01 units); init flags 3, 1F x 6..13 x z 0..17 blocked. Wall records 92 x 5 bytes at +0x1040 {slot,
  container, state}, 4 = free. Occupy FUN_101ced80, free FUN_101ceef0, fits FUN_101cf0a0 / FUN_101cefd0 (mask 2 also
  needs bit 0 clear and the same [0] / [2] under every cell). Links FUN_101cec50: top pieces join their floor piece's
  list (+0x6c / +0x70, at most 0x20); occupy clears every list first, free does not, so a held surface keeps its list.
- Confirm FUN_101ccf50(5): occupy and +0x2c = 1 on the piece, recursively on a surface's pieces; the object update
  FUN_101ce7a0 sends 0x0FA while +0x2c is set, the next frame, in object order (container 1 slots 0..80, then 9), so
  children may go before their parent (LSB relies on it). Cancel (6): the exdata place again, a surface's pieces too;
  no packet.
- c2s 0x0FA (FUN_100f0cc0; LSB GP_CLI_COMMAND_MYROOM_LAYOUT) from object +8 item, +5 slot, +0x10 container, +6 floor,
  +0x14 x or wall slot, +0x18 level, +0x1c z, +0x20 rot; the all-zero end body (FUN_100f0c80) is rate-limited per id;
  LSB runs UpdateMoghancement on it. 0x0FB (FUN_100f0d40) is sent from +0x2d.
- Object update after the record: record gone -> object 0; installed -> +0x2e = 1; not installed with +0x2e set ->
  freed (FUN_101d5140: cells freed, lists relinked, actors destroyed). Then +0x7e6 = (+0x7e6 != n) ? n : 0 with n the
  piece nearest the old selection (FUN_101d5cd0): removing the selected piece selects its neighbour, and freeing
  another piece while one is selected clears the selection (retail quirk).
- LSB's answers: 0x0FA -> s2c 0x0FA {item, result 0, slot, container} (handler LAB_100f0c70 = `MOV AL,1; RET`), 0x020,
  0x01D, plus 0x01C for a new install; 0x0FB -> 0x020 (pots emptied), 0x01C, 0x01D, a mannequin 0x026 + 0x01F. It
  refuses silently: wrong container / slot / item, 2F without mhflag 0x20, a footprint on the 1F walkway (x 6..13, z
  < 18) or z > 23, a floor overlap, an OnTable piece without its Surface parent (height / 10 == y, footprint over (x,
  z)), a wall slot out of range or taken, a wall with y / z != 0, a pot on 2F, moving an installed piece to the other
  floor, the house open to visitors, an event; 0x0FB when not installed or Storage would overflow.
- Sounds: SeSep in file 32922 (0x809a): "8058" move, "8059" rotate, "8060" place (FUN_101d56a0(0 / 1 / 2)).
- Tints: XiFurnitureActor's colour method is empty (0x10081d30), so MMB furniture never tints; skinned pieces and
  mannequins (+0x660) use 0x80808080, 0x80606060 while a piece is held, 0x20202020 for pieces between the camera and
  a pot / mannequin in modes 3 / 4 (FUN_101d4310). Blink FUN_101ce900: high byte 0x40 in states 1 / 2, 0x80 in 3 / 4
  or for mannequins; v from 0x80 by -+8 x frame ticks, bounced at 0x20 and 0x100; the count +0x28 drops at each pass
  through 0x80 (-1 forever).

## Mog House layout mode, part 3: Place (2026-10-26)

Ours: client/layout.rs (more detail at the end of this entry).
- Place (rmlo1 row 1, rmlo2 row 3, rmlo4 row 4; FUN_101d6c90) opens bankmenu over the rmlo window: Mog Safe / Safe 2
  (row 2 dim until the second floor is unlocked, `mh_floors`), titles 0xd 3 / 0xd 0xb5, help 938 / 939. Enter opens
  the furniture list on container 1 or 9 and closes the rmlo window; Escape closes bankmenu only.
- The list ("menu    inventor" with layout's source, FUN_101f4270): furnishings and mannequins, flowerpots on 1F only;
  installed on this floor green 0x80509050, on another floor not listed, not installed white; LockFlg not 0 / 5 /
  0x1b grey (Enter buzzes). Enter: the eleventh pot / ninth mannequin are refused by the moogle (0x62 / 0x63); an
  installed piece is held as Move holds it; a new one starts at (9, 12) or the selected floor piece's cell, centred
  (FUN_101cd3b0), and is held new (Escape drops it). The item info window shows the cursor's item.
- Live (Lnxcsfix, San d'Oria house, a Desk installed and a Simple Bed in the Safe): rmlo2 Place, Mog Safe, the list
  (bed white, desk green), Enter held the bed at column 7 row 1 (inside the 1F walkway: refused), moved to column 1
  row 8, Enter sent 0x0FA 02 00 01 01 00 01 00 08 00 00 00 00 and the server wrote it installed there.
- Correction to part 2: the "textures 31 -> 75" figure was a running total (render's upload counter and
  TEXTURE_BYTES never go down); clear_furniture drops the old set's textures. Moving the held piece's instance
  matrix instead of reloading: part 4.
- Not yet: the mannequin's equipment row (the grid overlay and the link-999 ceiling: part 4).

From the research notes:
- FUN_101d6c90 returns 0 while a callback is pending. bankmenu (FUN_101d6d10): Enter -> callback(row 1 ? 1 : 9),
  Escape -> callback(.., cancelled). Layout's callbacks (LAB_101f4a00 / 4a50 / 4aa0) set the list source
  DAT_10663790's container (vt +0x58) and open FUN_101f23a0(DAT_10663740, source).
- List source vt 0x1033a668: open FUN_101f4130 (FUN_1021c7e0(0, 3, 0x12, 0), inferred: view 3 rebuilt), close
  FUN_101f4160, count FUN_101f4190 (installed pots, type 12, and mannequins, type 14, in both containers on any
  floor). Enter FUN_101f42e0: the caps also refuse an already installed piece; else FUN_101d39e0(item, slot,
  container, 0) (creates the object or returns the existing one, so this also moves an installed piece), context
  0x42, hold, close the list, SE 0002. Escape: back to select mode, no rmlo.

## Mog House layout mode, part 4: the grid overlay (2026-10-26)

FUN_101cf110 (c:359035) and its quads FUN_101cf350 / FUN_101cf410 / FUN_101cf4d0 /
FUN_101cf510 (client/layout.rs `overlay`, render/lines.wgsl, ZoneRenderer `set_lines` / `render_lines`).
- Drawn only while a piece is held. Render state FUN_101779c0: world identity, LIGHTING off, FVF 0x142, colour and
  alpha SELECTARG1 CURRENT (the vertex diffuse). FUN_10177b40 draws each quad as DrawPrimitiveUP(LINESTRIP, 4, 24-byte
  vertices, closed back to v0) with ZENABLE (7) off around the call; it repacks 0xAABBGGRR to D3D ARGB (byte 0 red).
  Blend state is inherited *(inferred: alpha blending, as the world's last state)*.
- Colours: 0x80ff6060 blue, 0x8060ff60 green, 0x808080ff red-pink, 0x80606060 grey.
- Wall piece: slots 0..4 (1F) / 0..91 (2F, count 5 + 0x57) blue, its slot red-pink, plus a second outline at
  scale 0.9 (0x3f666666). Corners = slot place (FUN_101cce90, San d'Oria's 1F table for map 0x121) + scale x
  PTR_DAT_1037e248[floor * 4 + turn] (turn from PTR_DAT_10337dec): 1F (+-1.65, +-2.0, -0.2) turn 0, (-0.2, +-2.0,
  +-1.65) turn 1, z +0.2 turn 2, x +0.2 turn 3; 2F the same with 0.5 / 0.3 / 0.2 (dumped from the DLL).
- Floor piece: every cell in DAT_1037d7d4[floor]'s bounds that passes FUN_101cefd0(x, z, 1, 1, mask 1) blue; a
  stackable piece (flag 4) also every cell passing mask 2 green; the footprint red-pink when it fits on the floor
  (mask 1) or, stackable, on a top (mask 2), else grey. Red-pink cells get a second outline inset 0.05 (0x3d4ccccd).
- A cell (FUN_101cf350): gx = ftol(col - O.x), gz = ftol(row - O.z) (O = DAT_1037d7b4[floor], 10 / 12 or 13);
  y = -height x 0.01 - (blue 0.04 : 0.06), height = the cell's u16 (tops draw on the surface); corners (gx 0.6 + i,
  gz 0.6 + i), (+s, 0), (+s, +s), (0, +s), s = 0.6 - 2i.
- FUN_101cefd0 returns 0 for a cell past the grid (x 0..0x14, z 0..0x1a); our Grid::fits skipped it, now refuses.
- Ours: a line-list pass over the finished scene (after the effects), no depth, alpha blended, rebuilt on the CPU
  while held and uploaded only when it changes.
- Live (Lnxcsfix, San d'Oria house): the held bed red-pink with its inset over blue free cells (the walkway none); in
  the walkway grey, no inset; a held Timepiece green over the Desk's 3 x 3 top and grey on the bed; an Imperial
  Tapestry red-pink at wall slots 0, 1 and 3 with the other slots blue.
- The link-999 placements (FUN_1017a590: the house's ceiling beams, m_san01_b and kin) are hidden while
  layout mode is in view 0 and shown again in views 1 / 2 and after it (render show_link999, the zone instance zeroed
  as the sub-area stand-ins are). Live: the beams over the San d'Oria room's east side gone top-down, back after.
- Moves in place (as retail moves the actor): when only exdata 6..9 of the same pieces changed and the set
  on screen is the last one asked for, furniture::changed re-places each drawn piece (and a pot's plant, 0.3 up) with
  FUN_101cdd90's matrix instead of loading again; the renderer finds the instance drawn with the old matrix in that
  file's CPU copy and rewrites it (move_furniture); the effects' matrices, skinned pieces' places and the ground's
  boxes and camera triangles follow. Placing then changes nothing more (the record matches the held place). Live:
  the bed moved two cells, cancelled, placed one cell over and back, with one load (at login) in the whole run.
- Layout entry also drops the action menu suspended under a list (ours, `held_menu`): it came back mid-layout.
- Not yet: the mannequin's equipment row.

## Mog House Remodel (2026-10-26)

- /remodel (FUN_1007e7a0) and myroom row 7 (which runs it, as rows 4 / 5 run /garden / /layout): the Mog House
  gate as /layout's (zone flag 0x100, own house else 7 0xbc, the myroom object, status gate 0x44, the job-change
  cooldown, a busy window); FUN_101d5fe0 (not furnished) -> refusal index 5 (7 0x47); 2F not unlocked (FUN_100f97a0,
  ours `mh_floors`) -> Err; open to visitors or asked to be (DAT_105782b4 +0x16 / FUN_100f96e0) -> SE 0004; then
  FUN_101d6890 on DAT_106631e0. No moogle-home check (unlike /layout).
- The list (FUN_101d6890 / FUN_101d6900, vtable 0x103384c8): "menu    roomlist" (FUN_101d6820 open / FUN_101d6840
  close), FUN_101f6700(5) rows, column table DAT_1037ec5c (20, 245); five type-3 cells (game font in the row tint):
  group 0xc 0x1c2 "No changes" (map 0), 0x1be "San d'Orian style" 0x267, 0x1bf "Bastokan style" 0x268, 0x1c0
  "Windurstian style" 0x269, 0x1c1 "Mog Patio" 0x26a; the patio row 0x80808080 with key item 0xbeb (Mog Patio Design
  Document, FUN_10097e80) else 0x80404040.
- FUN_101d6b20 (event 5, Enter): map 0 closes (FUN_101d6b10, SE 0003); child 5 without the key item SE 0004 (stays);
  else FUN_10210e30 yes / no group 0xc 0x1c3 "Make changes?" and SE 0002; Yes (LAB_101d6ab0 -> FUN_101d6ad0) sends
  c2s 0x0CB {5, +0x50, map} (FUN_100f0a40), SE 0002, closes. Event 6 (Escape) closes with SE 0003. Sounds:
  FUN_10037b90 "0002", FUN_10037bf0 "0003", FUN_10037c50 "0004". +0x50 is sent as Param1 *(inf: 0; LSB ignores it)*.
- LSB (0x0cb_myroom_is): Kind 5 stores the style in mhflag bits 7..8 (map - 615), says MsgStd::SuccessfulRemodel and,
  on 2F with a new style, rezones; the patio without the key item falls back to the nation's style.
- Ours: client/remodel.rs (list, keys, mouse, bars, draw), `Confirm::Remodel(map)`, textcmd id 0x80.
- Live (Lnxcsfix, its San d'Oria house, mhflag set to 0x20 for the test and restored to 0 after): /remodel -> the list
  (title "Remodel", help "Select house style.", Mog Patio grey), Bastokan -> "Make changes?", Left, Enter -> c2s
  0x0CB {5, 0, 0x268}; LSB wrote mhflag 0xa0 (style 1).

## Mog House mannequins, part 1: the look and the poses (2026-10-26)

Ours: client/furniture.rs `mannequins`, actmotion.rs,
dat/motionfile.rs, net.rs (s2c 0x026).
- s2c 0x026 (LAB_100ec730) keeps packet bytes 4..0x1b per (container @5, slot @6); is_used 1 stores, else drops
  (`World.mannequin_looks`; retail's 16-record inbox only matters for stale records).
- The furniture scan takes item type 14 too; after the layout overrides the mannequins split off: each is a PC-look
  actor 0x04000000 | (0x1ff down) with race exdata[0x12] (0 drawn as 1), **face 30** (a plain head per race, 7110 /
  10286 / .. / 26390: `part_file` face range + 30), gear from the record's 8 shorts (low 12 bits), placed as its piece
  (`State::place_of`, so layout moves move it). A changed look or bank rebuilds the actor (FUN_101cdd60).
- Poses (FUN_101cd3b0, DAT_1037e028): bank = exdata[0x13] >> 3, motion "mq(pose & 7)"; pose 8 = bank 1 by the
  record's item class (LSB sends 0: class 6). The bank files (FUN_100d1f70 on status 0x31): DAT_1035d83c[race] + bank
  and DAT_1035d84e[skirt + race * 2] + bank (`mannequin_files`, loaded in the riding files' slot); every status name
  of the actor is the pose (status 0 picks the idle name).
- Live (Lnxcsfix, its San d'Oria house; Safe 5 a Mithra mannequin with exdata head = Storage 1, body = Storage 2,
  pose 0; Safe 6 a Galka, main = Storage 6, pose 1, rot 1; Storage 1..8 the Bronze set): LSB's two 0x026 records at
  zone-in, the Mithra standing in the Bronze Cap and Harness, the Galka seated with the Bronze Sword.
- Not yet: dressing (layout mode 4, c2s 0x03B), the worn Storage rows greyed, the cap of 8 (part 2).

From the research notes:
- Mannequins are items 256..263 (0x100..0x107), item type 14. Exdata: [1] flags (installed 0x40, floor & 3), [6..9]
  column, level, row, rotation, [10..17] the Storage slot worn in main, sub, range, head, body, hands, legs, feet (0
  none), [0x12] race 1..8 (FUN_100fe990), [0x13] pose (FUN_100fe9c0). FUN_100fe860 maps an equipment slot to that
  index: 0..2 -> 0..2, 4..8 -> 3..7, anything else -> 8 (none); LSB's 0x03B ContainerIndex uses the same 0..7.
- s2c 0x026 (LSB ITEM_SUBCONTAINER): @4 is_used, @5 container (1 / 9), @6 slot, @7 unknown, @8 u16 an item id whose
  class picks pose 8's motion *(inf: retail's main weapon; LSB sends 0)*, @0xa race_hair (overwritten with 0x1e),
  @0xc..@0x1a head, body, hands, legs, feet, main, sub, range with the slot nibble 0x1000..0x8000; the race and pose
  bytes LSB adds at @0x1c / @0x1d are never read.
- Retail's inbox: G + 0x198d0 + 0x18 i, i < 16, count u16 G+0x19a50; the same key overwrites, else appended (even
  is_used 0); full: the last free record noted, only when is_used != 0. FUN_1021c380 (the view sync, run when the item
  counter G+0x198c8 moves: 0x01D @4 == 1, or 0x01F / 0x020) hands each record of containers 1 / 9 whose slot holds an
  item to that slot's object (a copy, FUN_1021bc30; freed when is_used != 1) and deletes it; a record for an empty slot
  waits. The scan (FUN_101d2b10) passes FUN_1021cbf0's record to FUN_101d39e0 (new) or compares object +0x3e with the
  record's +6 (FUN_101cdd60) and rebuilds (FUN_101d3a70). So a cleared record never rebuilds a mannequin, a mannequin
  built before its record is rebuilt when the record lands, and race / pose are read only at creation.
- LSB sends 0x026 at zone-in into any Mog House (charutils updateMannequins: the installed mannequins of Safe and Safe
  2, before the inventory), after each 0x03B, and on removal (naked); an install or `!posemannequin` sends nothing (a
  naked mannequin in mq0 until the next zone-in). Race 0 (LSB's default exdata) reads every per-race table's entry 0,
  Hume male *(inf)*.
- The face 30 files (7110, 10286, 13462, 16638, 19814, 22982, 23214, 26390) hold only the head mesh 'hm_h' and its
  'hh_h': no voice schedulers. The client never maps an item to a model; LSB fills the model ids from the Storage
  items' MId.
- Footprints (file 32922 'furn'): Hume 256 / 257, Elvaan 258 / 259, Mithra 262 3 x 2; Tarutaru 260 / 261 2 x 1; Galka
  263 4 x 4; floor pieces, height 1; the furn entry's model is never loaded. LSB: size 1 x 1, storage 28 (each
  installed on 1F adds 28 Storage slots).
- The entity (FUN_100ab750): the highest free index <= 0x3ff of DAT_10480af0, id 0x04000000 | index; kind +0xee 0,
  GraphSize 0, name "", status +0x16c = +0x170 = 0x31, +0x130 |= 8 (client furniture: spared by /hidetrust's destroy);
  actor +0xc0 = 2 (not a target; 1 while laying out).
- CXiMannequinActor (vt 0x1032f0d0, 0xcb8 bytes, FUN_100ab4b0) differs from CXiDancerActor (vt 0x1032f4f0) only in
  +0x404 = FUN_100ab680 returning 1: FUN_100cbde0 then hands FUN_10033ea0 the shadow direction (0, -1, 0), straight
  down, instead of the zone light (not done in client/shadows.rs). No 'init' play and no unfurnished hide in its class
  (the statue class has them); FUN_101ce7a0 hides it in unfurnished rooms. No furniture box, no camera-ray mesh; the
  character bump applies (kind 0, id high byte 0x04, status 0x31) *(inf: not seen)*. GraphSize 0 makes a Hume 0.95
  *(as read; compare with retail footage)*.
- Poses (DAT_1037e028 "mq0?".."mq7?"): 0 normal, 1 sit, 2..4 the nation salutes (LSB's names), 5..7 not in bank 0's
  file; 8 bank 1 by item info +0x2c (FUN_1015bc40; no info: 6); 9..15 bank 1; 16 bank 2 mq0; n >= 17 bank n >> 3; no
  look record: mq0. Bank 1's mq0..mq6 are the /hurray poses by weapon class *(inf)*. The names go to +0x7c8..+0x7d4,
  the bank to +0x8a0; status 0x31 is not a case of FUN_100c8bb0 (the idle name at rate 1.0 x +0x7e0). A pose missing
  from the files plays nothing new *(inf: the rest pose; not seen)*.
- Files: FUN_100d1190 (status 0x31 -> request 5, +0x8a4), run by FUN_100d1070 once all nine parts are in, for kinds 0 /
  1 / 6: FUN_100d1f70 (race > 8 -> 1; the skirt is body info[9] at +0x881; the bases 10088.. per race in
  dat/motionfile.rs). Banks 3..31 repeat bank 0 for Hume M *(the other races not checked)*. Headers (Hume M): mq0 2
  frames speed 1.0, mq1 1 frame 0.2, mq2..mq4 1 frame 0.5, bank 1 1 frame 0.4.
- No client path changes a pose (no text command, nothing writes exdata) *(inf: an NPC event, server side)*. LSB's
  `!posemannequin <race> <pose>` writes the first item 255 + race it finds and the DB, no packet; seen at the next
  zone-in.
- Not checked: whether a mannequin shows its range weapon (PCs hide it through 'init' / hwpc; FUN_100d0fc0 plays
  'init' only in some +0xa4 states).

## Mog House mannequins, part 2: dressing (2026-10-26)

Ours: client/mannequin.rs, layout.rs, items.rs.
- rmlo4 row 1 (FUN_101f48e0 case 1) closes rmlo4 and starts mode 4 (`Layout.dress`): "menu    inspect" in mannequin
  mode plus the Storage list "menu    inventor" at (200, 48). Context 0x3e; the layout cursor (anc_l) is mode 1 only
  (FUN_101d5680). rmlo4's Place closes rmlo4 too (case 4).
- The grid: the ammo, neck, ear, ring, back and waist children disabled (FUN_10133560: FUN_100fe860 gives 8); the worn
  Storage pieces' icons (exdata[10..17]); child 17 "Remove all" = windowps 545 with anything worn, else state 5 with
  windowps 546. FUN_10119c00 settles a child's state sprite first and then lets the FUN_1011ae50 override (+8) win,
  with +0x48 = 1 from the matched kind-4 ref: so the dim one draws 546 at full tint (cursor 0x80805020 at +1 px), not
  the layout's kind-4 431. 545 / 546 are the same 88 x 17 button at alpha 169 / 97.
- Keys (FUN_10134250 / FUN_10130e40), as the Equipment screen: mode 2 (slot first) Enter on a slot lists its
  pieces, Enter on a row equips; Num+ to mode 1 (item first): a row is picked (orange) and the grid walks its slots
  (Left / Right in 0x1036f744 order); Escape closes from the grid in mode 2 or the list in mode 1, back to mode 1 with
  the mannequin selected. The list keys as the Equipment list: Up / Down no wrap, Left / Right a page (vt +0x1c is the
  same function in both list sources, 0x10333778 and 0x103336c0).
- FUN_10133410: the cursor slot's index (none fails, SE 0004); a piece not worn by this mannequin goes on (c2s 0x03B
  kind 1 {c, slot, idx, 2, Storage slot, 0x12}), else the slot comes off (kind 2 {.., 0x12, 0}); Remove all asks
  9 0xe0 and sends kind 5.
- List rows: Storage view 2 by (resource, id), slots & 0x1f7 only; tints FUN_10130d30: race can't wear grey, picked
  orange, worn here green, worn by another mannequin (one with a look record) grey, else white; locks grey as usual.
- Mode 4 (FUN_101ce6a0): the mannequin at y min(y, -0.3), yaw from 0 turning 3° a retail frame (0.02618 a tick
  *(inf: 2 ticks a frame)*), back to 0 when its look changes (a rebuild); `mannequin::place` over the furniture place.
  Camera FUN_101d4760: h = halfway to attach point 12 (posed), kept when missing; eye 2.5 (h + 0.3) away towards the
  room's axis; focal 300. Both layout cameras now ease 0.3 a retail frame (1 - 0.7^(ticks / 2)) instead of 0.3 a
  frame of ours.
- Bars: title slot 2 "Layout" (0xd 4), help slot 2 0xe 0x25c, the list's 0xe 3. Item info mode 0: the cursor slot's
  worn piece or the list row. Mouse: hover / click on the grid children and the rows, the pointer over the other
  window moves the focus (message 8), right click Escape; the list's bar and wheel.
- Storage views (FUN_101db220 case 2 and FUN_101dbdb0): a Storage piece any mannequin wears is grey; Manual also
  greys installed furniture (dark red on the other floor) and refuses grey rows (SE 0004).
- The cap (FUN_101f42e0): 10 installed flowerpots / 8 mannequins refuse every row of that type, installed or not.
- Live (Lnxcsfix, the Mithra in Safe 5, the Galka holding Storage 6's sword): keys and mouse; Sub lists the sword grey
  and the shield, the shield goes on (kind 1, LSB's 0x026 back, the actor rebuilt); the sword refused (SE 0004); item
  first (Num+) the mittens onto Hands; Remove all (prompt, kind 5) leaves her bare and child 17 dim; Escape back to
  mode 1. The Storage view (moogle, Storage) shows the Galka's sword grey. Num+ also cycled the log focus (key
  function 0x78) until the dressing windows joined log_cycle's blockers (/check's inspect too: main-class).
- The see-through tint and the 4 pulses: section "Layout mode: piece colours and pulses". Retail's saved-focal quirk (below) not copied.

From the research notes:
- FUN_10134670 (rmlo4 case 1): inspect (DAT_105781b8, vt 0x103337e0) +0x14f = slot, +0x150 = container; Storage view 2
  rebuilt with 0xffff; the list source DAT_105781b4 (vt 0x10333778): +8 slot, +0xc container, +6 race; FUN_101f23a0
  opens the list, then "menu    inspect" (focused). Open hook FUN_10133560: playermo closed, Ammo 13, Neck 6, Ear 10 /
  14, Ring 11 / 15, Back 4, Waist 8 disabled, then FUN_101d3380(4, slot, container); layout hook FUN_101335e0 (child
  17 state 5 with windowps 546, the cursor on child 1, help +0x140 = 0xe 0x25c, title +0x144 = 0xd 4); focus hook
  FUN_101337d0 (slot 2). Frame FUN_10133d70 (child 17 state 0xb with 545 when anything is worn), draw FUN_10134180 (the
  worn icons, scale 1), cursor hook FUN_101338f0, close hook FUN_101336d0 (iteminfo closed, slot 2 cleared, the views
  reset FUN_1021c7a0(0, 1), FUN_101d3380(1, ..)), close FUN_10134760.
- The list source vtable 0x10333778: +0 0 (iteminfo mode 0), +4 1 (place (200, 48)), +8 row help 0xe 3, +0x24 open
  (unpick), +0x2c no Ctrl compare, +0x30 tint FUN_10130d30, +0x34 FUN_10130e40 (messages 5 / 6 / 8), +0x44 default (no
  Storage Options row), +0x54 container 2. The tint drops rows with no level, races or slots, or slots & 0x1f7 == 0;
  race 0 greys every row; "worn by another" counts only mannequins with a look record (FUN_101334c0 walks the Safe's
  view, exdata[10..17]).
- Mode 4 (FUN_101d3380 case 4, FUN_101d4d90): furnished: context 0x42, every object state 0, the mannequin state 4 with
  4 blinks (FUN_101ce9e0(4)), +0x7e6 its entity index; unfurnished: FUN_101d55d0(0); targetwi, menuwind, roommenu and
  mogpost closed. Each frame the record FUN_100eb490(+0x150, +0x14f) feeds the camera; mode 4 takes no keys.
- The saved-focal quirk (not copied): 1 -> 4 saves camera +0x2f4 (the layout's 250) at +0x7f4 and sets 300
  (DAT_1037eb94[4]); 4 -> 1 runs the same branch, saving 300 and setting 250, so leaving layout afterwards restores
  300, not the player's focal *(as read; not seen: check retail footage before copying it)*.
- Leaving state 4 (FUN_101ce1e0, any new state): y -0.001 and the rotation again (FUN_101cdf50). The camera's h is kept
  per (container, slot) at myroom +0x2d4 + (slot + 0x51 (c == 9)) x 4; D = (-P.x, -0.3, -P.z) normalised (no camera
  that frame when 0), k = (h + 0.3) x -2.5 (DAT_103384c4), E = (P.x + k D.x, h + k D.y, P.z + k D.z), L = (P.x, h, P.z).
- Keys: Up / Down off child 17 land in the remembered column. FUN_10133410 checks neither slot nor race, so in mode 1
  an Up / Down move can put the picked item on any slot *(as read)*; it returns 1 whatever the queue says.
- c2s 0x03B (0x20 bytes; FUN_100ed450 / FUN_100ed4c0 / FUN_100ed530): u32 kind @4 (1 / 2 / 5), u32 the mannequin's
  container @8 (1 / 9), u8 its slot @0xc, u8 index 0..7 @0xd (0 for kind 5), u32 @0x10 2 (equip) or 0x12, u8 the
  Storage slot @0x14 (0 unless equipping), u32 0x12 @0x18, u8 0 @0x1c. Queue keys: slot << 8 | storage slot, slot << 8
  | idx + 1, slot << 8.
- LSB 0x03B: dropped outside the player's Mog House, in an event, with a bad kind or index, or Category1 9 without 2F;
  the item must be 256..263. An equip whose slot already holds ItemIndex2 unequips it; else 0x01F lock 0x1B and the slot
  set; no check that the Storage item exists, fits, or is on another mannequin, and the replaced item gets no unlock.
  An unequip unlocks ItemIndex2, which the client sends as 0 (nothing unlocked until the next zone-in). Then 0x020,
  0x026, 0x01D. Zone-in sends Storage items with lock 0, so worn ones are not 0x1B after a re-zone.
- Removal (c2s 0x0FB): refused when Storage would overflow (its 28 slots go); else a naked 0x026, 0x01F lock 0 for each
  worn item, exdata[10..17] zeroed, 0x01C, 0x020, 0x01D; the naked record stays on the slot and is used when it is
  installed again.
- The cap (FUN_101f42e0; FUN_101f4190 / FUN_101f41d0 count Safe and Safe 2, any floor, exdata[1] & 0x40): moogle line
  7031 0x63; LSB has no cap. An event or a zone change ends layout mode as usual; the inspect broadcasts 0x838 close the
  window.

## Layout mode: piece colours and pulses (2026-10-26)

client/layout.rs (`Pulse`, `frame_colors`, `see_through`, `walk`); furniture.rs `pulses`, `actor_pieces`.
- Only actor pieces change colour (skinned furniture, mannequins): XiFurnitureActor's colour method (vt +0x30) is the
  empty FUN_10081d30 (section "Mog House furniture"). FUN_101cea80 sets one piece, FUN_101d39a0 every piece.
- Pulse (FUN_101ce9e0 sets +0x24 level 0x80, +0x26 step -8, +0x28 count; FUN_101ce900 each object update while the
  piece is the selected one, states 1..4): level += ticks x step; under 0x20 back to 0x40 rising, at 0x100 to 0xff
  falling; one pulse counted when the level lands on 0x80 (so rising: whole 8-steps from 0x40); count -1 = for ever.
  Colour = alpha << 24 | level x 3, alpha 0x40 in states 1 / 2 unless a mannequin (type 14), else 0x80; the pieces on
  the selected surface pulse with alpha 0x40. Count 0: nothing set. Ours steps whole ticks (the rest kept).
- When (callers of FUN_101ce9e0 / FUN_101d39a0): a new selection by the arrows (FUN_101d4d90) sets every piece to
  0x80808080 and every pulse to -1; picking up (FUN_101d37e0) every piece 0x80606060 and the held one (with its tops)
  pulses -1; placing or cancelling an installed piece (FUN_101ce360) 0x80808080 (a cancelled new piece leaves the
  dim); mode 1 entry / exit (FUN_101d3380 cases 1 / 0) 0x80808080; mode 4 entry (FUN_101d3910) the mannequin pulses
  4 times. Pulses live with the piece objects, so a count of -1 carries into the next layout session (ours:
  `furniture::State::pulses`, cleared with the room).
- Mode 4 (FUN_101d4760 then FUN_101d4310, before the objects update FUN_101d5120, so the pulse wins): a Bresenham
  walk from the mannequin's cell to (10, 13), each cell's floor and top pieces 0x20202020; the piece under the
  mannequin (level != 0) and the mannequin 0x80808080. As read, the error subtracts the signed run, so a walk towards
  lower x or z steps the other axis at every cell once the error passes the run (kept).
- Our actors take it as Actor.alpha / rgb (the op 0x29 path): the lit colour clamps at 1 before MODULATE2X as in
  D3D's fixed function, so on bright surfaces only the dim end of the pulse shows.
- Live (Lnxcsfix, a Mithra and a Galka mannequin): the selection pulse logged on the Galka (0x70..0xef levels), the
  hold's 0x60 dim on the Galka while the Mithra was held, all back to 0x80 after the cancel.

## Moogle menus: the mouse (2026-10-26)

- moogle.rs `pointer` (winhits.rs): myroom / mogext, the storage menu, mogpost, jobchang and jobcselu as the generic
  window on whichever has the focus; nothing while a storage view is up (the item lists take the mouse).
- Live (Lnxcsfix in its San d'Oria house): hover Change Jobs, click Storage, hover Mog Sack, right clicks back out.

## Mog House layout mode: the mouse (2026-10-26)

- layout.rs `pointer` (winhits.rs): the rmlo windows and bankmenu as the generic window (hover moves the cursor, a
  click on the cursor's row is Enter, a right click over the window Escape); the furniture list's rows (inventor's
  rect, ROW_PITCH) as the item list. The dressing windows (mannequin.rs) have theirs. Nothing while a confirm is up.
- Live (Lnxcsfix, its Mog House): hover rmlo1 Back / Remove All moved the cursor; a click on Layout opened bankmenu; a
  click on Mog Safe opened the (empty) list; a right click on the list went back to select mode (as Escape,
  FUN_101f42e0); Enter reopened rmlo1 and a right click closed it.

## Mog House: the item-gated NPC (FUN_101d4c80) (2026-10-26)

- Table 0x103383d8 (rows of 0x84 bytes: up to 32 item ids, then a u16 model at +0x80); this build has one row: items
  0x1aa Orchestrion, 0x11e Nanaa Mihgo Statue, 0x11f Nanaa Mihgo S. II, model 0x737. The scan of the installed pieces
  (FUN_101d...: type 10 / 12 / 14 with the installed bit on the other floor) sets myroom +0x44 bit k (FUN_101d4ba0 via
  FUN_101d4c20's row / index) and clears it when taken away (FUN_101d4be0). Each frame FUN_101d4c80 shows (FUN_10085990)
  the zone NPCs (+0x78 0x01xxxxxx, model ready) whose +0xfc model is the row's while the row's word is set and the
  house allows it (FUN_101d5fe0), else hides them (FUN_100859d0(0)), and sets their +0xa0 object's +0xc0 to 1 / 2 by
  the layout view.
- LSB spawns no NPC with model 0x737 (npc_list looks): nothing to show or hide there, not built.

## Mog House furniture: the l_01 light (2026-10-26)

- Correction: XiFurnitureActor is lit as scenery, not as an actor. Its draw FUN_101844c0 (from FUN_100c4c20 with the
  zone renderer DAT_10631f24) sets the directional light, ambient and fog with FUN_1018b9a0 / b9e0 / ba20 mode 0 (the
  background group) and area 0, as the scenery frame does; no material light factor (one fixed zone material). Skinned
  pieces and mannequins take the actor path, as ours already does.
- Its one point light: with the myroom object set, the light-table entry keyed 'l_01' (FUN_10178760) in the first
  point slot (+0x394b0, D3D light 1), else that slot off. Every Mog House scene (389 / 390 / 391, 2F 83806..83809)
  lists only 'l_01', fed by an auto-start world generator; the room and the actors on its floor already took it.
- Ours: render set_furniture gives every furniture instance lights [slot of 'l_01' + 1, 0, 0, 0] (furniture_lights),
  kept in furn_inst for move_furniture.
- Live (Lnxcsfix in the San d'Oria house, Simple Bed / Desk + Porcelain Flowerpot / Fire Lamp / aquarium / Imperial
  Standard; before / after shots, ~/ffxi/lab/scratch/furnlight/cmp_*.png): the bed's top, the banner and the aquarium
  frame warm slightly; walls, rug and actors unchanged. Pieces near the walls change little (our point-light falloff,
  below).
- Open (below): the scenery ambient may be twice retail's (D3DRS_AMBIENT = ftol(ambient x 128)); the 3 blended pieces
  keep z writes in retail *(inf)*. Neither changed.

From the research notes:
- FUN_100c4c20 (XiModelActor draw, vt +0x288): a 0x16c-byte instance record at actor+0x5c8 (+0x18 the MMB, +0x40 the
  world matrix, +0xd4 mirror 0); +0x774 > 0 (a ship's 4-frame delay) counts down without a draw; then
  FUN_101844c0(inst, the '_' flag +0x770) with ECX = DAT_10631f24. Ships ('fune' / '_fun') draw through it too.
- FUN_101844c0 states: LIGHTING 1; one-light mode (zone+0x394a4 == 0): FUN_1018b9a0(light, 0, 0) into +0x394a8;
  two-light mode (bump mapping off): FUN_10188b70's bg sun and moon into +0x394a8 / +0x394ac ('l_01' then is D3D
  light 2); AMBIENT from FUN_1018b9e0; FOGENABLE 1 (table fog LINEAR with device +0x92d, else vertex fog, RANGEFOG
  +0x92f); SetMaterial zone+0x3913c (diffuse 1, ambient 0.7, emissive 0, power 50; with the COLOR1 sources only the
  emissive 0 counts); stage 0 MODULATE2X / MODULATE4X, WRAP; ZBIAS DAT_10632038 = 0; '_' -> alpha test GREATER 0x60;
  SRCALPHA / INVSRCALPHA; cull CCW (CW when mirrored). Per 0xc0-byte piece: light 0, ambient and fog set again;
  piece+0x24 (MMB bit 29) -> CULL NONE (148 of 658 pieces); ALPHABLENDENABLE = piece+0x20 (MMB bit 31). Exit: AMBIENT
  0, ALPHATEST 1, CULL NONE, the 'l_01' slot off; light 0 stays on.
- FUN_1018b9a0 / b9e0 / ba20 (out, mode, area); a non-zero area swaps to FUN_101889c0(area). Mode 0 (bg group):
  direction env+0x14c, diffuse env+0x16c x [env+0x18]+0x44, ambient env+0x104, fog end / start [env+0x18]+0x3c /
  +0x40. Mode 1 (actor group): env+0x17c, env+0x19c x +0x24, env+0x84, +0x1c / +0x20. Callers: the scenery frame mode
  0, area 0 (per instance its area, FUN_1017c9c0); the actor update (0x100a5d1c) mode 1 while actor+0xa8 == 0, else
  0, area actor+0x5e4 (the writer of +0xa8 not traced; setter 0x10082374); furniture mode 0, area 0. AMBIENT bytes =
  ftol(min(c, 1) x 128.0) in both modes; the light's Ambient (DAT_1065ca34) is never written (inferred 0).
- Light table in this build: DAT_10632040 (256 x 0x70), cleared by FUN_101784e0; the zone load FUN_1017a6d0 ->
  FUN_10178720 (find or allocate), DAT_1065c4d8 the index map. The element (FUN_10056400, dtor FUN_10056390): the
  first draw FUN_10178610 writes I 0 (Att2 1, Theta 0: one frame at "I = 1"; ours writes the full I at once, not
  visible); later draws FUN_10178530.
- 'l_01' generators (attach 0, flags 0x1000, one kind-0x47 element, op 0x58 (range, I, 0, 0), no update ops):
  389 San d'Oria (-0.028, -4.832, -0.078), bytes 99 73 3d, range 9, I 25; 390 Bastok (-0.028, -3.174, -0.078), f2 b7
  63, 11, 10; 391 Windurst (-0.028, -3.051, -0.078), 99 73 3d, 12, 25; 83806 2F (0, -4, 0), 80 67 46, 11, 24; 83807
  (two identical) 94 75 40, 11, 24; 83808 (0, -5.3, 0), 80 67 46, 32, 24; 83809 (0, -4, 0), 36 36 36, 11, 10 (flags
  0x40001000, update op 0x2e (40, 50)). Collision objects naming it: 389 9 of 10, 390 / 391 6 of 7, 2F all.
- The blended pieces (bit 31: items 113 Cleaning Tool Set, 203 Bomb Lantern, 221 Arcane Flowerpot): retail keeps z
  writes on and bias 0 (inferred), unsorted, in the actor pass; ours uses the scenery blend pipelines (no z write,
  bias -8).
- Open: retail's scenery AMBIENT (set at 0x1017bd24 from FUN_1018b9e0 mode 0) is ambient x 128 / 255, about half;
  ours lit_zone adds bytes / 255 unhalved (lit_actor halves), so scenery and furniture shadow sides may be twice as
  bright; to be checked against a retail screenshot first. Our point lights fade by (1 - (d / R)^4)^2 where retail
  cuts hard at R: San d'Oria at d 7.3 (R 9) retail adds 0.47 C, ours 0.47 x 0.32 C. The two-light mode is not
  modelled for scenery or furniture.

## Mog House gardening (2026-10-28)

Ours: client/garden.rs (replacing layout mode's stand-in /garden).
- /garden (its gate in textcmd.rs, plus ours: not while gardening) opens bankmenu for the Safe (myroom mode 2);
  Escape ends it. A Safe with no installed pot: moogle 0x3b. Else mode 3: furnished rooms (myroom::has_floors) hide
  the player at the room's middle with focal 350 and frame the pot under the list's cursor (FUN_101d4500: look 0.4
  above it, eye 1.5 from it toward the room's axis, eased 0.3 a retail frame); context 0x42 holds the player.
- The pot list (inventor with the pot source): installed flowerpots of that Safe in slot order; every open says
  0x3d (furnished 1F); the row last entered comes back as the top row (FUN_101f7080). Enter opens the stage's
  window (table 0x103854f4; dried plnt6; from stage 12 gardening ends); Escape ends gardening (myroom's menu again).
- plnt1..6 (stacked on the log): Examine (c2s 0x0FD and the moogle's line by stage, one of two at random; dried
  0x8b), Plant Seeds / Feed Crystal (bankmenu, then the seed list (type 11) / crystal list (0x1000..0x1007), moogle
  0x4b / 0x4c; Enter asks 0xc 0x30 / 0x32 with 0x53 / 0x54; Yes c2s 0x0FC), Harvest / Dry Flowers / Empty Pot (0xc
  0x33 / 0x31 / 0x34 with two moogle lines each; Yes c2s 0x0FE flag 0, 0x0FF, 0x0FE flag 1). Any answer brings the
  pot list back. A stage change of the current pot (s2c 0x020) closes its windows and the prompt and reopens the list.
- Rooms without furniture (rent-a-rooms): the moogle goes over (0x50, the control lock, file 0xbf8's 'main' on it;
  the list on its first frame; after 180 ticks hidden, 0x51) and comes back on leaving (fades in over 180 ticks,
  0x52), also when it never left, as read. Not seen live.
- Seen live 2026-10-28 (Lnxcsfix's San d'Oria Mog House, seven test pots at stages 0, 1, 4, 9, 10, 11 and dried; both
  UIs): sow (LSB 0x084 "Your moogle plants the bag of herb seeds"), feed (0x088), harvest (0x086: 16 rock salt),
  dry (0x085), Examine with LSB's "Seeds sown / Crystal used" lines, Empty Pot, the dried pot's plnt6, leaving.

From the research notes:
- Paths in: /garden (id 0x83, flags 0x11) or myroom row 4 "Gardening" (FUN_10145460 case 4 runs "/garden" and closes
  myroom). Nothing in the world: flowerpots are furniture actors with +0xc0 = 2 (not targetable), and layout mode
  gives a pot plain rmlo2.
- The /garden gate (FUN_1007e8d0), in order: zone flag 0x100 (FUN_101cc070(0)); a Mog House scene (FUN_100f9680);
  visiting -> 7 0xbc; the myroom object; the status gate FUN_101cc0d0(0x44, 0); the job-change cooldown
  (FUN_101039e0() <= myroom window +0x18); the window manager busy (FUN_10160c80); the moogle away -> 7 0x48; then
  FUN_101d3380(2, -1, 1). No furnished-room or open-to-visitors test. Its flag 0x10 makes FUN_10081230 refuse it in
  layout mode (7 0x50).
- Names: myroom = DAT_106631d4 (mode +0x1c, previous mode +0x1e, objects +0x4c, the away timer / state +0x3c / +0x40,
  selected entity +0x7e6, saved focal +0x7f4); pot source DAT_10664420 (vt 0x10338030; +4 container, +8 "list was up",
  +0xa saved row, +0xc the current pot), seed source DAT_10664424 (vt 0x10337f60), crystal source DAT_10664428 (vt
  0x10337fc8); the one item list "menu    inventor" DAT_10663740 swaps sources (FUN_101f23a0); comyn DAT_10664520.
- Mode 2 opens only bankmenu (LAB_101d3bf0: cancelled -> mode 0; picked -> container 1 / 9, mode 3). Mode 3 entry:
  FUN_10207360 counts type-12 records with exdata[1] & 0x40 (none: moogle 0x3b, mode 0); furnished or off 1F
  (FUN_101d5fe0 / FUN_101d6020): context 0x42, the list with the pot source, lock-on released (FUN_10157660(0)); else
  FUN_101d55d0(0) (the trip); then targetwi, menuwind, roommenu and mogpost close.
- FUN_101d4d90 (furnished rooms), on a mode change but 0 -> 2: 2 -> 3 the player camera off (FUN_100842d0), the player
  +0xb2 |= 0x10, its position DAT_1037eba8[floor] = (0, 0, 0) 1F / (0, 0, -9) 2F, the saved focal = camera +0x2f4,
  focal DAT_1037eb94[3] = 350; -> 0 the reverse (FUN_10084210, focal = +0x7f4). Quirk as read: cancelling bankmenu (2
  -> 0) runs it too, putting the player at the room centre with the saved focal.
- Pot camera (FUN_101d4500) constants: DAT_1032df40 0.4, DAT_1032a3ac 1.5, DAT_1032b15c 0.3 (per frame); P = the pot
  actor's +0x734; nothing when (-P.x, 0, -P.z) is zero; then FUN_101d4310 tints from the pot. Vector: P = (4.5, -0.5,
  -3.9) -> look (4.5, -0.9, -3.9), eye (3.36647, -0.9, -2.91760). The link-999 ceiling stays drawn in mode 3.
- The moogle's trip (FUN_101d55d0 / FUN_101d5410, every frame unless furnished on 1F): +0x3c starts at 180 and drops
  to trunc(t - frame ticks) a frame *(inferred: 3 s at 2 ticks a frame, shorter at high frame rates through the
  truncation)*. Going: DAT_10482f18 = 1 (the control lock), 0x50 on 1F, scheduler 'main' of file 0xbf8 on the moogle
  (FUN_10062e20) unless it runs; on the first frame FUN_101590a0 (target dropped *(inferred)*) and the pot list; at t
  < 0 FUN_100a17f0(1) (entity +0x120 bit 15: model hidden), lock 0, 0x51 on 1F. Back (FUN_101d55d0(1)): lock 1, shown,
  alpha ((180 - t) x 0x80) / 180 through vt+0x2c / +0x30, at t < 0 lock 0 and 0x52 on 1F. Called by the pot list's
  Escape when unfurnished or off 1F, and by mode 0 in an unfurnished room from any other mode. Quirks as read: in a
  rent-a-room cancelling bankmenu or having no pot plays the return though the moogle never left; on 2F the Escape
  plays it too (no line; FUN_101d5580 keeps the 2F moogle at y 100).
- The pot list: iteminfo mode 0 stacked on the log, place (16, 48) group 0x10, help 0xe 3, cursor memory, Left / Right
  pages of 10; rows type 12 with exdata[1] & 0x40 (installed pieces are LockFlg 5) in slot order (view 3); every open
  says 0x3d when furnished on 1F; close stores the row (FUN_101f7100); reopening with FUN_101f7080(+0xa, 0) puts the
  saved row on top. Per frame (FUN_10207490) and on cursor messages FUN_101d3880(slot, c): every object state 0, the
  pot's object state 3 with 4 pulses (FUN_101ce9e0(4), invisible on MMB pots), +0x7e6 = its entity.
- plnt windows: registry flags 0x00021002, layer 2, group 4, title 0xd 0x59 "Gardening", rows 88 x 16 at (21, 5 + 16
  (n - 1)), no disabled sprites, x 16, y stacked on the log. Rows (windowps -> help 0xe): plnt1 61 Examine 0x171, 60
  Plant Seeds 0x172, 102 Exit 0x173; plnt2 Examine, 58 Dry Flowers 0x174, 63 Empty Pot 0x175, Exit; plnt3 Examine
  (0x176), 62 Feed Crystal 0x177, Dry, Empty, Exit; plnt4 Examine (0x176), 64 Harvest 0x178, Dry, Empty, Exit; plnt5
  Examine, Harvest, Exit (never opened; its Exit only closes); plnt6 Examine, Empty Pot, Exit. Links wrap. A focused
  plnt window sets DAT_1057876c +0x74 bit 0 (FUN_10206b20), which stops the target keys.
- The seed / crystal lists: rows item type 11 (every one, though LSB takes only 572..575, 1236..1238, 2235) / ids
  0x1000..0x1007 (no HQ crystals); both open hooks rebuild the Mog Safe's view (DAT_10666e30) even for Safe 2 (quirk
  as read); Enter closes the list and asks; the crystal Enter plays no sound (as read). The seed list's Escape keeps
  the plnt window, the crystal list's closes plnt1..6.
- A stage change (FUN_101cda60 from FUN_101ce7a0, per flowerpot object, exdata[0] against the cached +0x2a): the old
  plant model goes; with a new stage != 0 and this record the current pot in mode 3, plnt1..6 close, comyn is
  cancelled without its callback and the pot list reopens if it was not up (+8 == 0). Drying is not compared.
- c2s bodies (offsets with the header): 0x0FC (0xc) @4 pot item, @6 added item, @8 pot slot, @9 added slot, @0xa pot
  container, @0xb added container; 0x0FD (8) @4 item, @6 slot, @7 container; 0x0FE (0xc) the same, @8 CancellFlg (0
  harvest, 1 Empty Pot); 0x0FF (8) as 0x0FD. Queued with a nonzero key: no 1 s throttle. s2c 0x0FA is a no-op
  (LAB_100f0c70).
- Flowerpot exdata: [0] stage; [1] bit 6 installed, bit 7 dried (bits 0..1 floor); [2] / [3] crystal elements 1..8
  (crystal 4095 + e); [4] kind 1..8 (fruit, herb, grain, vegetable, cactus, tree cuttings, tree saplings, wildgrass);
  [5] bit 0 examined, bits 1..7 strength; [6..9] column, level, row, rotation; [12..15] / [16..19] time planted / next
  step (Vana'diel seconds). The client reads [0], [1], [4] and the place only. Stages: 0 empty, 1 seeds, 2 / 3 / 5 / 6
  / 8 sprouts, 4 / 7 waiting for a crystal, 9 blooming, 10 ripe, 11 wilted.
- Texts: moogle lines 7031 0x3b, 0x3d..0x57, 0x8b (0x3c has no caller); system lines 0x84 sow, 0x85 dry, 0x86 harvest,
  0x88 feed, 0x89 nothing to pick; Examine's 7027 256 / 257 / 258 (259, two crystals, LSB never sends); prompts group
  0xc 0x30..0x35.
- Open: what 0xbf8's 'main' shows *(inferred: a vanish effect)*; a plnt window left under the seed / crystal flow and
  resumed by the group walk on a stale pot (not seen); the item list's generic Escape sound; container 9's view order
  in the Safe 2 lists (FUN_1021c210's upkeep); /garden typed in mode 3 (only FUN_10160c80 could stop it; read
  literally the focal becomes DAT_1037eb94[2] = 0.0 and the saved focal 350).

## The Mog House door's target arrow (2026-10-29)

- The client's "Door: Back to Town" (FUN_101d2cc0) is an XiDoorActor like the server's doors: FUN_101d2ff0 makes
  it at the `_720` record's position (FUN_100ad010: record +0xac..+0xb4, the box centre), and its screen point is
  FUN_100ac390's (the position, unlifted). Ours took it for a modelled actor and pointed at the mesh top (above the
  arch); it now uses the position, as the other doors.
- Its entity +0xee is 3, which is SubKind 2 + 1 (a door, kind bit 0x20 in FUN_1008e290), not the lift kind 3 we had.
  FUN_1008e290 gives a door 2 (NPC) | 0x20, so F10 / Alt+F8's NPC-or-monster pick (0x12) takes doors too; ours gave
  doors 0x20 alone. Heads never turn to the Mog House door, as to the others.
- Seen live (Lnxcsfix in its San d'Oria Mog House, Tab twice, locked on): the arrow sits in the middle of the doorway.

## Mog House: the item-gated NPC, built (2026-11-01)

- Correction and completion of "Mog House: the item-gated NPC (FUN_101d4c80)": the row table at 0x103383d8 holds u32
  item ids (up to 32 per row, rows of 0x21 words), the u16 model at +0x80 (0x10338458); one row: 0x1aa, 0x11e, 0x11f,
  model 0x737. FUN_101d4c20 gives row x 32 + index; FUN_101d4ba0 / FUN_101d4be0 set / clear that bit of myroom +0x44.
  Set by the scan FUN_101d2b10 for an installed piece on the other floor and by FUN_101d39e0 when a piece on this
  floor gets its object; cleared by FUN_101d5140 when the object goes. So: any row item installed, either floor.
- FUN_101d5fe0 = S+0x40db1 bit 4 clear = S+0x40db0 bit 12, set at the zone-in from FUN_100f9650 (myroom::has_floors).
  In a room without floors (rent-a-rooms, the Mog Garden) the row's NPCs are always hidden.
- FUN_100859d0 sets the model's +0xb2 bit 3 (hidden), FUN_10085990 clears it; FUN_10083430 rejects any +0xb2 != 0,
  so a hidden one is not targetable. FUN_101d4c80 runs every frame of the myroom update (FUN_101d4a20, game mode 0x60).
- Seen on a server that sends it: the Symphonic Curator (model 0x737) in Ru'Lude Gardens' rent-a-room, which ours
  drew (a black 3 mm stand-in) and let be targeted. Ours: furniture::gated_hidden in event::hidden (drawing, plates,
  picking, Tab, the target drop). Not seen live in a furnished room with an Orchestrion.

## Mog House: the Symphonic Curator's place (2026-11-01)

- The item-gated NPC (model 0x737, the 3 mm black stand-in) stands where the server puts it: in a Windurst nation house
  at (2.0, -7.5) by the door, while the Orchestrion that unlocks it is ordinary furniture wherever it was placed. Only
  FUN_101d4c20 / FUN_101d4c80 read the gated table; nothing moves the NPC onto the furniture. The original client does
  the same (user, 2026-11-01): an invisible target by the door. Not a bug.

## Furniture: blended meshes keep their depth writes (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch7.md item 23): furniture and ship models are drawn
  by FUN_101844c0 in the actor pass. Per mesh it sets ALPHABLENDENABLE from the mesh's bit-31 flag, but it never sets
  ZWRITEENABLE and never sets ZBIAS, so the blended meshes keep the pass's depth writes (on) and bias 0. There is no
  depth sort either: meshes go in file order, instances in actor order.
- The zone scenery draws (FUN_1017c9c0 / FUN_1017de20) do the opposite: a bit-31 mesh gets ALPHABLEND on and
  ZWRITE off. So retail's depth behaviour differs between scenery and furniture. This also answers MODLOG L4325 for
  scenery.
- Ours used the scenery blend pipeline for furniture (no depth write, bias -8). render/mod.rs now has furniture
  copies of the two blended classes with depth writes on and no bias, used for furniture and for ship models.
- Inferred: the depth compare. Retail leaves whatever the actor pass set; ours uses Less, as the opaque classes do.

## Moogle motions: the NPC we talked to goes first (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch6.md item 17): S+0x40daa holds the index of the
  NPC we last talked to. The talk action FUN_1007bf30 writes it after the request goes out, unless we are dead
  (status 2 / 3). It is cleared at zone-in (the 0x00A handler), at the event end (FUN_100ae3f0) and per frame by
  FUN_10096640 once that actor is gone.
- The moogle actor FUN_100a0080 tries that index first, so with several moogles in range the one spoken to plays the
  `17 n` motion. FUN_100a0010 also requires the actor kind +0xee to be 1 (a PC-look NPC marked talkable), 2 (a
  model-id NPC) or 7 (0x00E SubKind 6) beside the model check.
- Ours: World::talked_index, written by client/event.rs's talk, cleared on zone-in, at the event end and when the
  actor leaves. moogle::moogle_actor prefers it and now applies the kind test (our sub_kind 0 / 1-with-npc_pet / 6).
- Not built: retail also sets a "watch it" flag when the target's +0x128 bit 5 is clear, and clears the index when
  the actor becomes both talkable and +0x124 bit 12. Neither changes which moogle plays in practice.

## The Mog House door menu drawn again (2026-11-05, reported on [Reddit](https://www.reddit.com/r/FFXIPrivateServers/comments/1xla0lk/comment/19s664xtf8pky/))

- The classic UI never drew "mogdoor" (the exit menu when the house's exits are unlocked: Stay, Area you entered
  from, Change floors, Select an area): myroom::WINDOW was the 16-byte padded "menu    mogdoor ", while layouts are
  kept trimmed (dat::ui::norm_name), so the window lookup, its children (the mouse rows) and the drawing all missed.
  The keys still worked, so the menu answered while invisible. The name is now trimmed, and UiFile::menu trims the
  name it is given, so a padded name finds its layout. The Modern UI draws its list and was not affected.

## The Mog House door swings open (2026-12-03)

- User report: leaving the Mog House, retail's door swings open before the zone fades; ours did not move.
- Retail (FFXiMain 30261006_0 decompile): the client-made door is a plain door. FUN_101d2ff0 makes an XiDoorActor
  (FUN_100ac8e0) and calls FUN_100acba0(0x3032375f, `_720`), the same set-up as a server door: RID box +0x870,
  collision on, door group +0x664, open / clos into +0x884 / +0x888.
- Opening any door is FUN_100ad1e0(keep_solid): the open scheduler, +0x87c = its resource +0x7c (data u32 @0x1c, the
  header length in ticks), and the box off unless keep_solid. FUN_100ad270 closes (clos, box on). FUN_1008c6c0 (server
  door states) uses both: 8 / 0x1a / 0x1d FUN_100ad1e0(0), 0x2d FUN_100ad1e0(1), 9 / 0x1b / 0x1e / 0x2e FUN_100ad270.
- FUN_100ac4e0 (per frame) counts +0x87c down by the frame's ticks and, when it drops below 1, calls +0x880 once and
  clears it. The countdown runs only after a scheduler was found, so with no open scheduler +0x880 never runs.
- The exit: the menu's choice (FUN_101d6540) and the prompt's Yes (LAB_101d5f90) set door +0x880 (LAB_101d6190 /
  LAB_101d5f70) and call FUN_100ad1e0(0). They also set DAT_106631d0 (the door no longer talks; ours
  leaving_room) and DAT_10482f18, the control lock (ours control_lock on the door, taken in leave_room, so no walk
  or c2s 0x015 through the swing; released by the zone change). DAT_106218e6 is set too (not copied: only ever
  written, no direct read found). The callback sends c2s 0x05E 'zmrq' through FUN_1008aec0 (mode from the menu
  +0x15, or 0 from the prompt). So the request goes out when the swing ends, 63 ticks in every nation's room
  (60 in Whitegate's).
- Ours: the door entity has door = `_720` (myroom::DOOR), so it uses the shared door path: client/doors.rs open /
  close (FUN_100ad1e0 / FUN_100ad270, used by server doors too), Doors.swing (+0x87c / +0x880, kept across a
  restart), Effects::door_scheduler_len. leave_room opens the door with the 'zmrq' send as its end. Picking it with
  the mouse now uses the `_720` RID box (+0x870), as retail does, and not the 0.5-tall box (that was only because
  door was 0). The occlusion query skips it (never culled, +0x12c bit 17).
- Mog Garden (0x2d4) and the Feretory (0x2d9) have no `_720`, so no door (FUN_100ad010 fails, FUN_101d30b0).
- Test: doors::tests::mog_house_rooms_have_door_data (every room with a door: two parts, an open with a length).

## Mog House layout: the held piece's turn keys (2026-11-15)

<!-- dll-build: 30261102_0 -->

Queue row 154, opened by the re-baseline to 30261102_0. It corrects three things in "Mog House layout mode"'s
"Held keys" note, two of which were already so in 30261006_0. All addresses are build 30261102_0 (the old ones in
brackets).

**The function.** FUN_101cf930 (FUN_101ce360) is the held piece's key handler in context 0x42, read from Ghidra's
C and checked in the disassembly (0x101cfae9..0x101cfc67).

- Gate FUN_10160380, Enter 0x8f, Escape 0x90: as before.
- Arrows 0x34, 0x33, 0x31, 0x32 (mode 0): each one that is down runs FUN_101ce670 once. Only the last call's
  result counts: when it moved, FUN_101d6c70(0) (SE 8058) and return. When it did not move, the function goes on to
  the turn keys in the same frame. Ours returned on any arrow.
- Turn keys 0x8d (rot - 1, 3 after 0) and 0x8e (rot + 1, 0 after 3), mode 1, both read every frame, one after the
  other. **New in 30261102_0:** each step is skipped while FUN_101d01b0 (flag bit 0 of the 'furn' entry: a wall
  piece). In 30261006_0 a wall piece's +0x20 changed and nothing else happened; now nothing changes at all.
- When +0x20 changed (0x101cfb4e compares with the value saved before the keys):
  1. w0 = FUN_101d00c0() / 2 and d0 = FUN_101d0110() / 2 (0x101cfb5b, 0x101cfb69). Both read +0x20, which is
     already the new turn.
  2. FUN_101cf520(rot), then FUN_101cf360 puts the model at its place.
  3. w1 and d1 the same way, then FUN_101ce720(w0 - w1, d0 - d1). Because step 1 runs after the turn, the
     arguments are always (0, 0): there is no re-centring, in either build. FUN_101ce720 still clamps the turned
     footprint to the floor's bounds (FUN_101ce490), and when that moves the piece it sets the level (0, or the
     cells' for a stackable piece) and carries the pieces on it by the same cells (FUN_101ce860).
  4. FUN_101d01d0 (flag bit 2, stackable): level = 0, then the height / 10 (FUN_101d73c0 -> FUN_101d01f0) of the
     last cell of the footprint (x < 0x14, z < 0x1a) that has one. A piece that is not stackable keeps its level.
  5. FUN_101d6c70(1) (SE 8059).
  In 30261006_0 steps 1 to 5 were inside `if (!wall)`; in 30261102_0 the wall test moved to the keys, which is the
  row's "re-centring before the FUN_101d01d0 test". The order of the steps did not change.

**The pieces on it.** FUN_101cf520 (FUN_101cdf50), for a surface (FUN_101d01c0, flag bit 1) with pieces on it
(+0x6c, +0x70..), first calls FUN_101ce8a0(piece on it, the surface, rot) (FUN_101cd2d0) for each:

- rx = its +0x14 - the surface's, rz = its +0x1c - the surface's.
- A four-way switch on rot (table 0x101ce968) whose two targets, 0x101ce8d2 and 0x101ce8f2, are the same code:
  new rx = FUN_101d00c0(surface) - rz - FUN_101d0110(piece), new rz = the old rx. The surface's width is the turned
  one, the piece's depth is the one before its own turn.
- Its +0x20 goes down by one (3 after 0), whichever way the surface turned.
- +0x14 = the surface's + rx, +0x1c = the surface's + rz; FUN_101cf520 and FUN_101cf360 for it. Its level stays.

So they turn with the surface about its first cell, always in the -1 direction: right for 0x8d, and for 0x8e
the surface turns one way and the pieces on it the other. The old note said they move without turning; that was a
misreading, FUN_101cd2d0 did the same in 30261006_0.

Escape's FUN_101ce520(6) also runs FUN_101cf520 on the surface before it empties +0x6c, but each piece on it is
then put back from its own record, so nothing shows.

**Ours.** `layout::rotate` (layout.rs): false for a wall piece; else the turn, the pieces on it by FUN_101ce8a0,
`shift(0, 0)` for the clamp with its delta given to the pieces on it, and a stackable piece's level over its new
cells. `held_keys`: each arrow's delta goes to the pieces on it as it happens, only the last arrow decides the
sound and the return, and the two turn keys together cancel. Tests `turns`, `rotate_and_walls`, `live_room`.

Not checked against a retail client on screen: the trace is the DLL only.
