# Network and the map session

The zone session, packets and entity updates, datagrams, send rate, server differences.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Zone (xi_map, UDP 54230)
- 28-byte header: u16 our seq, u16 last server seq seen, u32 time @8. Sub-packets: u16 (id:9 | size:7 in
  4-byte units), u16 sync (must be our current seq).
- First datagram: raw 0x00A + MD5 trailer, unencrypted. Retry it: the zone learns of the session ~0.2 s
  after the lobby's 0x0B. LoginPacketCheck = byte sum of packet[8..92].
- Later: Huffman-compressed payload (leading 0x01, LSB-first), u32 bit count (+8), MD5, then Blowfish over
  whole 8-byte blocks after the header.
- Blowfish variant: F = ((S1[b]&1)^32) + ((S3[a]&1)^32) + S2[c] + S0[d]; key bytes sign-extended in the
  key schedule; key = MD5(20-byte session key) cut at first zero byte. Matches LSB blowfish.cpp (test).
- Compression table source: FFXiMain.dll `.data` VA 0x10355aa8 (file 0x37ea8), 256 packed 9-byte records
  `{u8 sym, u32 code, u32 bits}`, sym = (i - 0x80) & 0xff. Encoder builder 0x100dcae0, tree builder
  0x100dcb90, decompressor 0x100dcc90, net init 0x100f6a30. Regenerates LSB compress.dat and
  decompress.dat byte-for-byte (`~/ffxi/lab/compress_re/gen_tables.py`); Rust test checks equality.
- FFXiMain.dll code is packed: `.text` has no raw data; LZSS stream in section `POL1` (0x1df410 bytes)
  unpacked by the stub at entry 0x10b93410, real entry 0x1030bceb. Flag byte MSB-first, 1 = literal,
  0 = `b0 b1`: offset `((b0<<8)|b1) & 0xfff` (0 ends), length `(b0>>4)+3`. Unpacked PE for Ghidra:
  `~/ffxi/lab/compress_re/unpacked/FFXiMain_unpacked.dll`.
- Zone scenery DAT = file id 100 + zone (verified zone 231 -> ROM/1/32.DAT, 2150 chunks).

## Zoning (verified 231 -> 230 live)
- RID chunk 0x36: count @0x30, 0x40-byte entries at 0x40: pos, rot, scale (oriented box), name[8] @0x24.
  'z' + 8 chars = zone line (own tag + destination tag); 4-char 'z' names are arrival spots. Positions
  match LSB data/zones/*/zone.yaml exactly.
- Client sends 0x05E {u32 tag (first 4 chars), x, y, z (wire order), u16 ActIndex, u8 exit bit, u8 mode}.
  Server: 0x00B {u8 state @4 (2 = zone change, 1 = logout), u32 ip @8, u32 port @12}; reply 0x00D with the
  old key, then key counter += 2 and reconnect with 0x00A retries (server logs the session move).
- Zone change fade (user, 2026-10-25: a fade to black, then the new zone; a crossfade tried first was dropped): a
  touched zone line or the 0x00B arms a hold once a world frame was drawn (client/zonefade.rs). The next frame first
  copies the scene texture (still the last frame drawn, before the zone-in: 0x00B and 0x00A can come in one drain)
  and draws it over the scene, under the zoning fade, until the screen is black (the camera has moved on by then).
  The fade (0.4 s out) always runs to black; the new zone fades in (0.6 s) once it stands ready and is on the GPU
  (zone_uploading clear).

## Zone session
- New characters log in inside their intro cutscene (0x00A EventPara != 0); 0x0E7 logout is rejected
  `InEvent` until 0x05B ends it.
- After view 0x21 (create) the client goes straight in with the new character: LSB fills only its name and ids
  in the session's list ("We never _see_ the character", login_helpers.cpp createCharacter), so the select screen
  would show it as race 0 / no job / area unknown *(inf: from LSB, not traced in FFXiMain)*. Ours selects it by name
  right after the list (2026-10-22: a Mithra MNK from Windurst showed as a Hume male; the DB had race 7, mjob 2).
- LSB sends a 0-byte datagram when a session has nothing queued (map_networking.cpp send_parse: *buffsize = 0).
  Ours drops datagrams shorter than the header instead of disconnecting; a new character's first login hit it
  ("short datagram (0 bytes)") while the server had loaded it into Port Windurst fine.
- Status byte (LSB `xi::Animation`, data/enums/animation.yaml): 0 none, 1 attack, 2 despawn, 3 death,
  4 event, 5 chocobo, 33 healing (rest, also the logout countdown), 47 sit, 63..73 sitchair, 85 mount.
  POS_HEAD @0x1F in 0x00A/0x00D/0x00E.
- 0x037 (own status): BufStatus[32] @4, UniqueNo @0x24, flags0 u32 @0x28 (hpp bits 16-23, GraphSize 11-12),
  flags1 @0x2C, server_status @0x30, Flags2 @0x34, Flags3 @0x38, dead_counter1 u32 @0x3C (60 Hz; includes 6 min,
  the client forces home point below that), dead_counter2 u32 @0x40 (absolute: Earth s since the Vana'diel epoch)
  (corrected 2026-10-23; asm 0x1009d976..0x1009d9b1).
- 0x0DF (own/trust vitals): UniqueNo @4, Hp @8, Mp @0xC, Tp @0x10, ActIndex @0x14, Hpp @0x16, Mpp @0x17.
- Home point while dead: 0x01A {UniqueNo, ActIndex, u16 ActionID 0x0B, 16-byte union, StatusId 0 = accept}.
- 0x0E7 {u16 Mode, u16 Kind}: 1/1 = /logout. Server applies LEAVEGAME, which adds HEALING; disconnect after 30 s.
  Damage cancels healing.
- A character saved with hp 0 is re-killed on every 0x00A zone-in (loadDeathTimestamp -> Die), each time
  adding a KO to char_history. Retail never lets the dead walk or touch zone lines; the client must block it.
- Open: Djarum twice reached 0 HP with no mobs in the zone (Ronfaure has no spawn data on this server):
  once around a session timeout, once right after /logout in East Ronfaure (knelt, stood, died). Not
  reproduced in three tries; 0x029 battle messages now print in the chat log (see Combat), which should show the source.

## c2s 0x01A ActionID 0x14 (LSB SendResRdy) (2026-10-23)

- Builder FUN_100780d0 (all.c 89972; 5-argument wrapper FUN_100780a0): 0x1c bytes, UniqueNo @4, ActIndex @8,
  ActionID @0xa, four u32 params @0xc..0x18.
- FUN_100882d0 (all.c 106166): once DAT_1047d6a0 is clear and our actor has a model (+0x120 bit 9), it sends
  {own id, own index, 0x14, 0, 0, 0, 0} and sets the flag (retried each frame until the send works). The flag
  is cleared only by the zone-load reset FUN_10093720 (all.c 113539), so it goes once per 0x00B / 0x00A load:
  login, zone change, Mog House entry and exit. No other resend.
- Caller FUN_10096640 (all.c 115624, per frame) gates: 0x00A handled, FUN_10094190 set-up, c2s 0x00C sent, the
  entity wait DAT_10482f43 (0x00A SendCount u16 @0xac reached by distinct 0x00E actors with u32 @0x18 bit 16
  KingFlag, all.asm 167839, or 600 ticks; skipped in the Mog House, all.c 114158), game mode 0x60, in the Mog
  House the room object's +0x18 counted down from 0x14 per frame (FUN_101d2cc0 / FUN_101d4a20), and any zone-in
  event starts first.
- LSB: in the Mog House it runs SpawnConditionalNPCs, the only way the Mog House moogle (z 1.5, model 0x52) and
  the Symphonic Curator reach the client; elsewhere it sets requestedInfoSync and spawns NPCs / mobs.
- Ours (client/mod.rs res_rdy): once the world is shown, in the Mog House after 20 ticks of 1/60 s *(inf: the
  frame length)*, elsewhere when the KingFlag count reaches SendCount or 600 ticks after the 0x00A.
- FUN_100a1860 now prints nothing without a moogle actor, as retail.
- Live (Lnxcsfix, Mog House 1F): the moogle appears; Change Jobs WAR -> MNK -> WAR, each with the moogle's dance
  (file 5038 'main' on the moogle and us) before c2s 0x100.

## Entity size only from General updates (2026-10-24)

- GraphSize (0x00D / 0x00E Flags1 u32 @0x20 bits 9-10) comes with SendFlg.General (mask 0x04) only, like the other
  @0x20 fields: LSB's CEntityUpdatePacket and CCharUpdatePacket fill Flags1 under General, and a position update
  (mask 0x01) carries zeros there.
- Ours applied it on every update: a mob of size 1 (most LSB mob pools: 364 at 1, 147 at 2, 46 at 3, 234 at 0)
  went to info[10] (85 %) at each position update and back at the next General one. The user's "mobs constantly
  changing sizes" in Valkurm.
- Live (La Theine, 45 s): 79 mask-0x01 updates, all size bits 0; General updates (0x04 / 0x05 / 0x0f) carried 0 or
  1. The size now holds through the position updates.

## Resent datagrams (2026-10-24)

- FUN_100f76b0 (the zone receive): once connected (state 3), a datagram whose header u16 @0 is not newer than the
  last one handled ((last - seq) as u16 < 0x8000) is dropped and counted (FUN_100f7ab0 slot 2); a sub-packet whose
  sync is not newer is skipped (slot 4). Only an accepted datagram stores the new sequence (+8) and ack (+10).
- LSB (map_networking.cpp recv_parse): when our header u16 @2 is not its latest server_packet_id, it resends its last
  datagram unchanged. Our 400 ms datagram leaves before a late reply arrives, so a slow map server (15 bots) sent
  some datagrams two or three times, and we printed every battle line in them again (user's run, 2026-10-24). We
  now drop them as retail does.

## Listed-only NPCs: s2c 0x077 and TargetOffFlag (2026-10-25)

- 0x00E with mask 0x04, u32 @0x24 bit 31 (u8 @0x27 bit 7; asm 0x1009c3fb..0x1009c424) sets entity +0x13c bit 23; 0x00D
  never writes it. FUN_100cd040 (each frame from the actor update FUN_100c63d0): such an NPC whose UniqueNo is not in
  the s2c 0x077 list gets +0xb2 bit 7 (FUN_10085ac0: not drawn (FUN_10082d70 needs +0xb2 == 0), not targetable
  (FUN_10083430), no radar dot (FUN_102203b0)) and, once its `init` ran, a one-time effects kill (FUN_10085b10);
  listed, the bit clears and the effects restart (FUN_10085ad0). With the bit clear the block is skipped, so +0xb2 bit 7
  stays as it was (ours keeps `unlisted`).
- s2c 0x077 (LAB_10098f30): Flags u8 @4 bit 0, then UniqueNo[32] @8 copied to DAT_10480900 (FUN_10087ae0; zeroes kept,
  LSB's enableEntities({}) sends all zeroes). The zone load clears it (FUN_10093720 -> FUN_10093b10). LSB sends it from
  three scripts only (ROTZ 1 in Norg, CoP 1-1 in Lower Delkfutt's, Full Speed Ahead); "LSB never
  sends it" under "Compass radar dots" is out of date.
- About 103 LSB NPCs carry name_prefix bit 0x80 (@0x27): every town's Tales' Beginning (model 2433, the book) and its
  model 2478 glow (an invisible stub mesh with endless kir0 / cil0 / pou0 generators), the model-1525 "???" sets in
  Bastok Markets, Southern San d'Oria and Windurst Waters, Batallia Downs' Raptor's Food, Valhallan Rift, Talos and
  others. The user saw the Windurst Woods pair (0x10F11E0 / 0x10F11E1 at (90.3, -32.0)) drawn and targetable; retail
  shows neither.
- TargetOffFlag u32 @0x20 bit 19 with mask 0x04 (0x00E asm 0x1009c0a3, 0x00D 0x1009a477) sets +0x128 bit 4: never a
  target candidate (FUN_10083430 -> FUN_10084580) nor the claimed auto-pick (FUN_10157d60). LSB's entity_flags 0x800.
- Zone name records keep an empty name (FUN_10093430 copies the record's 24 bytes), so "NPC" (0x1035bb44) is only for
  ids without a record.
- Ours: net.rs target_off / listed_only and NetEvent::EntityVis; Entity target_off / listed_only / unlisted;
  event::hidden() adds `unlisted` (events included); target.rs candidate and auto_target; radar::shown.
- Live (Lnxcsfix, !pos onto (90, -4.5, -26) in 241; its zone-in plays event 0x347, the Seekers prompt): both models
  hidden at once, the glow's generators never start, Tab picks Sevah Kummekihn.

## 0x00E SubKind 5 / 6 and event op 0xb6 0x11 (2026-10-26; partly traced)

- The 0x00E look switch (current jump table 0x1009ce88 on byte @0x30 & 7): SubKind 5 (0x1009cd38) sets entity +0xee =
  6, SubKind 6 (0x1009cda2) +0xee = 7; both store the model word +0x10e = u16 @0x32 | 0x9000 (a change sets +0xf5 bit
  1); SubKind 6 models 0x7b8..0x7cb and 0x7d3..0x7da also set +0xf6 = 2. Ours parses both as an ordinary model id
  (dat/npc.rs, FUN_100c3180 type 0) *(not retail: the word's type bits pick another table; FUN_100c51c0 type 1 is id +
  0x996b, type 2 the furniture table thunk_FUN_101cce00: < 0x100 0x809f + id, < 0x200 0xc7ef + id, 0xe00.. 0xe75b +
  id)*. How FUN_100d0ef0 decodes the 0x9000 word is not traced (for LSB's only SubKind 6 NPC, Qiqirun 0x13fe, neither
  44393 = type 1 with the full id nor 40297 = type 1 with 12 bits is a model).
- Event op 0xb6 0x11 (FUN_100b1150 -> FUN_1008a750): only when the event actor's model is an XiModelActor (furniture
  class), FUN_100c4380(val@2) swaps its model to file FUN_100c51c0(2, val) (the furniture table). Not done (needs the
  SubKind 5 / 6 actors above).

## s2c 0x039 map schedulers, 0x02F chocobo digging, 0x04F equipment clear (2026-10-28)

Handlers from the bulk registrations (PUSH handler / PUSH id / CALL 0x100fc3a0, asm ~0x100944f6..0x10094719):
0x039 -> 0x1009dd20, 0x02F -> 0x1009fac0, 0x075 -> 0x10098e90; 0x04F registers through FUN_100fc370 (LAB_100e5ac0).
- 0x039 {UniqueNoCas @4, UniqueNoTar @8, 4cc @0xc, ActIndexCast @0x10, ActIndexTar @0x12}: all four 0 -> DAT_1065cb04
  vt+0x18 = FUN_1018b770(name, 0, 0): the zone resources (+0x1ac) searched for a type-7 scheduler of that name
  (FUN_10072290(.., 7, name)), started on no actors (FUN_10056c70). Otherwise both indices valid, both entity slots
  present with the matching ids (+0x78), both models in (+0x120 bit 9), then refusals: (DAT_104808fc | DAT_1047fb40) &
  0x800 while an event runs (DAT_10487e48); & 0x20 with either +0x120 bit 7; either +0x124 bit 30; else the same start
  on the two actors (+0xa0). LSB's entityVisualPacket sends the ids of `entity` or zeros (zone visuals at zone-in:
  Whitegate '1pb1' = generators g0c1 / g0b1 of zone file 150, AlTaieu 'on00', RuHmet 'lst1'.., PsoXja 'brmp'..).
  Ours: combat::on_map_scheduler / run_map_schedulers, held until the zone's effects are loaded (ours loads zones
  apart from the packet stream); the refusal flags are not modelled. Live (230): `!exec
  player:entityVisualPacket("open")` ran zone 330's `open` on no actors, `("clos", player)` on Lnxcsfix.
- 0x02F {TarUniqueNo @4, TarActIndex @8, Flags @0xa}: the entity at the index with that id; Flags & 0xf == 1, status 5 /
  0x55 (FUN_10095680 / FUN_100956a0) and model in -> +0x12c |= 0x30, else +0x12c = (& ~0x10) | 0x20. Each frame
  FUN_1008e740: bit 4 with the model in (and +0x120 bit 10) -> for us FUN_100a6070(0), then if FUN_100d65b0(1) (a
  motion-slot test on the rider) `chor` on the animal (+0xa4) and on the rider (+0xa0); bit 4 cleared. Bit 5: another's
  clears at once; ours waits until the animal's `chor` no longer runs (vt+0x2a0), then FUN_10088270(0, 0x11) sends c2s
  0x063 {UniqueNo, para 0, ActIndex, mode 0x11} (LSB ignores it) and resets both actors' +0x7d8 to "    "; while bit 5
  is set FUN_100964f0 refuses our control. LSB sends 0x02F to everyone in range on a dig; the result line comes at
  once. `chor` lives in the chocobo file (39275) and the rider's riding file (38603.., ride.rs FILES).
  Ours: ride::on_dig / dig_update / digging (World.digs = +0x12c bits 4 / 5 by id; movement held); FUN_100d65b0 taken
  as passed *(inf)*. Live (Lnxcsfix on a chocobo in West Ronfaure, LSB's 60 s zone-in dig cooldown): the chocobo
  lowered its head and dug (dirt), the rider leaned; "You dig and you dig, but find nothing.".
- 0x04F (no data): G+0x19a54's 16 equipment records {u32, u8} zeroed, then the hook DAT_104b1774. LSB sends it at login
  (before the 0x050s), on Monstrosity changes and from char_entity. Ours: every equip slot emptied.

## s2c 0x03A: magic schedulers (2026-10-28)

- Handler 0x1009d9d0 (registered at 0x10094502). {UniqueNoCas @4, UniqueNoTar @8, ActIndexCast @0xc, ActIndexTar @0xe,
  fileNum @0x10, type @0x12}: both indices valid, slots present with matching ids, models in (+0x120 bit 9), the same
  refusals as 0x039 (flags 0x800 in an event, 0x20 with +0x120 bit 7) and +0x124 bit 31; then by type (jump table
  0x1009dce0, 0..0xc) the caster model's vtable slot on (target model, fileNum, "main"): 0 +0x2c4 (magic; its two
  extra arguments 0, so no text), 1 +0x2d0 (item), 2 +0x2cc, 3 +0x2d4, 4 +0x2d8, 5 +0x2dc, 6 +0x2f0 (weapon skill
  action), 7 +0x2f8 (swing), 8 +0x2e0, 9 +0x2f4 (monster skill action), 10 +0x2e4, 11 +0x2e8, 12 +0x2ec — the slots of
  "Event ops 0x73 / 0xad / 0xc4 / 0x7d" (kinds 1, 0, 2..5, 0x10, 0x11, 6, 0x12, 7..9).
- LSB: independentAnimation(target, id, mode) (`!menu`'s hearts 251 / notes 252 / lightbulb 250 at mode 4 = file
  0xc7ef + id, Full Speed Ahead, warps, the Archaic Gear).
- Ours: combat::on_magic_scheduler, combat::action_file (the event VM's, moved there). Live (Lnxcsfix in 230, `!exec
  player:independentAnimation(player, 251, 4)` ..): hearts and notes over her head, Cure's light pillars for mode 0
  id 1; the lightbulb's file 51433 ran (not caught in the shot). Refusal flags not modelled.

## s2c 0x0AD and 0x0B5: kept but unused on LSB (2026-10-28)

- 0x0AD (LAB_100e6150, LSB GP_SERV_COMMAND_DUNGEON at game-ok): 128 bytes from @4 into G+0x3c2b8, G+0x3c2b4 |= 1;
  read only through FUN_100e6050 by the Moblin Maze Mongers maze window (FUN_101fe930: mode 0 the vouchers, bits of
  the first 8 bytes as items 0x7040 + n, help 0x2a5; mode 1 the runes, bits of the next 64 as 0x7080 + n, help 0x2a6 /
  0x2a7, colours 0x80404040 / 0x80804020). That window only opens from the MMM NPC's event, which LSB never starts, so
  ours does not keep it.
- 0x0B5 (LAB_101131f0, LSB's answer to c2s 0x0D4 FAQ_GMPARAM): while the Help Desk counter DAT_104e1b5c is non-zero,
  32 bytes from the packet into DAT_104e1b44, which nothing reads (only cleared with 0x0B5 / 0x0B6's handlers). Ours
  ignores it, as retail effectively does.

## c2s 0x017: asking again for a partly known entity (2026-10-28)

- s2c 0x00D / 0x00E register FUN_100fbb80 / FUN_100fbc30, wrappers that keep per ActIndex (G+0x3c43c, 0x900 x {u32 id,
  u16 masks seen}) and call FUN_100fc830 = c2s 0x017 CHARREQ2 {ActIndex @4, UniqueNo2 @8 = the packet's id, UniqueNo3
  @0xc = the slot's id, Flg @0x10 = masks seen, Flg2 @0x12 = this mask} before storing: mask 0x20 frees the slot (id
  -1, masks 0), else masks |= mask and id = the packet's.
  - 0x00D (full 0x1f): same id: asks unless the masks seen or this mask already have all of 0x1f, or this is 0x20;
    another id in a used slot (not 0 / -1): asks unless this mask is exactly 0x1f.
  - 0x00E (full 0x17 for SubKind (@0x30 & 7) 1 / 7, else 7): another id in a used slot and this mask not exactly
    full: asks; then (any slot) the masks seen lacking a full bit and this mask lacking one and not 0x20: asks (so a
    brand-new NPC whose first update is partial asks at once, possibly twice).
- LSB (c2s 0x017) resends the entity's full spawn (and 0x067 sync for PCs within 50 yalms).
- Ours: client::charreq before every Entity update, World.index_masks (cleared at the zone load *(inf)*). Live: an idle
  25 s in Southern San d'Oria with bots and NPCs sent none (LSB's spawns are full).

## c2s 0x01C: the pet command list asked for again (2026-10-28)

- FUN_10223ec0 (the ability list builder) for type 2 (Pet Commands): with a pet (FUN_101cc510) and no row, it sends
  FUN_100fc9c0(our ActIndex DAT_10485f7a, 1) = c2s 0x01C {u16 ActIndex @4, u32 1 @8}; FUN_10222e20 does the same when
  an ability id is looked up and not found in the list while a pet is out. LSB answers with 0x0AC (COMMAND_DATA).
- Ours: magic::open_ability (type 2 only). Not seen live (LSB always sends the pet's commands).

## Zone entry: the search comment again and c2s 0x00F (2026-10-28)

- netstat's init (FUN_10201640, vtable 0x10338368, handler DAT_10663acc) calls FUN_100e57c0, which runs once a session
  (+0x19d4c = 0; the session block is zeroed at each map connection): the counter DAT_104df770 +0x136a4
  (FUN_100f0630, reset to 0 by FUN_100f05f0 in the lobby's login steps) is 0 on the first zone after a character login:
  the comment and its type are cleared and saved empty to "ffxiusr.msg" (FUN_100e32d0: 0x90 bytes {12 zero, text[128],
  u32 type}); later zones load it back (FUN_100e3340). Then c2s 0x0E0 with it (the editor's layout), FUN_100f0610,
  +0x19d4c = the counter, and c2s 0x00F (FUN_100fc7f0: 0x24 bytes, 32 zero; LSB GP_CLI_COMMAND_CLSTAT, which reads
  nothing). So retail logs in with no search comment and keeps it across zones.
- Ours: seacom::zone_in at each 0x00A (Store.entered for the first since login; the comment kept in memory).
  Live: a login of Lnxcsfix, no server warning.

## Map session details LSB does not check: header words, 0x00B states, 0x00E gates (2026-11-01)

More addresses and details at the end of this entry.

- Datagram header (FUN_100fa9f0, FUN_100fdbf0): after the zone-in every client datagram carries @0x0C = 1 and the two
  words s2c 0x00A sends @0x94 / @0x98 (session +0x4164 / +0x4168, set only by the 0x00A handler) @0x10 / @0x14; login
  datagrams have 0 there. @4 / @8 are the clock's ms and seconds (DAT_10492e10), set by the zone-in (@0x38 seconds,
  @0x34 ms) and re-synced from the server header on its datagrams with seq % 30 == 0 (FUN_100fbd10). The plain login
  repeats every 400 ms until the zone-in is handled, @6 = 0 first, then 2 (3 once any datagram was read); a second
  zone-in in the session is ignored (error 0x10). LSB reads none of these; ours sent zeros and local time.
- s2c 0x00B (FUN_100fb730): state 1 logout, 4 cancels a logout (nothing sent), 8 time-out (message 0xfa2 / 0xfa6);
  every other state queues 0x00D and reconnects, to @8 / @0xC when non-zero (else the same server). State 3 (MYROOM)
  comes with leaving or entering the Mog House; LSB sends 2 for every zone change. Ours: 2 and 3 reconnect.
- s2c 0x00E (FUN_1009b550; FUN_100fbc30 is only the partial-entity wrapper): mask 0 is ignored (0x1009b55b); index
  < 0x400 or 0x700..0x8ff; a first update needs mask & 7 (& 0x17 for SubKinds 1 / 7). The look switch (table
  0x1009ce88) applies a kind-0 model id @0x32 and kinds 2..6 on every accepted update, kinds 1 / 7 only with 0x10
  (0x1009c976 / 0x1009ce64). KingFlag is counted only with 0x04 (0x1009c739). There is no default NPC model from any
  DAT: the zone NPC list holds names only. Correction to "### 0x00E update mask": its last sentence (the model from any
  non-despawn update) holds for kind 0 only. Ours now drops mask-0 updates, gates kinds 1 / 7 and KingFlag; the name
  rules, reserved-actor skips and index ranges (below) are not done yet.
- Lobby character records (0x20): model ids 1..7 may carry their slot in the top nibble, as the zone's GrapIDTbl does;
  net::lobby::parse_char masks it (LSB sends bare ids).

From the research notes:
- Session object DAT_104dfd98 (zeroed by FUN_100f9eb0 at each connection): +0 socket, +6 u16 next send seq (from 1),
  +8 u16 last accepted server seq, +0xA u16 the server's ack of ours, +0xC state (1 created, 2 login being sent, 3
  zoned, 4 dead), +0xD "0x011 sent", +0x10 send queue, +0x2020 receive cipher, +0x30C0 send cipher (it also keys the
  login ticket; same key), +0x416C server IPv4, +0x4170 port, +0x4172 local port, +0x417C send interval, +0x4188 last
  receive time, +0x41B0 receive timeout, +0x3C35C login flags. No per-datagram key change (FUN_100dd570 bumps cipher
  +0x109C, which nothing reads).
- Per frame (FUN_100f9d50 -> FUN_100fa180): the state-3 receive timeout (no datagram for +0x41B0 ms -> state 4,
  message 0xFA1), the login build / 0x011 (FUN_100fb830), the send when timer 0 reaches +0x417C, then one recvfrom
  (at most one datagram a frame, 0x550 max; the sender's IPv4 must match, the port is not checked).
- Login @6 = DAT_104df920 (FUN_100fa940): 0 at connect, 2 after each build (1 after the name-override build
  FUN_100fb920), 3 when any datagram is read, 4 in the 0x00A handler. Login @8 = DAT_104df924 (FUN_100fa950): the last
  4 receive error codes, no immediate repeats: 1 sender IP not the server's, 2 MD5 mismatch, 3 decompress failure, 5
  simulated drop (config +0x184), 6 stale datagram, 7 zero-size sub-packet, 8 stale sub-packet, 0xA / 0xB no handler,
  0x10 (twice) 0x00A outside state 2, 0x20 0x00A accepted. Login datagrams: raw sub-packets plus MD5, nothing
  encrypted; the replace-mode slot re-stamps the 0x00A's sync with each datagram's seq; no retry limit.
- s2c 0x00A (LAB_100facf0): LoginState u32 @0x80 (table 0x100fb640): 1 MYROOM -> flags 1 | 0x100; 2 GAME, 0 or > 5
  -> 1 and the area print (FUN_100fb660); 3 POLEXIT -> 0x200; 4 JOBEXIT -> 0x2000 | 0x100; 5 POLEXIT_MYROOM -> 0x200 |
  0x100. It zeroes +8 / +0xA before the receive loop stores the carrying datagram's header, so the rest of that
  datagram passes the sync filter whatever its syncs.
- After the zone-in: next frame c2s 0x011 (8 bytes, @4 = 2, @5 = 0, once per connection), with 0x015 once the player
  actor has a position (x + y + z != 0 and DAT_10482f18 == 0); when flag 1 is set and the scene is up (FUN_10094190 ->
  FUN_10093db0) c2s 0x00C {0, 0}, then c2s 0x061 {0} (FUN_10097fd0(0, 0)); then 0x01A 0x14. The zone-in is acked only
  by header @2 of the next datagram; there is no ack packet.
- Later datagrams (FUN_100fdbf0 / FUN_100dd590): a queue entry over 0x104 bytes aborts the build; the build stops
  when the raw size would pass 3999 - 28 or the estimated compressed size passes config +0x448 - 0x31; a datagram over
  0x550 bytes is dropped. In state 3 each send adapts the interval: |+6 - +0xA| > 1 -> +50 ms (at most base + 3000),
  else back to the base. Queue: 30 slots of 0x110, 10 kept for 0x00C / 0x0F2 and replace-mode rewrites. Local UDP
  port 54090 (+0x100 per failed bind). Ours: no 0x550 cap, a fixed interval; the port as retail since 2026-11-04.
- Clock re-sync FUN_100fbd10 -> FUN_100dc1b0(header @8, header @4 + (+0x4190 >> 1)), at most 20 ms per tick; +0x4190
  is the measured receive interval (inferred: a round-trip estimate).
- s2c 0x00B u32 @0x18 is LSB's cliErrCode (1 RESERR, 2 ZONEDOWN, 3 REGERR, 4 CLIVERSERR, 5 CLINOEXERR, 6 UNKNOWN);
  state 8 gives 0xFA6 when it is 6. After the 0x00D the next send sets flag 8 and FUN_100f02b0 state 8 -> 9 closes
  the session: exactly one more datagram.
- Entity updates: registered at 0x10094430 (0x00D -> FUN_10099ae0, 0x00E -> FUN_1009b550); the old build's +0x141
  (first full update) is +0x145 here.
- 0x00E order: mask 0 ignored; index < 0x400 or 0x700..0x8ff (FUN_1009ceb0); a new UniqueNo resets the slot; R =
  entity +0x138 bit 31 (op 0xac sub 2, reserved); the name, before the despawn and first-update gates; 0x20 despawn
  unless R (SubKinds 5..7 clear the look slots, +0x145 = 0, +0x120 bit 14 unless bit 8); the first update unless R
  (short of the full mask: reset, +0x12c bit 15 for c2s 0x016, nothing applied); 0x01 position, heading, speeds,
  @0x18 (skipped when R and +0x13c bit 0; face target and @0x20 bits only when not R); 0x02 claim unless R; R stops
  here (no general fields, no look); 0x04 General (Flags1, @0x2A, HP% @0x1E, status @0x1F unless +0x120 bit 1, for a
  trust unless status 0x21, 0x2f or FUN_10095790, KingFlag); then the look switch.
- 0x00E names (FUN_10093430; FUN_100dde40 copies at most 15 characters): 1. SubKind 0 / 1 / 5 / 6 / 7, mask 0x08,
  index >= 0x700: @0x34; 2. SubKind 1, mask 0x40, index >= 0x700: @0x44; 3. SubKind 1, mask 0x40, index < 0x400, u8
  @0x44 > 0x20: @0x44; 4. index < 0x400, mask 0x08, u8 @0x34 == 1, u8 @0x35 > 0x20: @0x35; 5. index < 0x700: the zone
  list by UniqueNo, else "NPC", on every update; 6. otherwise unchanged. LSB uses rule 2 for renamed dynamic entities
  (mask 0x57).
- 0x00D (FUN_10099ae0): index 0x400..0x6ff only (FUN_1009aad0), no mask-0 test, full = 0x1f, no reserved exception.
  On every non-despawn update, before the first-update gate: u16 @0x3C -> +0x1fa, u16 @0x30 -> +0x166, u8 @0x32 ->
  +0x294, @0x33 bits 0 / 1 / 6. Name @0x5A with 0x08 (15 characters).
- Not done in ours: the name rules (kinds 2..4 at >= 0x700 take @0x34; no SubKind 1 + 0x40 rule; 16 characters; the
  zone list / "NPC" fallback for any index and only while the name is empty); reserved actors (FFXiMain skips
  despawn, claim, 0x04 and the look, accepts a partial first update, skips the position while +0x13c bit 0 is set,
  inferred from op 0xac sub 4); the index ranges; an event-held actor's despawn clearing +0x145; SubKind 7's main /
  sub / range words @0x3E..@0x42 (ours zeroes them).

## Mask-0 0x00E names an NPC to ask for; s2c 0x017 Attr bit 3, coded lines (2026-11-01)

- Correction to "Map session details LSB does not check": FUN_1009b550 ignores a mask-0 0x00E (0x1009b55b), but the
  wrapper FUN_100fbc30 (registered by thunk_FUN_100fc370(0xe)) runs on it first: an index whose accumulated mask lacks
  7 (0x17 for SubKinds 1 / 7) gets c2s 0x017 (FUN_100fc830: ActIndex @4, new id @8, old id @0xc, mask so far @0x10,
  this mask @0x12; 0x14 bytes) unless the mask is 0x20. A server that sends static NPCs only as mask-0 0x00E (seen:
  every one but a handful of named NPCs in Ru'Lude Gardens and its Mog House, the moogle and the lifts among them, one
  per datagram until asked) relies on that ask for the full update. Ours dropped mask 0 before the wrapper, so it
  never asked: the moogle and the lifts were missing. Now charreq (client/mod.rs, rule in `reasks`) sees every 0x00E
  and only the entity handler skips mask 0. Test mask0_npc_asks.
- The named NPC updates of that server carry SubKind 0, the model @0x32 and the name from @0x34 (mask 0x0f, then 0x08
  repeated): Monberaux 0x326, ElevatorButton 0x32, ArtisanMoogle 0x52, HomePoint#2 0x33, SymphonicCurat(or) 0x737,
  HuntRegistry 0x928, SurvivalGuide 0x981, TrailMarkings 0x34.
- Model 0x737 (file 52142, the Mog House item-gated NPC) is a stand-in: skeleton `toum` with 2 bones, a 3 mm mesh
  `hf_t`, texture "tim     black", scheduler `shwh`. FUN_101d4c80 (rows at 0x10338458, 0x84 bytes, up to 0x103384dc)
  shows or hides zone NPCs (+0x78 0x01xxxxxx, +0x120 bit 9, +0xfc the row's model) by myroom +0x44 + 4k unless
  FUN_101d5fe0, and sets their +0xa0 object's +0xc0 to 1 / 2 by the layout view.
- s2c 0x017 (LAB_100e37a0): with Attr bit 3, Mes at @0x17 opens with "%x,%x,%x,%x,%x,%x,%x," (FUN_100fd910,
  0x1036249c): message source u16, number u16, then five u32; the line's text starts past the prefix as
  "%02hx,%04hx,%08lx,%08lx,%08lx,%08lx,%08lx," would print it (53 bytes). The kind's branch passes source / number /
  values to FUN_100d9b20: with a source, FUN_100964a0(source, number) (table 0x1032d600, sources below 0xb) gives the
  text, none drops the line; the five values go to both DAT_10487020 (work[0..4], msg +0xc50) and DAT_10488800
  (num[0..4], msg +0xc64; FUN_100c2e20 copies them) and FUN_100ad660 prints it
  as event text in the kind's mode, the formatted chat line ("{%s%s} %s\n" for kind 0x21) as the message's name
  string (msg +0xc10, 7f 93).
- FUN_100964a0's sources: 1 DAT_10489908 (the event's zone dialogue; the current zone's when the same), 2..6 language
  slots 0x63, 0x64, 0x65, 0x66, 0x68, 7 slot 0x69 (ids above 0x10ff read 0), 8 DAT_10487e84 (the zone's dialogue,
  FUN_1008a7d0), 9 FUN_100bd760 / FUN_101c8450 (not done), 10 slot 0x6a (file 7039, 551 entries: Unity leader lines);
  FUN_10095430 loads them. All are event-text files (dat::dialog).
- Seen: kind 0x21, no name, "0a,01bd,00000009,0000002d,00000123,00000002,00000002," = source 10 0x1bd: "{Flaviria}
  Alright then, it seems a group of Quetzalcoatl's minions is looking to set the stage at ?-? in Reisenjima. Go
  introduce yourself!" Ours printed the prefix as text. Now event::coded_chat / source_line; tests coded_unity_line,
  coded_unity_text. `dmsg-dump SLOT` prints event-text slot files too.

## Trimmed 0x00E updates: the look read zero-padded (2026-11-01)

- A server may send 0x00E only as long as its contents: a kind-0 NPC with a short name ("Moogle" from @0x34) ends near
  0x3c. FUN_1009b550 reads the look at @0x30 whatever the packet's size (kind 0 needs only the model u16 @0x32). Ours
  parsed the look only from packets of at least 0x44 bytes, so such NPCs got no model and were never drawn (the Mog
  House moogle, and every short-named NPC of Ru'Lude Gardens on that server: about 30 entities ever had a long
  update there). LSB pads its updates, so this never showed. Now the look is read zero-padded from any update of
  at least 0x34 bytes (test trimmed_npc_update); the 0x00E log line prints every update with its size.
- The earlier entry's reading of the mask-0 0x00E as the server naming NPCs to ask for was wrong for this case: the
  mask-0 updates seen named NPCs already fully known (kind 1, 0x0c4 / 0x02a / 0x022 / 0x098), so no c2s 0x017 went
  out. The wrapper rule itself stands (FUN_100fbc30).
- Ru'Lude Gardens' lifts: LSB defines none there (only Elevator Button, model 50, at the Mog House door); not seen
  in any logged update, so they too came short. Not confirmed yet.

## Map session: unreadable datagrams (2026-11-02)

- FUN_100f76b0 (2019 build) reads each datagram through FUN_100dad80: 0 is an MD5 mismatch (FUN_100f7a40(2), slot 0),
  below 0 a size or decompress failure (FUN_100f7a40(3), slot 1). Either way the datagram is dropped and the session
  goes on. Only a datagram that reads counts its bytes (FUN_100f9b90 in the > 0 branch), as net/map/session.rs now
  does for the Network window.
- Ours: the first 40 drops per session are logged, and 50 unreadable datagrams in a row end the session with the
  reason. LSB resends a datagram we have not acked (map_networking.cpp), so a single drop is recovered.

## Server replies: size limits (ours, 2026-11-02)

- Lobby (net/lobby.rs): a reply shorter than its packet needs is an error, not a panic: 0x05 needs 0x28 bytes, 0x0B
  0x48, 0x03 0x20, a refusal 0x24 (code at 32..36), 0x20 / 0x23 at least 32 (LSB view_session.cpp,
  data_session.cpp). Replies are at most 0xB68 bytes.
- xi_connect (net/auth.rs): the JSON reply is read up to 64 KiB.
- xi_profile (net/profile.rs): an answer is at most 0x400000 + 0x1000 bytes (LSB's ReadFile fileSizeLimit 0x400000
  plus its checksum; the mailbox is capped at kMailboxLimit 100 messages of 0x108 bytes); an IRC line at most 64 KiB.

## TLS: certificates checked or pinned (ours, 2026-11-02)

- net/tls.rs: the handshake signature is checked against the key of the certificate sent (its SubjectPublicKeyInfo
  read from the DER by hand, v1 or v3; rustls verify_tls13_signature_with_raw_key): TLS 1.3 only, no PKCS#1, SHA-1 or
  SHA-224 schemes.
- The certificate is first checked against the public authorities (webpki-roots). One that passes is accepted and
  the server is pinned as authority-signed, so a self-signed certificate is refused there later. One that doesn't
  (LSB's self-signed v1) is pinned by the SHA-256 of its key at the first connection; a later one with another key is
  refused before anything is sent. A learned key pin gives way to an authority-signed certificate; a fixed one (set
  with `trust-server --fingerprint`) does not.
- known_servers.json ("host:port" to {"trust": "authority"} or {"trust": "key", "sha256", "fixed"}) is in the data
  folder, or beside an FFXI_CONFIG copy. One that doesn't read is renamed .bad and the pins learned again; a pin that
  can't be written is logged and the login goes on. Saved through a synced temp file named for the process.
- A pin is recorded under a lock against the store as it is then: if it changed since the connection began (another
  login thread, or `trust-server` meanwhile), the certificate is judged by the new pin, so a fixed pin made meanwhile
  is never overwritten by a connection that started before it.
- (2026-11-03) A pin that can't be written is kept for the rest of the run, by store and server (tls::session_pins),
  so the auth, profile and later connections are checked against it, and the player gets one red log line in game
  naming the file and the error (tls::take_notice). trust-server drops the run's pins for the host too. Seen live with
  known_servers.json a directory: the three servers (54231, 51220, 51240) pinned once each, the line in the log.
- `vana-client trust-server HOST [--port P] [--fingerprint F]` forgets the host's pins (every port: an LSB reinstall
  changes the login port's and xi_profile's 51220 / 51240), or sets a fixed key pin.
- (2026-11-09) The lobby over TLS (LSB for xiloader 3.0, see "Lobby"): net/tls.rs connect_with_key holds data and view
  to the key the login port sent (a fixed key pin; nothing is stored for those ports), only when the login server took
  a 3.x version (auth.rs lobby_key). Both links open at once and nothing is sent until both handshakes pass. A lobby
  port that sends no certificate is named as not TLS; a plain lobby that hangs up unanswered is named as maybe TLS.
  There is no fallback from TLS to plain: it would hand a downgrade to anyone in between. The version each server took
  is kept in loader_versions.json ("host:port" to [major, minor, patch], beside known_servers.json) and sent first next
  time, so a 2.x server is not refused (and sent the password twice) at every login.
- Character names from the server become file names (chat history, regime state) only as letters and digits, and not
  a Windows device name on Windows; anything else as '_' and the name's bytes in hex.
- The Friend List's message names (GetFileList, up to 0x100 bytes) are written as files in the mail folder only when
  the whole name is the 96 digits of a message header (polcore's alphabet has no separator or dot); a longer one
  could have walked out of the folder on Windows.
- PlayOnline chat: a short session-key block, routing reply or notice is refused, not sliced out of range; a refusal
  with bytes that are not UTF-8 before its "(POL " is read from the bytes (a lossy string's index was off by two
  for each invalid byte).

## The map key on servers with LSB's older login (2026-11-04)

- A private server (not ours) signed in and listed and created characters, then every map datagram failed its MD5:
  50 in a row ended the session. Its login is LSB's (the TLS sign-in, the 54230 data link with xiloader's 0xA1 / 0xA2);
  its version is unknown.
- LSB keyed the map differently before its 2026-10-09 login changes (commits 393e176732, 01e5b447e1). 0xA2 carried
  xiloader's 20 bytes, 16 zero bytes and the counter 0xAD5DE058; LSB kept the zero value, added 6 to the counter byte for
  a character made in the session and 4 for each delete or rename, and stored that as the map key. Its 0x05 seed was
  the fixed 0xAD5DE04F. The current LSB takes the counter it tracked and the profile value MD5(session hash).
- The counter half matches either way: from the seed 0xAD5DE04F, a plain login (0x1F, 0x24, 0x07 and their replies, then
  two steps at world entry) lands on 0xAD5DE058, and a creation (0x22, 0x21 and a second 0x1F) adds 6. Only the 16-byte
  value differs. The retail client must hash a zero value there, since the loader's zeros keyed its map for years
  *(inferred: the loader's polcore without a profile server leaves the value zero)*.
- Ours, not retail (a loader settles it there): an LSB login also carries `MapLogin::old_key`, the zero value with our
  counter. MapSession tries it on a datagram that fails with ours until one datagram has been read; the key that reads
  one is kept and stepped at each zone change, and the other is dropped. Tests: `old_key_matches_the_older_lsb_login`
  (the counter from LSB's old seed), `old_key_taken_before_the_first_read`. Seen live on our LSB: the current key reads
  the first datagram and the older key is never tried. Seen live on the other server (user, 2026-11-04): the first
  datagram failed with ours and read with the zero value, and the character zoned in.

## Servers that check for another loader version (2026-11-04)

- xi_connect's sign-in checks the JSON request's `version` by major.minor. LSB's refusal is an `error_message` reading
  "Unsupported xiloader version 2.2.0. This server requires version 2.0.x.". One private server words it its way
  ("Your xiloader is too old. Please update to version '2.0.x'. Your client reported '2.2.0'.") and wants 2.0.x.
- Ours (a loader matches its server there): net/auth.rs takes the first `major.minor.patch` in the refusal that isn't
  ours (patch `x` sent as 0) and asks once more as that version, with the same request. Test:
  `asked_version_from_refusals`. Live on our LSB the first request is accepted and no second one is sent. Not tried on
  that server yet.

## The zone socket's local port (2026-11-04)

- FUN_100dc430 (each map connection, after FUN_100f9eb0 zeroes the session): socket(), bind to INADDR_ANY at the
  port FUN_100f0130 stored (htons(0xD34A) = 54090); a failed bind takes ntohs(port) + 0x100, htons'd back (a u16, so it
  wraps), at most 50 retries (counter += 2 until it passes 99), then fails; SO_RCVBUF 0x1C138, SO_SNDBUF 100000. The
  old session's socket is gone by then, so every zone change comes from the same local port.
- We used an ephemeral port per connection. LSB before 2026-10-09 (commit b2efc53f9f) keyed a map session by the
  client's address and port. A zone change back to the same map process (the Mog House) from a new port found the
  character's session bound to the old one and got no answer ("0x00A ... ignored, session is bound to ..."); the
  current LSB moves the session to the new address, so ours worked there.
- net/map/session.rs binds as FUN_100dc430 (the buffer sizes not copied). Seen live: our LSB zones from 54090 each
  time; the other server zoned in and out of the Mog House from 54346 (54090 was held by a second client); a
  PlayOnline (-net 3) sign-in zoned out of the Mog House and back with it too (user, 2026-11-04).

## Net: the per-id 1000 ms send gate (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch6.md item 12 and the batch 11 addendum):
  - FUN_100fc3c0(id, force, …) gates every c2s id. With force 0, a send within 1000 ms of that id's last gated send
    is refused (NULL). The time is stored before the queue slot is taken (char data +0x41b4[id]); the interval is
    1000 for all 0x120 ids.
  - Which ids are always gated, always forced, or vary by caller is listed in batch 6 item 12.
  - On a refusal, most callers drop the send silently: chat, /check, cancel status, /logout, item use, drop, move.
  - Some callers retry instead:
    - event ops 0x43, 0xa7 and 0x47, and the event end (FUN_100ae960), stay on 0x05B / 0x05C;
    - the zone-in pair 0x00C / 0x011 keeps its pending flag;
    - persona, mp_stat and FUN_101d3260 ask for 0x061 again.
- Chat and tells refuse before their echo: FUN_100e3400 sends 0x0B5 through FUN_100fc3c0(0xb5, 0, 0), and the echo
  (FUN_10127c00) runs only when it returns 1 (all.c 90092..90096); otherwise the /say handler returns a negative
  value and the dispatcher (FUN_10080dc0) prints ">> " and the line, then group 9 0x78. Ours gates 0x0B5 / 0x0B6 in
  client/textcmd.rs (`call_gate`, a per-id time map in World) and fails the command there, which prints the same two
  lines; they are not in GATED. Two chat lines within a second (a macro's two /p lines too) give the error for the
  second, as retail.
- Ours: client/net.rs SendGate gates the packets each command queues, for the ids in GATED (force 0 at every call
  site). Ids that are forced, or whose force depends on the caller, are left ungated. A refused send of a RETRIED id
  (0x00C, 0x011, 0x05B, 0x05C, 0x061) is held and goes out once its id's gate opens, oldest first. Any other refused
  send is dropped with a warning in the log.
- Differences:
  - Our event VM doesn't stay on the op while its 0x05B / 0x05C is held, and our event end doesn't wait for the
    send before the local end.
  - Every 0x061 is retried, including the callers that drop it in retail. A held repeat only adds one more request.

## 0x00E SubKind 5 / 6: the model word's low 12 bits (2026-11-03)

- Retail (docs/re/notes/2026-11-03-modlog-gaps-batch2.md §5): SubKind 5 / 6 store u16 @0x32 | 0x9000 in look slot 9;
  bits 0..11 are the model id (always the NPC table, FUN_100c51c0(0, id)) and bits 12..15 the look slot
  (FUN_100d0b50), 9 = the whole model.
- Ours (`dat::npc::parse_look`) took the whole word as the model id, so a word with any of bits 12..15 set named a
  wrong file. It now keeps the low 12 bits. SubKind 0 is unchanged. Test `looks`.
- Not done: SubKind 6's +0xf6 = 2 for raw words 0x7b8..0x7cb / 0x7d3..0x7da (not traced); slot 9 attached at +0x864
  over a race or a slot 0 base (event op 0xb6 sub 0x0c, kind 7).

## Send Rate and zone preloading (2026-11-04, ours, not retail)

- LSB answers each client datagram with one of at most 1300 bytes and 32 packets (map_networking.cpp send_parse,
  kMaxPacketPerCompression), and the game sends every 400 ms, so what a player receives follows the send rate.
- Settings > Misc. > Send Rate (config `send_interval`, ms; Retail 400, 2x 200, 4x 100, 8x 50): used only on an LSB
  sign-in (MapLogin::lsb); a PlayOnline sign-in keeps 400. A mod's `send_interval` option still wins over both. Live
  at 4x on our LSB: datagrams every 105..120 ms (the receive loop wakes every 20 ms); the server logged nothing new but
  one more "POS packet while disappearing" warning per zone-out. Touching a zone line still waits about 400 ms for
  0x00B: that is the server's zone tick.
- Zone preloading (client/preload.rs): data/zonelines.txt (zonelines_gen.py from LSB's data/zones/*/zone.yaml and
  data/enums/zone.yaml; 844 lines) maps (zone, the line's 4-byte tag, as 0x05E sends it) to the destination. Lines
  back into the same zone (Mog House doors) are skipped. The map is the zone id, as LSB's 0x00A sends it (@0x42,
  MapNumber = getZone()), offset as scene_of does past 255.
  - Within 40 yalms of a known line's box, the destination loads on a thread (the zone-in's loader, load_zone_data)
    and a ZoneRenderer for it streams in each frame's spare upload room after the active zone's. It is kept while a
    line to it is within 80 yalms, and replaced when another zone's line is the nearest in range.
  - The zone-in for that zone takes it (zone_loaded with the streaming renderer and the texture names); one still
    loading is claimed and goes in when its thread ends; any other zone-in drops it.
  - Live (Lnxcsfix, Bastok Markets z6j0 to Bastok Mines): preload started on arrival, loaded in 296 ms; through the line
    10 s later the zone was on the GPU 3 ms after the zone-in (Bastok Markets itself had taken 431 ms on arrival).
  - Off since the same day (user didn't like it; preload::ENABLED = false, the code kept): nothing preloads; seen live
    beside Bastok Mines' line back to the Markets.
- Settings pages hold 7 rows in the 296-px frame: the Client page had run past it since the gamepad rows. Gamepad
  and Stick Dead Zone are on a Gamepad page now, Extras' Misc. is split into Battle and Misc.; test
  `pages_fit_their_frame`. At the title the Client page leaves out its last row, Panel Places again (it had been
  leaving out Stick Dead Zone).

## Zone-in: no steps before the settle, and the settle snaps as FUN_1017a400 (2026-11-15)

- Reported: walking through the door from Ve'Lugannon Palace (177) into Ru'Aun Gardens (130) left the user floating
  under the island. LSB placed us at (145.6, -25.66, 404.5); the road there is at -24.0. The key was still held, and
  the steps ran on the new zone during the half second before it settled (falls were held, input steps were not),
  taking us to -23.0; the settle then looked only from 0.5 above the feet down (a step's floor ray), missed the road
  1.0 above and took the next face down, 3.08: the island's underside, 26 below.
- Now no input step runs while the zone-in is unsettled, and Ground::settle is FUN_1017a400's snap (from 2 above the
  feet down 50, else from 2 below up 15; nearest to the start), the ray retail puts entities on the floor with, then
  the nearest face. Test ruaun_zone_in_settles_on_the_road (-25.66, -24.5 and -23.0 all land on -24.0). The select
  screen ring (select.rs, settle from -1) renders the same.

## Riding out a local link drop (ours, 2026-11-26)
- Seen over Wi-Fi: a beacon loss, a failed roam, NetworkManager taking the address away for about 20 s
  until DHCP gave the same one back. The zone session's send failed with ENETUNREACH (os error 101) and the client
  went back to the login screen; the PlayOnline chat's keep-alive read failed 0.14 s before and closed it.
- net::link_down: unreachable network or host, network down, address not available, ENOBUFS (Windows WSAENOBUFS).
  The zone session counts such a send as a lost datagram (its unacked sub-packets go again in the next one, as after
  any loss) and such a read as a quiet one (sleeping its timeout, as the failure comes at once); one log line when the
  link goes, one when it is back. After net::LINK_WAIT (120 s) down it ends with the error, as any other did at once.
  Any other error ends it as before. Not seen live yet: whether the server keeps the session through the gap.
- The PlayOnline chat is not waited for: a read on an established socket that fails as unreachable has already
  closed it (Linux tcp_write_err -> tcp_done), so the next read returns 0. Its close line now names the error.

## Zone-in flags, the forced follow, the filtered-line icon, /lsmes (2026-11-11)

<!-- dll-build: 30261102_0 -->

Modlog-gaps queue rows 15, 19, 20, 42 and 55 (the easy tier's leftovers that touch packets and the move step).
Addresses are 30261102_0; the character data block moved +0xb0 from 30261006_0 (old +0x40dac = +0x40e5c, old
+0x40db2 = +0x40e62).

- **Zone-in flags (row 19).** s2c 0x00A carries our own flags in 0x00D's layout: Flags0 u32 @0x18, Flags1 @0x20,
  Flags2 @0x24, Flags3 @0x28. Its handler FUN_100faf90 packs them into the character data and the zone-in
  FUN_10094190 writes them on our new entity before any 0x037 comes:
  - +0x40e5c: bits 10 / 11 / 12 = Flags1 bits 0 / 1 / 2, bit 13 = Flags0 bit 15 (GroundFlag, entity +0x120 bit 20),
    bits 0..2 = u8 @0x2a & 7, bit 7 = Flags2 bit 31 (auto-party, +0x124 bit 21), bits 8 / 9 = Flags2 bits 29 / 30,
    bit 3 = Flags3 bit 1 (+0x140 bit 3), bits 5 / 4 = Flags3 bits 4 / 5 (+0x12c bits 25 / 27), bit 6 = u8 @0xaf bit 0.
  - +0x40e60: bits 2 / 3 = Flags1 bits 11 / 12 (seeking, anonymous: +0x124 bits 20 / 23), bit 5 = bit 13 (+0x124 bit
    24), bit 4 = bit 14 (away, +0x124 bit 22), bit 6 = bit 15, bits 7 / 8 / 9 = bits 16 / 17 / 18 (PlayOnline,
    LinkShellFlag, link dead: +0x124 bits 26 / 27 / 28), bits 10 / 11 = bits 19 / 20 (+0x128 bits 4 / 5), bits 13..15
    = u8 @0x23 & 7 (the GM level, +0x128 bits 11..13).
  - +0x40e62: bit 0 = Flags1 bit 28 (+0x128 bit 16), **bit 1 = Flags1 bit 29 (InvisFlag, +0x128 bit 6)**, bit 3 =
    bit 31 (bazaar, +0x128 bit 9), bit 4 = Flags2 bit 25 (+0x12c bit 10), bit 7 = Flags2 bit 28 (GmIconFlag, +0x12c
    bit 18); +0x40e94 = Flags1 bit 27 (HackMove, +0x128 bit 14); +0x40e90..92 = the linkshell colour @0x24..0x26.
  - The entity is new, so the flags the zone-in does not write start clear (frozen +0x128 bit 15, charmed +0x12c
    bit 13, sneak, New Adventurer, mentor, allegiance).
  - Ours: `net::zone_in_plate` reads them from the 0x00A and the ZoneIn handler makes them our plate; the model
    radius, the Monstrosity fields and the zone's pool flag, which only 0x037 carries, stay until it comes. Before
    this our plate kept the last zone's 0x037 until the new one arrived. LSB's 0x00A sets none of these bits (its
    Flags1 holds only size and gender), so on LSB the flags are clear for the frame or two before its 0x037.
- **/lsmes (row 55).** FUN_100805f0 prints 7 0x71 unless linkshell 1 is worn **and** our entity's +0x124 bit 27
  (LinkShellFlag: 0x037 u32 @0x28 bit 25, at zone-in 0x00A Flags1 bit 17) is set; /ls2mes (FUN_100807d0) tests only
  the worn shell. Ours: `linkshell::lsmes` now needs `my_plate.marks.ls` for linkshell 1. The other two parts of the
  row were already as retail: Escape on link2..4 is the generic close with the focus back on link5, and "/lsmes
  level" sends c2s 0x0E4 (LSB only logs it, so nothing is printed there).
- **The filtered line's icon (row 20).** The "icon-bearing filtered shout / yell" is the Misc. 4 chat filter's
  second verdict. In the 0x017 handler FUN_100e37a0, FUN_100da5e0 returning 2 on kinds 1, 0x1a, 0x22 and 0x23 swaps
  the text for group 9 0x159 and sets a flag; the line builders then put the icon pair 0xEF 0x4D in front of the
  name: the shout FUN_100da170 "%s%c%c%s : %s", the yell FUN_100da200 "%s%c%c%s[%s]: %s" (both printed through
  FUN_100d9e50, the printer without the whole-line cut, with the name and the text cut on their own by
  FUN_10191210), the assist lines FUN_100da380 "%s%c%c%s(%c) : %s" and, with a rank, FUN_100da2a0
  "%s%c%c%c%c%s(%c) : %s" (rank icon first). Ours: `chat_line` takes `filtered` from `spamfilter::screen` and adds
  the pair. Our cut is already per field (net.rs chat_text), so nothing else changes.
- **The forced follow (row 42).** s2c 0x037 u16 @0x46 goes to our entity +0x2a2 (0x1009d846; LSB's
  `warp_target_index`, which it never sets), cleared at entity init. FUN_10097a40 resolves it through the actor
  table. Its readers:
  - FUN_100a6240 (our move step), first thing: with a live target T, d = T's position - ours; the move is d x 0.25
    (FUN_100272e0), or none when the horizontal distance less our radius (FUN_100aaef0) is under 0. It is added
    to the frame's move and the function returns, before the input, the bump test and every turn. Third person:
    yaw = -atan2(z, x) of the move when it has an x or a z. First person (DAT_10489130): our yaw goes a quarter of
    the wrapped difference toward T's yaw (+0x18).
  - FUN_100cd040: in first person T is not drawn (already noted in "The near-camera fade's tail").
  - FUN_100d0510: in first person T has no name plate.
  - FUN_100c63d0 (the actor frame): our turn toward the move direction is skipped while T exists.
  - FUN_10084aa0 (drawobj vtable +0x12c) returns T's drawobj; no caller found.
  - The move step runs only where our input would (FUN_100a57f0 / FUN_100a5dc0): not dead, resting, seated,
    synthesising or in a chair, not in an event, not charmed.
  - Ours: client/forced.rs (`step`, `face`, `ease`), `World::my_pull` from SelfStatus, the move step in mod.rs
    (one quarter per 2-tick step, through the ground walk, no bump), `near_fade_tail`'s `led` and the plate gate.
    The run motion while pulled is ours *(inferred)*. Not seen live: no server we have sends the field.
- **Scheduler ops 0x11..0x14 (row 15).** The "other movement modes" of FUN_100a57f0 (+0x103 FUN_100a9fc0 close in
  on an actor, +0x104 FUN_100aa1f0 back to its own point, both ahead of the knockback) are set only by scheduler
  ops 0x11 / 0x13 (FUN_100aa380) and 0x12 / 0x14 (FUN_100aa3b0). The op histogram of every scheduler in every DAT
  (`light_op_census`, 2026-11-10) has no op 0x11, 0x12, 0x13 or 0x14 at all, so no game file can start either mode.
  Not built; closed as dead in the data.

## Send cadence: the interval that follows the server, and what else the send path does (2026-11-12)

<!-- dll-build: 30261102_0 -->

Queue row 143. The row named two things. The per-id 1000 ms refusal was already built ("Net: the per-id 1000 ms
send gate", 2026-11-03), so that half was an audit. The interval step was not built, and reading its function
turned up more that ours did differently. All addresses are build 30261102_0.

**The send timer (FUN_100fa2d0 / FUN_100fa5f0).** Each frame, `FUN_100dbfe0(0, net +0x417c)`: timer 0 adds the
frame's ms and fires once it reaches the interval at +0x417c, then starts again from 0. A fire runs FUN_100fab40,
which builds and sends one datagram. The same timer carries the login datagrams (connection states 1 and 2) and
the game's (state 3).

**Where the interval comes from.**
- The base is PacketCnt, DAT_104e0f44 +0x44c5c. session_start (FUN_100f9a80) stores its argument there: the
  config's +0xd0, 400 (FUN_10103480), passed down through FUN_100f0270 and FUN_100f9b70.
- At the connect FUN_100fa000 sets the interval to **5 × the base** (0x100fa044 `lea eax, [eax + eax*4]`): 2000 ms.
  Nothing resets it at the zone-in (the only writers of +0x417c are the connect, the step below and s2c 0x005).
- s2c 0x005 (FUN_100fadf0, registered by FUN_100f9c60): u32 at 4 becomes the base and the interval at once.

**The step (FUN_100fab40, 0x100fab53..0x100fabcf).** Only in state 3, before each datagram is built:
```
d = (u16 net+6, the sequence this datagram will carry) - (u16 net+0xA, the server's ack of ours: its header @2)
if d < -1 or d > 1:    interval += 50; at most base + 3000
else if interval > base: interval -= base; at least base
```
Both are zero-extended and subtracted as ints, with no wrap handling. In step means the server has acknowledged the
datagram before this one. So:
- After every connect the interval starts at 2000 and comes down by 400 per datagram: the login is repeated every
  2000 ms, and after the zone-in the game's datagrams go 2000, 1600, 1200 and 800 ms apart before settling at 400.
- Each datagram sent while the last one is still unacknowledged adds 50 ms, up to 3400. Once the server has caught
  up it comes down by 400 a datagram (3400 takes eight).

**The sequence (0x100fad1c).** +6 is incremented after a datagram is sent, and 0 is stepped over (0xFFFF is
followed by 1): sync 0 marks a queue slot that has not gone out yet.

**The queue (FUN_100dda10 / FUN_100dda60).** 30 slots of 0x110 bytes, 10 of them kept back. A slot is given while
free ≥ 10 (0x100ddaff `cmp [kept], free; jle`), so the 21st waiting packet still gets one and the 22nd is refused;
the ids registered with FUN_100dddc0 (0x00C and 0x0F2, FUN_100fa000) may use the kept ones, up to 29 waiting. A
slot stays taken until the server's ack reaches the sequence it first went out with (FUN_100fdd40). FUN_100fc510
has already stored the id's gate time when the queue refuses (0x100fc5d9 comes before the call at 0x100fc5f0).

**The gate (FUN_100fc510).** As in the 2026-11-03 entry, with one correction: the test at 0x100fc56a is `now <=
last + 1000` (jbe), so the gate opens at 1001 ms, not 1000. The interval table (+0x43ee4, 0x120 ids) is filled
with 1000 by session_start and written nowhere else.

**The datagram (FUN_100fdd40 / FUN_100dd590).** Slots are copied in order while header + sub-packets stay within
3999 bytes. The second limit, an estimated compressed size against DAT_104e1ca4 +0x448 - 0x31, never applies:
nothing in the DLL writes +0x448 (searched by displacement), so the unsigned limit is 0xFFFFFFCF *(inferred from
the zeroed config block)*. The compressed datagram must fit 0x550 bytes or FUN_100dd590 returns -1 and nothing is
sent that tick (the sequence does not advance).

**Not used.** +0x4194..+0x41a4 measure time spent sending with no answer (5 or more datagrams since the last
read), and +0x4194 set would zero movement axes 4 and 5 (FUN_10124e00). Its thresholds +0x4198 / +0x419a are only
ever zeroed (the zone-in handler FUN_100fae40) and printed (FUN_100fc000), so the flag can't be set.

What changed in ours (client/net.rs, net/map/session.rs):
- The interval is a session value: 5 × the base at the connect, stepped by `step_interval` before each datagram
  once zoned in, from `MapSession::lag`. The login repeats on the same timer (2000 ms; it was 400). The base
  follows one rule (`wanted_interval`): a mod's `send_interval`, else Settings' Send Rate when faster than 400 on a
  private server, else the server's s2c 0x005, else retail's 400. A change of any of them sets base and interval
  at once. Retail's connect interval is always 2000: session_start zeroes the block holding PacketCnt before it
  stores the config's 400 (FUN_100f9940 / FUN_100f9a30 in 30261006_0; run before every connect *(inferred: the zone
  change's address goes into the block the connect reads, DAT_104df770)*). Ours caps 5 × the base there, so a mod
  at 1000 ms does not slow the login and the first sends after the zone-in to 5 s.
- s2c 0x005 is handled, under the rule above; its value lasts the session, as PacketCnt does.
- The sequence steps over 0 (ours sent sequence 0 after 65535 datagrams, about 7 hours).
- A sub-packet gets its sync when a datagram first carries it. Ours stamped it when queued, so one left out of a
  full datagram could be taken as acknowledged without ever being sent.
- The queue's room rule: with 21 waiting a send is refused (dropped, or held for the ids ours retries); 0x00C and
  0x0F2 up to 29. A refused gated id has used its second, held ones too, so a retry goes no sooner than a second
  later. Chat, tells and fishing (0x0B5, 0x0B6, 0x110) ask for room where they are made, in `call_gate`, from the
  slot count the network thread publishes (NetStats::waiting), so their callers see the refusal as retail's do.
- The gate opens at 1001 ms.
- The raw limit is 3999 - 28 (was 4000), and a datagram never exceeds 0x550 bytes. Difference kept on purpose:
  where retail sends nothing until the same datagram fits, ours sends the oldest sub-packets that fit and leaves
  the newest for the next datagram. The session's last datagram (0x00D, answering s2c 0x00B) always carries
  the 0x00D and leaves older ones out instead, since no datagram follows it. A sub-packet that alone compresses
  past 0x550 bytes, which no retail datagram ever carries either, is dropped rather than holding up the rest. The
  sizes come from the code lengths (`Codec::bits`), so each datagram is compressed once.
- `FFXI_NET_DROP=n` throws away n % of the datagrams read, as retail's DAT_104e1ca0 +0x184 does (0x100fa7f1). It
  is there to test the step.

Packets the mods send (`SendBatch`) go out at once as before, outside the queue rules.

Found and not built (left):
- **Replace-mode sends.** FUN_100fc510's second argument, when not 0, skips the gate and makes FUN_100dda60 look
  for a waiting slot of the same id whose stored key (the third argument of the call that made it) equals it; that
  slot is rewritten and goes out again with a new sync, so only the newest of such a packet is sent. Call sites
  with (force, key): (1, 1) for 0x00A 0x00B 0x00D 0x03C 0x076 0x078 0x0BE..0x0C2 0x0C5 0x0C6 0x0C9..0x0CB 0x0DB
  0x0DC 0x0F2 0x101, 0x0D1 and 0x0D3 by kind, 0x033 kinds 1..3; (1, 0) for 0x04B 0x04D 0x04E, (n, 0) for 0x01A
  and 0x116, (2, 3) for 0x01E and (1, 2) for 0x01F, which never match; a register for 0x015 0x016 0x035 0x03B 0x042 0x050 0x05E 0x082..0x084 0x0E1 0x0E8
  0x0FA..0x0FF (not traced). Ours rewrites only the position (0x015).
- **The connection timeout.** In state 3, FUN_100fa2d0 ends the session (state 4, message 0xFA1) when no datagram
  has been read for +0x41b0 = 3 × config +0xc = 90 s by default.

Tests: client::net::tests::interval_steps, interval_precedence, send_queue_room, send_gate, send_gate_hold,
call_gate_once_a_second; net::map::session::tests::sequence_and_lag, datagram_size_limit.

## Map session: 0x00E names, index ranges, slot resets, reserved actors, a held actor's despawn (2026-11-14)

<!-- dll-build: 30261102_0 -->

Queue row 147, the "Not done in ours" list of "Map session details LSB does not check" (2026-11-01). Addresses are
build 30261102_0 (FUN_1009b550 and FUN_10099ae0 did not move). client/net.rs (`npc_name`, `name_len`,
`EntityUpdate::reserved`, `in_range`, `name_for`), client/mod.rs (the `NetEvent::Entity` arm, `slot_resets`,
`drop_entity`, `name_update`), client/event.rs (op 0xac, `respawned`, `unbind`), dat/npc.rs.

**0x00E names (asm 0x1009b666..0x1009b7b5).** Read before the despawn and first-update tests, in this order:
1. SubKind 0 / 1 / 5 / 6 / 7 with mask 0x08 at an index from 0x700: the text @0x34. Doors, lifts and ships
   (SubKinds 2..4) never take it: their id words sit there. Ours took @0x34 for every SubKind and dropped an empty
   or odd one; retail writes what is there, an empty name too.
2. SubKind 1 with mask 0x40: the text @0x44, at an index from 0x700 always, below 0x400 only when its first byte
   is above a space (LSB sends mask 0x57 for every equipped NPC, with nothing there). Ours had no such rule.
3. Below 0x400 with mask 0x08, a byte 1 @0x34 and a byte above a space @0x35: the text from @0x35. This one is not
   sized: FUN_10093430 copies 24 bytes from the packet.
4. Else below 0x700 the zone list's name by UniqueNo (FUN_1008a930, the first record with the id), else "NPC"
   (0x1035cb44), on every update. Ours looked the list up for any index and wrote "NPC" only into an empty name.
   From 0x700 the name stays.
- Rules 1 and 2 go through FUN_100dde40(dst, 0x10, src, limit, size): the sub-packet's size less the limit (0x38 /
  0x48, 4 past the text's start), 15 at most. The compare is unsigned (`ja`, 0x100dde59), so a packet that ends
  before the limit still copies 15. Ours read 16.
- FUN_10093430 writes nothing while the actor has a Monstrosity word (+0x210).
- 0x00D (0x10099e36): the name @0x5A with 0x08, limit 0x5c, after the first-update test and never on a despawn.
- Ours named entities again from the zone list once it loaded; now only the ones that took "NPC" before the list
  was there (retail has the list before any packet).

**Index ranges.** FUN_1009ceb0: an 0x00E for an index of 0x400..0x6ff or from 0x900 is dropped (after the mask-0
test); FUN_1009aad0: an 0x00D for an index outside 0x400..0x6ff is dropped. The wrappers (0x017 asks) run first and
only refuse an index above 0x8ff. Ours had no test.

**Slots.** The actor table is by index. An update whose UniqueNo is not the slot's resets the slot (FUN_1008ee30,
FUN_10092900, FUN_1008a350(0)), and FUN_10099a40 resets every other slot holding the update's id: for 0x00E
whenever its slot held another id or none, and again at each full update; for 0x00D only when its slot held
another id, or with the full mask 0x1f. Ours keys entities by id: an id arriving under an index that another
entity held left that entity behind, and an id arriving under a new index moved the entity. Now the old holder
goes, and a moved id is a new actor there (a partial update asks for it; an 0x00D that may not sweep leaves the
old one until the full update).

**Reserved actors.** Entity +0x138 bit 31, set by event op 0xac sub 2 and cleared by sub 3 (which then asks for
the actor, c2s 0x016) or by the slot's reset; an event's end leaves it. FUN_1009b550 reads it once (0x1009b632):
- the name rules run as for any actor;
- a despawn (0x20) is not taken (0x1009b7f0): no hide, no +0x145 = 0;
- a first update needs no full mask (0x1009b963);
- mask 0x01 writes the position, heading, speeds, counter and @0x18's bits 13..15, unless +0x13c bit 0 is set
  (0x1009b9f3); the face target (@0x18 bits 17..) and @0x20's bits 0..2 are skipped (0x1009bc29);
- mask 0x02's claim is skipped (0x1009bcf3), and the handler returns before the general fields (0x1009bda9) and
  the look switch (0x1009c8f5).
- 0x00D has no such test.
- Op 0xac (FUN_100bb180): subs 2 / 3 act on actor@2 (FUN_100afac0(2) / FUN_100afb00), not on the running actor,
  and only when its slot exists. Sub 4: actor@2's +0x13c |= val@6 & 3; bit 0 is the position hold above, bit 1 has
  no reader, the slot's reset clears both (FUN_1008a350). Census (`dat::event::status_census::reserve_census`):
  1,434 uses, all in zone 280 (Mog Garden): sub 2 1,377 times (29 on the running actor), sub 3 53 times (1), sub
  4 four times, each with value 0.
- Ours already took actor@2 for subs 2 / 3 and kept bit 0 of sub 4 (`Entity::keep_event_pos`); the update rules
  above are new (`EntityUpdate::reserved`).

**A despawn while an event holds the actor.** 0x1009b8f6..0x1009b93a (0x00D: 0x10099c6a..0x10099cab): every
despawn sets the mark +0x124 bit 12 and +0x145 = 0 (0x00E also puts +0x124's sub-animation fields back to 0x880); the hide
bit (+0x120 bit 14) only when no event holds the actor (+0x120 bit 8, set by the start scan FUN_100aeea0 and
cleared with bit 7 by FUN_1008ee30). The frame pass FUN_10096640 frees a marked actor that is not bound, not held
and not ours. Any later update for the slot clears the mark first (0x1009b7db / 0x10099c07). So a held actor
stays through its event, and:
- a full update before the end keeps it for good. Ours removed it at the end all the same.
- a partial one finds +0x145 = 0: the slot is reset at once, which unbinds it from the event, and the actor is
  asked for again (+0x12c bit 15). Ours applied the partial update. *(inf: after the unbind ours keeps the actor out
  of the VM's poses until the event ends, `detached`.)*
- a plain despawn (no event holds the actor) never calls FUN_1008ee30, so it does not unbind: an actor the VM
  drives that respawns mid-event is posed again (ours: `drop_entity`; only the slot resets use `reset_entity`).
- with no update it goes at the event's end, as before.
`Entity::awaiting_full`, `event::respawned`, `event::unbind` (from `reset_entity`).

**SubKind 7.** FUN_1009b3f0 writes all nine words @0x32..@0x42 into the look slots (+0xfc..+0x10c); ours zeroed
the main, sub and ranged words @0x3E..@0x42.

**Checked.** Unit tests `npc_name_rules`, `index_ranges_and_reserved_view`, `slot_reset_rules`, `looks`. Live
against LSB: zone-list names as before; a static NPC renamed with `renameEntity` shows the sent name (rule 3,
"Renamed Static N": LSB sends 16 bytes); dynamic NPCs (index from 0x700) show their packet names by rules 1 and 2.

**Not done.** Retail keeps a despawned actor's slot, with its look and flags, until the zone changes; ours drops
the entity. So op 0xac sub 2 on a despawned actor does nothing in ours, where retail reserves the hidden slot (the
server's next update then only moves it, and the event shows it with the look it had). The Mog Garden scripts are
the only users.

## Map datagrams: the coder's plain form and size limits (2026-11-15)

<!-- dll-build: 30261102_0 -->

Queue row 149. The row quoted the Zone notes' "Later: Huffman-compressed payload ... MD5, then Blowfish over whole
8-byte blocks" as not built. "Later" there meant the datagrams after the first one: the compression, the MD5 and the
cipher were already built and every session uses them. So this was an audit of net/map against the coder, and
it turned up the differences below. All addresses are build 30261102_0 (the Zone notes' 0x100dcae0 / 0x100dcb90 /
0x100dcc90 are from an older build).

**The functions.**
- FUN_100dd590 (out, room 0x550, cipher or 0, header + sub-packets, length, code table): the datagram a send makes.
  FUN_100fab40 calls it with no cipher in connection states 1 and 2 (the login) and the send cipher in state 3.
- FUN_100dd6c0 (out, room 10000, cipher, tree, datagram, length): the datagram a read takes. FUN_100fa710 calls it.
- FUN_100df7c0 compresses, FUN_100df5d0 decompresses, FUN_100df780 is the compressed length in bytes of some input,
  FUN_100df6e0 writes one code's bits.
- FUN_100dd520 keys a cipher: the key is strncpy'd (0x50) into the context, its length is fixed at 0x10, and
  FUN_100dc710 is the key schedule. FUN_100fa000 keys two contexts from the same string, +0x2020 for reads and
  +0x30c0 for sends. FUN_100dd570 counts datagrams at context +0x109c; nothing reads the count, so the key never
  changes during a session.
- FUN_100dca00 / FUN_100dcf60 encipher / decipher `length >> 3` blocks; FUN_100dc8e0 / FUN_100dc970 are the single
  block forms. FUN_100dde90 / FUN_100ddec0 / FUN_100ddf60 are MD5 init / update / final.

**Sending (FUN_100dd590).**
1. The 28-byte header is copied.
2. With no cipher and a body, the body is copied as it is (the first 0x00A). Otherwise FUN_100df7c0 compresses it
   into the room less 0x2c (0x524 bytes) and the size field, a u32 of bits, goes behind `(bits + 7) / 8` bytes.
3. If body + field + 0x2c passes the room the datagram is not made (-1). FUN_100fab40 then sends nothing and the
   sequence does not move.
4. MD5 over body + field goes behind the field; with a cipher, body + field + MD5 are enciphered in whole blocks.

**The compressor (FUN_100df7c0).** Byte by byte it adds the code's length (table +0x600, indexed by the byte as a
signed char) and writes the code's bits (+0x200) LSB first behind the leading byte. Before each write it tests
`(room - 1) * 8 <= bits so far + this code`:
- never true: the leading byte is 1 and the result is the bits + 8.
- true: the output is zeroed, the input is copied behind a leading **0** and the result is `(length + 1) * 8`,
  if `length + 1 <= room`; if not, -1.

With the room at 0x524 the plain form starts at 10,520 code bits. The compressed form only leaves FUN_100dd590 up to
10,488 bits (1 + 1311 bytes, + 4 + 0x2c = 0x550), so code lengths of 10,489..10,519 bits make no datagram at all, and
from 10,520 the body goes plain if it is at most 1311 bytes. The retail table's codes are 1 to 12 bits (232 of the
256 are over 8), so bodies that are mostly rare bytes reach the plain form.

**Reading (FUN_100dd6c0).**
1. Refused (-1) when the length is over 0x550 or under 0x2d. (FUN_100dc670 reads the socket into 0x550 bytes, so a
   longer datagram already fails the read.)
2. Deciphered from the header on, `(length - 0x1c) >> 3` blocks. This is done in every connection state.
3. MD5 over `[0x1c, length - 0x10)` against the last 16 bytes: a mismatch returns 0.
4. FUN_100df5d0 gets the body, the u32 at `length - 0x14` as the bit count, and 10000 - 0x1c bytes of output.

**The decompressor (FUN_100df5d0).**
- Leading byte not 1: `(bits - 8) >> 3` bytes are copied from behind it. That is the plain form above.
- Leading byte 1: `bits - 8` bits are walked through the tree, LSB first; a leaf (both children null) gives its byte
  and the walk restarts at the root. A code the count cuts short gives nothing. When the output count reaches the
  room the result is -1.
- `bits - 8` is unsigned and not compared with the datagram's length: a field under 8, or one past the data, reads
  whatever lies behind the datagram on the stack.

**What FUN_100fa710 does with the result.** 0 (MD5): counter slot 0 (FUN_100fab10, session +0x40ea4), dropped. Below
0: slot 1, dropped. Neither ends the session; nothing in the read path does.

**What matched already.** The cipher (round function, the sign-extended key bytes, key = MD5 of the 20 bytes cut at
its first zero, 16 bytes always), the block counts, the MD5 ranges, the raw first 0x00A, the code table and bit
order, the 0x550 send limit and the 3999-byte build limit (FUN_100fdd40). FUN_100fdd40 also stops at a compressed
size, `config +0x448 - 0x31`, but nothing writes +0x448 (the config is zeroed at start and no instruction in any
function that uses its pointer stores there), so the unsigned test never trips.

**What changed in ours.**
- `Codec::pack` is FUN_100df7c0 with its room: compressed, plain behind a 0, or nothing. `MapSession` sends through
  it, and `sendable` is FUN_100dd590's whole rule (compressed up to 10,488 bits, plain from 10,520 up to 1311 bytes),
  used when choosing how many waiting sub-packets a datagram takes. Before, anything over 10,488 bits was split
  over several datagrams.
- `Codec::decompress` reads the plain form (before: an error, the datagram dropped), fails at 9972 output bytes, and
  fails on a field under 8.
- A read takes 0x2d..=0x550 bytes (before: 48 and up, no upper limit) and takes the size field from 20 bytes before
  the end wherever that falls, with everything behind the header as the compressor's input. On Windows a datagram
  longer than our buffer fails the read (WSAEMSGSIZE); that is a drop now, not the end of the session.

**Ours, kept on purpose.**
- A field past the data is cut to the data; retail reads its stack.
- When the waiting sub-packets do not fit one datagram, the newest wait for the next one. Retail builds the same
  oversized body again each time and sends nothing.
- 50 unreadable datagrams in a row end the session with the reason ("Map session: unreadable datagrams",
  2026-11-02); retail only counts them.

**Tests.** `stored_form`, `decompress_limits` (compress.rs); `sendable_forms`, `plain_form_both_ways`,
`datagram_size_bounds`, and `datagram_size_limit` / `bad_datagram_dropped` updated (session.rs).

## Zone-in: the handler walk's c2s 0x0DB, 0x112 and 0x05A; s2c 0x072 (2026-11-17)

<!-- dll-build: 30261102_0 -->

- Retail captures (7 sessions, 62 zone-ins, client 30261102_0): after c2s 0x00C, 0x061, 0x118, 0x11B, 0x053, 0x0E0
  and 0x00F, every zone-in sends c2s 0x0DB kind 1 (mask 0x02), 0x112 kind 0 (`00 00 00 00`) and 0x05A (no body), in
  that order and in the same frame. Ours sent none of the three at a zone-in.
- Where they come from: FUN_10160530 (each frame) sets +0xac when game mode becomes 0x60 and then, with the session
  and DAT_1047e5a0 (set by FUN_10093db0 with the zone-in's 0x00C and 0x061) present, runs FUN_101604c0: every
  registered handler's vtable slot 0x30, in registry order (0x10373320, 0x2c a row). Three send: prty5 (row 94, also
  prty5us / fr / de, one handler DAT_10665574) FUN_10207070, mapframe (row 204) win_mapframe_v30, cnqframe (row 210)
  win_cnqframe_v30. netstat's 0x0E0 / 0x00F come from its open slot (FUN_10202c50 -> FUN_100e5900), before.
- prty5 FUN_10207070: while its +0x30 is clear, +0x2c = config 0x98, or 1 << table 0x10386450 [client language x 5]
  when 0; FUN_100e4980 -> FUN_100e46a0(1, mask) (c2s 0x0DB: @6 kind, @8..@0x14 the three config words, @0x24 mask);
  +0x30 = 1. Slot 0x2c (FUN_10203120) clears +0x30 from the zone teardown's walk FUN_10160470(1) (FUN_10093b70), so it
  sends once a zone. The window's open (slot 1, FUN_102070c0) sends nothing; rows toggle +0x2c (FUN_102071b0); the
  close (FUN_102070e0) saves and sends when +0x2c differs from config 0x98. Ours sent on every open: now the zone-in
  sends, World::party_langs is +0x2c, and the open reads it.
- mapframe: FUN_101fbc90(zone, map, 0) -> FUN_10098080: c2s 0x112 {kind 0} (no gate), callbacks DAT_1048904c =
  FUN_101fbd00 and DAT_10489050 = FUN_101fbdd0, both blocks' valid flags (DAT_10664960 / 61) cleared. Kind 1
  (FUN_100980c0) and kind 2 (FUN_10098100) send only while DAT_1048904c is clear (kind 2 checks the sidebar's callback
  though it sets the overlay's). FUN_101fbc90 is called with 0 (win_mapframe_v30) and 2 (FUN_101fc100 from the map's
  open FUN_101fb060, only for a map of zone 0x11e, FUN_101fc0c0); kind 1 has no caller.
- s2c 0x072 (FUN_100999a0, registered in FUN_10094190 next to 0x05E / 0x071): Kind @4; 0 runs and clears
  DAT_1048904c over @8, 1 runs and clears DAT_10489050. FUN_101fbd00: words a @8, b @0xc, c @0x10; records from
  0x10664964 (4 words each): 0 zero, 1 = b split 7 / 10 / 14 / 1 bits, 2 = a split the same; c bit 0 and bits 1..3.
  FUN_101fbdd0: 10 records from 0x1066499c: byte @8 + i, then the word @0x14 + 4i's bits 0..1, bits 2..16 and 17..31
  (both signed); not valid, its getters give 0, 3, -1, -1. The zone load FUN_10093720 clears both callbacks.
- Readers: the sidebar's getters (FUN_101f8810 / 8870 / 87d0 / 87b0) only from FUN_10220f60 (FUN_10220a20: session
  +0x3c400 == 0x11e, and FUN_101cdac0's object with +0x1d0 bit 10 set and +0x1ff 8..9), the overlay's (FUN_101f88c0..8930) only from
  FUN_101fc150 (win_mapframe_v10 -> FUN_101fc130, a map of zone 0x11e). Zone 0x11e has no area name in this client
  (file 55466 entry 0x11e empty) and the captures hold no s2c 0x072. Ours: client/battlefield.rs keeps the callbacks,
  the gates and both blocks as retail does; the two zone 0x11e readers and the kind 2 send followed (the entry
  "Zone 0x11e: the battlefield sidebar and map overlay").
- cnqframe win_cnqframe_v30: _DAT_10664744 = 0, then FUN_101e9600 (FUN_101e8030 in 30261006_0): the 120 s gate always
  passes, and FUN_10098010 sends c2s 0x05A unless DAT_10489044 is set, which the zone load cleared. s2c 0x05E
  (FUN_100998a0) only runs that callback (FUN_101e96c0), so the zone-in's reply now fills the conquest data; a 0x05E
  nothing asked for is still dropped, as retail does. FUN_10093720 does not clear the colonization callback
  (DAT_10489048); the 0x071 mode 2 callback (session +0x3c200) goes with the session block. Ours: region::Data
  zone_in / zone_load / take.
- Ours: client/mod.rs `zone_walk` right after seacom::zone_in (0x0E0, 0x00F) at our zone-in.
- Not replicated: the one c2s 0x0D8 a session in the captures (first event end, tabula 0, slot 0, bytes that change
  per session). FUN_100ae3f0 (event end) calls FUN_101fe5c0 with ECX = prvdungp's handler DAT_10664c64 (0x118 bytes,
  operator_new in menu_comyn_fn; FUN_101fe610 sets only +8..+0xe and +0x24..+0x2a). Its +0x14 / +0x16 / +0x17 / +0x18 /
  +0x30 / +0x3c / +0x58 are heap garbage until the tablet window first opens, and the send happens when that garbage
  passes the checks; FUN_101fec10 then copies its encoding to +0x3c, so later event ends match and send nothing.
- The existing sends in retail's order too: ours sent 0x053 (equipsets::field_entry) before 0x118 and 0x061
  (StatusRequest) after 0x11B; now 0x061 (FUN_10093db0, after its 0x00C), 0x118 / 0x11B (FUN_10095650), 0x053.
- Open: retail sends the zone-in's batch (0x00C on) when the zone is loaded (FUN_10093db0, about 2 s after the
  0x00A); ours sends it at the 0x00A.
- Tests: battlefield.rs (sends, gates, both replies, dropped replies), region.rs (zone-in ask, one request out, the
  0x05E drop, colonization kept), partymenu.rs (the captured 0x0DB byte for byte), mod.rs (the walk's order).
