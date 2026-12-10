# Main menu windows

Party, Status, Missions, Quests, Key Items, Search, Linkshell, Friends, Help Desk, macros, Region Info.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Macros (2026-10-23)

From the macro spec (scratchpad macros/SPEC.md; current addresses). Corrections to earlier notes: 40 books
(mcr.ttl books 1..20, mcr_2.ttl 21..40), and on the palette Down = next set, Up = previous.
- Files under <game>/USER/<content id, lowercase hex>/ (LSB: content id = char id). Container (FUN_101b9a10 /
  FUN_101b9bc0): u32 1, u32 (unwritten), MD5 of the payload, payload. mcr.dat / mcr<N>.dat (N = book * 10 + set):
  20 x 0x17c {u32, 6 x 61-byte lines, 10-byte title}; a record without a NUL in its title's 9 bytes or a line is
  cleared. Missing: mcr.dat gets 19 defaults (titles in FFXiMain, lines group 9 0x87..0xb5), others are cleared and
  written back. mcr.sys u32 = book * 20 + 2 * set. Read at every field entry, written when leaving and on a set switch.
- Keys: Ctrl / Alt + 1..0 (0x6d..0x75, 0x6c / 0x63..0x6b, 0x62) run macros 0..19 at once; Shift + Ctrl / Alt + digit
  (0x59..0x61, 0x58) picks set 1..10. Gate FUN_101a33e0: field, UI shown, no sub-target, no event hold, alive, no
  other window. The palette (Ctrl / Alt held 0x76 / 0x77) shows at the next whole-second tick: display only.
- Runner FUN_101a1cc0: one line a frame (ours a 2-tick frame) through the text-command path in macro mode; the
  first empty line ends it; "//" lines skipped; "/wait n" (1..60) waits unsent; "<wait n>" (0..60) sends the line cut
  at the tag, then waits. A new macro replaces the running one; nothing but leaving the field stops it.
- /macro set|book N (cmd 0x16): three tokens, out of range wraps once.
- Ours: client/macros.rs (files, defaults, runner, tests), keys and /macro in mod.rs. Not done: the palette windows,
  <t> / <pos> / <st> expansion, auto-translate bytes, the editor.

## The mount list, /mount, /dismount (2026-10-23; spec: scratchpad mount/SPEC.md of that session)

- "menu    mount" (list object DAT_10667170, FUN_10226490(1, sortable)): abimenu row 6 attaches abisortw, abiselec
  row 5 does not; subwindo in mode 10 (only "Next" on its second line, the shared mount recast). Rows: the owned
  mounts (s2c 0x0AE: 64 bits @4, LSB key items 3072 + n; none before the first 0x0AE) in moix.dat order (USER file,
  version 1, u16[0x40], identity by default; written with the other USER files on leaving the field). Names / icons
  from d_msg 55681 (en; ja 55561, fr 55801, de 56221: field 0 the name, field 1 the magico2w icon 86 / 87),
  descriptions 55682. Empty: group 9 0x4f "No mounts" / 0x50 "available." on two lines.
- Refusals (FUN_10226d80): fishing 0x4d, mounted 0x4b, healing 0x51, sitting 0xa0, no-action area 0x44, the recast
  (s2c 0x119 u32 @0xfc seconds) 0x4c; rows grey while any applies (but the cursor row). Enter: refused -> the line and
  SE 0004, the list stays; else `/mount "<name>"`, SE 0002, closed. Manual Sort (abisortw row 1): help 0xe 0x3e6 /
  0x3e7, abisortw's help 0x3e5; the picked mount is inserted at the cursor mount's place in moix (FUN_10226d00).
- /mount (id 0x28, FUN_1007bb90): gate 0x7f, the mount by its 55681 name, c2s 0x01A category 0x1A param = index.
  /dismount (0x38, FUN_1007aa80): category 0x12. LSB checks level 20, the zone (ZoneMisc::Mount: 316 "That action
  cannot be used in this area."), the key item, a 60 s recast and enmity; success sets Mounted (252) and status 5
  (chocobo) / 0x55, with the chocobo music.
- Not done: the mount model under the rider (status 5 / 0x55), the riding layouts of the action menu (Dig, Dismount
  with its "Dismount?" prompt, table 0x1036f390), the emote list.
- Live (Lnxcsfix, !addkeyitem 3072 / 3073, !changejob war 20): the list showed Chocobo and Raptor with their
  descriptions and "Next 0:00"; in Southern San d'Oria the server refused (316); in West Ronfaure /mount Chocobo
  started the chocobo music (212) and /dismount went back (109).

## The emote list (2026-10-23; spec: scratchpad mount/SPEC.md section B of that session)

- Social menu child 9 "Communication" (drawn between 10 Current Time and 11 Shut Down) opens "menu    commenu" (384,
  48): 1 Friend List (flistmai, not done), 2 Emote List. Its open hook sends c2s 0x119 (empty); the s2c 0x11A answer
  gives the unlocked job emotes (u32 @4, bit job - 1) and chairs (u16 @8); nothing else asks for them.
- "menu    emote" (FUN_10225460) always with abisortw. The tree is file 96 (u32 count, 0x20-byte entries {id, name
  string, help string, parent (0xffff none), cmd[0x10], arg[8]}; a folder has no command): root 51 rows with the
  folders /bell (25 notes), /jobemote (22 jobs), /sitchair (13); strings from d_msg 55676 (en; ja 55556, fr 55796,
  de 56216). Rows in eix.dat order (USER file, version 1, u16[0x80], identity default), every row magico2w 63; each
  folder keeps its cursor row. Locked job emotes (0x4c..0x61) and chairs (0x63..0x6e) are grey.
- Enter: a folder opens; a locked job emote still runs its command with SE 0004; a locked chair: group 7 0xc2 and SE
  0004; else the target prompt (flags 0x7f) and "/<cmd> <arg>" runs while the pick is still the target, then the old
  target comes back (LAB_10225c50; ours SubThen::Command). Escape goes up a folder, at the root closes. Help: the
  entry's help string; Manual Sort 0xe 0x3a3 / 0x3a4 (the insert on eix), abisortw's help 0x39f; title 0xd 0xb4.
- /sitchair [n] (id 0x34): c2s 0x113 {u32 mode 0 toggle, u32 chair} (LSB's layout; the handler's checks are not
  traced). /jump (0x35, a client-only motion) is not done.
- Live (Lnxcsfix): commenu, the emote list (/aim, /amazed, ...), the /bell folder and back with the cursor kept,
  /aim through the target prompt sent; the server's echo could not play the aim motion without a ranged weapon
  (group 9 0x66 "Failed to execute command.", as retail).

## Change Jobs: "menu    jobchang" / "menu    jobcselu" (2026-10-23; spec: scratchpad moogle/SPEC.md section 4)

- s2c 0x01B (GP_MYROOM_DANCER from @4): get_job_flag u32 @0xc (bit n = job n), job_lev[16] @0x10, sjobflg @0x44,
  job_lev2 @0x48 (indexed by job, used for 16..23). Ours World.job_info.
- myroom / mogext row 3 opens jobchang (16, 256) over them; myroom first has the moogle say 0x32 when the zone has a
  moogle (FUN_10097b40). jobchang row 2 (Support Job) is disabled while sjobflg is 0. Enter opens jobcselu (16, 48)
  with +0x14 = 1 / 2; its cursor starts on child 1 *(inf)*. Escape closes only the top window.
- jobcselu (FUN_10145850 / FUN_101458f0 / FUN_10145a90): child n = job n, rows with a clear job bit disabled
  (sprite 333 "? ? ?"); links follow the layout (two columns). "L.%d" (group 10 0x5a) right-aligned with the
  sprite font at (child x1 + 0x1e, y0 + 2): gold 0x80e09620 main (its level from s2c 0x061), blue 0x804070a0 sub,
  else white. Enter on the current main or sub: SE 0004. Else (n, 0) / (0, n) goes to FUN_101d32c0 (Mog House) /
  FUN_101d52d0 (MogZoneFlag zone; nothing elsewhere), jobcselu closes, myroom +0x18 = now + 3.
- FUN_101d32c0: refused (SE 0004) while a request is pending or equal to the last one; the moogle actor
  (FUN_100a0080) gets scheduler 'main' of file 0x13ae (5038) as FUN_10062e20(0x13ae, 'main', moogle effect object,
  FUN_10081550, 0); then FUN_101a8030(0, 1, 0) = c2s 0x053 {0, Disable, 0} (0x88 bytes). Per frame, once the moogle
  is gone or its 'main' no longer runs, c2s 0x100 {u8 main @4, u8 sub @5, u16 0}. The monstrosity path (no 0x053,
  DAT_105782d4 retry) is not done.
- The +0x18 cooldown (FUN_101039e0 <= it) also refuses the myroom / mogext rows (silently) and FUN_101dae10 /
  FUN_101daf70 (the storage openers and /bank etc.).
- FUN_100a1860 (the moogle's line) prints nothing without a moogle actor (all.c 120034); ours still names a
  stand-in "Moogle" (see the next note on why there is none).
- Disabled children in general (FUN_101177d0 / FUN_10119c00 / FUN_10119870): state maps to a ref kind (0 -> 0,
  1 -> 1, 3 -> 3, 5 -> 4, 7 -> 2, 9 -> 5, else 6); refs of kind 0 or that kind match and the last match wins. A
  non-zero kind draws at 0x80808080 (cursor 0x80805020 at +1 px); a state-5 child left with its kind-0 sprite draws
  at 0x30808080 (cursor 0x40402810 at +1 px); state 0x10 never highlights. Ours GameUi::disabled_children (iuse,
  itmstora, the moogle menus).
- Live (Lnxcsfix, own Mog House 1F): myroom row 3 with the line, jobchang with Support Job dim, jobcselu with WAR
  L.20 gold and five L.1 jobs, WAR -> WHM (gold moved, HP 30 / MP 26, LSB took the gear off) and back. The moogle
  dance did not run: no moogle actor in our Mog House (LSB sends it only after c2s 0x01A ActionID 0x14
  SendResRdy, which we never send).

## /pcmd live test with the server bots (2026-10-24)

- LSB bots (another session of the user's) log in when a real player does, up to 15 over 3 minutes, and accept party
  invites. Tested as Lnxtest in Southern San d'Oria: /pcmd add (two bots joined), kick (the member left, the plate
  went back to the normal colour), looter, breakup (Solo), leader (the leader dot moved to the bot), leave (Solo).
- LSB sends the inviter no line on a sent invite or a join (0x06e_group_solicit_req, 0x074_group_solicit_res): the empty
  chat log is the server's.
- Not done: /pcmd add NAME for someone outside the zone (FUN_1007c740, a search server name lookup).
- Test tool: script step follow:PATH runs lines appended to PATH as scripts until a line "end", so a live run can be
  steered once the bots' names are known.

## Search: the search server client and name lookups (2026-10-24)

- net/search.rs: one TCP connection per query to the lobby's search address (MapLogin.search, LSB xi_search 54002);
  request = 0x10 header ("IXFF", data length, 0x80, wire type) + payload padded to 64 k + session word, MD5 of
  [8, P-8), salt; Blowfish (the map server's variant, no zero cut) keyed MD5("0s=m<1IZ2zBCc8{~" ++ salt) over
  [8, P+8). Replies keyed MD5(fixed ++ salt echo ++ session word), MD5 checked, entries `[u8 n][bits]` decoded by
  5-bit type (FUN_101061d0) into the 0x48 record; read until reply +0x0a bit 7 (LSB sends every page at once and
  answers retail's "more" with empty auction packets), then close. Conditions so far: all areas, one area, name
  only. Unit test: a fixed vector (session word 0x11223344, salt 0x55667788, zone 101; request bytes exact, reply
  decrypt + 3 records); an ignored live test.
- FUN_1007c740 name lookup (client/search.rs): name normalised (first upper, rest lower, 15 chars), all areas, name
  only; the callbacks take only an exact name match (LSB matches a case-insensitive prefix).
- /pcmd add NAME, /acmd add NAME with nobody by that name in the zone (LAB_1007d5b0): c2s 0x06E {UniqueNo rec+0x18,
  ActIndex 0, kind 5 when the record has flag 8 (party leader), else 0} for both commands; no match: silent. Live:
  Lnxtest in Southern San d'Oria invited Rokuro in East Ronfaure, who joined.

From the research notes:
- Retail keeps the search address at G +0x13808 (IP) / +0x1380c (u16 port), G = DAT_104df770, and hands it over at
  map-login step 6 (FUN_100e1790, which also makes the session word +0x1e88 = MD5 dword 2 of the rolling state and
  builds the "more" packet). Connection object DAT_104ae8b8 (FUN_100e1470 at login, freed by FUN_100e1770): +0 the
  socket object (FUN_100d8490, a worker thread), +4 IP, +8 port, +0xa sequence, +0xc state; +0x10 four condition
  buffers of 0x794; +0x1e60 the request key (fixed 16 + salt), +0x1e74 the reply key (fixed 16 + reply salt +
  session word); +0x1e8c the 20-byte rolling state (MD5 + rand(), seeded with time() % 10 + 3 MD5 rounds); +0x1f0c
  two request slots of 0x7d4 (a third query is refused: FUN_100e1c30 returns 0).
- Slot: +0 time() stamp, +4 packets seen, +5 entries used in this packet, +6 entries delivered, +8 kind (0 condition,
  1 id list, 2 group list, 3 auction, 4 comment, 5 a 0x404-byte group list with no caller), +0xe extra, +0x14
  callback, +0x18 arg, +0x1c entries delivered a frame (5 the window, 0x14 name lookups, 1 default), +0x1e "more"
  pending, +0x20 the payload copy (0x68, or 0x790 with friend ids / names).
- Driver FUN_100e0d50 per frame on conn +0xc: 0 idle (a slot pending: connect -> 3, failure -> 2); 3 work (the oldest
  slot's steps on the one connection; a slot older than 30 s or a failing step calls every slot's callback(arg,
  NULL) -> 2; none left -> 1); 1 linger (close -> 0: the connection closes after each batch); 2 error (shutdown, close
  -> 0). The socket worker (FUN_100d8520) reads 8 bytes and requires 0x17 < length < 0x56d.
- Request: u32 total @0 (= P + 0xc), "IXFF" @4 (plain), u16 data length (0x10 + payload) @8, 0x80 @0xa, type @0xb, u16
  0 @0xc, u16 extra @0xe, payload @0x10; the session word at P - 0xc, MD5 of [8, P - 8) at P - 8, the salt at P + 8;
  P = ((datalen + 0xb) >> 6 + 1) x 0x40; Blowfish over [8, P + 8). Salt = the first dword of MD5(rolling state).
- Reply: u32 length L @0 (LSB writes a u16), "IXFF" @4 (zeroed by the client once decrypted), u16 data size D @8 (D <
  L, D + 0x14 <= L), flags @0xa (bit 7 the last packet), type @0xb (0x80 players, 0x82 group list, 0x88 comment, 0x95
  auction list, 0x85 auction history; masked & 0x1f), u16 total matches @0xe, 4 x u16 group counts @0x10 (LSB 0),
  entries @0x18, MD5 of [8, L - 0x14) at L - 0x14, the salt echo at L - 4; (L - 0xc) & ~7 bytes decrypted from +8.
  LSB counts the blocks in a u8, so its replies stay under ~1032 bytes. Cipher FUN_100dc710 (init, 0x1048 bytes) /
  FUN_100dca00 / FUN_100dcf60.
- Kinds -> wire type: 0 condition (FUN_100e1b90; FUN_100e29c0 refreshes friend ids / request names first): 3 with
  cond +0x4e bit 1, else 0; the condition [+ u16 n, n x u32 friend ids (<= 200) with flag 0x1000] [+ u16 n, n x
  16-byte names (<= 64) with 0x1000000]. 1 id list (FUN_100e2e70 / FUN_100e2ee0, the Friend List): u16 n (<= 0x14) +
  n x u32. 2 group list (FUN_100e2f10): 5 x u32 (party, alliance, LS1, LS2, 0); LSB sends nothing when all are 0. 3
  auction (FUN_100e2ac0, FUN_100e2b60 / FUN_100e2c30): 0x15 when payload +6 != 0, else 5 / 6 by payload +5; 0xa8
  bytes. 4 comment (FUN_100e2fd0 / FUN_100e3040): type 8, u32 char id; LSB sends nothing for an empty comment (the
  client then waits 30 s). "More": type 0x10, no payload (FUN_100d8a20).
- Condition (0x68 bytes; init FUN_10103ec0, reset FUN_10103f20; the window's copy W +0x5c): u32 flags @0 (1 name, 2
  area, 4 nation, 8 job, 0x10 level, 0x20 race, 0x40 status, 0x80 master level, 0x800 LS1, 0x1000 friend, 0x10000
  rank, 0x20000 comment, 0x80000 LS2, 0x100000 LS3, 0x1000000 request list); sort list u8[8] @4 (type, bit 7
  descending; a 9th entry would overwrite name[0], a retail bug); name @0xc (16); level min / max i16 @0x1c / @0x1e
  (shared with master level); sort count @0x20; area anchor i16 @0x22 (-1 ALL); areas i16[16] @0x24 (-1 ends);
  nation @0x44; job @0x46; race @0x48 (0..4; FUN_10107d50 maps a model race 1..8); status low half @0x4a; rank min /
  max u8 @0x4c / @0x4d; @0x4e bit 0 name exact (never set), bit 1 area given (wire type 3), bit 2 friend ids, bit 3
  request names; LS1 / LS2 / LS3 u32 @0x50 / @0x54 / @0x58; comment type @0x5c (genre << 4 | sub); status u32 @0x60;
  own unity bits @0x64; friend count @0x68 + u32[200] @0x6c; name count @0x38c + char[64][16] @0x390.
- Encoder FUN_101041e0 -> FUN_10104200: bits MSB first, values big end first, out[0] = the byte count after it. First
  +0x4a = low16(+0x60) and the sort list gets, when absent, 0 name, 4 level, 7 master level, 3 job, 2 nation, 5 race, 1
  area, 6 status, 0x10 rank (after the typed sorts). Per entry: 5-bit type, desc bit, present bit, then the value:
  name 1 bit (exact) + 4-bit length + 7 bits a char; area 10 bits, each further area `[00001][desc][1]` + 10 bits,
  closed by `[00001][desc][0]` (none after a 16th); nation 2; job 5; level 8 + 8; race 4; status 16; master level 8 +
  8; rank 8 + 8. An entry whose flag is clear goes out as `[type][desc][0]`. Then, without desc / present: LS1
  `[01011]` + 32, LS2 `[10011]` + 32, LS3 `[10100]` + 32, friend `[01100]`, request list `[11000]`, comment `[10001]`
  + 32, status high (+0x60 != 0) `[10110]` + 32. Payloads @0x10: `/sea` in zone 230 `04 00 14 E6 08` (wire type 3,
  total 0x4c), zone 101 `04 00 14 65 08`, `/sea all` `02 00 10` (wire type 0).
- Entries (0x80 / 0x82) from +0x18, each `[u8 n][n bytes]`, taken only when offset + n < D; fields `[5-bit
  type][value]`; FUN_101061b0 -> FUN_101061d0 stops at the first repeated type (the zero padding reads as a second
  name). The record (0x48): +0 present bits; type 0 name @4; 0xe full char id @0x14 (32; *inferred*; LSB 0;
  /blacklist uses it); 8 char id @0x18 (20; 0x06E / 0x11C / the Friend List); 2 nation @0x1c (2); 5 race @0x1d (4); 0x10
  rank @0x1e (8; 0 drawn as 1); 3 main / sub job @0x20 / @0x21 (5 + 5; 0x17 MON); 4 levels @0x22 / @0x23 (8 + 8); 7
  master level @0x24 (8); 1 zone @0x28 (10); 6 flags low @0x2a (16); 0x17 languages @0x2c (16, *inferred*); 0x16 flags
  @0x30 (32; the low half replaced by type 6); 0x11 comment type @0x34 (32); 0xd LS ranks 1..3 @0x38..0x3a (8 each)
  and LS ids @0x3c / @0x40 / @0x44 (32 each). LSB's order: name, area, [nation, job, level, race, rank unless
  anonymous], flags1, id, 0xe (0), [comment], flags2, languages; the group list adds 0xd after the id.
- Flags (rec +0x30): 0x1 mentor, 0x8 party leader, 0x10 has a comment, 0x20 auto-group, 0x100 away, 0x400
  *(inferred: a PlayOnline Friend List link; LSB never sets it)*, 0x800 linkdead, 0x2000 in a party, 0x4000 anonymous
  (job / level / nation / race / rank not sent), 0x8000 seeking a party, 0x10000 *(inferred: icon colour
  0xfffffffe)*, 0xe0000 Ballista team, 0x300000 Monstrosity (0x100000 in it), 0x0fc00000 unity leader << 22
  (0x0f800000 none), 0x10000000 accepting party requests, 0x20000000 on our mute list, 0x40000000 master level shown.
- Comment 0x88: @0x18 u32 char id, @0x1c u16 length (<= 0x80), @0x1e text; FUN_10106eb0 -> {u32 id, char[0x80]},
  shown as 3 lines of 0x28. Delivery (FUN_100e2060), callback events: {0, 0, i16, i16} (kind 0, first packet), {1, 0,
  u32 total, 4 x u16} (first packet), kind 3 sub 1 a record (at most slot +0x1c a frame), sub 4 a comment, sub 2 / 3
  auction rows, NULL = finished (last packet, 30 s timeout, socket error).
- LSB: names match by case-insensitive prefix; results sorted by the sort list, at most 40 shown while +0x0e carries
  the total; GM-hidden characters skipped; anonymous players drop out of job / nation / race / rank / level searches;
  comment searches match only (type & 0xf0) == value; master levels are not stored (a master-level range finds
  nobody); group counts always 0.
- The other users (name lookups through FUN_1007c740, 20 records a frame, exact strcmp on rec +4): /blacklist add /
  delete (callbacks LAB_1007c7c0 / LAB_1007c920; c2s 0x03D {rec +0x14, or 0 with no match, name, mode 0 / 1});
  /pcmd add / /acmd add (LAB_1007d5b0); /prcmd add / remove out of the zone (LAB_1007dc00 / LAB_1007dd40: c2s 0x11C
  {rec +0x18, 0, kind 0 / 1}; refused 9 0x78); /befriend (FUN_1007a020, LAB_1007a0b0; the Friend List is PlayOnline's);
  /mutelist (FUN_1007ca40: all areas, status 0x20000000, results mode 1); /recruitlist (FUN_1020c390: the request
  flag and the party-request history's names, mode 2); the Linkshell menu's member list (FUN_101e5c50, kind 2, mode
  3); the Friend List refresh (FUN_100e6650, kind 1); the auction house (kind 3 and "more").

## Search: /search and the results window (2026-10-24)

15 visible rows and 7 columns, paged by 15; the zone cell is a plain "%s"; "Search" goes in the title bar (more
below).
- /search /sea (0x3a, FUN_1007c570): nothing while the results window is up; no argument = the current zone, ALL =
  every area (the full grammar FUN_10104f00 is not done yet). FUN_1020a9d0 mode 1: the window opens on " [Searching]".
- scresult: layout (16, 48) 366 x 248, no anchor bits, registry flags 0x30000 (no placement meaning: only 0x100000,
  scaling, feeds FUN_101193f0), and FUN_1020bf90 does not move it: top-left like scanlist. Rows at (x + 4, y + 4 +
  16 k), columns {0, 0, 18, 146, 150, 238, 270, 300}. Header: windowps 323 and " [%d]" in shape font at +150,
  0x60808080. Person row: status icon (keytops3 by flag priority), job / level cell (pname brackets, jobs 1..22,
  digits 30+, race 40+, nation crest 27+, rank; Num+ the master-level view), comment dot, name fitted into 80 px
  (ncol 5 leader, ncol 1 party member), language letters, the short zone name when not ours. Cursor bar windowps 75
  while focused; scroll bar (menu scroll 0..3) past 15 rows. "Search failed." (7 0x65) in the game font at (+36,
  +28), 0x80804040.
- Chat: group 10 0x05 / 0x35 / 0x06 with the total, then 9 0xbf when fewer rows came than were found; both mode 0x79.
  Title slot 2 group 0xd 0 "Search"; help slot 2 the header's 0xe 0x13, mentors 0xe 0x259.
- scoption (top right, anchored): Tell (the chat line on "/tell Name "), Befriend (dim: the Friend List is
  PlayOnline's), Invite (0x06E, kind 5 to a leader; dim on a party member, a member who is not a leader, recruiting,
  MON, ourselves), "/partyrequestcmd add / remove Name" (remove dim on ourselves).
- Live (Lnxtest): /sea "3 people found in this area", /sea all "10 people found in all known areas" with the bots'
  rows (BST14 Hum, zones Pashhow, Konschtat ...), scoption over a row, Tell opened "/tell Kakaru ".
- Not done: the grammar and its tables, scsibori / searchma and the criteria windows, the comment fetch on Enter,
  acoption / /mutelist, /recruitlist, the LS member list, s2c 0x008 known-zone bits.

From the research notes:
- /search (FUN_1007c570): DAT_106644d8 = 0; needs S (DAT_104dfd98) and W (DAT_10664494), W closed; own unity bits
  FUN_100e3200(S +0x40de6) ((id & 0x3f) << 22, 0x0f800000 none); the LS ids of the equipped linkshells, slots 1..3
  (FUN_100e9730; slot 3 *inferred* never equipped); FUN_1020a600(0); the region list FUN_1020c1c0(zone, buf, 16);
  FUN_100e31c0 -> FUN_10106f40 -> FUN_10104f00; friend ids (FUN_100e3070, <= 200) / request names (FUN_100e3130)
  when asked; FUN_1020a9d0(1, cond, 1, 0, 0, 0). No failure lines: the parser stops at the first token it cannot use.
- Window objects (handler vtable base 0x10333360: +4 open, +8 close, +0x10 draw, +0x18 select, +0x28 frame, +0x2c
  cursor): scresult W (vtable 0x1033b948; open FUN_1020bf90, Enter FUN_1020c250, messages FUN_1020a580); scoption
  DAT_10664498 (0x1033b9d8; FUN_1020c540 / FUN_1020c9a0); acoption DAT_1066449c (0x1033ba20; FUN_1020cc90 /
  FUN_1020cd00); searchma DAT_106644a0 (0x1033b900; FUN_1020d250 / FUN_1020d340); scsibori DAT_106644a4 (0x1033b8b8;
  FUN_1020ce40 / FUN_1020cf60); arealist DAT_106644c0 (0x1033ba68; FUN_1020ee70 / FUN_1020ef00); searchjo
  DAT_106644a8 (FUN_1020d670); scchar DAT_106644ac (FUN_1020dd50); searchle DAT_106644b0 (rank, FUN_1020d5e0);
  searchna DAT_106644b8 (FUN_1020d6e0); searchra DAT_106644b4 (FUN_1020d750; row -> DAT_10385a0f); scname
  DAT_106644bc (FUN_1020e3a0); comgenre DAT_106644c4 (FUN_1020d7f0); sccompar / sccomite / sccomls DAT_106644c8 /
  cc / d0 (FUN_1020d940 / da10 / dae0); scmlev DAT_106644d4 (FUN_1020e0a0).
- FUN_1020a9d0(mode, data, summary, p5, no_window, p7): returns while busy (DAT_10385a04: 1 sent, 2 header in, 3 rows
  arriving, 4 idle); closes the old window (FUN_1020b3a0 -> FUN_1020c010, scoption / acoption too); DAT_106644d8 =
  cond +0x60; the list DAT_106644dc (+0 rows, +4 capacity 0x284, +8 filled, +0xc total, +0x10 group counts, +0x16
  scope, +0x17 summary, +0x1c rows of 0x54, +0x20 data of 0x4c); senders by mode: 0 FUN_100e1b90, 1 / 2 FUN_100e29c0,
  3 FUN_100e2f10 (group list), 4 FUN_100e2d00, 5..7 auction (list DAT_106644e0, capacity 14), 8 local AH rows;
  callback LAB_1020ac30, 5 rows a frame; with no_window the rows are only counted (the Monstrosity area search).
- The callback: kind 0 sets the scope (2 no area, 0 one, 1 several: the summary line); kind 1 allocates the rows and
  adds the header row (FUN_1020c060), group rows on when ev +0xc != 0; kind 3 sub 1 a group row (FUN_1020c140) when
  the comment type changes (grouping only; never on LSB), then the person row (FUN_1020a740); NULL: busy still 1 ->
  "Search failed."; else " [%d]" (FUN_1020b330), "No applicable entries." with no rows (only in mode 3: modes 0..2
  always have the header), the summary, idle.
- Geometry (open: FUN_101f6700(15) -> 15 visible rows (+0x18), 7 columns (+0x16), row height 16, origin (+4, +4)):
  window windowps 72, children windowps 74 (356 x 16 at (0, 4 + 16 i)). The list draw (FUN_101f6a60) recolours no cell
  on the cursor row (+0x48 = -1); the cursor bar windowps 75 at (winx, winy + 4 + 16 (sel - 1)) only while focused.
  Scroll bar (`menu    scroll` 0..3) at x 374, y 48, h 248, past 15 rows: 0 top cap 8 x 4, 3 thumb at (x + 1, y + 4 +
  off) 6 x len, 1 track (x, y + 4) 8 x (h - 8), 2 bottom cap; len = ((h - 9) visible + total) / total, off = (h - 8
  - len) top / (total - visible).
- Sheets (FUN_101c8c30(n)): 0 fontshp, 1 windowps, 2 keytops3, 3 pname. Icons (W +0x898, k): 2 keytops3 68
  (linkdead), 3 69 (seeking), 4 352 (auto-group), 5 70 (0x400), 6 65 (away), 7 67 (anonymous), 8 362 (mentor), 9 550
  (recruiting), 10 365 / 11 364 (Ballista 0xa0000 / 0xe0000 and 0x80000 / 0xc0000), 12..21 windowps 492, 495, 493,
  496, 494, 499, 498, 71, 70, 70 (comment genres 1..10), 22..24 pname 27..29 (Ballista 0x20000 / 0x40000 / 0x60000);
  the header bar windowps 323; group bars windowps {581, 575..580, 693, 694, 697}.
- Cells (FUN_101f4bb0): 0x0e icon (-2: scale 0.9 at (x - 4, y + 2) in 0x80808080; -1 the same in 0xffffffff; else
  scale 1 at (x, y + 2)); 0x0f icon at 0.8, centred by its bounds; 0x10 the job / level cell at y + 2; 0x14 language
  letters windowps 595 + i at (x + 6 i, y + 5); 0x20 a bar at (x - 3, y); 0x23 "%s" in the shape font at y + 2 (0x24
  would be "<%s>"); 0x29 the name fitted into w - 8 at y + 2 in ncol 5 (leader) / ncol 1 (party member) / 0x80808080;
  type 1 the shape font at (x, y) (the header's " [%d]", 0x60808080).
- The job / level cell (`menu    pname`: 0 brackets, 1..22 jobs, 30..39 digits, 40..44 races, 27..29 crests, 45 the
  "ML." brackets, 46 "--"): FUN_101ca6c0: the brackets always (anonymous: only them); main job (x + 4, y + 1), level
  tens / ones (x + 27 / x + 34: "05"), sub job x + 45, its level x + 68 / x + 75; race 40 + DAT_1037d36f[race] at x +
  85 unless MON, the crest 18 after, the rank 12 after that (tens only from 10, y + 3, 6 px apart; rank 0 shown as 1).
  The Num+ view FUN_101caa10: pname 45; main job x + 17; master level x + 40 / x + 47 or "--"; sub job x + 59, its
  level x + 82 / x + 89; no race; the crest x + 103; the rank x + 115 / x + 121; rows built after the toggle start in
  the default view *(inferred)*.
- Ballista (f & 0xe0000): 0x20000 ncol 0x12 icon 0x16, 0x40000 ncol 0x13 0x17, 0x60000 ncol 0x14 0x18, 0x80000 /
  0xc0000 ncol 0x15 0x0b, 0xa0000 / 0xe0000 ncol 0x16 0x0a; the second icon (column 1) then 4 (0x20), 3 (0x8000) or 9
  (0x10000000), at 0.8. Group rows (never on LSB): g = (cmt >> 4) & 0xf, s = cmt & 0xf; s 1 / 2 -> W
  +0x900[DAT_10385a07[g] - 1 + s] (DAT_10385a07 = {0, 1, 1, 1, 3, 7, 9, 0}), else windowps 581.
- The summary: FUN_10153150(group 10, id, total - DAT_106644f0 (always 0)) printed by FUN_10129e80 (mode word 0x379:
  chat mode 0x79); 9 0xbf when filled - 1 < total (filled counts the header and group rows).
- Sounds (list base FUN_101f6c70; its open FUN_101f68b0 clears +0x85 / +0x86): Up / Down 0001 when the cursor moved
  or the list scrolled, silent at the ends; Right / Left page by 15 with 0001 (at the last page only if the cursor
  jumps); bar caps 0x16 / 0x17 a line, 0x18 / 0x19 a page; Enter 0002 when FUN_1020c250 returns true, else 0004 (the
  header outside modes 1 / 2, a group row outside 1 / 2 or genre 6 / 7); a person while busy 0004, then 0002 as
  scoption opens; Escape 0003, then FUN_1020a550 -> FUN_1020c010 and FUN_1020a460 frees the rows; Num+ silent.
- Enter on a person with f & 0x10 while idle fetches the comment (FUN_1020b3e0, kind 4; the reply LAB_1020b440 ->
  FUN_101dd780 prints it in mode 0xcc: `"%s (%s %s):"` / `"%s (%s %s / %s %s):"` / `"%s :"` (MON) / the anonymous
  form, levels through 10 0x59 or 10 0x7a, job names group 0x12, then 3 trimmed 40-character lines with
  auto-translate expanded).
- scoption Invite is disabled when the person is in our party (FUN_102031f0), has 0x400, is in a party but not its
  leader, is recruiting, is in another zone where cross-zone invites are not allowed (zone flag bit 4 of either zone
  clear, FUN_100fd370), an event / layout is up, is MON (rec +0x20 == 0x17), or by FUN_10201f00; for a leader it
  becomes "Form an alliance" (14 0x61) when FUN_10203310(1), else disabled. Tell with f & 0x400: 14 0x11 "Send a
  Knock Message." (FUN_101ffc20, PlayOnline's).
- Not traced: rec +0x14 against +0x18 (LSB fills only +0x18); the meaning of flags 0x400 and 0x10000; whether
  searchma stays open under scresult.

## Search results: first cursor row (2026-10-24)

- Retail (vanilla, the user's screenshot) shows the cursor on the first person once the rows are in, not on the header;
  ours now does too. The window position (16, 48) and the drawing match that shot with mods off; with the xiPrime menu
  pack (it replaces ROM/119/51, the in-game menu DAT, including menu ustats and the windowps bands) the status icons
  turn into green arrows, the header band reddish and the cursor bar whitish.

## /check on a player: "menu    inspect" (2026-10-24)

- /check on a PC sends c2s 0x0DD; LSB answers s2c 0x0CA (bazaar message, name, title), then 0x0C9 kind 3 (equipment,
  8 a packet) and kind 1 (jobs, linkshell). 0x0CA prints group 10 0x33 "%s's title: %s" in chat mode 0x29 (not
  for our name) and arms View Wares.
- The first 0x0C9 after the check opens "menu    inspect" (16,48 182x190) with an empty iteminfo; later packets fill
  the store, the window reads it every frame. A second check is ignored while it is up (holder +0x74).
- 4x4 slot grid (children 1..16, the equipment layout), child 17 View Wares (the cursor starts there; enabled with a
  bazaar, 0x00D flags1 u32 @0x20 bit 31, once the message arrived or 120 ticks passed). Title slot 2 the name, help
  slot 2 "Lv.12 Ranger" (group 10 0x58 / 0x79 + " / " sub job, "？　？　？" when anonymous). The linkshell icon
  and name at the bottom. The item info follows the cursor; on View Wares the bazaar message ("menu    comment").
- Escape closes (SE 0003); so do zoning, engaging, an event start and losing the target.
- Left: the bazaar list behind View Wares (shop list window + c2s 0x105).
- Live: Brannoc (a bot) showed "Lv.16 Warrior" and its gear; the cursor moves by the column rule.

From the research notes:
- Handlers (G = DAT_104dfd98): 0x0C9 LAB_100e5af0 (primary table, registered by FUN_100e5190); 0x0CA primary
  LAB_10157370 (the title line), secondary LAB_10133870 (bazaar flag, comment). 0x0C9 is dropped unless u32 @4 ==
  G+0x19d20 (UniqueNo) and u16 @8 == G+0x19d1c (ActIndex).
- Store G+0x19adc: 16 records of 0x24 {u32 slot (0x10 empty), u16 item @4, 28 data bytes @8 (24 from the packet)};
  G+0x19d24 the packet counter (bit 0x80: general info in); G+0x19d28 the info block (jobs, levels, mjob, mlvl, mflags,
  packed LS name, colour, LS item, chevron count and flag, Ballista flags). FUN_100e55f0 resets it; FUN_100e5660 sends
  c2s 0x0DD {UniqueNo @4, ActIndex u32 @8, kind @0xc} and clears id / counter / info, not the slots.
- 0x0C9 by u8 @0xa: 0 and 2 legacy (item @0xc / slot @0xe; 8 items @0xc, 8 slots @0x1c), 3 equipment (count @0xb,
  0x1c-byte entries {item, slot, pad, Data[24]}, until item 0), 1 general (LS item @0xe, name @0x10, colour @0x20 &
  0xfff, jobs @0x22, levels @0x24, mjob @0x26, mlvl @0x27, mflags @0x28, chevrons @0x2c, flags @0x30, Ballista @0x32,
  MesNo @0x34, Params[5] @0x38). With @0x30 bit 1 and MesNo != 0, FUN_100a1ab0 prints file-7031 message MesNo (LSB sends
  0). Kinds 0 / 2 / 3 count +1; the general one only sets bit 0x80. LSB: slots in our order, 8 a packet (a last packet
  with count 0 after exactly 8 or 16 items); jobs 0 for /anon targets unless we are GM 3+.
- 0x0CA: message[123] @4, u8 @0x7f (bit 0 bazaar, bit 1 self, bits 2..7 race), name @0x80, title u32 @0x90. English
  takes the title's field 0; DE / FR pick a field by the race's gender (table 0x101575c0). Title 0 is printed too. The
  bazaar state comes from the actor's +0x128 bit 9 (0x00D bit 31), not from the 0x0CA bit. The message is cut into 3
  lines of 40 (trailing spaces trimmed) into "menu    comment" slot 1 (checking ourselves: slots 0 and 4 too).
- 0x0DD on LSB: refused in an event or jail; a PC beyond 50 gets no reply at all; the target sees MsgStd 89.
- Registry: inspect 0x00020002 (2: the generic handler does not close it on Escape), extra 0x00100201; comment
  0x00020002 / 0x000c0201; iteminfo 0x01400003. Holder DAT_105781b8 (vtable 0x103337e0): +0x74 the checked UniqueNo,
  +0x148 last event child, +0x14a remembered column, +0x14e no action-menu reopen, +0x14f 0xff player mode (else the
  mannequin view). DAT_105781c0 / c1 / c2 bazaar flag / 0x0CA arrived / View Wares delay; DAT_105781c4 the time of the
  last 0x0DD.
- Moves: horizontal wraps (column 0 <-> 3); the top and bottom rows lead to View Wares. From View Wares Up lands on the
  bottom of the remembered column, Down on its top; Left / Right stay. +0x148 is not reset on open, so the first move
  off View Wares follows the plain links (Down Main, Up Back).
- Draw: slot icons at scale 1.0 with no stack counts. Ballista (not done): when info Ballista flags and our actor +0x1ff
  team are both in 2..6, keytops3 359 at (x0 + 0x10, y0 + 0xa2), "x %d" chevrons in the sprite font after it (y0 +
  0xa6), keytops3 360 after the text when chevron flag bit 0; else the linkshell line: icon at half scale tinted
  0x80RRGGBB (R = (c & 0xf) * 13 + 0x38, G from bits 4..7, B from bits 8..11), name at (x0 + 0x24, y0 + 0xa6) in
  fontshp, clipped at 140 px. FUN_100ed650's decode ends on 0x35..0x3d and 0x3f and maps 0 to '`' (ours skips them).
- View Wares is also disabled when we and the target are in Ballista teams 8 / 9 and the teams differ (FUN_101339f0). On
  View Wares the cursor hook opens "menu    comment" (16,240 366x56) without focus (inferred), 3 lines at (x0 + 4, y0 +
  4 + 16i); on an empty slot iteminfo stays open as an empty frame (inferred).
- Close (FUN_10134760, hook FUN_101336d0): iteminfo, the comment and the bazaar list close, DAT_105781c4 = 0; the action
  menu ("menu    mp_pmode" for the Monipulator) reopens unless +0x14e (a typed /check or Ctrl+C with the action menu
  closed). Broadcasts 0x838 close it and reset the store: 0x8 zoning, 0x10 target dropped (gone, hidden, status 2 / 3,
  beyond 50), 0x20 engaged, 0x800 an event; the registry extra adds 0x200 (game mode 0x40, inferred). The checked player
  walking off while not our target only disables the button.
- The first 0x0C9 opens no window while any window with registry flag 0x20000 is open (FUN_1015ecc0): DAT_105781c4 = 0,
  the data is still stored.

## Search: the /search grammar (2026-10-24)

Checked against the decompile (FUN_10104f00, FUN_10105520,
FUN_10105640, FUN_10105930, FUN_10105bd0, FUN_10105de0, FUN_10105ab0, FUN_10105fa0).
- Word lists ({i32 value, char *word}, NULL-ended) in a row from 0x10331cf0: categories (14), the UNITY keyword
  (0x10331d68, FUN_101055f0), areas (460 words, ALL = -1), nations, races, jobs, status words; unity leaders at
  0x10364880. Found at run time by the pointer to "NAME" / "PIEUJE" (the packed FFXiMain.dll keeps its data
  sections plain). Regions: 0x32 pointers at 0x103858a8 to 0-ended u16 zone lists (entry 30 points into .bss);
  zone flags DAT_103669b8, u32 words, 8 zones a word, low nibble first, zones < 300 (FUN_101070f0); FUN_1020c1c0
  keeps a region's zones with flag 2 (searchable), 16 at most.
- FUN_10105520: a token (quoted, or up to whitespace) against an upper-case word, whole and case-insensitive; the
  first table entry that matches wins. No match returns the terminator's -1.
- FUN_10104f00 per token: `+` / `-` + a category (a `-` before a digit is a range): STATUS / UNITY, LINKSHELL(2),
  FRIEND, a set or sorted category end the parse; the sort goes in, and a value after it is optional (not consumed
  when it does not parse). A keyword: a set category ends the parse (STATUS / UNITY may repeat); FRIEND sets +0x4e
  bit 2 and flag 0x1000; LINKSHELL / LINKSHELL2 take the equipped LS ids (ours: the LS item's exdata u32 @0,
  LSB GroupId *(inf for retail)*); REGION copies the searchable zones of the current region when no area is set;
  other values through FUN_10105640, a failure ends the parse. A bare word: a status word, an area (no area set or
  sorted, not starting with a digit), level, master level, job, nation, race, name, each only while its category is
  free and unsorted; nothing ends the parse.
- FUN_10105640: NAME keeps up to 15 characters as typed (quotes allowed; it never fails); AREA puts the zone first
  unless listed (16 at most) and sets +0x22 (ALL -1); levels and master levels share +0x1c / +0x1e (`/sea 75 30-40`
  sends 30..40 as both); UNITY with nothing after it = the own unity bits (+0x64), an unknown word sets 0x0f800000
  and is read again.
- FUN_10105930: an area word for zone 1..0x17f fails without its known-zone bit, and with no bits at all.
- FUN_10105bd0: skip whitespace; digits with at most one `-` / `<`; a single value over 255 is 0; a pair clamps to
  0..255 unless the side over 255 is the larger one (then 0..0); no swap. FUN_10105de0 (rank): a single value as a
  byte, unclamped; a pair: below 0 -> 0, over 99 -> 100.
- End: no area -> the current zone and +0x4e bit 1 (wire type 3); an area with +0x22 > 0 sets the bit too.
- Encoder FUN_10104200 now covers every field: the sort list (typed sorts, then name and the set fields' types),
  per entry type / descending / present and its value, the LS / friend / status-high markers.
- s2c 0x008 (LSB GP_SERV_COMMAND_ENTERZONE after every 0x00C): EnterZoneTbl @4, 0x30 bytes, kept in World.
- Ours does not track the own unity yet (0x0f800000, "none").
- Live (Lnxtest, bots): `/sea all war` 2 WARs; `/sea all 10-20` the 8 players from 10 to 20; `/sea region` "4 people
  found in this region." (zones 230..233); `/sea all elv -level` 4 Elvaan, levels 18, 15, 10, 8; `/sea name Doran`;
  `/sea "Southern San d'Oria" war` area 230 + WAR; "Northern San d'Oria" (not visited by Lnxtest) became a name, as
  FUN_10105930 refuses it.

From the research notes:
- Category words (0x10331cf0, {id, word}): NAME 0, AREA 1 (an area of 0x10331d78, or ALL), HOME 2 (SANDORIA / SAN 0,
  BASTOK / BAS 1, WINDURST / WIN 2; 0x10332be0), JOB 3 (WARRIOR / WAR 1 .. RUNEFENCER / RUN 22; 0x10332c70), LEVEL 4,
  RACE 5 (HUME / HUM 0, ELVAAN / ELV 1, TARUTARU / TAR 2, MITHRA / MIT 3, GALKA / GAL 4; 0x10332c18), STATUS 6, UNITY 6
  (leaders 0x10364880: PIEUJE 0x400000, AYAME 0x800000, ISHIELD 0xc00000, APURURU 0x1000000, MAAT 0x1400000, ALDO
  0x1800000, JAKOH 0x1c00000, NAJA 0x2000000, FLAVIRIA 0x2400000, YORAN 0x2800000, SYLVIE 0x2c00000), MLEVEL 7,
  LINKSHELL 0xb, LINKSHELL2 0x13, FRIEND 0xc, RANK 0x10, REGION 0x12. Area names have a long and a short form
  ("PHANAUET CHANNEL" / PHANAUETCH 1 .. "KAMIHR DRIFTS" / KAMIHR 267).
- Status words (0x10332dd8, OR'ed into +0x60 with flag 0x40, several allowed): DOWN 0x800, AWAY 0x100, INV / INVITE
  0x8020, BALLISTA 0xf0000, REC / RECRUIT 0x10000000, MUTE / MUTELIST 0x20000000, `*` 0x2000.
- Ranges: `75` = 75..75, `10-20` / `10<20`, `-20` = 0..20, `50-` = 50..255 (rank ..100); min > max goes out as is
  (LSB then ignores the level filter).
- Examples (the parser test): `/sea`, `/sea all`, `/sea all war 70-75`, `/sea "Lower Jeuno" inv`, `/sea name Lnx`,
  `/sea all -level 1-75 elv` (descending by level), `/sea all region`, `/sea all linkshell`, `/sea all unity ayame`,
  `/sea all mute` (what /mutelist does).
- Lines: "Search failed." (7 0x65) with no header (refused, timed out), "No applicable entries." (7 0x6b) for zero
  rows; the summary group 10 0x05 (one area), 0x35 (several), 0x06 (no area), then 9 0xbf when truncated (LSB: over
  40 found).
- Regions (FUN_1020a680 / FUN_1020a3e0; 0x32 lists at 0x103858a8, name index DAT_10385970; entry 30 points into .bss):
  0 {230..233}, 1 {234..237}, 2 {238..242}, 3 {243..246}, 4 {48, 50, 52, 71}, 5 {256..259, 280, 284, 283}, 6 {100,
  101, 140, 141, 142, 190, 167}, 7 {103, 108, 196, 102, 193, 248}, 8 {104, 105, 195, 149, 150, 1, 2}, 9 {106, 107,
  172, 143, 191, 173}, 10 {109, 110, 197, 147, 148}, 11 {115, 116, 145, 169, 192, 194}, 12 {118, 117, 198, 249, 213,
  3, 4}, 13 {119, 120, 200, 151, 152, 7}, 14 {111, 166, 204, 9}, 15 {112, 161, 162, 5}, 16 {126, 127, 158, 157,
  184}, 17 {121, 122, 251, 153, 154}, 18 {114, 125, 247, 208}, 19 {113, 174, 128, 212}, 20 {123, 250, 252, 176}, 21
  {124, 159, 160, 205}, 22 {130, 177, 178}, 23 {185..188, 134, 135, 39..42, 294..297}, 24 {11, 12}, 25 {26}, 26 {24,
  25, 27..30}, 27 {16, 18, 20, 22}, 28 {33, 34, 35}, 29 {37, 38}, 31 {65, 51, 68}, 32 {62, 61}, 33 {53, 79, 54, 78},
  34 {72..77}, 35 {80, 81}, 36 {82, 84, 85, 86, 175}, 37 {87, 88, 89, 93}, 38 {83, 90, 91, 92, 171}, 39 {94, 95, 96,
  129}, 40 {97, 98, 99, 164}, 41 {136}, 42 {137, 138, 155, 156}, 43 {132, 15, 45, 215..218, 253, 254}, 44 {182, 298,
  279}, 45 {43, 44, 183, 287}, 46 {260..273, 281, 282}, 47 {274, 275, 133, 189, 276, 277}, 48 {288, 289}, 49 {291,
  292}.
- Zone flags (DAT_103669b8, FUN_101070f0, 4 bits a zone, 300 zones): bit 2 searchable, bit 1 listable, bit 4
  cross-zone invite *(inferred)*. The known-zone bits are S +0x3c409 (0x30 bytes from s2c 0x008 +4, handler
  LAB_100facd0).

## Party menu (2026-10-24)

FFXiMain 30261006_0; ours client/partymenu.rs.
- Main menu child 6 (FUN_10140400 case 6, SE 0002 always) -> FUN_102016e0: prtyjoin while an invite is pending, prty3
  for the alliance leader or a party leader with no alliance, prty7 for a party leader in someone else's alliance,
  prty2 for a member, else prty1. The row is disabled (its kind-4 sprite, silent) while the party is us and trusts
  only (FUN_10201f00 over all 18 slots); HudState::menu_off draws disabled main-menu children.
- The windows close the main menu (FUN_10205570) and bring it back on the Party row when the bottom one closes
  (FUN_10205660, which also closes the search results and a menu pick on the party list). prty4 / prty8 / prty5us /
  alarm stack over their parent; the walk (group 0x81) hides the parent meanwhile. A window watching the party state
  ([7]: prty1 / prty5us 2, the others 3; FUN_10201690) closes when it changes; ours closes the whole stack *(inf)*.
- Labels swap per frame through the child's sprite (FUN_1011ae50; GameUi::lobby_window_swaps), from the s2c 0x0B4
  SAVE_CONF bytes (World.conf_sys): Seek Party 78 / Play Solo 257 (InviteFlg), Autogroup 474 / 484 (AutoPartyFlg; 485
  and disabled where zone flag 8 is off), Request 778 / Stop Request 780 (RecruitFlg), Level Sync 611 / Lv. Sync Off
  613 (a member with GAttr 0x100). The Find Member child is hidden and drawn by the window (FUN_10205790): 82 / 79
  Invite with the help 0xe 0x10 / 0xf, by whether the target is someone else seeking a party or in autogroup.
- Rows done: the three 0x0DC toggles (which 2 / 6 / 0xb; textcmd::config_flag gained 6 and 0xb), Find Member (the
  seeker search `/sea [region] inv`, title slot 2 0xd 0x13 "Party": FUN_10150ce0 is titlewin) / Invite (0x06E {id, 0,
  0}), Languages (prty5us: config 0x98, check marks keytops3 431, c2s 0x0DB kind 1 on open and on a changed close),
  Alarm (config 0xc7, windowps 483 mark, sounds 0027 0031 0033 0034 0038 0029 0022), Distribution view (group 10 0x02 /
  group 9 0x00, mode 0x79), Leave (0x06F 0), Disband (0x070 0 with own GAttr 4), Dissolve in prty7 (0x06F 5), prty4
  Form (0x06E {target, index, 5}) / Dissolve (0x070 5 with GAttr 8), prty8 Lottery (0x077 change 5 per quartermaster)
  / Quartermaster, Chg. Leader (the menu closes after the pick), Rmv. Member (us: nothing). The picks use the party-list
  cursor (SubThen::Party). The enables of FUN_10205ff0 / FUN_102061e0 / FUN_102062c0.
- s2c 0x0DC: unless AnonFlag bit 1, group 10 0x04 / 0x03 in mode 0x87 (the name as string 0, the pronoun FUN_101cc590 as
  int 1: "Ann invites you to his party.", "... to join a party." for pronoun 2; LSB sends RaceNo 0); a party invite plays
  the alarm; the invite is pending (keytops3 69 centred on the party window's top-left corner) until prtyjoin's Yes / No
  (0x074) or /join / /decline. prtyjoin's help is the question (group 10 0x00 / 0x01, printf %s). Not done: the name's
  0x7F 0xFC / 0xFB codes in the party line (FUN_100da580; the log draws no 0x7F codes yet).
- Not done: Member List, View Request, Level Sync (c2s 0x078 / s2c 0x0E1 and GROUP_LIST searches, levelsyn), Focus
  (/focustarget), Rearrange (local roster order), the request history prompt (comyn 9 0x140), the auto-pool area rule
  (actor +0x18c, group 9 0xc2), Monstrosity.
- Live (Lnxtest, Southern San d'Oria, bot Rosalind): prty1 Seek Party -> "Play Solo" once 0x0B4 came, and back;
  Languages and Alarm; prty3 with Alliance dim (no target); Rmv. Member through the party cursor (the menu stays, Chg.
  Leader / Rmv. Member dim with one member: LSB keeps a party of one); Chg. Leader (menu closed, main menu back on Party,
  the leader dot on the bot); prty2 (its leave row's windowps 80 reads "Disband"); Leave -> Solo and the window closed
  itself; Find Member with no target: 8 seekers in the region. The receiving side is untested live (no bot invites).

From the research notes:
- Names: G = DAT_104dfd98 (our id G+0x3c390, zone G+0x3c350); P = DAT_10664390 (FUN_10203120): P[0] the alliance
  leader, P[1] our party's leader, DAT_10664394[1..2] the other parties' leaders, DAT_106643a0[0..2] their numbers
  (0xf none), DAT_106643a3..a5 the member counts, DAT_106643a6 invite pending, DAT_106643a7 its kind (1 party, 0
  alliance); filled by FUN_10201fb0 / FUN_10202b80. Config bytes C = G+0x2cfd8, 12 bytes from s2c 0x0B4 @4..@0xF
  (LAB_100e4f20; @0x10 u16 -> G+0x40e2c, @0x12 -> G+0x2cff4); FUN_100e47c0(n): 0 anon C[0] bit 2, 1 away bit 1, 2 seek
  bit 0, 6 autogroup C[1] bit 7, 0xb request C[3] bit 5.
- Window events (FUN_10118260, before the handler): 1..4 the links (SE 0001 if +0x85), 5 Enter (SE 0002 if +0x86; a
  disabled child gets SE 0004 and no handler call), 6 Escape (SE 0003 if +0x84, closes unless registry flag 2). State
  5 disabled (FUN_10118b60(5, c)), 0xb enabled again (FUN_10205440 / FUN_10205470). The Party row is also disabled in
  Monstrosity (FUN_10097d50; FUN_10140090 at open, FUN_10140270 each frame); menuwind sets +0x86 = 0, so a disabled
  row is silent *(inferred)*. FUN_10201690: 0 no G / partywin, 1 invite pending, 2 solo, 3 party, 4 us and trusts.
- Registry (0x103722d8): prty1..prty8 flags 0x00220000, layer 2, word +0x2a 0x0081; prtyjoin and alarm 0x00020000;
  prty6 is in the DAT, not registered. Handlers (FUN_102017a0): prty1 DAT_106643b8 (vtable 0x1033aef8), prty5*
  DAT_106643bc (0x1033aea8), alarm DAT_106643c0 (0x1033ae60), prty2 DAT_106643c4 (0x1033ae10), prty3 DAT_106643c8
  (0x1033adc0), prty7 DAT_106643cc (0x1033ad70), prty4 DAT_106643d0 (0x1033ad20), prty8 DAT_106643d4 (0x1033acd0),
  prtyjoin DAT_106643d8 (0x1033b0c8). The base FUN_10205500: open FUN_10205570, close FUN_10205660, draw FUN_10205790
  (the Find Member child in 0x80808080, 0x80805020 under the cursor, or the 9-tick press pulse), FUN_10205860 (Enter
  -> slot 17), per frame FUN_102056c0 ([6] = the target is someone else with +0x124 bit 20 or 21; [7] the state
  watched), slot 19 the labels. [5] / [7]: prty1 2 / 2, prty3 and prty7 1 / 3, prty2, prty4, prty8 -1 / 3, prty5 -1 /
  2.
- Rows top to bottom (child: windowps label, help 0xe). prty1 (title 0xd 0x13, comwin 6, 112 x 122): 1 Seek Party 78 /
  Play Solo 257, 0x180; 2 Find Member 82 / Invite 79, 0x10 / 0xf; 5 Request 778 / 780, 0x3b7; 6 View Request 782,
  0x3b9; 3 Autogroup 474 / 484 (485 dim), 0x182; 4 Languages 49, 0x183; 7 Alarm Type 791, 0x3be. prty2 (0xd 0x5e): 1
  Member List 81, 0x184; 6 Request; 7 View Request; 4 Rearrange 703, 0x346; 5 Focus 776, 0x3b6; 2 Distribution 258,
  0x185; 3 leave 80 (its glyphs spell "Disband"), 0x186. prty3 (0xd 0x5f, comwin 11, 112 x 202): 1 Find / Invite; 2
  Member List; 11 Request; 12 View Request; 3 Distribution 83, 0x188; 4 Chg. Leader 84 (dim 455), 0x189; 9 Rearrange;
  10 Focus; 5 Rmv. Member 85 (456), 0x18a; 6 Disband 86 (457), 0x18b; 7 Alliance 87 (458), 0x61; 8 Level Sync 611 /
  613, 0x2a1 / 0x2a3. prty7: as prty3 but 3 = 258 (0x191, the view) and 7 = Dissolve 89 (460, 0x18c). prty4 (0xd 0x60,
  comwin 1, 112 x 42): Form 88 (459), 0x61; Dissolve 89 (460), 0x18c. prty8 (0xd 0x62): Lottery 91, 0x193;
  Quartermaster 90, 0x194. prty5us (0xd 0x61, comwin 4, 112 x 90): English 93, French 94, German 95, Japanese 92,
  Other 574 (help 0x18e, 0x18f, 0x28d, 0x18d, 0x28e; bits from table 0x10385388 + 5 x the language: 1, 3, 2, 0, 4).
  alarm (frames 134, (440, 48) 56 x 140): OFF keytops3 351, 1..7 keytops3 542..548, help 0x3bf..0x3c6, sounds table
  0x1032a8e4. prtyjoin ((384, 48) 112 x 56, frames 64, title 0xd 0x63): Yes 251, 0x195; No 252, 0x196.
- The auto-pool area rule (open above): prty3's open FUN_10205e20 gives child 3 windowps 258 and help group 9 0xc2
  "All treasure obtained will be automatically pooled." when FUN_101cc330 holds (our actor +0x18c != 0, set from 0x00D
  @0x20 bit 3; meaning not traced); child 3's Enter then shows the setting (FUN_10205280) instead of opening prty8,
  and the Distribution view prints 9 0xc2.
- Packets: 0x06E {u32 id, u16 ActIndex, u8 kind} (0xc; an invite kind 0 with ActIndex 0, Form kind 5 with the target's
  ActIndex); 0x06F {u8 kind} (6); 0x070 {u8 kind} (FUN_100e9090 sends only with our GAttr G+0x97f8 4 for kind 0, 0x40
  for 1, 8 for 5); 0x071 {u32 0, u16 0, u8 kind 0, pad, name[15]} (0x1c); 0x077 {name[16], kind, change kind} (0x16; 0
  leader, 4 quartermaster, 5 lottery, 6 / 7 level sync on / off); 0x074 {u8 answer} (6); 0x0DB (FUN_100e4630, 0x28: @6
  kind, @8 / @0xc / @0x10 the C words, @0x24 the mask; LSB's kind 1 stores only the languages); 0x0DC (FUN_100e46a0,
  0x14: which 0 @4 |= 4, 1 |= 2, 2 |= 1, 5 @5 |= 0x40, 6 @5 |= 0x80, 8 / 9 / 10 @7 |= 2 / 4 / 8, 0xb @7 |= 0x20; @0x10
  1 set, 2 clear).
- s2c 0x0DC (LAB_10203a50): {UniqueNo @4, ActIndex @8, AnonFlag @0xa, Kind @0xb, name[16] @0xc, RaceNo @0x1c}; the
  pronoun is 2 with AnonFlag bit 0. /join and /decline (FUN_1007d640 / FUN_1007d670) also clear the pending invite, as
  does the partywin reset FUN_10204140.
- The party-list cursor FUN_10202d80(cb, cb2, win, f0, f1, f2, mode): modes 2 / 3 start at -1 (the fellow row), 18
  slots in mode 3, else 6; it opens on the target's slot when in range. The callback gets ({ActIndex, id}, name), null
  on cancel. When done: raise win; f0 reopens it (FUN_1015e530), else f1 closes it. Escape (FUN_10202f00): in stage 2
  only cb(null); else cb(null), raise, f0 reopen, else f1 && f2 close.

## Status window (2026-10-24)

Ours: client/status.rs.
- Main menu child 1 (FUN_10140400 case 5, SE 0002): persona in Status mode at (16, 16) with its group 0x30 (titlewin's
  bit too: GameUi::set_group; the walk hides the title bar), level at its layout place, statcom2 at (384, 48); c2s 0x061
  {0} with the busy strip until the next 0x061. Ours closes the main menu and brings it back on the Status row (retail:
  statcom2's group 0x81 suspends it).
- statcom2: links, SE 0001 / 0002 / 0004 / 0003; Enter on rows 1..5 / 12 shows profile, joblevel, btlskill, mgcskill,
  trdskill, masterle at (130, 48) (the shown row again: nothing); Play Time runs /playtime; Escape closes the page, else
  statcom2 (persona and level with it). Children 3 / 4 / 5 / 12 / 13 start disabled: 3..5 enabled once the stats are
  ready by the skills there are, 12 at level 99+ with 0x061 @0x66 bit 0, 13 at 99+ with key item 0xd21; 7 needs 0x063
  type 2 bit 13, 8 type 5's access and level 99+.
- Pages (two a row alternating left / right, FUN_10148030): job names windowps 212 + job (gold main, blue support),
  skills keytops3 208 + id (blue capped), crafts with the rank keytops3 193 + rank and "(level)"; heights ((n + 1) / 2)
  x 14 + 0x16, crafts n x 14 + 0x16. Profile: crest keytops3 74 + nation, race (table 0x10364cb0), home point in group 4
  (the 10-letter names: "SSandOria", so that is what retail shows), rank and the framesus 103 / 98 gauge, with the
  0x063 type 3 / 4 data the gladiator rank, prestige, mastery rank and mentor; "Title: <name>" in help slot 2. Level:
  "Level N" (0x067 @0x25), EXP / NEXTLevel with the gauge, or the master level's with an unlocked one.
- Persona (shared with Equipment): ILv is 0x061 @0x55 + 99 ("---/" for 0); the job names are windowps 212 + job (was
  text); the main job blue on 0x063 type 2 bit 14; encumbrance (0x01B @0x60 bits 0x10..0x18) reds the stat / max HP /
  max MP with keytops3 430; only the name until the stats are ready.
- New data: 0x061 exp / title / rank / rank points / home / nation / master level fields, 0x01B mentor / mastery / master
  levels, 0x063 types 2 / 3 / 4 / 5, 0x067 @0x25.
- Not done: Currencies 1 / 2 (evitem modes), Unity (ut_menu), Merit Points (merit1 / levmerit), Job Points (merit2ca),
  Alter Ego Points (fp_cat): logged; Monstrosity (mp_stat); the stats request retries.
- Live (Lnxtest, WAR 1): persona "Lv 1 Warrior", level 499 / 500, profile (New Adventurer, San d'Oria, Hume,
  SSandOria, rank 1, Gla, prestige 0), job levels, combat skills (blue capped Hand-to-Hand 4 / Evasion 5), Magic Skl.
  refused (SE 0004, no magic skills), crafts "Amateur (0)"; Escape twice back to the main menu on Status.

From the research notes:
- persona: vt 0x10334928 (open FUN_10146ec0, close FUN_10146fd0, draw FUN_101470d0, frame FUN_10147030); Status mode
  (+0x1c = 1) moves it to (16, 16), sets its group byte +0x38 |= 0x20 and opens level, then statcom2 (raise order
  persona, level, statcom2). level DAT_105783e8 (vt 0x10334970), (16, 208) 112 x 88, frames 12 (y + 0x14 in mode 1,
  + 0x34 in mode 2). statcom2 DAT_10578404 (vt 0x10334778; open FUN_10148e80, close FUN_10148bb0 (persona, mp_stat and
  the pages close with it), frame FUN_10148be0, events FUN_10148d00), (384, 48) 112 x 218, comwin 12.
- Registry (flags / group): statcom2 0x00220002 / 0x81; level 0x1 / 0x04; persona 0x1 / 0x10 (0x30 in Status);
  profile, joblevel (0x10001), btlskill, mgcskill, trdskill, masterle 0x1 / 0; merit1, ut_menu 0x20000 / 0x220000,
  0x81; levmerit 0x1 / 0x04; merit2ca, jbpcat, fp_cat, fp_cat2, meritcat, evitem 0x30002 / 0x1c. Flag 0x200000:
  FUN_101190f0 puts child +0x58 in state 0x10 at creation *(inf: the caption child)*. All state 1.
- The stats request (persona's frame): every frame while +0x1e == 0, +0x21 counts down; below 0
  FUN_10097fd0(LAB_10147010, 0) queues c2s 0x061 {0}; queued: +0x1e = 1 and busy bit 0x40 (FUN_10221270); queue full:
  a retry every 20 ticks (+0x21 = 0x14), given up after 12 tries (+0x20); the first try is on the first frame. LSB
  answers with 0x0DF, 0x061, 0x062, 0x119 and 0x063 types 2, 3, 5 (type 4 only at login).
- statcom2 rows (child, y, label normal / dim, help 0xe): 1, 6, keytops3 181, 0x1e0; 2, 22, keytops3 52, 0x1e1; 12,
  38, keytops3 564 / 565, 0x41d; 3, 54, 182 / 333, 0x1e2; 4, 70, 183 / 334, 0x1e3; 5, 86, 184 / 335, 0x1e4; 6, 102,
  506, 0x2d0; 10, 118, 528, 0x2d0; 11, 134, 529 / 530, 0x375; 9, 150, windowps 32, 0x1dc; 7, 166, windowps 549 / 670,
  0x25e; 8, 182, 669 / 671, 0x31f; 13, 198, 843 / 844, 0x448; 14 the "Status" caption, comwin 17. The cursor starts on
  child 1 *(inf)* and is not kept (the object is made on every open). The display pages by name table 0x103716b8.
- Fields (window origin; fontshp; white 0x80808080; numbers FUN_101c9440 with group 0xc 0x5b's ","): persona's name at
  (4, 7) cut at width - 6; "Lv%2d " (group 10 0x59) at (4, 0x13) / (4, 0x1f), the job sprite after it; "ILv" (4, 0x2b)
  with the value right-aligned at 0x46, "Su%2d" (0x4a, 0x2b); HP "%4d/" right at (0x46, 0x3a), the max at (0x48, 0x3a);
  MP the same at y 0x46; TP "%4d" right at (0x4b, 0x52); STR..CHR at (0x32, 0x60 + 13 i), the bonus " +%d" green
  0x80408040 or " %d" red 0x80804040; keytops3 430 at (0x1f, row y + 1) for a stat, (0x17, 0x3b) HP, (0x17, 0x47) MP.
  level: "%s %d" (0xc 0x56) at (8, 10), 0xc 0x57 "EXP" (0xf, 0x16) with the value right at (0x5a, 0x22), 0xc 0x58
  "NEXTLevel" (0xf, 0x2e) / (0x5a, 0x3a), the gauge at (0x16, 0x48) windowps 97 / 38; blue 0x802060a0 heading and
  dark grey 0x80404040 numbers on 0x063 type 2 bit 14. Master-level mode (0x061 @0x66 bit 0): 0xc 0x203 "M. Level"
  with @0x65, 0xc 0x204 "Exemplar Points" (7, 0x16) u32 @0x68, 0xc 0x205 "Next M. Level" u32 @0x6c (LSB fills none).
- profile (130, 48) 252 x 178, frames 97: the crest keytops3 74 + nation at (0x37, 0x12); race at (0x32, 0x24) (table
  0x10364cb0; in Monstrosity from 0x063 type 3 u32 @8 >> 0x12 & 0xf); home point at (0x5e, 0x34); rank right at (0x40,
  0x44); the rank points gauge (0x5c, 0x54), framesus 103 / 98, @0x48 / 4096; with the Monstrosity data (DAT_10483158):
  the gladiator rank {"Gla", "CG", "HCG"} (table 0x103716ac) at (0x8c, 0x91), prestige 0x063 type 3 u16 @0x14 at (0x5a,
  0xa1) (LSB writes infamy at @0x12: a mismatch on its side), mastery rank 0x01B @0x66 at (0x6e, 0x6a), mentor
  keytops3 560 + rank at (0xda, 0x68) or "--". The home point's 10-letter group 4 names (file 55466) are to be checked
  live against retail.
- joblevel / masterle (130, 48) 252 x 182, frames 102 / 203: names at x 0x0a / 0x82, levels right at 0x6e / 0xe6, rows
  from y 0x13; main gold 0x80e09620, sub blue 0x804070a0. btlskill 252 x 248 frames 99, mgcskill 252 x 136 frames 100:
  values at 0x6e / 0xe6, combat at 0x78 / 0xf0 except in Japanese. trdskill 252 x 136 frames 101: the rank sprite at
  x 0x6e (0x5f Japanese, 0x7d de / fr unless +0x18), "(%d)" right at 0xf5; FUN_101d29c0(1, 0) true picks a random rank
  instead (not identified, left out); the draw sets the height to (n / 2) x 14 + 0x16, overwritten by the update's n x
  14 + 0x16 before the frame draws *(inf)*.

## Missions (2026-10-24)

FFXiMain 30261006_0. Ours client/journal.rs (the store
and the row rules), client/missions.rs (the windows), dat/journal.rs (the name files).
- s2c 0x056 (LAB_10098ad0): data u32[8] @4, Port @0x24 into the store: quest areas' current (0x50 + 8 a, 0xE0, 0xF0,
  0x100) and completed (+0x40, 0xE8, 0xF8, 0x108) bits, 0xD0 the nations' and Zilart's completed missions, 0xD8 ToAU /
  WotG, 0x30 / 0x38 Campaign, 0xFFFF the mission record (CoP sub-path nibbles clamped to 9), 0xFFFE TVR; other ports
  refused; complete at received == 0x83ffffff. Reset per world entry.
- Name files: d_msg {u32 number, name, description}: missions 55715..55724 / 55735..55742 by log, quests 55706..55713,
  55722, 55739, 55740 by area (English); read on the first open.
- Social child 1: missionm (SE 0002) over the social menu (group 0x81 suspends it; Escape brings it back): children
  2..5 and 7 disabled without Zilart / CoP / ToAU / WotG / Adoulin (World.expansions = the lobby's bits & installed,
  FUN_1022dad0). Enter: the category's log (Nations = ours; Add-ons RoV until RoV 340, then TVR).
- miss00: waiting ("Preparing data." / "Please wait a moment.", the busy strip) until the store is complete; then
  "Current:", the current row (FUN_1022dfa0 per log family) or 0xc 0x38 / 0x39, "Completed:", every completed entry
  in file order (FUN_1022e3a0) or 0xc 0x3a; the title at (60, 10); entries with framesus 35, '_' indents of 6 px
  (none on the current row), wrapped names; the cursor row 0x80803040; headers skipped by Up / Down; Left / Right the
  log cycle (expansion bits, TVR after RoV 340), Ctrl / Alt a page; Enter the description box; the scroll bar and
  wheel (Owner::Journal). /mission (0x4e) opens it alone on the titled log or the nation's.
- Inferred: row bands beyond the count hidden; the held-key header stop not done.
- Live (Lnxtest, San d'Oria rank 1): "Smash the Orcish Scouts" current, its description; Bastok "Not allowed under
  current allegiance."; Zilart "No current missions."; Escape back to the social menu on Missions; /mission.

From the research notes:
- Windows (registry flags / group; layout): socialme (0x02 / 0x81); missionm DAT_1066837c, vtable 0x1033c578 (open
  FUN_1022da40, Enter FUN_1022db40) (0x20000 / 0x81) (384, 48) 112 x 122, comwin 6; miss00 DAT_10668378, vtable
  0x1033c5c0 (0x30002 / 0x1c) (16, 48) 366 x 248 windowps 72, rows 1..8 at (39, 40 + 25i) 320 x 18, arrows 9 (9, 11)
  frames 25 and 10 (343, 11) frames 26 (not cursor stops); quest00 DAT_10668ecc (0x30002 / 0x1c); quest01 DAT_10668ed0
  (0x1000a / 0: 8 = no open zoom); evitem DAT_106671d4 (0x30002 / 0x1c), rows at (40, 13 + 29i) 256 x 18; evitem01
  DAT_106671d8 (0x1000a / 0). Registry flag 2 keeps the generic Escape from closing the lists; their handlers do.
- Titles (group 0xd): missionm children 1 0x2a, 2 0x18, 3 0x83, 4 0x87, 5 0x90, 6 0x31 "Misc.", 7 0x9f; miss00 0x55,
  quest00 / quest01 0x64, evitem 0x3b. Help: missionm 0xe 468; the lists have none, so the help line is empty while one
  has the focus (inferred).
- The store: current quests 0x1047fb48 + a x 0x20, completed 0x1047fca8 + a x 0x20 (received bits a / 11 + a); missions
  done 0x1047fe08 (64 bits each San d'Oria, Bastok, Windurst, Zilart; bit 22), ToAU / WotG 0x1047fe28 (23), Campaign
  0x1047fe48 / fe68 (24 / 25); the received mask DAT_1047feac, complete byte 0x1047fe8f. Areas: 0 San d'Oria, 1 Bastok,
  2 Windurst, 3 Jeuno, 4 Other Areas, 5 Outlands, 6 Aht Urhgan, 7 Crystal War, 8 Abyssea, 9 Adoulin, 10 Coalition. Area
  6's current words 4..7 are the Assault / ToAU / WotG / Campaign current missions, its completed words 4..7 the Assault
  bits. Port 0xFFFF: @4 nation -> fe8e, @8 u16 nation mission -> fe8c (0xffff none), @0xc RotZ fe88, @0x10 CoP fe90,
  @0x14 CoP sub-paths fe94 (low 5 nibbles, >= 10 clamped to 9), @0x18 & 0xffff ACP / AMK / ASA nibbles fe98, @0x1a
  Tales' Beginning flags fea8 (bit 0 RotZ, 1 ACP, 2 ASA, 3 CoP, 5 SoA, 6 RoV declined), @0x1c SoA fe9c, @0x20 RoV fea0;
  0xFFFE TVR fea4. Zeroed by FUN_10093a30 in the world-entry reset FUN_10093720. The lists do not rebuild while open
  (only state 0 polls; inferred: a change shows at the next build).
- Mission logs (table DAT_10667a90 + log x 0x94; title group 0xd; English file; expansion bit DAT_10386984): 0 San
  d'Oria 0x15 55715 (0), 1 Bastok 0x16 55716 (0), 2 Windurst 0x17 55717 (0), 3 Zilart 0x18 55718 (1), 4 CoP 0x83 55719
  (2), 5 Assault 0x86 55720 (3), 6 ToAU 0x87 55721 (3), 7 Campaign 0x8f 55724 (4), 8 WotG 0x90 55723 (4), 9 SoA 0x9f
  55738 (0xb), 10 RoV 0xb7 55741 (0), 11 TVR 0xbc 55742 (0), 12 ACP 0x98 55735 (5), 13 AMK 0x99 55736 (6), 14 ASA 0x9a
  55737 (7); ja = en - 120, de = en + 120, fr = en + 540. Quests (DAT_10668380 + a x 0x94): areas 0..6 55706..55712, 7
  55722, 8 55713, 9 55739, 10 55740. FUN_1025b580 maps de / fr to en when DAT_10456a28 +0x18 is negative. Quest files
  are XOR 0xff with fixed 0x280-byte records. Placeholder entries show only if their bit is set.
- Shared pieces: rows FUN_10221f50 with colours 0x103860fc (0x80808080, grey 0x80404040, cursor 0x80803040); the icon
  row FUN_10233250 / FUN_10233280 (framesus 35, ja frames, at (4 + 6 indent, 5), text at (18 + 6 indent, 0), width 319 -
  that x); the description box FUN_10233130 / FUN_10233190: framesus 35 at (36, 25), the name at (50, 20), the text at
  (40, 50) wrapped at 327 px; the row bands hidden, hand and bar off, the arrows kept (inferred). Waiting: "Preparing
  data." (9 0x61) at (20, 20), "Please wait a moment." (9 0x62) at (20, 40); Escape there clears the busy bit and
  closes. Enter on a row that does nothing still plays 0002 (inferred: the generic method runs first). Mouse: hover over
  children 9 / 10 hides the hand and disables the list until a row is hovered again.
- missionm: disabled children draw their kind-4 sprites (windowps 623..626, 622, 661) and keep the cursor; Enter there
  plays 0004. Screen order 1, 2, 3, 4, 5, 7, 6 (1 <-> 6 wrap). Enter: child 1..5 -> category 0..4, 7 -> 5, 6 -> 6; the
  log: 0 the nation, 1 -> 3, 2 -> 4, 3 -> 6, 4 -> 8, 5 -> 9, 6 -> 10 while RoV < 340, else 11.
- Current row (FUN_1022dfa0): nations -3 unless ours, -4 at 0xffff; Zilart fe88, entry 0x3f when fe88 <= 3 with Tales
  bit 0; CoP the entry numbered fe90 (or 1000 at 0 with Tales bit 3), else the largest number below; Assault / ToAU /
  Campaign / WotG area 6 current words 4 / 5 / 7 / 6 (Assault / Campaign 0 -> -4); SoA / RoV / TVR the last entry
  numbered <= fe9c / fea0 / (fea4 & 0xefff), 999 -> -4, TVR -4 with fea4 bit 31, SoA / RoV 0 with Tales bit 5 / 6 ->
  1000; ACP / AMK / ASA the nibble as the index (ACP 0 with Tales bit 1 -> 0xc, ASA 0 with bit 2 -> 0xf).
- Completed (FUN_1022e3a0): 0..3 bit log x 64 + i of fe08; CoP: at 325 n - 330 in 0..=sub & 0xf, or n - 340 in 0..=sub
  >> 4 & 0xf, or n <= 325; at 530 n - 540 / 550 / 560 in 0..=nibble 2 / 3 / 4, or n <= 530; else n <= current. With
  LSB's values the current CoP mission is listed as completed too (inferred; to check against retail footage). Assault
  area 6 completed bit 128 + i; ToAU fe28 bit i; Campaign fe48 bit i; WotG fe30 bit i; SoA / RoV / TVR: number(i + 1) <=
  value; ACP / AMK / ASA i < nibble.
- The held-key header stop (not done): a -1 header reached on a held repeat steps back Down and sets +0x60 = 2 (the list
  stops); on a fresh press Up from row 1 wraps to the last row. Scroll messages 0x16..0x1b skip no headers. The three
  nations are always in the Left / Right cycle.

## Quests (2026-10-24)

Ours client/quests.rs.
- Social child 2 runs /quest (0x4d, FUN_1007d240, SE 0002): quest00 beside the social menu (group 0x1c, the menu stays
  drawn unfocused); its setup sends c2s 0x061 {0}; waiting with the busy strip until the 0x056 store is complete.
- quest00: five rows moved to y 14 / 46 / 110 / 142 / 174 (FUN_1022f670): Current, Completed, the RoE "Current" with
  "%s" + 10 spaces + "%d/%d" of the objectives taken (records 0..29 with an id, + 63, + 42) over 30, Objective List,
  Vana'Bout (enabled while a record 43..62 is set, else grey and not a cursor stop); the RoE panel (FUN_10233560):
  Sparks / Deeds (s2c 0x110, 0 before one), Unity Accolades (0x061 @0x58 bits 10..26 once stats are ready), Number
  Completed (the set bits of 0x112's first 0x173 bytes once Offset 3 came), Plaudits; 99999 in 0x80407090.
- quest01 over quest00 (its frame under it): one area's quests in file order: current (bit set and '+' or not
  completed) / completed; numbers 1039..1045, 1047..1049 read area 9 bits 39..45 / 47..49 (FUN_102333f0); the area cycle
  (5 Zilart, 6 ToAU, 7 WotG, 8 Abyssea, 9 / 10 Adoulin; 0..4 always), the titles "<area>: Current / Completed
  Quests", "No current / completed quests.", the description box, the scroll bar.
- Not done: Enter on the RoE rows 2..4 (their lists, FUN_10232b80, not traced): logged.
- Live (Lnxtest: empty lists, the panel at 0; Lnxcsfix with !addquest 0 10 / !completequest 0 11: "A Squire's Test"
  current with its description, "Grave Concerns" completed; both removed again with !delquest and checked).

From the research notes:
- quest00 (messages FUN_102300c0, draw FUN_102300a0): "menu    ut_menu" (Unity) children 1 / 2 open it in modes 1 / 2
  (Unity Information / Ranking); /quest sets mode 0. Row 0 is moved to y 14 but keeps the layout's bottom (35 high, a
  retail quirk). Rows: framesus 35 at child (4, 5), text at (16, 0); 0xc 0x3b, 0x3c, 0x6d (format 0x103869e4), 0x6e,
  0x208. Vana'Bout is enabled (child state 0xb, total 5) only while FUN_10087160() and one of the 20 dwords from
  0x1048058c has low 12 bits, else state 5, total 4, drawn grey.
- RoE panel (FUN_10233560, window-relative): "Records of Eminence" (0xc 0x6c) at (20, 78); Sparks (0x78) / Deeds (0x7a)
  at (20, 200) / (20, 220), values right at 160; Unity Accolades (0x79) / Number Completed (0x82) at (168, 200) / (168,
  220), values right at 350; Plaudits (0x209) at (180, 174), value at 350.
- RoE data: s2c 0x110 @4 & 0xffffff Sparks -> 0x104804d0, @8 Deeds, @0xa Plaudits, @0xc 8 bytes; flag 0x104807ec bit 0
  (Sparks / Deeds read 0 before). s2c 0x111: 64 records {Id:12, Count:20} -> 0x104804e0, flag bit 1. s2c 0x112:
  Data[128] @4, Offset @0x84 -> 0x104805e0 + Offset x 0x80; Offset 0 clears flag bit 2, Offset 3 sets it. Unity
  Accolades (DAT_1048568c >> 10) & 0x1ffff once 0x119 was seen.
- quest01 (messages FUN_102330b0, draw FUN_10232720): the first area is the nation; built once per open or area change.
  Numbers above 1000 map through a 10-entry table to area 9 bits (the Mog Garden quests listed in Other Areas). Titles
  (group 0xd) by area: current 0x19..0x1e, 0x88, 0x91, 0x9c, 0xa0, 0xa3; completed 0x1f..0x24, 0x89, 0x92, 0x9d, 0xa1,
  0xa4. "No current quests." (9 0x63) / "No completed quests." (9 0x64) at (20, 40), hand hidden. The area cycle table
  DAT_10386998 (4 bytes an area, a negative byte ends): 5 bit 1, 6 bit 3, 7 bit 4, 8 any of 8 / 9 / 10, 9 / 10 bit 0xb.
  Escape closes quest01 (FUN_1015e790(w, 0)) and gives quest00 its hand, rows and bar back.

## Key Items (2026-10-24)

Ours client/keyitems.rs.
- s2c 0x055 (FUN_10098710): tables 0..7 only; the owned bits @4, the seen bits @0x44 (keyitems::Seen): a table whose
  DAT_104802b8 low-word bit is set merges (local |= ~last & new, keeping the marks made here); the others take the
  packet; only the first table ever received gets the bit (asm 0x10098790..b2).
- Social child 3 runs /keyitem (0x4c, FUN_1007d220, SE 0002): evitem beside the social menu; waiting until a 0x055.
- The table (55705, d_msg 0x2bc records, English list name field 4): '-' headers close the entries before them and
  title that section (Names::key_item_list, keyitems::categories): 10 sections, Temporary 1632, Permanent 389, Abyssea
  412, Voidwatch 117, Geas Fete 102, Mounts 40, Mog Garden 127, Magical Maps 134, Claim Slips 89, Active Effects 192
  (unit test on the real file).
- evitem: the categories (framesus 35 at child (22, 5), the name at (36, 0), 8 of 10 with the bar); a category's
  owned key items in file order with the variable-height pages (FUN_1022a590: a row is 16 a wrapped line at 283 px,
  18 at least; rows from y 12, 12 apart, within 224 px and 8 rows: 7 one-line rows; max top, page starts, the cursor
  follow), seen framesus 35 / new keytops3 170, help slot 2 the section's name, "You do not possess any key items.";
  the description box. evitem01 over it (evitem's rows, hand and bar off): "Examine %s?" (9 0x5f) at (28, 30), Yes /
  No (0xc 0x2b / 0x2c); Yes marks it seen with c2s 0x064 {UniqueNo, the table's 16 seen words, ActIndex, table}.
- Inferred: the cursor-follow rule (FUN_10221dc0), Yes / No drawn as plain text at their children, the mouse.
- Not done: event op 0xcc sub 0x20 (the display-only description).
- Live (Lnxcsfix, !addkeyitem 1 / 2): "Zeruhn report" and "Palborough Mines logs" new, Examine, Yes, the description,
  then seen; LSB accepted the 0x064. Both removed with !delkeyitem (their seen bits stay set on the server, as LSB
  keeps them).

From the research notes:
- s2c 0x055: @4 owned[16], @0x44 seen[16], @0x84 u16 table (refused above 7). Owned -> 0x1047feb8 [table x 16 + i] (test
  FUN_10097e50); the last packet's seen bits at 0x104802bc + table x 0x40; the local seen table DAT_104800b8 (test
  FUN_10097eb0). "Any 0x055 received" (FUN_10087650) = DAT_104802b8's high word. Zeroed by FUN_10093ad0 at world entry.
  Mark seen: FUN_1022b040 -> FUN_10097f10, sent only from Yes; opening a seen item sends nothing.
- The table (code 0x3f: en 55705, ja 55585, de 55825, fr 56245): fixed 0x2bc-byte records, 3244 entries; en fields [id,
  article type, -, -, singular, plural, description]; field 1 is the article type, not a category. Descriptions are
  field ja 2 / en 6 / de 8 / fr 10.
- evitem (messages FUN_1022aaa0, draw FUN_1022a8b0): +0x88 mode (0 key items; 1 / 2 the Currencies windows), +0x89
  opened by an event, +0x8e the id to show, +0x90 state (0 waiting, 1 categories, 2 items, 3 description), +0x74 the
  category cursor, +0x78 row records {u16 w, u16 h, i32 entry}. Close FUN_1022ad60 clears helpwind slot 2. The
  event-start broadcast 0x800 closes it unless +0x89 (FUN_1022ad80). Categories: 8 visible, bar total 10; the unseen
  mark is keytops3 170 at (18, 1); pages FUN_10221a80(n, 1): max top = the smallest i with rows(i) + i == n, 0x18 back
  to the previous page start (FUN_10221d60). In state 3 with +0x89 the keys are ignored.
- evitem01: FUN_10222600(callback LAB_1022ae00, ..), handler FUN_10222710; Escape answers No; it closes with
  FUN_1015e790(w, +0x70).
- Event op 0xcc sub 0x20 (FUN_100b9d90, val @2; not done): id != 0 -> FUN_1022a640(0, id): +0x89 = 1, +0x8e = id, evitem
  opens display-only (window +0x30 |= 4, +0x34 |= 1) in state 3 on that id; id 0 -> FUN_1022a6d0 closes it; the
  zone-change teardown closes it too. FUN_101bb430 (the auto-translate key item group) uses the owned test.

## Search menu, part 1 (2026-10-24)

Ours client/searchmenu.rs.
- Main menu child 8 (FUN_10140400 case 8, SE 0002): searchma in the main menu's place (ours: the menu closes and comes
  back on Search; retail: group 0x81 suspends menuwind), the criterion windows in searchma's place (all 0x81: the
  walk shows the newest); title slot 2 0xd 0 "Search" while searchma is open; cursor memory per window.
- Disabled at open (FUN_1020d250): Friend (no POL friend list), Linkshell / Linkshell 2 without one equipped,
  Ballista (S+0x40dac bit 15; LSB: never). A pick while a query is out: SE 0004.
- Each pick searches the current zone with that one criterion (FUN_1020d310 resets the condition when searchma gets
  the focus back) and opens the results beside searchma (search::run); the criterion window closes: Job (searchjo,
  job = child), Country (searchna, nation = child - 1), Race (searchra, child 1..5 Hume, Elvaan, Tarutaru, Mithra,
  Galka = race 0..4), Rank (searchle, min = max = child), Request (status 0x10000000), Linkshell / Linkshell 2 (the
  equipped shell's id).
- Not done yet: Area (arealist), Name (scname), Level / Master Level (scchar / scmlev), Unity / Monstrosity (arealist
  modes 4 / 3), Comment / Edit Comment (comgenre, the comment editor, c2s 0x0E0), Refine (scsibori).
- Live (Lnxtest, Southern San d'Oria): Job -> Warrior: Lnxtest and Pellam; Country -> Bastok: Pellam, Pomomaru; Escape
  back to searchma, then to the main menu on Search.

From the research notes:
- Windows (registry 0x103722d8; object, flags / group, layout, title 0xd): searchma 0x106644a0 (vtable 0x1033b900:
  open FUN_1020d250, close FUN_1020d2f0, select FUN_1020d340, focus FUN_1020d310), 0x00220000 / 0x81, (384, 48) 112 x
  282, 0 "Search"; scsibori 0x106644a4, 112 x 250, 105 "Refine by Type"; arealist 0x106644c0, 0x00031002 / 0, (16,
  208) 366 x 88, 38; searchjo 0x106644a8, group 0x83 (also suspends subwindo), 22 rows, 39; searchna 0x106644b8, 42
  "Search by Allegiance"; searchra 0x106644b4, 43; searchle 0x106644b0, 106 "Search by Rank"; scchar 0x106644ac,
  0x00020002, windowps 205, 103; scmlev 0x106644d4, windowps 815, 190; scname 0x106644bc, windowps 253, 104; comgenre
  0x106644c4, 7 rows, 44; sccompar / sccomite / sccomls 0x106644c8 / cc / d0, 105; the own comment editor "menu
  comment" 0x10663484, (16, 240) 366 x 56.
- searchma rows in screen order (child, help 0xe): 1 Area 0x1c5, 2 Name 0x1c6, 3 Job 0x1c7, 4 Country 0x1c8, 5 Race
  0x1c9, 6 Level 0x1ca, 17 Master Level 0x41e, 7 Rank 0x1cb, 16 Request 0x3c7, 14 Unity 0x379, 8 Friend 0x1cc, 9
  Linkshell 0x1cd, 15 Linkshell 2 0x390, 10 Ballista 0x25a (status 0xf0000), 13 Monstrosity 0x2cd, 11 Comment 0x1ce,
  12 Edit Comment 0x1cf; child 18 is the "Search" tag. Up / Down wrap 12 <-> 1. Busy = DAT_10385a04 != 4.
- FUN_1020a600(0): the condition reset (FUN_10103f20 on W+0x5c) plus the current zone (FUN_10107b00); its arg 1 with
  zone flag bit 2 would add the whole region (the menu never passes 1). Ballista's S+0x40dac bit 15 is written by the
  zone-in handler near 0x100fb07e *(inf: the Ballista state)*.
- Criterion helps: searchjo 0x6e..0x78, 0x1b7..0x1ba, 0x27a..0x27c, 0x291, 0x292, 0x2b3, 0x2b4 in child order (jobs
  1..22); searchna 0x83..0x85; searchra 0x86..0x8a (child -> model race DAT_10385a0f {_, 1, 3, 5, 7, 8} ->
  FUN_10107d50); searchle 0x1bb..0x1c4.
- Sub-genres (rows 1..3): sccompar 0x26b looking for a party, 0x26c for members, 0x271 misc; sccomite 0x26d sell,
  0x26e buy, 0x33a crafting; sccomls 0x33b join, 0x33c members, 0x271 misc. LSB matches comments by (type & 0xf0) ==
  value, so a base + row search finds nobody there; it stores no master levels (a master-level search finds nobody).

## Search menu, part 2 (2026-10-24)

- scchar / scmlev (FUN_1020dd50 / FUN_1020e0a0): shown, they ask for fresh stats (c2s 0x061) and set both values to
  our main level (scmlev: the master level with 0x061 @0x66 bit 0, else 0); Enter on a field edits it (Up / Down
  step within 1..99 / 0..99, raising the minimum pushes the maximum up and lowering the maximum pushes the minimum
  down; Left / Right edit the other field; Enter / Escape stop); OK searches the current zone with the level (or
  master level) pair; Cancel closes. The values "%d" right-aligned at (child right - 2, top + 2) in the shape font,
  0x80a06040 while edited. The windows' links include Left / Right (now followed for every search window).
- scname: Enter on the field opens a 15-character box (typed text, Backspace; Enter commits, Escape closes it keeping
  the text); OK searches name + current zone; the name stays between opens (World.search_name).
- comgenre in mode 1 (searchma's Comment): genre rows 1..7 search comment type genre << 4 (Cond.comment, flag
  0x20000, encoded after friend as [10001] + 32 bits; "Search: the search server client and name lookups").
- Live (Lnxtest): level 10..20 and name "Pellam" in Southern San d'Oria found nobody, and /sea all showed why
  (Pellam in Tahrongi, the 10..20 players elsewhere).

## Linkshell menu: link5 / link6, the item submenus, link11 (2026-10-24)

Ours client/linkshell.rs.
- Main menu row 10 (child 9, FUN_10140400 case 9): in Conflict SE 0004 + 0002 only; else link5 and link6 open beside the
  main menu (registry group 0: nothing is suspended), SE 0002. Order on the page: Status, Equipment, Magic, Items,
  Synthesis, Abilities, Party, Trade, Search, Linkshell, Region Info, Map.
- link5 rows (FUN_101e3b40, rebuilt every frame): bags 0, 5, 6, 7 in view order (FUN_1021cb80), only while player flags
  have 0x800 or 0x200000, index != 0, lock != 0x19, record type 6; 0x51 at most. Flag @8 0 new / 1..3 / else "Broken"
  (an embedded ASCII string, not a message). Name tint green 0x80509050 worn as LS1 / LS2, grey for another item of
  the same GroupId worn (FUN_101e3a20), a new shell while LS1 is worn, or broken. Icon tint from Color @6 (state 0:
  untinted). FUN_101cb7a0 returns null only for an empty slot, so every row has extdata.
- List geometry (FUN_101e4470 over the list base FUN_101f67c0): rows from (+3, +3), 18 apart, columns {0, 18, 160, 355};
  cells type 0x46 (keytops3 0x219 backdrop when present, the icon at half scale at (x, y+2), "1" / "2" in the shape
  font at (x+6, y+1) in the icon's tint), 0x19 (item name, game font, y+2: vt +0x68 = FUN_101e4170), 0x27 (the LS
  name in the game font fitted to the column - 8 by FUN_101ca250: 16 px kept for "..."). The cursor bar windowps 75
  at (+0x2e, +0x2f) = (0, 4) only while focused; no cell recoloured (+0x48 = -1). Empty: 7 0x68 at (+0x20+3, +0x18+3)
  in 0x80804040, no bar, no hand (FUN_101f69d0 puts the cursor on child count - top = 0).
- List keys (FUN_101f6c70): Up / Down stop at the ends (no wrap; link5's layout links end on themselves), Right / Left
  page by 10 (+0x47 = 1 from the constructor); Enter's sound from +0x5c (true 0002, false 0004).
- link6 mode 0 (FUN_101e57b0): the cursor row's LS name (game font) at (+0x40, +0x14), the icon at full scale at
  (+10, +0xc), GroupId 0 tinted 7 / 7 / 7 without a name; no row: 7 0x71 "No linkshell items equipped." (even for an
  empty list). The grey square under the icon is link6's own frame art.
- Enter (FUN_101e4770): pending change -> refuse; the worn LS1 / LS2 row opens link2 / link3 / link4 by state; else a
  same-group shell worn -> refuse; new: link1 unless LS1 is worn (then true, nothing opened); else link13.
- link2..4 open (FUN_101e5f90): the Equip row drawn as windowps 122 (Unequip), help 0xe 2, except on each window's
  first open of the session: the open hook runs inside FUN_1015e350 before FUN_101e4770 clears +0x16 (constructor
  value 1), so that time help is 0xe 1. Broken: the Equip row off (link13 also row 3); link2 / link3 Create Pearl off
  without a free inventory slot (FUN_100eb800). All open on child 1 (registry flag 0x10000).
- c2s 0x0C4 (FUN_100e95e0): u16 @4 = 0xf000 | b << 8 | (g << 4 ^ r); refused when the slot >= the bag's ItemNum or the
  name is empty. Equip / unequip send the 15 bytes at 0x1037f448: "dummy" and what follows it in the image
  (64 75 6d 6d 79 00 00 00 0b 00 00 00 c0 14 a8). LSB checks a == 15, r / g / b 0..15, LinkshellId 1 / 2.
- The pending change (0x10663510): +4 is the linkshell number n, not an item slot; FUN_101e3370 settles it when LS n
  is worn with that GroupId (ActiveFlg 1) or none is worn (ActiveFlg 0), or after 0x3c ticks *(inf: 1 s)*.
- Set as No.n (FUN_101e5d60): LS n worn -> comyn 9 0x07, Yes (LAB_101e5cd0) sends with the bag / slot captured then.
  Drop: a holder asks 9 0x157, then FUN_10210f10 swaps the same prompt to 9 0x158; others 9 0x08; Yes sends c2s 0x028
  {1, the cursor row's bag at answer time, the slot captured}. LSB puts dropped items in the Recycle Bin (17), emptied
  when the character next loads (charutils.cpp LoadChar -> EmptyRecycleBin).
- link11 (FUN_101e5240 / 5310 / 5490 / 5280): +0x14 0 rows, 1 typing (FUN_101c5be0(1, 0x13): 19 characters), 2..4 a
  channel (Left / Right -1 / +1, 0..15; Enter keeps, Escape restores +0x33). Bars windowps 97 at child (+12, +1), x scale
  value * 1/15 (DAT_1033976c), tints 0x70808080 / 0x70008000 / 0x70000080. Name at child 1 (+1, +8) fitted to 0xa2
  (shape font). OK: empty -> SE 0004; else 0x0C4 {LS1 worn ? 2 : 1, active 1, FUN_100ed590 name, r, g, b}. Cancel
  reopens link5 from the top (FUN_101e4470). The name field's links go Right to R, not Down.
- One shared name decoder (FUN_100ed650, linkshell::ls_name): code 0 decodes to '`' (iteminfo's copy skipped it); the
  encoder FUN_100ed590 maps non-letters to 0x3e (space).
- Live (Lnxcsfix, !additem 512 / 515): rows, header, link1, link11 bars and colour, Cancel, both Drop prompts, the empty
  list. !additem 515 gives Flag 3 with GroupId 0, so it opens link13. Not yet seen live: a real shell (create, equip,
  unequip, switch), Create Pearl; Link List (link12) not done.

From the research notes:
- Windows (registry from 0x103722d8): link5 DAT_10663520 (ctor FUN_101e3f50, list base vtable 0x103394c0, flags
  0x30000, (16, 106) 366 x 190, windowps 721); link6 DAT_1066352c (FUN_101e5750, flags 0x1, (16, 48) 366 x 56); link1
  DAT_10663530 (0x210000 group 0x81, (384, 48) 112 x 42); link11 DAT_10663528 (0x10002, frames 28); link2 / 3 / 4
  DAT_10663534 / 38 / 3c; link13 DAT_10663540; link12 DAT_10663524 (FUN_101e4a20, the scresult class, 0x30000 group
  0xc); link7..10 DAT_10663544 / 48 / 4c / 50; lscswin DAT_10663554 (0x80002). link14 ("Drop", help 0xe 0x123) and
  inlink have layouts but no code reference. Every title is 0xd 0x47 "Linkshell".
- Helps (0xe): link5 0x126, its rows 0; link1 0x11b Name Link, 0x11c Drop; link2..4 0x124 Link List, 0x122 (then 1 /
  2) Equip, 0x125 Create Pearl; link13 rows 1 / 3 / 2 (that order) 1, 1, 0x11c; link7..10 0x11d Tell, 0x127 To Sack,
  0x129 To Pearl, 0x128 Kick; link11 0x11e the name, 0x11f the colours, 0x120 OK, 0x121 Cancel. Label sprites: link13
  705 / 707 / 57, link7 131 / 127 / 125, link8 131 / 126 / 125.
- FUN_101e4470's mode 1 is the concierge's language-filtered item picker (caller 0x100b809d, callback 0x100b8460, rows
  FUN_10087cb0(i), i < 16); msg 8 (Num+) focuses lscswin with SE 0013. Event 0x800 (FUN_101e43f0) closes link5 in mode
  0 *(inf: a close-all / zone event)*. link5 +0x65 bit 0 marks "equip sent", bit 1 "pearl or drop sent" (readers not
  traced).
- Row data (0x17 bytes): slot, bag, state, a 20-character name. Extdata (LSB Exdata::Linkshell): u32 GroupId, u16
  GroupKey, u16 Color (R, G, B, A nibbles, low first), u8 Flag, u8 Name[15]. Icon tint 0x80000000 | (R x 13 + 0x38) <<
  16 | (G x 13 + 0x38) << 8 | (B x 13 + 0x38). The container check FUN_101e3b10 *(inf: always true for real items)*.
- link11: values +0x30..+0x32 (7, 7, 7 at open), backup +0x33, name +0x34; Left / Right are key function 0x3e 3 / 2
  *(inf)*; while typing msgs 4 / 3 move the caret (FUN_101c6920(4 / 5)) and msg 0x11 ends it. The encoder FUN_101c8f60
  -> FUN_100ed590(buf, 16, name) (strlen < 0x14): 6-bit codes MSB first, 'a'..'z' 1..26, 'A'..'Z' 27..52, NUL 0x3f,
  anything else 0x3e. LSB's createLinkshell needs item 512, turns it into 513 with the colour and sends 0x020; it does
  not equip it *(inf: retail the same)*. The R bar's tint 0x70808080 is as read: compare it with retail footage.
- link2..4 draw the Equip row themselves (FUN_101e6090): the cursor on it: the press animation (FUN_10119f80, 30
  ticks) while +0x5e > 0, else 0x80805020 enabled / 0x40402810 disabled; elsewhere 0x80808080 / 0x30808080. Their case
  4 ("menu    comment" type 0x73) has no child in the layout: dead code.
- Open: the generic Escape path from link2.. back to link5 *(inf)*.

## Search: arealist, scsibori (Refine), the own comment editor, maplist fixes (2026-10-24)

Ours client/arealist.rs, searchmenu.rs, seacom.rs, search.rs, map.rs; more of the trace at the end of this entry.
- arealist (registry 0x31002, layer 3, group 0: stacked on the log, suspends nothing, draws over scresult): 5 rows,
  columns {20, 245, 320} from the row origin (+3, +4); names game font y + 2, "[n]" shape font right-aligned at the
  column end - 2 (y + 4), "(s)" and "~Lv%2d" shape font y + 2; windowps 75 cursor bar, nothing recoloured, no scroll
  bar; its +4 replaces the list base's, so the generic sounds stay on (0001 even when Down is clamped past the last of
  fewer than 5 rows).
- Rows (FUN_1020ebf0): Current Area / Current Region (only when the region has more than one zone with zone flag 2) /
  All Areas, then by region (the default every login: config 0x45 is dead) region rows "[count]" of zones that are
  known (s2c 0x008), named (group 0x14) and flagged & 3 == 3, or flat (Num+, SE 0013). Enter on a region folds it out
  (top 0, child 1); Escape folds back to the region row (FUN_101f7080: top = min(row, max top)).
- Picks change the opener's condition: zone -> single area (wire type 3), 0 -> no area, -1 -> the region's flag-2 zones
  inserted in front (wire order reversed, +0x4e bit 1 clear). Mode 3 Monstrosity: status 0x300000, the summary line
  only (no results window; an open one closes), the window stays. Mode 4 Unity: 12 rows (0xc 0x1ba, 0xc 0x192 + i;
  the mixed-case names right after the upper-case unity list in the DLL), status (i & 0x3f) << 22, row 0 ours
  (0x061 @0x58 & 0x1f, none 0x0f800000).
- The level table DAT_1033b430 (6-byte rows to zone 0xffff, 60 rows, signature in dat/tables.rs): only zones 5, 112,
  118 have a max level, so Monstrosity lists those three at most.
- W+0x5c (ours World.search_cond) is every search's condition; searchma's picks start from the current zone (its focus
  reset), scsibori's from W+0x5c. DAT_106644d8 (search_status0): 0 at searchma's open and /sea, then the first status
  searched. scsibori (from Enter on the results header, no busy check; group 0x81 over searchma, the results stay
  beside it unfocused): disables 8 / 10 always for us, 9 / 13 without LS1 / LS2, and by that status; Request sets
  0x10000000 only while no status is set; Area / Unity open arealist on W+0x5c.
- The comment editor ("menu    comment" mode 2; registry 0x00020002 group 0xc, the window sets flag 0x1000 on itself
  so it stacks on the log): searchma Edit Comment -> comgenre mode 0 (1..3 sccompar base row << 4, 4 sccomite 0x40, 5
  sccomls 0x50, 6 / 7 type 0x61 / 0x73), sub-genre row r -> type base + r; neither closes. Three 40-byte lines at
  (x0 + 0x14, y0 + 4 + 16k), the edited one live, others cut to 335 px; the genre dot at (x0 + 8, y0 + 8). Down /
  Enter next line, Up previous, Escape commits and closes. On close, when the lines or the type changed: c2s 0x0E0
  {text (lines padded to 40, 123 bytes; all blank -> ""), installTime (ffxiusr.sys), "WIN", ex codes, msgType}.
  Live: the comment dot shows on our search row, gone after sending blank lines.
- maplist (the same list class, FUN_101fccf0) corrected from the entry above that said the cursor row's first cell is
  0x80803040: retail draws the windowps 75 bar and recolours nothing; columns are +3; counts "[n]" in the shape font
  right-aligned at y + 4; small texts "(s)"; names at y + 2; Up / Down stop at the ends (SE 0001 on a move, the list
  base's); its window is stacked on the log (flag 0x1000) like arealist.
- The results window drops its bar and hand while scsibori or arealist has the focus.
- Not done: /seacom and /seacomup on the same store, scoption's
  Request / Cancel Request (/partyrequestcmd is not supported yet).

From the research notes:
- arealist object (0x74 bytes, FUN_1020ed00; vtable 0x1033ba68 over the list base FUN_101f67c0 / 0x1033a730): +0x50
  row capacity (258 in modes 0..3, 12 in mode 4), +0x54 rows filled, +0x58 i16 the expanded region + 2 (0 none), +0x5a
  i16 the row to return to on the fold, +0x5c u8 view (1 by region, the construction default; 0 flat), +0x60 cell rows
  (0x54 bytes each), +0x64 data (8 bytes: i32 value, u8 level-text form), +0x68 windowps 75 (copied to +0x34, the
  cursor bar), +0x6c mode (0 search, 1 / 2 event pick, 3 Monstrosity, 4 Unity), +0x6d picking, +0x6e i16 the pick (-1
  at open), +0x70 the level tier. Row values: a zone id; 0 All Areas; -1 Current Region; -2 - i region i (0..49); in
  mode 4 the unity index.
- Vtable: +4 FUN_1020f4e0 replaces the list base's FUN_101f68b0 (so no scroll bar, the generic window sounds stay on
  and the +0x44 config hook never runs); +8 FUN_1020f4f0 close (mode back to 0); +0x40 FUN_1020f500 (broadcast 0x800,
  the event start: close unless mode 1 / 2); +0x44 / +0x4c FUN_1020ede0 / FUN_1020ee00 load / save config 0x45, never
  called; +0x58 FUN_1020ef00 messages; +0x60 FUN_1020ed40 the game font at (x, y + 2); +0x70 FUN_1020ee20 show (modes
  1 / 2 with no rows close at once).
- Openers: searchma row 1 and scsibori row 1 FUN_1020ee70 (mode 0, as the last close left it); searchma row 13
  FUN_1020f210 (mode 3); searchma row 14 and scsibori row 12 FUN_1020f3a0(0, 0) (mode 4); "menu    ut_menu" row 3
  FUN_1020f3a0(1, 1) (the condition reset and the area cleared first). Column table DAT_103859b4 (mode 4:
  DAT_10385a18) u16 {20, 245, 320, 380}, row height 16. *(inf: an opener running while arealist is open would reset
  the mode through +8; not reachable by keys.)*
- Top rows (FUN_1020e570): Current Area (the current zone; 9 0x23 / 9 0x24 "(Area)"; help 0xe 0x14 "Select area to
  search."), Current Region (-1; 9 0xba / 9 0xbb "(Region)"; help 0xe 0x62), All Areas (0; 9 0x25 / 9 0x26 "(World)";
  help 0xe 0x15). Region rows (FUN_1020e890): the name group 0x13 id DAT_10385970[i], help 0xe 0x14; region 30 (0x1c
  "Empire of Aht Urhgan") points into .bss that is never written (0x10664490): always empty, never shown. Zone rows
  (FUN_1020ea30): column 1 the group 4 short name (FUN_101cbc10), fallback 9 0x40 "---------".
- The zone filter: known (FUN_100fc6e0: zone < 0x180 and its s2c 0x008 bit), a group 0x14 name, zone flags
  (FUN_101070f0, DAT_103669b8) & 3 == 3. At most 230 zones pass (156, 277 and 282 lack the flags); FUN_1020ea30 has no
  bound check.
- Unity rows (FUN_1020f290): column 0 0xc 0x1ba "Unity" for row 0, else 0xc 0x192 + i; column 1 the name whose key is
  i << 22 in the {key, name} list at 0x103648e8; help 0xe 0x37c "Select a Unity.". Order: Unity, Pieuje, Ayame,
  Invincible Shield, Apururu, Maat, Aldo, Jakoh Wahcondalo, Naja Salaheem, Flaviria, Yoran-Oran, Sylvie.
- The level table's rows: {u16 zone, u8 tier @2, u8 min @3, u8 max @4, u8 0}; it starts `05 00 02 3a 5a 00 18 00 02 1f
  00 00 19 00 02 1f 00 00 21 00 02 44 00 00` (unique in the DLL). Max levels: zone 5 90, 112 60, 118 30.
- Window: layout (16, 208) 366 x 88, frame 2, children 1..5 at (0, 4 + 16k) 356 x 16 windowps 74, title 0xd 0x26
  "Search by Area"; registry 0x10373ae8 flags 0x00031002 (0x1000 stacked on the log, 0x10000 the cursor starts on
  child 1, 0x20000 closes the macro palettes, 0x2 the generic Escape does not close), layer 3. Help slot 2 = the
  cursor row's text (FUN_101f6720); the title slot 2 stays "Search".
- Enter on Current Region works only with the region found (else the list's SE 0004). FUN_1020a9d0 returns at once
  while a query is out (DAT_10385a04 != 4), but the windows still close, 0002 plays and the condition has changed
  *(inf)*.
- scsibori (DAT_106644a4, vtable 0x1033b8b8, open FUN_1020ce40, rows FUN_1020cf60): from scresult's Enter
  (FUN_1020c250) on the header or no row, only in results modes 1 / 2 (W+0x58; every search of ours is mode 1), else
  0004. Registry 0x10373abc flags 0x00220000, layer 2, group 0x81; layout (384, 48) 112 x 250, title 0xd 105 "Refine
  by Type", child 16 the "Search" tag; cursor memory.
- scsibori's disabled rows at open (FUN_10118b60(5, child); s = DAT_106644d8): 8 Friend when the friend count G+0x132
  is 0; 9 / 13 without LS1 / LS2; 10 Ballista when S+0x40dac bit 15 is clear; 10 and 14 with unity bits (s &
  0x0fc00000); 12 with s & 0xf0000; 14 with s & 0x8000, s & 0x20 or s & 1; 12 and 10 with s bit 28 or s & 1; 12, 14
  and 10 with s bit 29.
- scsibori's rows top to bottom (wrapping): 1 Area (0xe 0x1ad; arealist mode 0, scsibori stays), 2 Name (scname), 3
  Job (searchjo), 4 Allegiance (searchna), 5 Race (searchra), 6 Level (scchar), 15 Master Level (scmlev, 0xe 0x41f), 7
  Rank (searchle), 14 Request (0xe 0x3c8: status 0x10000000 only when none is set, run, close), 12 Unity (0xe 0x37a:
  arealist mode 4, close), 8 Friend (friend flag 0x1000, run), 9 Linkshell (the LS1 id, run with p7 1), 13 Linkshell 2
  (p7 2), 10 Ballista (0xe 0x25b: status 0xf0000 only when none is set, run), 11 Comment (comgenre mode 2). Every row
  first checks busy (FUN_1020a410) -> 0004. Run = FUN_1020a9d0(1, W+0x5c, 1, 0, 0, p7).
- The comment editor object (DAT_10663484, FUN_101dd000, vtable 0x10338e60): +0x14 the line being edited (-1 none),
  +0x15 the current line, +0x16 mode (0 bazaar, 1 view, 2 search comment, 3 linkshell), +0x17 type, +0x18 the type
  last sent (0xff), +0x1a seven blocks of 3 lines x 0x29 bytes (mode m edits block m; block 5 = the search comment
  last sent), +0x378 the text box (FUN_101c5be0, kind 9, 40 bytes). The first menu reset (FUN_1015d860) clears blocks
  2 / 5 and +0x18 *(inf: the comment starts empty each login)*. Genre dots windowps {492, 495, 493, 496, 494, 499,
  498} for genres 1..7 (FUN_1020b4b0). Types: 0x11..0x13, 0x21..0x23, 0x31..0x33, 0x41..0x43, 0x51..0x53, 0x61, 0x73.
- c2s 0x0E0 (0x98 bytes): text[128] @4 (<= 123 bytes), installTime @0x84 (FUN_100e3220: a u32 from "ffxiusr.sys", 8
  bytes {time(), -1}, made if missing), "WIN" @0x88 with byte @0x8b = DAT_104b1770 *(inf: from that file's read)*,
  srvExCode @0x8c (PTR_DAT_103601bc + 0xac) and cliExCode @0x90 (+0xb0) *(inf: the login expansion / feature bits)*,
  msgType @0x94. LSB ignores 0x84..0x93, stores an empty message as type 0 and answers with the char status packet.
- Not traced: the generic handler running before the list for arealist (inferred from +0x85 / +0x86 staying set); the
  editor's FUN_101c6920 code 3 (messages 8 / 0xc) and message 0x12; where ffxiusr.msg lives (FUN_101c4920; probably
  the character's USER folder, as the .MRK files *(inf)*).

## Linkshell message: s2c 0x0CC, the client's 0x0E1, /lsmes and /ls2mes (2026-10-24)

Ours client/linkshell.rs (MsgState, on_equip, on_message, lsmes).
- s2c 0x0E0 (LAB_100ea780) after storing the slot: with ItemIndex != 0 and the ask state S+0x9818 + 4n 0 (fresh at
  login) or 1 (set by our 0x0C4 with ActiveFlg 1), c2s 0x0E1 goes out with reason 1 or 2 (S+0x9834 + 4n); the
  state is 2 afterwards either way. Typed /lsmes asks with reason 0.
- c2s 0x0E1 (FUN_100eac70): @5 = (~old & 0x3f) ^ (n * 0x40 - 1) on a zeroed buffer = (n - 1) << 6; @6 bag, @7 slot.
- s2c 0x0CC (LAB_100ea810, jump table 0x100ea9f0 by opType - 1): n = (@5 >> 6) + 1, stat = @4 & 0xf.
  - op 1 (post): stat 0 with @4 & 0x40, or stat 5, prints the message only when non-empty (FUN_100eab30); stat 3 the
    denied line; any other stat the error line.
  - op 2 (load): stat 0 with 0x40 the text; stat 5 no text; else error. FUN_100eaa20 by reason: 0 prints either
    (no text -> 7 0x9d "No linkshell message exists."), 1 / 2 only a non-empty text.
  - op 3 (level): stat 0 the level line with writeLevel ((@5 >> 2) & 3); stat 3 denied; else error. Op 6 the same line
    (any stat bits -> error). Ops 4 / 5 nothing.
- Lines (DAT_104ca3f4 / 3f8 / 3fc = LAB_10080370 / 390 / 570): error 7 0x9c, denied 7 0x9e (FUN_10129e30); the message
  in mode 0xcd / 0xd9 / 0xda (table 0x1032cf40 by n): "[n]" (FUN_100e3750: "[1]" / "[2]" / "[3]" for chat kinds 5 /
  0x1b / 0x1e) + 10 0x34 with (LS name, poster), then the text expanded and trimmed + " (" + FUN_101c8fd0(time, 1) +
  ")"; the level line 9 0xbc / 0xbd / 0xbe in mode 0xcd.
- /lsmes (0x108) / /ls2mes (0x109), FUN_100805f0 / FUN_100807d0: linkshell n worn, else 7 0x71; also actor +0x124 bit
  27 (from the zone-in flag word at S+0x40db1 bit 0, FUN_1008xxxx at all.c 114350) *(inf: not modelled)*. No
  argument: 0x0E1 reason 0. /lsmes only: "level" -> c2s 0x0E4 (@4 0xb0, seq S+0x9852 incremented to 15 bits, never 0);
  "level ls|ps|all" -> 0x0E2 @4 0x20, @5 (level << 2) & 0xc, seq (not incremented); "clear" -> 0x0E2 @4 0x40 empty;
  "set TEXT" / "TEXT" -> 0x0E2 @4 0x40 with the text at @0x10 (strncpy 0x80, @0x8f 0).
- Live (Lnxcsfix, no shell): both commands print 7 0x71. The message lines need a real shell (not seen yet).

From the research notes:
- c2s layouts (offsets with the header): 0x0C3 (FUN_100e96f0) @4 State 0, @5 LinkshellId, size 6; 0x0C4 @6 ItemIndex,
  @7 Category, @8 ActiveFlg, @0xc..0x1a the name, @0x1b LinkshellId, size 0x1c (ActiveFlg 1 sets S+0x9818 + 4n = 1);
  0x0E1 also @0xa seq 0, @0xc 0, size 0x90; 0x0E2 message (FUN_100eace0, LS1 only): @4 low nibble | 0x40, @5 &= 0x3f,
  @6 bag, @7 slot, @0xa 0, @0x10 the text; 0x0E2 level (FUN_100ead60): @4 | 0x20 (unless level 4), @5 bits 2..3 the
  level, @0xa seq S+0x9852; 0x0E4 (FUN_100eabc0) @4 0xb0, @0xa ++S+0x9852.
- s2c 0x0CC: @4 stat (low nibble) / attr, @5 readLevel bits 0..1, writeLevel 2..3, pubEdit 4..5, n - 1 6..7, @6 seq,
  @8 the message (128), @0x88 u32 time, @0x8c the poster (16), @0x9c u16 opType, @0xa0 the encoded LS name. LSB: Load
  op 2 stat 0 attr 7, Post op 1 stat 0 attr 7 (LS2 members get @5 |= 0x40), a level change op 3 attr 3, denied op 3
  stat 3; it answers 0x0E1 only when a message exists, takes 0x0E2 posts only on LS1 with the rights (else denied) and
  levels only from the holder; 0x0E4 is not implemented (logs only).
- The ask state S+0x9818 + 4n is set for n 1..3 by FUN_100e8930 (the session's handler setup in FUN_100fa050): 0 when
  FUN_100da570() is true, else 2 *(inf: true only for the first zone-in after character select)*. The line callbacks
  are registered by FUN_100e8b40 from FUN_10080350.
- The message's text is expanded for auto-translate (FUN_101b7280, 0x280) and trimmed (FUN_101c8f40); table 0x1032cf40
  holds {mode, 3, 0} per n.
- /lsmes's actor +0x124 bit 27 is not traced; "set TEXT" encodes auto-translate (FUN_1018fb30). /ls2mes takes no
  argument, only the 0x0E1.

## Region Info: "menu    region", cnqframe and the conquest maps (2026-10-24)

Ours client/region.rs, dat/tables.rs `conquest`.
- Main menu row 11 opens "menu    region" (group 0x81, cursor memory; help 0xe 0x14b, title 0xd 1); Enter opens the map
  of the row (mode row - 1) and hides region; the map's close resumes it. /regionmap /rmap 0x50, /besiegemap 0x51,
  /campaignmap 0x52, /colonizationmap 0x53 open the map when none is (queued to the frame, which has the UI).
- Marker tables: FUN_101e6fb0 fills each entry's record pointer (+0x1c) and name (+0x18) at run time from record runs
  that sit before the entry tables in one block (30261006_0: records from 0x1037f45c, the mode 3 (region, zone) pairs
  at 0x1037f610, entries at 0x1037fcd0 / 0x103811f0 / 0x10381630 / 0x10381b70, icons 0x10381e10, colours
  0x10382084). Ours finds mode 0's table by its first entry (mode 2 starts with the same 0x12 bytes 0x1960 on), takes
  every run at its offset from there and checks the first records (ids 1 / 24 / 30 / 1). Names: group 0x13 for
  regions and fronts, 0x15 for zones (now loaded); mode 3's regions are zone names except Ra'Kaznar (id 9).
- c2s 0x05A (empty) when 120 s have passed since the last reply and none is out; every icon resets to "?"; helpwind
  busy bit 2 until s2c 0x05E. An unasked 0x05E is ignored (LSB also pushes it at tally time). 0x05E D = packet + 4:
  Besieged orbs (D+0x98, +0x9c), owners per region (D+0x19 + 4r: region icon owner + 3, its zones owner + 9, or
  owner + 0xe for the region's first zone of a nation). 0x071 mode 3 (one-shot): bayld @0x38, rank nibbles @0x10,
  eight area words @0x18 {rate & 0x7f, bivouacs >> 7 & 7, max >> 10 & 7}; mode 2 merged by ZoneOffset @9 (LSB never
  sends it).
- cnqframe: zoom = base = W / 512 x 2.3, the cursor point (W x 200 / 512, H / 2) moved by axes 0x9d / 0x9e x 15 inside
  [W / 512 x 40, W - W / 512 x 60] x [H / 448 x 65, H - H / 448 x 180] (past it the view scrolls). In cursor mode
  (flag 0x100) FUN_101ef0a0 reads only 0x9d / 0x9e, never the scroll axes 0x79 / 0x7a; map.rs's marker placing and
  scan narrowing now do the same (0x7e still works there). Num5 (or both zoom keys) over a marker puts the cursor back
  at the point and scrolls that marker under it. Escape fades out and closes every info window at once.
- Markers (FUN_101ee7b0): centred on their pixel by the bounds icon (icon2 with 0x100), icon2 plain first with 0x100,
  the icon in alpha << 24 | 0x808080 blend 0x44 (plain with 0x200); labels in the game font (FUN_10129f00), colour x
  alpha / 128 (alpha halved with 0x800), by the label offset or the place code (0x40). Alpha (FUN_101eef90) 6 a tick;
  flag 4 blinks. Under the cursor (FUN_101efb20): |d| < 5 map pixels.
- Mode 0 (FUN_101e8320): nothing under the cursor -> conq6sta (balance: "%d." and the nation per rank, ties on the
  next row, the alliance bracket keytops3 119); a region -> its zones selected (the player's zone blinks in his
  region), help slot 2 by its icon (sprintf of 10 8 with group 0x13 0..3, or 9 3 / 9 2 / 9 4), conquer1 for regions
  past the four capitals. conquer1 (FUN_101e9110, filled once at open): banner keytops3 74..76 or framesus 94 / 93,
  sprintf 10 0x56 / 0x57 days right at (x + 0x65, y + 0x32), rows framesus {73, 75, 74, 94} with keytops3 {81, 80, 78,
  77, 79} levels (coarse) or gauges (precise, own region in a named conquest zone; the nation ahead pulsing 0x20..0x80,
  8 a frame), framesus 95 "The beastmen are dominant."; height - 0x1e coarse, - 8 precise. conq3pts "%10d" points.
- Mode 1 (FUN_101e8570): beseige1 (136 wide: Al Zahbi orders keytops3 370 + ((ov >> 2) & 3), armies 367 + k with "Lv"
  and orders 377 + n) or beseige2 for the strongholds (keytops3 374 + k, forces with FUN_101e9af0's gauge, mirrors,
  prisoners); imperial "%10d". Mode 3 (FUN_101e88b0): colorank over Adoulin (id 1), coloresu else (area by
  FUN_101e6b80: ids 2..9 -> areas 0, 1, 2, 4, 3, 5, 6, 7; rate "%3d%%" with framesus 148 x rate / 100, bivouacs);
  colopoin bayld. Mode 2: the map and markers; its windows wait for data LSB never sends (help 9 6).
- The info windows flip to x 16 while the cursor is past the middle; the legends (flag 0x2000) stack on the party window
  (GameUi::stack_dy now does flag 0x2000 for any window). GameUi::window_sized draws a window in a custom rect
  (FUN_1011a5a0).
- Live (Lnxcsfix in Metalworks): the conquest map over Bastok ("under the control of Bastok"), Gustaberg's zones,
  conquer1 (Neutral, Minimal x 3), conq6sta (all tied first on LSB), Conquest Points 0; Besieged's stubs (Defend Al
  Zahbi, three armies Lv 1 Defending); Colonization with bayld 0.
- Not done: Campaign's windows (campresu / campsan / camparea / allied), the mouse on cnqframe, Japanese placements.

From the research notes:
- Sub-windows (all built by FUN_101e6fb0; object, vtable, draw): conquer1 DAT_10663650 0x10339b78 FUN_101e9410;
  conq6sta DAT_1066364c 0x10339b30 FUN_101e95d0; conq3pts DAT_10663654 FUN_101e9710; beseige1 DAT_10663658
  FUN_101e99c0; beseige2 DAT_1066365c FUN_101e9c40; imperial DAT_10663660 FUN_101e9e20; campresu DAT_10663664
  0x103399c8 FUN_101e9ec0; campsan DAT_10663668 0x10339980 FUN_101ea150 (open FUN_101ea0d0); camparea DAT_1066366c
  0x10339938 FUN_101ea330 (open FUN_101ea2f0); allied DAT_10663670 0x103398f0 FUN_101ea640; coloresu DAT_10663674
  FUN_101ea6e0; colorank DAT_10663678 FUN_101ea850; colopoin DAT_1066367c FUN_101ea910. cnqframe: registry #207,
  DAT_10663648, vtable 0x10339bc0, flags 0x20042, group 0x5e. Images: mode 0 5312, 1 53416, 2 53443, 3 53569 (512 x
  512 IMGs).
- Marker record (8 bytes, entry +0x1c): i16 +0 id (region id; a zone's owning region), +2 -1 region / -2 campaign
  front / else zone id, +4 name id (-1 none), u8 +6 mode (low nibble), +7 (conquest bit 0: the region's first zone;
  campaign: the area index 0..25); names (+0x18) group 0x13 (file 55654) for -1 / -2, else 0x15 (file 55661). Entry
  (0x20 bytes): u16 flags, u8 +2 icon, +3 second icon, +4 overlay icon (with +0x88; unused here), +5 alpha, i16 +6 /
  +8 the 512-image pixel, +0xa / +0xc label offset, u8 +0xe / +0xf label place (Japanese / other languages), i16 +0x10
  colour index into DAT_10382084 {0x2020c0 capitals, 0x6060a0 regions, 0x606070 zones, 0x504010, 0x7020c0 fronts /
  beastmen}. Flags besides those above: 0x4000 the overlay icon, 0x400 / 0x2000 the fade direction (FUN_101eef90).
- Place codes (flag 0x40; iw / ih the icon box, tw the text width, 16 high): 0 above centred (x + iw/2 - tw/2, y -
  17), 1 below centred (y + 1 + ih), 2 left (x - 3 - tw), 3 or > 7 right (x + 2 + iw), 4 above (x + iw/2 - 3 (tw/4)),
  5 above (x + iw/2 - tw/4), 6 below (x + iw/2 - 3 (tw/4)), 7 below (x + iw/2 - tw/4); tw/4 rounded toward zero.
- Per mode (entry table; top, top + regions, total, default region): 0 0x1037fcd0 (4, 0x17, 0xa9, 4), 1 0x103811f0 (1,
  6, 0x22, 0x18), 2 0x10381630 (8, 0x10, 0x2a, 0x21), 3 0x10381b70 (1, 9, 0x15, 1). At open a region (+2 == -1) gets
  flags |= 1, &= ~0x20; a front (-2) |= 1 | 0x20; a campaign zone (record +0 == 0) loses 1 and 0x20; any other zone
  loses 1 and gets 0x20; alpha 0. Icon set (DAT_10381e10, keytops3): {63, 63, 307, 113, 110, 111, 112, 432, 115, 113,
  118, 117, 116, 114, 115, 180, 179, 178, 383, 385, 384, 502, 433, 0}: 2 Jeuno crest, 3 white square (a neutral
  region), 4 / 5 / 6 the San d'Oria / Bastok / Windurst crests, 7 the beastmen crest, 8 / 14 "?", 9 white, 10 red, 11
  blue, 12 yellow, 13 purple (zone squares by owner), 15..17 squares with crests, 18 the Aht Urhgan crest, 19 / 20 the
  Astral Candescence orb lit / unlit, 21 the Adoulin crest, 22 a white square. A new request resets mode 0 entries 4..
  to icon 8, mode 1 entries 1..5 (flag 4 off) to icons 8, mode 2 entries 16..41 (flag 0x200 off) to 0xff / 8, mode 3
  entries 1..8 (flag 4 off) to icons 3.
- Campaign layouts (x anchored right, framesus frames): campresu (384, 48) 112 x 88 fs 141; campsan 112 x 144 fs 151 +
  child fs 146; camparea 112 x 176 fs 145 + child fs 147; allied (384, 256) 112 x 40 fs 140 (a flag-0x2000 legend like
  conq3pts 72, imperial 122, colopoin 176).
- s2c 0x05E, D = packet + 4: +0 balance (2 bits per nation at bits 0 / 2 / 4 for SdO / Bastok / Windurst: rank 1..3, 0
  none), +1 alliance, +0x16 + 4r rank with beastmen, +0x17 + 4r without (unused), +0x18 + 4r graphics (a 2-bit level
  per nation, bit 6 beastmen ahead, bit 7 unknown), +0x19 + 4r owner (0 none, 1..3 nation + 1, 4 beastmen), r = record
  id - 5 (0 Ronfaure .. 18 Tavnazian Archipelago); +0x82..0x84 the current region's nation %, +0x88 days to the tally,
  +0x8c u32 conquest points, +0x90 u32 the region's beastmen %, +0x94 calculating (group 9 5), +0x98 Besieged valid,
  +0x9c the Besieged overview (bits 0-1 candescence, 2-3 Al Zahbi orders, 4-7 / 8-11 / 12-15 Mamool / Troll / Undead
  levels, 16-18 / 19-21 / 22-24 their orders), +0xa0 + 4k stronghold k (bits 0-2 orders, 3-10 forces, 11-14 level,
  15-18 mirrors, 19-22 prisoners; LSB puts MirrorDestroyed at bit 15, mirrors at 16-19 and prisoners at 20-23, so its
  mirrors read as (mirrors << 1 | destroyed)), +0xac imperial standing.
- Campaign data (not done; LSB never sends 0x071 mode 2: the sender is commented out and campaign::SendUpdate has no
  caller): 0x071 mode 2 stores AlliedNotes (+0xc), ControlledAreas (+0x10) and 7 nation dwords (+0x14) at S+0x3c158..,
  then 13 zone records of 12 bytes from +0x30 into S+0x3c17c + 12 off (off = packet +9, < 26); when off + 13 >= 26 the
  callback (S+0x3c150, LAB_101e8200) takes the buffer: per area entry (mode 2 entries 16..41) bit 0 (battle *(inf)*)
  -> flag 0x200 and icon 0x16 (white square 433), else icon 0xff; the second icon = owner (bits 1-3, > 3 -> 4) + 9.
  Area record: dword 0 bits 0 battle, 1-3 owner, 4-13 fortifications, 14-23 resources, 24-31 heroism; bytes 4..7
  influence SdO / Bastok / Windurst / beastmen; dword 2 bits 0-9 max fortifications, 10-19 max resources.
- Campaign windows (FUN_101e86b0; without data help 9 6): nothing, a front (record +2 -2), the Jeuno capital (name 3)
  or icon +3 == 9 -> campresu; names 0..2 / 0x2a..0x2d -> campsan with nation index name + 1 / name - 0x26 (1..7);
  else camparea with area index record +7; allied always.
  - campresu: the ControlledAreas 5-bit counts SdO / Bastok / Windurst / beastmen, "%d" right-aligned at (x1 - 6, y +
    0x16 + 16 k).
  - campsan (dword n = buffer + 4 + 4 i): three sprites at (x + 4, y + 8), (x + 0x20, y + 6), (x + 0x20, y + 0x14)
    (not traced); reconnaissance 10 0x59 "Lv%2d " of n & 0xf right at (x1 - 0x10, y + 0x40); morale (n >> 18 & 0x7f)
    and prosperity (n >> 25) gauges (framesus 148 scaled v / 100 at (+1, +2)) at (x + 0x1d, y + 0x5e / 0x7e).
  - camparea (record = buffer + 0x24 + 12 i): fortifications "%d/%d" at (x1 - 8, y + 0x12), resources at (x1 - 8, y +
    0x2e), influence gauges at (x + 0x1d, y + 0x56 / 0x6e / 0x86 / 0x9e), the heroism gauge (byte 3 >> 1) beside the
    marker at (x - 0x10, y + 0xb), 0x1e higher for place codes 1 / 6 / 7.
  - allied: "%10d" of AlliedNotes.
- Japanese placements: a marker's label place byte +0xe (other languages +0xf); beseige1 / 2 width 120 (else 136);
  conquer1's tally at x + 0x5f without the + 6.
- Not traced: the beseige2 / campsan sprites and the Besieged forces gauge sprites (in FUN_101e9c40 / FUN_101e9af0 /
  FUN_101ea150); the zoom limits (taken as [fit, 4 fit]).

## Party menu: Member List, Level Sync, Focus, Rearrange; /focustarget (2026-10-24)

Ours client/partymenu.rs, levelsync.rs, target.rs, search.rs.
- Member List (prty2 child 1, prty3 / prty7 child 2, FUN_10204d50): c2s 0x078 (no body) with the callback and its mode
  stored (FUN_100e9800: G+0x9860 / +0x9864; mode 0, or 5 when our GAttr & 3 != 0). s2c 0x0E1 {GroupID @4}
  (LAB_100ea7f0) calls the stored callback on every answer (never cleared). LAB_10204cd0: a group list query (search
  kind 2, wire type 2: five u32 at @0x10 party, alliance, LS1, LS2, 0; mode 5 puts the id in the alliance slot,
  FUN_10107650) into the results window in mode 3 (FUN_1020a9d0(3, ..): no header help, no summary line, Enter on the
  header does nothing), title slot 2 0xd 0x13. LSB's 0x0E1 GroupID is always the party id (GetPartyID).
- Level Sync (prty3 / prty7 child 8, FUN_10204e50): with a party member synced (GAttr 0x100, FUN_10203190) the comyn
  group 10 0x72 "Remove your level synchronization with %s?" (Yes, LAB_10204e00: c2s 0x077 {name, 0, 7}); else 0x078
  with LAB_10204da0: the group list of the party id into "menu    levelsyn", a second results window (DAT_106643b4,
  vtable 0x1033af48: +0x70 open FUN_10204880, +0x74 close FUN_102048f0, +0x78 rows FUN_10204940, +0x7c / +0x80 header
  and group rows stubs returning 0, so no header row), title slot 2 0xd 0x95, frame help 0xe 0x2a2. Rows only for ids
  in our six slots (FUN_102031f0(id, 1, 1)); columns at 0x10385378 {1, 18, 160, 270}: keytops3 471 before the synced
  member, the job / level cell, the name (0x80404040 under level 10 or with 0x4000), the zone name when not ours.
  Enter (FUN_10204af0): under level 10 SE 0004; else 10 0x72 for the synced member / 0x71 "Synchronize your level with
  that of %s?" (name and the race pronoun), Yes c2s 0x077 {name, 0, 7 / 6} and the window closes; its close drops its
  pending prompt.
- Focus (prty2 child 5, prty3 / prty7 child 10, FUN_102051d0) and Rearrange (prty2 4, prty3 / prty7 9, FUN_10205100):
  the party cursor with the menu closed (FUN_1015e6e0) and reopened after the pick or Escape (FUN_1015e530).
  FUN_10202fe0: with two callbacks (Rearrange) we are refused; mode 1 (Focus) refuses us and anyone not in our six
  slots or a trust (FUN_102031f0(id, 1, 0); FUN_10201eb0 is the trust test, +0x7a set and ActIndex > 0x6ff), SE 0004,
  the cursor stays. Focus runs "%s %s" of "/focustarget" (0x10385488) and the slot tag (FUN_10076810, "<p0>".."<p5>")
  through FUN_10080dc0. Rearrange: stage 1 (LAB_10205070) keeps the member and limits the cursor to its window party
  (slot / 6 x 6 .. + 6, FUN_102035c0 / FUN_10203680); stage 2 (LAB_102050c0) FUN_100e99b0 moves the first member to
  the second's place in roster list 0 (the ones between shift), no packet; back to stage 1 with the cursor up. Escape
  in stage 2 only goes back to stage 1 (FUN_10202f00).
- /focustarget (0x87, FUN_1007eb60): a member of our party by name (FUN_1007bed0, FUN_100e8b80(0)), else the resolver
  with the current target as fallback; the focus again clears it (9 0x13b); anyone but us in our six slots and not a
  trust sets it (target object +0x84 / +0x88) with "%s(%s)" of 9 0x13a and the name (mode 0x79); else 7 0xc3.
- The focus tag is `<focust>` (tag table 0x10357860 type 0x1d, expanded in target commands too: FUN_10159380, the
  member's name while in a window slot). `<ft>` (type 0x1b) is the adventuring fellow (FUN_101cc550) and `<fthpp>`
  (0x1c) its HP % (not the focus, as first assumed).
- The party icon display (FUN_10228440, config 0xc2) shows the focus target first, its name in "< >" (strings
  0x10386284 / 0x10386280, by the previous frame's +0x230); else FUN_10157cb0's (the party cursor's member while it is
  up, else the current target), each only when FUN_101593c0 (not us, in our six slots, not a trust). Ours had the
  brackets on the target.
- Live (Lnxcsfix in Metalworks with the bots Jorund (same zone) and Brakka (Southern San d'Oria, a cross-zone
  /pcmd add)): Member List [3] with jobs and levels; Focus refused us, then "Focus targeting is enabled. (Jorund)" and
  the menu back on Focus; Rearrange Jorund onto Brakka (party window Lnxcsfix, Brakka, Jorund); Level Sync's list,
  the prompt, LSB's "The party's level has been restricted to 21." and the row as "Lvl. Sync Off", then its removal
  ("Level Sync will be deactivated in 30 seconds."); /pcmd breakup. Brakka's level came back (RUN30) after the sync.
- Not done: View Request (/recruitlist and the party-request history), the request-history prompt, the stage-1 mark
  (if retail draws one), Level Sync's empty list text, the mouse in levelsyn.

From the research notes:
- "menu    levelsyn": (16, 48) 366 x 248, windowps 72, 15 rows 356 x 16, help 0xe 0x2a2 "Please select the player to
  whom you would like to synchronize your level.", title 0xd 0x95 "Level Sync".
- The cursor calls: Chg. Leader FUN_10202d30(LAB_10205020, win, 0, 1, 0, 0) (any slot, us too; the menu closes after
  the pick); Rmv. Member (LAB_10204fa0, win, 0, 0, 0, 0); Focus (LAB_10205160, win, 1, 0, 0, 1); Rearrange
  FUN_10202d60(LAB_10205070, LAB_102050c0, win, 1, 0, 0, 3) (mode 3, 18 slots); the move FUN_100e99b0 on the G+0x9534
  lists, then FUN_100e9a70 rebuilds.

## View House: "menu    mogcont" (2026-10-24)

Ours: client/viewhouse.rs.
- Social page child 4 (FUN_1014e7b0 case 4): in a room (FUN_101cc070(0), ours room_flag) the row checks first: in the
  nations' residential zones (230..232, 234..236, 238..241) before our first s2c 0x067 kind 2 of the zone
  (FUN_100f9680 / S+0x40c41, ours `mh_seen`, cleared at zone-in *(inf)*) SE 0004 + 0002 only; visiting another's Mog
  House group 7 0xbc + the same two sounds. Else "menu    mogcont" (group 0x81: menuwind / socialme come back on its
  close, cursor kept), SE 0002.
- mogcont (vtable 0x10336588): children 1 Mog Safe, 8 Safe 2, 2 Storage, 3 Locker, 4 Satchel, 5 Sack, 6 Case,
  7 Wardrobe, 9..15 Wardrobe 2..8 (screen order 1, 8, 2, 3, 4..7, 9..15; links wrap). Disabled at open
  (FUN_1014eaf0): the Satchel under 30, the Sack with no size, Safe 2 without the 2F flag, Wardrobes 2..8 with no
  size; never the Mog Safe (unlike the moogle's storage). Enter: FUN_101dae10 (Safe, Safe 2, Storage, Locker) or
  FUN_101daf70 (container, Satchel needed for the Satchel) with nomad 0, results ignored; Escape SE 0003.
- The read-only list ("menu    inventor", group 0) leaves mogcont drawn, unfocused; the two-list view (bank + itmsortw
  group 0x01) suspends it *(inf: the registry groups)*. Both come back to mogcont on Escape.
- Live (Lnxcsfix in Metalworks): Safe 2 and Satchel dim; the Mog Safe read-only beside mogcont; the Mog Case two-list
  view with mogcont hidden; Escape back to mogcont, then to the social page on View House. Not tried in a Mog House.

From the research notes:
- The social page socialme: DAT_10578468 (vtable 0x103363d8; open FUN_1014e720, messages FUN_1014e7b0, 2019
  FUN_10147fc0), registry flags 0x2, group 0x81, layer 2, (384, 48) right anchored, 112 x 202, comwin 11. Its open sets
  child 15 (the caption) state 0x10, children 13 / 14 (the page arrows) 0xf and window +0x86 = 0 (each row plays its
  SE itself). Rows (y, label, help 0xe, title 0xd): 4 View House (54, windowps 31, 0x1d7, 0x6b), 5 Set Bazaar (70,
  windowps 30, 0x1d8, 0x0f), 6 MacroPalette (86, windowps 29, 0x1d9, 0x50), 8 Help Desk (118, windowps 36, 0x1db, 0x3c).
- The gate: FUN_100f9680 is true outside zones 230..232, 234..236, 238..241; inside it is S+0x40c41, set by
  FUN_100f9620 the first time the 0x067 kind 2 owner field (@0x20) is stored (S+0x40c3c). FUN_100f9600 != 0 = visiting
  (group 7 0xbc through FUN_10129e30, mode 0x7b). Outside a room there is no check.
- mogcont: DAT_1057846c, registry flags 0x20000 (Num+'s log focus skipped while it is open), state 1, layer 2; vtable
  +4 FUN_1014eaf0, +8 FUN_1012ac40, +0x10 FUN_1011ba30, +0x18 FUN_1014ec40 (msg 6 not handled: the generic close);
  layout (384, 48) right anchored, 112 x 250, comwin 14, anc_s, header [-1, 0xd 0x6b]; children 88 x 16 at x 16.
- Rows (screen row: child, y, windowps (dim), help 0xe, opener): 1: 1, 6, 65, 0x280, FUN_101dae10(DAT_10663760, 1, 0,
  0); 2: 8, 22, 769 (770), 0x3a7, FUN_101dae10(DAT_10663778, 9, 0, 0); 3: 2, 38, 505, 0x281, FUN_101dae10(DAT_10663768,
  2, 0, 0); 4: 3, 54, 45, 0x282, FUN_101dae10(DAT_10663764, 4, LAB_101dadd0, 0); 5: 4, 70, 614 (615), 0x2a8,
  FUN_101daf70(5, 1, 0); 6: 5, 86, 627 (628), 0x2aa, FUN_101daf70(6, 0, 0); 7: 6, 102, 664 (665), 0x2ca, (7, 0, 0); 8:
  7, 118, 672 (673), 0x321, (8, 0, 0); 9..15: 9..15, 134..230, 798 / 800 / 802 / 816 / 818 / 820 / 822 (+1 dim),
  0x3de..0x3e0 / 0x422..0x425, (10..16, 0, 0). FUN_101daf70 is (container, need_satchel, nomad).
- The disables: the Satchel by FUN_100ec470 (size > 0x1d); Safe 2 by FUN_100f97a0 = S+0x3c43a bit 0 (s2c 0x067 kind 2
  @0x27 bit 0); Wardrobes 2..8 by the sizes of the objects DAT_10666e50..e68. The cursor starts on child 1 and is not
  remembered *(inf)*.
- In a room (not tried): the opener's callback first (the Locker without a lease: the read-only list and 7 0xb6); a
  moogle zone not yet given its 0x067: nothing; our house: the moogle's 7031 0x2e "I'll look after your items,
  kupo!" and the two-list view at the moogle; visiting: 7 0xbc; no moogle zone: the read-only list and 7 0x48 (as
  "Storage views").

## Currencies and Currencies 2 (statcom2 rows 6 / 10) (2026-10-24)

Ours client/currencies.rs.
- statcom2 child 6 / 10 (FUN_1022a620(1 / 2)): "menu    evitem" in mode 1 / 2 (group 0x1c: persona and level are
  suspended by the walk, statcom2 stays drawn unfocused, titlewin slot 2 group 0xe 0x2d1 "Currencies" for both). c2s
  0x10F / 0x115 (header only) is sent again every 31 ticks *(inf: 60 Hz)* until s2c 0x113 / 0x118 calls the stored
  callback once; before it the frame alone (no rows, hand or bar), only Escape works.
- Rows: tables 0x103862c8 (99) / 0x103865e0 (97) {field, label group 0xc, help group 0xe}, the fields' packet offsets
  from FUN_102297c0 / FUN_10229ca0 (u8 / u16 / u32; the five plans are 9-bit fields of the u64 at 0x113 @0xd8,
  Tutelary across both words); all rows shown, zero or not. At the layout's row children: framesus 35 at (4, 5), the
  label in the game font at (18, 0), the value "%d" (u32 as int) in fontshp right-aligned at (310, 3); the cursor
  row 0x80803040. Help slot 2 = the cursor row's group 0xe help (row 0's before the data).
- Keys (FUN_1022aa40): Escape closes (statcom2 has the focus again); Up / Down wrap, Left / Right page by 8, SE 0001;
  Enter nothing. The bar at (374, 48, 248), 8 visible.
- Live (Lnxcsfix): `!addcurrency sandoria_cp 1234`, `kindred_seal 7`, `bayld 56789` showed 1234, 7, 56789 in their rows
  (u32 @4, u16 @0x12, 0x118 u32 @4); removed with `!delcurrency` (char_points back to 0).

From the research notes:
- c2s 0x10F / 0x115: header only, 4 bytes (FUN_100fd520 / FUN_100fd550); the retry counter (+0x8b / +0x8c, vt +0x60
  FUN_1022ad20) counts down from 30. s2c 0x113 / 0x118 handlers 0x10099640 / 0x10099660 (registered at 0x1009462e).
  Row table records: {u32 field, u16 label (group 0xc), u16 help (group 0xe)}; the whole table (offset, size, label,
  help) is MODE1 / MODE2 in client/currencies.rs. Close FUN_1022ad60; an event start closes it.
- LSB fills both from char_points; its layouts match the client's offsets field by field (0x113 0xfc bytes, packed;
  0x118 in the same order up to @0x9c). It leaves 0x118's Mellidopt Wings (@0x48) 0 and sends Imperial Standing
  Accolades as u16 @0x94 + u16 padding (the client reads a u32: the same value while the padding is 0).

## Unity (statcom2 row 11) (2026-10-24)

Ours client/unity.rs.
- statcom2 child 11 (FUN_1014c260): c2s 0x116 {u32 week} for each complete week, which is then downloaded again;
  "menu    ut_menu" (group 0x81: statcom2 suspended) and "menu    ut_point" (group 2, flag 0x2000 on the party
  window: "%d/%d" of the accolades (0x061 @0x58 >> 10 & 0x1ffff) and 99999 right-aligned at (100, 0x14)). ut_menu
  rows: 1 Unity Info -> quest00 mode 1, 2 Ranking Info -> quest00 mode 2, 3 Unity Lists -> the area list's Unity mode
  (group 0, flag 0x1000: stacked on the log).
- s2c 0x063 type 7: week @8, dataType @9, 0x80 bytes from @0xc into the week's 32 blocks; dataType 0x1f completes the
  week. Unity u's value of kind k (1 members, 2 points) = dword u of block k (FUN_100fddf0). Ranking FUN_100fde80:
  average = points / members (0 without members; entry 0 always 0), sorted by average down then id up (LAB_100fde10)
  unless every average is 0 (FUN_100fde50); rank FUN_100fdf20 = competition rank (ties share it, the next skips), 0
  while all are 0.
- **LSB's layout is off by one dword**: it writes a u16 status flag at @0x10 and members / points [11] from @0x14, so
  the client's unity 1 reads the flag (members 0x0108, points 0x0207 / 0x0208: Pieuje 1pt) and unity u reads LSB's
  leader u - 1. Seen live; ours reads as retail.
- quest00 mode 1 "Unity Information" (FUN_1022fb50): the texts of group 0xc 0x18b, 0x1b7, 0x18d..0x18f, 0x1c4,
  0x1c5 at their places; our unity's name (0xc 0x192 + u), each week's rank ("--" 0x1b2, 0x1b3..0x1b5, else "%d"
  0x1b6) and "%dpt" average, the personal evaluations (0x061 @0x5c, high u16 the previous week) right-aligned at
  0x15e; unity 0: "None" and "--" only; not ready (s2c 0x119 and both weeks): 9 0x61 / 0x62. Rows at window y 195 /
  218: the yellow marker (keytops3 170) on the current chat setting, framesus 35 on the other, "Active" / "Inactive"
  (0xc 0x1b8 + r). Enter sets the setting; per frame after a hold of 30 a changed setting goes out as c2s 0x118 {u8};
  the close stores it in config 0xb2.
- quest00 mode 2 "Ranking Information": rows at y 52 / 82 (0xc 400 + r); Enter opens quest01 mode 5 (previous week)
  / 6 (current week): the 11 unities in ranking order (rank, name, "%dpt"), the week's title (0xc 400 / 0x191) at
  (0x3c, 10); Left / Right the other week when complete (with Ctrl / Alt a page).
- quest00 / quest01 have no help strings (help slots cleared); titlewin slot 2 0xc 0x18b / 0x18c.
- GameUi::window_alpha draws nothing for a window the walk suspends: hudtop drew titlewin's text without its frame
  under persona (group 0x30 in Status mode).
- Live (Lnxcsfix, no unity): ut_menu and ut_point (0/99999 over the party window); Unity Information with None and
  "--"; both weeks' rankings (LSB's offset as above); Unity Lists stacked on the log. Not done: the mouse in these
  windows.

From the research notes:
- 0x061 @0x58: unity id bits 0..4 (1..11, 0 none), rank bits 5..9, accolades bits 10..26; @0x5c: u16 low the current
  week's evaluation, high the previous week's (LSB: accolades / 1000).
- s2c 0x063 type 7 (case 0x10099351): the 0x80 bytes go to table 0x10483164 + week * 0x1000 + dataType * 0x80;
  dataType 0x1f sets the week's complete flags (0x10483160[w], 0x10483162[w]). ut_menu's open (FUN_100996a0(0) / (1))
  sends c2s 0x116 {u32 @4 week} (8 bytes, FUN_100fd5e0) for each complete week and clears its flags. LSB sends both
  weeks at every zone-in and on each 0x116.
- ut_menu: no disabled rows (531..536's dim sprites unused); caption child 4 never highlights (flag 0x200000). Unity
  Lists = FUN_1020f3a0(1, 1): the search condition reset, all areas, mode 4 *(inf: the reset condition)*, only when
  arealist's object exists; the SE is the generic 0002.
- ut_point before the stats are ready (s2c 0x119, DAT_10485824 bit 0): retail formats "/%d" with no argument ("/" and
  garbage); ours "/" *(inf)*.
- quest00 mode 1: setup FUN_1022f8a0, draw FUN_1022fb50, messages FUN_10230150, frame FUN_102302b0, close
  FUN_10230370; Enter on child c sets c % 2 (1 Active, 2 Inactive). c2s 0x118 {u8 @4} is 8 bytes (FUN_100fd680); LSB
  takes the player out of / into the unity chat, then re-sends 0x061 (@0x60 the chat flag). Mode 2: setup
  FUN_1022fa10, draw FUN_10230060, messages FUN_102301b0.
- quest01 modes 5 / 6 (setup FUN_10231c20, list FUN_102319c0, draw FUN_10232720, messages FUN_10231ac0): rows built
  when the list is empty (stats and both weeks needed): rank at (0x10, 0), name at (0x3a, 0), "%dpt" at (0xfa, 0), 8
  visible; not ready: 9 0x61 / 0x62 at (0x14, 0x2d) / (0x14, 0x49). For the mouse: Enter on child 9 / 10 (quest01's
  arrows) = Left / Right; Escape gives quest00 its hand, rows and bar back.

## Set Bazaar: "menu    bazaar", Set Prices, Edit Comment (2026-10-24)

Ours: client/bazaar.rs, shop.rs (View::Bazaar), seacom.rs (mode 0).
- Social child 5: "menu    bazaar" (group 0x81) over the main menu: 1 Set Prices, 2 Edit Comment (links 1 <-> 2);
  Escape gives the social page back.
- Set Prices = the shop list with the price source (vtable 0x10338ed4): its open sends c2s 0x10B {u32 0}; the rows are
  the inventory once settled, "N G" (lock 0x19, s2c 0x020 Price @8, now kept per slot) in the row's tint and the count
  for stackables (columns 0x1037f044 {0, 18, 180, 240}; the count cell's end is *(inf)* the window's width - 8); the
  list keeps the layout's 256 px (no +18 for English). Tint FUN_101de790: grey for an augmented item with ext byte 1
  bit 1, worn, a linkshell, Exclusive (0x4000); orange the row being priced; NoSale and priced rows stay white. Title
  0xd 0x0f, help 0xe 0x31.
- Enter (FUN_101deaf0): moneyctr from the row's price (0 unpriced), max 99,999,999 (post.rs's keys and draw); Enter
  with a price -> shopsell with the cursor on Cancel (its help on Cancel is retail's 0xe 0x1a5 "Cancel search.");
  Sell -> c2s 0x10A {u8 slot, u32 price}; a price of 0 -> 0x10A {slot, 0} at once; Escape nothing. The row shows the
  price when the server's 0x020 comes. Escape on the list closes Set Prices; c2s 0x109 only when a row is priced.
- Edit Comment: the comment editor in mode 0 (x0 + 4, no genre dot, title 0xd 0x0f) once our s2c 0x0CA (MyFlag
  @0x7f bit 1, sent by LSB at every zone-in) filled the bazaar store (FUN_101ddae0); else SE 0004 after the 0002. Close
  sends c2s 0x0DE {the 123 padded bytes, NUL} (0x80 bytes) when the lines changed.
- s2c 0x108: group 10 0x0e / 0x0f with the name (HideLevel 0, the 0x0B4 word's bits 11..12 under 2), the customer
  count; s2c 0x10A: 7031 line 0x5c (item, count, buyer).
- Live (Lnxcsfix in Metalworks): worn gear grey, Fire Crystal priced 3 ("3 G") and back to 0 (char_inventory.bazaar
  0 again), the editor opened and closed unchanged (nothing sent; bazaar_message still NULL).
- Not done: the name's bazaar glyph (0x9c), the row disabled in Monstrosity, the buyer side (View Wares).

From the research notes:
- Objects: bazaar DAT_10663480 (FUN_101dce20, vt 0x10338e18; registry flags 0x20000, layer 2, group 0x81); the comment
  holder DAT_10663484 (FUN_101dd000, vt 0x10338e60; 0x20002, group 0x0c; also /check's message and the search
  comment); the price source DAT_1066348c (FUN_101de6b0, vt 0x10338ed4); the buying source DAT_10663488 (vt
  0x10338ea4); the shop list DAT_10664508; shopsell DAT_10664514; moneyctr DAT_1057824c (vt 0x10334070, group 0x0a:
  it suspends iteminfo); the customer count DAT_10663490.
- Layout (384, 48) right anchored, 112 x 42, comwin 1: child 1 (15, 6) windowps 406 "Set Prices" (help 0xe 0x24e),
  child 2 (15, 22) windowps 407 "Edit Comment" (0xe 0x24f), child 3 (0, 0) 60 x 9 comwin 29, the caption (state 0x10
  at open).
- Price source slots: +4 FUN_101de740 (c2s 0x10B, size 8), +8 FUN_101de6f0 (0x109 when +0x13, the rows priced at the
  last build, is not 0), +0xc FUN_1020f640 (iteminfo with the slot), +0x10 / +0x14 title / help, +0x18 FUN_101deac0
  (no widening), +0x1c rows FUN_101de860 (every frame; the inventory is settled when player flags S+0x3c35c & 0x200000
  or & 0x800), +0x20 tint FUN_101de790, +0x24 Enter FUN_101deaf0, +0x28 FUN_101ddfd0 (Escape closes). Japanese puts an
  unpriced stackable's count in cell 2; a priced row there shows no count.
- The tint's augment test: FUN_101cb960 / FUN_101cba20 (equipment types 4 / 5, item not 0, 0x200..0x203, 0x108c,
  0x108d, 0x1525, 0x1526; extdata byte 0 == 2 (ids in table 0x1037d378 excluded) or 3, and byte 1 bit 1).
- moneyctr (FUN_10140d90; (130, 240) 366 x 56, frames 23, help 0xe 0x160 "Specify the price.", title 0xd 0x58 "Price
  Set") calls back LAB_101deba0(price, entry); the confirmation is shopsell's FUN_10210e30(LAB_101dec10, price, 0, 0, 0,
  1, 0) at (16, 256), help 0xe 0x1d2 "Sell this merchandise?" on Sell.
- The comment holder: seven slots of 3 lines x 0x29 bytes at +0x1a + 0x7b slot (0 our bazaar message, 4 its copy as
  last sent / received, 1 the /check target's, 2 / 5 the search comment and its copy, 3 / 6 the linkshell message);
  +0x14 the line edited (0xff none), +0x15 the cursor line, +0x16 mode, +0x17 type, +0x19 our message in, +0x378 the
  input. Our message: s2c 0x0CA with MyFlag through LAB_10133870 (registered at every field entry, FUN_10133850) ->
  FUN_101ddae0(msg, 1): 3 lines of 40, trailing spaces trimmed, into slots 0 and 4. Mode 0: open FUN_101dd2b0 (flag
  0x1000, line 0 editing, title 0xd 0x0f, help 0xe 0x32), layout (16, 240) 366 x 56 frames 84, keys FUN_101dde60 (Down
  / 0x11 commit and the next line, Up the previous, 0x12 the auto-translate menu, Escape commits and closes), close
  FUN_101dd330 (slots 0 / 4 compared by FUN_101dd520, c2s 0x0DE through FUN_100e55b0).
- LSB: 0x10B closes the bazaar for current customers (s2c 0x107 to them) and sets isSettingBazaarPrices (refused in an
  event and in Monstrosity); 0x10A needs it, takes 0..99,999,999, ignores Exclusive items, refuses currency, answers
  0x020 + 0x01D; 0x109 clears it, so leaving with no priced row leaves LSB pricing until the next 0x109 (no bazaar
  either way); 0x0DE stores 120 bytes (refused in an event). hasBazaar (not pricing, not Monstrosity, any priced item)
  drives 0x00D / 0x037 u32 @0x20 bit 31 -> actor +0x128 bit 9, the name's bazaar glyph 0x9c (FUN_10097500 /
  FUN_10097840).
- s2c 0x108 (LAB_101dcd80): {UniqueNo @4, State @8, HideLevel @0xc, ActIndex @0xe, sName @0x10}, printed by
  FUN_10129e80 (mode 0x79); the count never goes below 0. s2c 0x10A (LAB_100e0500): {ItemNum @4, ItemNo @8, sName
  @0xa}.

## Help Desk: "menu    faqsub" (2026-10-24)

Ours: client/helpdesk.rs.
- Social child 8 (FUN_102174c0, SE 0002) and /helpdesk, /supportdesk (0x54, FUN_1007d3c0): faqsub (group 0x1c) beside
  the social page, which stays drawn unfocused; title slot 2 group 9 0xdd "Help Desk". faqsub draws its text, not
  its children: from the content origin (rect + (8, 10), rect height - 5; right pad 0x1c, bottom 0x14) each entry 10
  below the last, rows indented 0x14 and wrapped to the width - 0x1c - 0x14 - 10, 16 px lines (FUN_10216d30); markers
  at (x - 16, y): the hand on the cursor row, framesus 35 at y + 4 on the other rows (FUN_102167d0). The scroll keeps
  the cursor row inside; the bar at x1 - 8.
- Menu page (FUN_102133c0 / FUN_102136d0; its header has no height): Q&A, its keyword box (the label 9 0xc4 at
  indent 0x28, then a 14 px field), Adventuring Primer, Mentor Search, Help Desk, Config, Back; group 9 texts by the
  table FUN_10216a50. Help slot 2 per row (0xd5, 0x12c, 0xd8, 0xd7, 0xd9, none on Back); slot 1 stays empty.
- Q&A searches PlayOnline's knowledge base (kb_faq*.pib / .pfb through the host DLL): never loaded here, so the row
  and its box are grey (0x80404040) and Enter plays SE 0004, as retail does when the files fail to load.
- Mentor Search (FUN_10216500): a search of all areas with status flag 1 into the results window.
- Config page (FUN_102157c0 / FUN_10215a50): the "Config" header (drawn), Enable / Disable Mentor Status, Cancel New
  Adventurer Status, the terms (not a row), Back. Rows enabled by the 0x0B4 byte @7 (bit 0 mentor unlocked, 1 mentor
  on, 2 new adventurer off), else grey (Enter SE 0004). Enable / Disable send c2s 0x0DC which 8 (@7 |= 2) set / clear;
  Cancel asks group 9 0xd4 (cursor on No) and Yes sends which 9 (@7 |= 4) with SE 0002. Escape / Back return to the
  menu page; Escape there closes faqsub.
- Live (Lnxcsfix): the menu page beside the social page, Q&A refused, the Config page (mentor rows grey, the terms
  wrapped and scrolled to Back), Mentor Search (0 results on LSB). Not done: the Adventuring Primer (guide00), the GM
  call (faqmain, DAT 5813's script), the keyword box's field frame, the mouse.

From the research notes:
- FUN_102174c0 opens faqsub (FUN_10216600) when its holder exists; /helpdesk only while it is not open (FUN_1021bbf0 <
  1: holder +0x32). Holders, made at UI start (FUN_1021bb90): faqsub DAT_10664530 (FUN_10216570, 0x34 bytes, vt
  0x1033bcf8), faqmain DAT_106646a0 (FUN_102175c0, 0x37c bytes, vt 0x1033bd58). Registry: faqsub and faqmain
  0x00020002, state 1, layer 2, group 0x1c, layout (16, 48) 366 x 248 windowps 72, children 1..15 at (0, 4 + 16 (k -
  1)) 356 x 16 windowps 74 (not used as rows); guide00 0x00030002.
- Both draw their rows and markers themselves; their open / placed hooks clear +0x61, +0x84, +0x85, +0x86 and make a bar
  (FUN_10118530(100, -1)). faqsub: +4 FUN_10216650, +8 FUN_10216720, +0x10 FUN_10216790 -> FUN_10212760 (the state
  machine runs in the draw), +0x14 FUN_10216770 -> FUN_10212640 (pads: content +0x166 8, +0x16a 10, +0x168 0x1c,
  +0x16c 0x14, +0x170 0x14 indent, +0x174 10 gap), +0x18 FUN_102167a0 -> FUN_10212aa0. The content object FUN_102121b0
  (0x1d0 bytes, vt 0x1033bcec) at +0x14; anc_s (24 frames, counter +0x2c), sprite 35 of the language's frames library,
  windowps 75.
- Texts (FUN_10216a50, group 9): 0 0xc3 "Q&A", 1 0xc4, 2 0xc5 "Help Desk", 3 0xc6 "Config", 4 0xc7 "Back", 5 0xc8 "Your
  keyword search has failed.", 6 0xc9 (too many results), 7 0xca (the list truncated), 8 0xcb "%d matches found (%d
  results displayed).", 9..11 0xcc..0xce, 12 0xcf "Mentor Search", 13 0xd0 "What is a New Adventurer?", 14 0xd1 the
  terms, 15 0x12b "Adventuring Primer", 16 0xd5, 17 0xd6, 18 0xd8, 19 0xd7, 20 0xd9, 21..23 0xda..0xdc, 24 0x12c, 25
  0xdd. Help slot 2 by FUN_10216970 (only when it changed), cleared by FUN_102169c0; title FUN_102169e0 / FUN_10216a30.
- The page model: a header (+0xc, 0x94 bytes), 31 entries (0x400 bytes each), 31 long entries (4000 bytes, article
  lines) and the keyword box (+0x108: FUN_101c5be0(8, 0x20, .., x 0xc0, 0x3c, 0x8c), 32 bytes). Entry flags +0x28 bit 0
  selectable (the bullet), bit 1 the cursor row; +0x29 bit 0 not selectable. Without the sprites the markers are ">>"
  / "--"; text 0x80808080, a result or article page's header 0x80808000. The bar: thumb w x 100 / total, position
  -scroll x 100 / total (FUN_102148e0).
- States (content +0x110): 0 -> 1; 1 build the menu, the box text "" -> 3; 2 rebuild after a failed search -> 3; 3
  the menu page; 4 start the search (< 0 -> 2, > 0 busy bit 8, -> 5); 5 collect (Escape cancels); 6 / 7 reset the
  results -> 8; 8 the results page; 9 / 10 fetch the article "Q%05d"; 0xb / 0xc the article page "[Q%05d] %s" (Up /
  Down 15 px, Right / Left 150 px, Back / Escape -> 7); 0xd / 0xe Config.
- The keyword box (its field frame not done): active, Right / Left / Enter / Escape go to the input (FUN_101c6920(7 /
  6 / 1 / 8)) and 0x12 opens the auto-translate list; its done callback FUN_102132d0: confirmed copies the 32-byte
  keyword, state 4; cancelled acts as Escape on the menu. The Primer row hides socialme (FUN_1015e6e0(socialme, 1, 1,
  0, 0)) and opens guide00 (FUN_10233b80); Help Desk clears help and busy bit 8 and runs FUN_1021bb60 ->
  FUN_10217a40. faqsub's close (FUN_10216720) clears helpwind busy bit 8 and both slots 2.
- Q&A (PlayOnline only): FUN_10216250 reads kb_faq.pib, kb_faq_idx.pib and kb_faq.pfb from PlayOnline directory id
  0x14 through the host vtable (DAT_10456a2c + 0x1f8) and runs its knowledge-base calls (+0x9f8..+0xa74); up to 30
  result rows and Back.
- Config: the flags from FUN_100e47c0 (7 / 8 / 9 = 0x0B4 @7 bits 0 / 1 / 2); rows 0 / 1 send c2s 0x0DC with SetFlg
  @0x10 1 / 2 (FUN_100e46a0(8, ..)), row 2 FUN_100e46a0(9, 1) after comyn's Yes (LAB_10215c00); prompts 9 0xd2 / 0xd3
  ("Enable / Disable Mentor Status?") are loaded, but rows 0 / 1 never ask. LSB: MentorFlg changes only with the mentor
  role unlocked, NewAdventurerOffFlg can only be turned on; it answers 0x0B4 and the char status (and 0x067 when
  changed).
- Mentor Search (FUN_10216500): FUN_1020a600(0), FUN_10107b40, FUN_10107e70(crit, 1), FUN_1020a9d0(1, crit, 1, 0, 0,
  0); faqsub stays open under the results *(inf)*.
- Open: the page header against row 0 (both "Q&A" as decompiled); the hand's frame rate (counter / 24).

## MacroPalette: Edit Macro (2026-10-24)

Ours: client/macroedit.rs, macros.rs.
- Social child 6: "menu    mcrmenu" (group 0x81: the social page is suspended, the main menu keeps its cursor);
  Edit Macro -> "menu    mcrselec": 20 rows of the page's books (page 0 books 1..20, 1 books 21..40; Left / Right flip,
  the page kept across opens), the active book's red bar (keytops3 87), the names in mcralpha at (8, 2) cut before 75
  px (letters and digits only; other bytes skipped); help "Macro Book (#%d)" (10 0x6d), title the name; Escape writes
  mcr.ttl / mcr_2.ttl. Edit Equip. Set: section "MacroPalette: equipment sets".
- "menu    mcrselop" left of the cursor row (x = row x - its width, y = min(row y, mcrselec bottom - its height)):
  Confirm (the book becomes the active one at the same set, the palettes open), Change Name (the field: 15 bytes,
  Enter and Escape both commit, empty -> "Book%02d"), Copy (nmcr.dat .. nmcr9.dat), Paste (dim until a copy; 9 0xef),
  Delete (9 0xf0); every Enter closes it.
- The edit palettes "menu    mcr1edit" / "mcr2edit" (mcr?edlo long, as the play palettes), Alt 42 lower, both 0x82
  right while gaugewin is up; Left / Right the column; Ctrl Down / Alt Up the other palette at the column; Ctrl Up /
  Alt Down the set before / after (the old set file written, the new one read) then the other palette; Enter the
  editor; Escape back to the book list. Help "Macro Set %s (#%d)", title "Edit Macros", title slot 2 the macro's
  title. "menu    mcrbedit" beside them, Num+ (key function 0x11) gives it the focus (SE 0013): Copy / Paste / Delete
  of the macro (memory), or with Ctrl / Alt held 31 frames *(inf: at 30 fps)* of the set (smcr.dat; 9 0xed / 0xee).
- "menu    macro": "Ctrl %d" / "Alt %d" (10 0x5b / 0x5c), the title (8 bytes) at child 3 and the six lines (60) at
  (28, 73 + 30 k) cut at 315; Enter on a field edits it (typing appends at the end; Down / Enter the next field, Up the
  previous, Enter on line 6 or Escape stops); Prev / Next store the fields and step across Ctrl 1..Alt 0 (SE 0004 at
  the ends); Escape stores (a title over 8 or a line over 60 is refused) and gives the palettes back. Num+ on a line:
  "menu    mcrledit" (copy / paste / delete the line).
- macros.rs: set_title / set_line with retail's limits, the macro / set / book clipboards (smcr.dat, nmcr*.dat),
  rename_book, save_titles, the "BookNN" names before the ttl files are read (empty ones from our old files filled
  too).
- The play palettes' 0x82 shift tests gaugewin and cnttime (FUN_101a3840 reads DAT_105781ec and DAT_10578184 =
  "menu    cnttime"), not the cast bar as ours did.
- Live (Lnxcsfix, its USER folder backed up and restored after): rename to "Test", Confirm, the palettes and
  mcrbedit, Ctrl 1 edited (title and line 1), the cell's new title; mcr.ttl and mcr.dat held the edits.
- Not done: auto-translate and Shift-JIS input in the fields, the caret position (always at the end), the palettes'
  flip zoom, the mouse.

From the research notes:
- S = the macro store DAT_10662794 (FUN_101a1a20, 0x2360 bytes), E = the editor state DAT_106627a8 (FUN_101a4440, vt
  0x103373bc; +0xc the focused palette 1 / 2, +0xd / +0xe the Ctrl / Alt column). Windows (registry flags / layer /
  group; object, vtable; open / close / draw / handler / frame): mcrmenu 0x220002 / 3 / 0x81, DAT_106627c0 0x103374a8,
  FUN_101a6490 / - / - / FUN_101a64b0; mcrselec 0x220002 / 3 / 0x81, DAT_106627c4 0x10337828, FUN_101a6580 /
  FUN_101a65e0 / FUN_101a67c0 / FUN_101a68c0; mcrselop 0x210000 / 4 / 0, DAT_106627c8 0x103377e0, FUN_101a6a20 / - / - /
  FUN_101a6b10; mcr1edit (mcr1edlo) 0x20002 / 2 / 0x81, DAT_106627ac 0x103373c8, FUN_101a4820 / FUN_101a4750 /
  FUN_101a4a80 / FUN_101a4950 / FUN_101a4c00; mcr2edit 0x20002 / 2 / 0, DAT_106627b0 0x10337418, FUN_101a4ed0 /
  FUN_101a4e00 / FUN_101a5150 / FUN_101a5010 / FUN_101a52e0; mcrbedit 0x10002 / 2 / 0, DAT_106627b8 0x103378b8,
  FUN_101a5ef0 / FUN_101a5f10 / FUN_101a60b0 / FUN_101a6180 / FUN_101a5f40; macro 0x20002 / 2 / 0x89, DAT_106627b4
  0x10337460, FUN_101a5e00 / FUN_101a5ec0 / FUN_101a5af0 / FUN_101a5690 / FUN_101a5a00; mcrledit 0x10002 / 2 / 0,
  DAT_106627bc 0x10337870, FUN_101a62c0 / - / - / FUN_101a6350 / FUN_101a62e0. All state 1 (an event start closes
  them). The long names come from FUN_10160760's filter (menu manager +0xb5 == 0), as mcr?pall -> mcr?long.
- Layouts: mcrmenu (384, 48) 112 x 42 comwin 1, title 0xd 80; 1 windowps 698 (help 0xe 0x33d), 2 windowps 699
  (0x33e), 3 the "Macro" caption comwin 35. mcrselec 112 x 330 comwin 34, rows keytops3 86, arrows 21 / 22 (comwin 31
  / 32). mcrselop 112 x 90 comwin 4, caption comwin 19: Confirm windowps 66 (0xe 0x295), Change Name keytops3 30
  (0x296), Copy windowps 604 (0x297), Paste 475 / 582 dim (0x298), Delete 476 (0x299). mcrbedit (384, 134) 112 x 77
  windowps 481 ("Options" / "+ : Button Edit"): Copy 604 (0x293), Paste 475 / 582 (0x13e), Delete 476 (0x13d); set
  mode's helps 0x29c..0x29e. macro (16, 48) 366 x 248 framesus 61: Prev keytops3 102 at (8, 8), Next 103 at (302, 8),
  the title framesus 63 at (112, 32), the lines framesus 62 at (188, 68 + 30 k) with rect offset -168. mcrledit (384,
  48) 112 x 77 windowps 482: Copy Line 605 (0x294), Paste Line 477 / 583 (0x140), Delete Line 478 (0x13f). The edit
  palettes: the play palettes' geometry (frames 66, long 167), keycaps keytops3 120..129 / 130..139, title 0xd 75.
- Fields (FUN_101c5be0): the book name mode 4, 15 bytes (+0xc..+0x11 = 0, 0, 0, 1, 0; *(inf: no auto-translate)*);
  the macro title mode 8, 8 bytes; the lines mode 9, 60 bytes (auto-translate, 0x12 its menu). The editor blinks
  +0x24 40 on / 20 off of 60 frames while editing *(inf: the caret)*.
- The flip (not done): on a set change both palettes' element +0x44 = 2 for 20 ticks, then 3 for 20 *(inf: the close
  zoom, then the open zoom, the contents swapped at once)*.
- A broadcast (8 zone, 0x20 engage, 0x800 event) while "macro" is open closes everything without storing the fields:
  unsaved edits are lost.
- S: +4 the current set (20 macros x 0x17c: six 61-byte lines at +4, the title at +0x172), +0x1db8 2 x set, +0x1dbc book
  x 20 + 2 x set (mcr.sys), +0x1dc0 book, +0x1dc6 40 names x 16, +0x21d0 the macro clipboard, +0x234c the copied
  book's name, +0x235c / +0x235d / +0x235e macro / set / book clipboard valid, +0x235f no write-back while copying.
  File names (FUN_101a2610): prefix "" / "n" / "s" + "mcr" + (n or "") + ".dat". A missing file read with the
  write-back on writes the cleared buffer to the current set's file (retail quirk); a bad file prints group 7 0xc8
  "Macro Book %u Set %u contains invalid data and has been reset.".
- mcrselec +0x2c (FUN_101a6560) clears the book and set clipboards (S+0x235e / +0x235d) *(caller not traced)*.
- Open: the default cursors (mcrselec child 1?, "macro" the layout head's 4 = line 1?); FUN_101262e0 as the left click
  in the palettes' frame (a click in the other palette switches to it, in mcrbedit = Num+; in "macro", mcrledit =
  Num+).

## MacroPalette: equipment sets (2026-10-25)

Ours: client/equipsets.rs (store, commands, packets), esmenu.rs
(mcres20, mcresmn).
- Store: es<page>.dat in USER/<id> (macros.rs container, version 1, payload 20 x 0x50: name[16] + 16 slot entries
  {state | container << 2, index, u16 id}); pages read when the list opens and on every page turn, written on every page
  turn and on Escape (so turning pages writes the page being left). Sets of other pages are read one record at a time
  (version check only, no MD5) for /equipset and /lockstyleset; a missing file fails the command.
- mcres20 / mcresmn as below; mcres20's links: rows [prev, next, up, down, right, left] = [r-1, r+1, r-1, r+1, r, r]
  (Left / Right stay put and only turn the page), the arrows 21 / 22 have up / down -> 1. The link slots are
  0 / 1 prev / next, 2 / 3 up / down, 4 right, 5 left (macroedit.rs used 0 / 1 for Left / Right: the macro editor's
  Left / Right moved up / down instead of to Prev / Next; fixed).
- comyn's Yes / No sit side by side (Left to Yes).
- /equipset N [echo] (0x9e), /lockstyle [on|off] (0x9b, no status gate), /lockstyleset [N] [echo] (0x9c); "echo" is an
  exact 5-byte compare. Misc. 3's style-lock rows send 0x053 (FUN_1019b9c0: Off mode 0, On mode 4, or 1 when 0xbf was
  already 1) on every Enter, changed or not. Field entry: 0x053 mode 1 with config 0xbf set, else 0.
- s2c 0x116 / 0x117 / 0x11b / 0x11c parsed (0x117 / 0x11b: LSB never sends them).
- Live (Lnxcsfix, starter gear; USER/5 and the test config restored after): Overwrite set 1 with the worn gear, rename,
  Copy / Paste to set 2 (confirm), Delete; /equipset 1 echo re-equipped from bare (0x051, 16 entries, "Set #1
  equipped."), /lockstyleset 1 echo kept the tunic's look after /equip body took it off, the 9 s refusal, /lockstyle
  query ("Style lock mode is enabled."), /lockstyle off dropped the look.
- Since done: the slot editor (esedit.rs, mcrmogc) and the Monstrosity refusals ("Monstrosity, part 6").

From the research notes:
- Objects (registry flags / layer / group): mcres20 DAT_106627cc (FUN_101a6c10, vt 0x103374f0) 0x220002 / 3 / 0x81;
  mcresmn DAT_106627d0 (FUN_101a7280, vt 0x10337538) 0x210000 / 4 / 0; mcresed DAT_105781bc (FUN_10135850, vt
  0x10333898) 0x20002 / 2 / 0x91; mcrmogc DAT_105781a4 (vt 0x10335e50) 0x20002 / 3 / 0; the editor's list source
  DAT_105781c8 (vt 0x10333830); comyn DAT_10664520 0x31002 / 8 / 0. The store DAT_106627d8 (FUN_101a83c0, 0x670 bytes,
  vt 0x1033757c: +4 one page of 20 records, +0x644 a 20-slot LRU of {u8 set id, u8 next}, +0x66c its head), accessor
  DAT_106627d4, clipboard DAT_106627e8 (0x50 bytes, made on Copy, freed when mcres20 closes), last /equipset time
  _DAT_106627e0, last lockstyle time _DAT_106627e4, print flag DAT_106627dc.
- A record's 16 slot entries by equipment slot (0 main .. 15 back): byte 0 bits 0-1 the state (0 keep, 1 item, 2
  remove), bits 2-7 the container (0x3f not found, transient), byte 1 the index, u16 the id (LSB's
  equipsetrequestitem_t). Default names "Set%03d" (0x1037ab20). Page load FUN_101a8820, page save FUN_101a88d0
  (FUN_101a8a90 always 1), one record FUN_101a8530 (offset 0x18 + (id % 20) x 0x50).
- mcres20: (384, 48) right, 112 x 330, comwin 34, anc_s; rows keytops3 86 at (16, 6 + 16 k); arrows 21 (-16, 7)
  comwin 31, 22 (113, 7) comwin 32; caption 23 comwin 37. Open FUN_101a6c90 (mcralpha loaded, the page read), close
  FUN_101a6d00 (a name edit discarded, title slot 2 cleared), draw FUN_101a6e00 (the names in mcralpha at (x + 8, y +
  2) cut before 75 px; other characters draw nothing and take no space), frame FUN_101a6d60 (title slot 2 the name,
  help group 10 0x75 "Equipment Set (#%d)" as the child's help override through FUN_1011ae10 *(inf)*), keys
  FUN_101a6eb0. The name box (FUN_101c5be0 kind 4, 15): Enter and Escape both commit (FUN_101a7170(1)); FUN_101a8990:
  empty -> "Set%03d".
- mcresmn: 112 x 138, comwin 7, title 0xd 0xac "Equipment Sets", caption 9 comwin 19; rows (sprite (dim), help 0xe):
  Edit windowps 700 (0x33f), Name keytops3 30 (0x340), Copy windowps 604 (0x341), Paste 475 / 582 (0x342; asks 9
  0x115), Delete 476 (0x343; 9 0x116), Overwrite 701 (0x344; 9 0x117), Equip 702 (0x345), Set appearance 753 / 759
  (0x399). Placed at x = the cursor row's x - 112, y = min(row y, mcres20's bottom - 138); Paste dim without a
  clipboard; Set appearance dim in Monstrosity or within 9 s of the last lockstyle (checked every frame,
  FUN_101a73b0). comyn's cursor starts on No; LAB_101a7650 / 7690 / 7670 act only on Yes. Overwrite (FUN_101a75c0):
  every slot state 2, then each equipped item state 1, so empty slots end as "remove".
- Equipping (FUN_101a7af0): fails silently for set >= 200, no record, Monstrosity, or within 900 ms of the last; the
  fix-up (FUN_101a7930) keeps a state-1 slot whose bag (0, 8, 10..16) still holds that id at that index, else searches
  its container for the id (unused by another slot), then the bags 0, 8, 10..16; not found: 7031 0x113 "Unable to find
  the <item>." (when printing) and the slot dropped; the stored set is unchanged. c2s 0x051 (FUN_100e5420, 0x48
  bytes): u8 count @4, entries from @8 {index, slot, container, 0}, state 2 as {slot, 0, 0}; count 0 sends nothing.
  The line is group 0xc 0x15d "Set #%d equipped." (chat mode 0xca). s2c 0x117 (LAB_100e5e80 -> LAB_101a6fb0): 7031
  0x112 "Failed to equip the <item>." for each changed entry not equipped, when printing.
- Lockstyle (FUN_101a7df0): the 9 s refusal is index 0x22 (table 0x103763b0: group 7 0xc1, mode 0x7b); entries only for
  slots 0..8; c2s 0x053 (FUN_100e5490, 0x88 bytes): count @4, mode 3 @5, @6 bit 0 print, 8-byte entries from @8
  {index, slot, container, 0, u16 id, 0}; config 0xbf = 1; the line 0xc 0x1c8 "Appearance locked to equipment set %d.".
  FUN_101a8030(mode, no_wait, flags): modes other than 2 without no_wait get the 9 s check; mode 0 clears 0xbf, 1 / 3
  / 4 set it. Field entry: FUN_101a80d0. s2c 0x11b (LAB_101a8100): 0 / 1 clears / sets 0xbf; s2c 0x11c (FUN_100e5f30):
  7031 0x126 per id.
- Commands: /equipset (0x9e, flags 0x51) FUN_1007b570 with the gate FUN_101cc0d0(0x46) (fishing, synthesis and bit 0x40
  *(inf)*), N 1..200 (FUN_101a7ad0) else a failure, and a 0 from FUN_101a7af0 is a failure (the ">>" line and 9 0x78);
  /lockstyleset (0x9c, flags 0x161) FUN_1007f8b0: no argument -> FUN_101a7fd0(0) (mode 4, the 9 s check), "echo" ->
  FUN_101a7fd0(1); /lockstyle (0x9b, 0x161) FUN_1007f820: on -> 4 (1 when 0xbf is set), off -> 0, else 2 (Query).
- LSB: 0x051 is blocked in an event, an abnormal status or Monstrosity, count 1..16, containers 0, 8, 10..16 with a size
  (5, 6, 7 with EQUIP_FROM_OTHER_CONTAINERS), encumbered slots skipped; it never sends 0x117 or 0x11b. 0x053: 0 Disable
  (unlock, s2c 0x051 GRAP_LIST + char sync), 1 Continue, 2 Query (s2c 0x009 269 / 270), 3 Set (skips EquipKind > 8), 4
  Enable; 0x11c for weapons owned but unusable, not owned or mismatched.
- Open: who calls mcres20 vtable +0x2c FUN_101a7010 (it registers the 0x117 / 0x11b / 0x11c callbacks) *(inf: at
  load)*; the status gate's bit 0x40; chat mode 0xca's colour.

## Equipment sets: the slot editor (2026-10-25)

Ours: client/esedit.rs.
- mcresmn's Edit: "menu    mcresed" (16, 48), the 16-slot grid (children as the Equipment window's, labels frames
  40..55, help group 0xe 0xf3..0x102, title 0xd 0xac also in title slot 2), and the item list "menu    inventor" at
  (200, 48): the source's vfunc +4 returns 1, which FUN_101f1fe0 places at (200, 48) (0 -> (16, 48), 2 -> (314, 48)).
  "menu    mcrmogc" opens at (384, 48), mcres20's place; the walk suspends mcres20 under the editor.
- Grid (FUN_101359c0): state 2 keytops3 429 (a red cross) at (+1, 0), state 1 the item's icon at full size, state 0
  the label alone. Keys: FUN_10135c00 / FUN_10135c40 move as the equipment grid (wrapping) in mode 2 or with no mask;
  with a picked item Left / Right walk 0x1036f744's order {1, 5, 9, 13, 2, 6, 10, 14, 3, 7, 11, 15, 4, 8, 12, 16} over
  the allowed slots (wrapping, never back onto the start), Up / Down do nothing. Enter (FUN_10135ab0) in mode 2: the
  list on the slot entry's container (byte 0 >> 2, whatever the state) filtered to the slot, cursor on the top row; in
  mode 1 the pick goes in (nothing picked: FUN_10135f00(0, 1) fails, SE 0004), then the list. Escape (FUN_10135ba0):
  mode 1 unpicks, mode 2 closes. Num+ (FUN_10135bd0): mode 2 -> mode 1 on the list, SE 0013.
- List (FUN_101352c0 / FUN_10135650): rows = storage strip, "Remove piece." (group 9 0x113), "Keep same piece."
  (0x114), then the container's items whose record has slots and jobs (and the filter's slot). Tints (FUN_10135120):
  the picked index orange 0x80804020, in the working set green 0x80509050 (FUN_10131f10: any slot entry's container and
  index), else white; Remove / Keep yellow 0x80909040, orange when picked. Help: items group 0xe 3, Remove / Keep 0xc
  0x54, the strip none; title the container's (items.rs title_id). Mode 1 Enter on an item: picked, the mask its slots
  (or the one slot already holding that exact item), the grid cursor to the first allowed child in the order above;
  Escape closes all; Num+ with nothing picked back to mode 2. Mode 2: Enter assigns at the grid slot, Escape back to
  the grid. The strip's Enter opens mcrmogc on the list's container (FUN_10136130: container 0 / 1 / 2 -> child 1 / 2 /
  3, others theirs); mcrmogc's Enter shows child 1 -> 0, 2 -> 1, 3 -> 2, the others their number.
- The strip row: cell 0 kind 0x40 value = the wardrobe number 0..8, cell 1 kind 0x41 = framesus 185 (a 166 x 16 strip
  with "Storage Options" and a key glyph baked in, bounds x 16..182). The generic cell draw (FUN_101f4bb0, EBX = the
  cell's value, skipped when 0) would use these values as object pointers, so the source draws the row itself: ours at
  (x - 18, y + 2) of the icon column *(inf)*; the wardrobe number's glyph not drawn (unknown).
- Assign FUN_10135f00(item, kind): refused unless 700 ms since the last (any kind), then stamped; kind 0 zeroes the
  slot, 2 = {2, 0, 0, 0}; kind 1: the slot holding that exact item (container, index, id) is zeroed (a toggle), else
  the same item leaves any other slot and c2s 0x052 {slot @4, {1 | c << 2, index, id} @8, the 16 working entries @0xc}
  goes; s2c 0x116's 16 entries replace the working copy. Closing writes the working copy into the set (the file on
  mcres20's Escape / page turn).
- Item info: the grid's slot item (FUN_101360e0: its id whatever the state) or the list's cursor item, mode 0
  (FUN_1013e200(id, 0, 3, 0): +0x348 = 0; the 3 goes to +0x3a7).
- Live (Lnxcsfix; USER/5 restored): Main in mode 2 (list filtered to Onion Sword / Dagger / Bronze Dagger) -> 0x052 ->
  0x116 with the sword; Num+, Hume Tunic picked (grid to Body) -> 0x052 -> 0x116; Remove picked onto Head; Storage
  Options; es0.dat after Escape held main / body / head-remove.
- Not done: the mouse, the wardrobe number glyph.

From the research notes:
- FUN_10134d90(the record's slots): the source DAT_105781c8 on the inventory, FUN_101f23a0 opens the list (iteminfo
  mode 0 *(inf)*), FUN_10135de0: +0x74 = the record's slots, "menu    mcresed" opens, the working copy at +0x78 (16 x
  4), +0xb8 = keytops3 429 (from "menu    marker"), the s2c 0x116 callback DAT_104b1778 = LAB_10134d70; the base open
  sets mode 2 and window +0x61 = 0. The close hook FUN_101358e0 writes the working copy back; FUN_10134e70 closes the
  list and the editor together. Frame FUN_10135920: title slot 2 0xd 0xac; the slots' container / index copied to +0x22
  / +0x34 for the list's green.
- The grid: frame framesus 192; child of each slot from table 0x1036f734 {1, 5, 9, 13, 2, 3, 7, 12, 16, 6, 8, 10, 14,
  11, 15, 4}, at x 24 / 58 / 92 / 126, y 11 / 45 / 79 / 113.
- The extra rows: source +0x44 = 3, +0x38 FUN_101354e0; the strip's Enter FUN_10135520 (SE 0002, mcrmogc). Remove /
  Keep have help group 0xc 0x54 (" "); in mode 1 they pick kind 0xfe / 0 (the mask cleared).
- mcrmogc: (384, 48) 112 x 266, comwin 40, help 0xe 0x322 "Select a form of storage.", title 0xd 0xa9; rows in screen
  order Inventory windowps 674 / 675, Mog Safe 65, Safe 2 769 / 770, Storage 505, Locker 45, Satchel 614 / 615, Sack
  627 / 628, Case 664 / 665, Wardrobe 672 / 673, Wardrobe 2..8; no row is disabled in code (the kind-4 refs unused, as
  read). It is not the Equipment screen's mnstorag.
- c2s 0x052 is FUN_100e5380 (0x4c bytes). LSB answers 0x116 always (blocked in events), from its slot rules (2h against
  shield / grip, h2h removes sub, ranged / ammo skill match, removeSlot ids); unsent slots come back state 0, and a
  rejected request still sends a zeroed 0x116 that clears every slot to state 0 (LSB quirk; retail not known).
- Open: iteminfo's mode and place while the editor is open.

## Help Desk: the GM call questionnaire (faqmain) (2026-10-25)

Ours: client/faqmain.rs (state under helpdesk.rs's holder).
- DAT 5813 (ROM/19/62.DAT) is plain text (Shift-JIS Japanese column; the German / French columns have non-SJIS bytes,
  so only the Japanese column is read two bytes at a time): DATASET 2003022101, 54 nodes (select and question), 43
  LINK records. English = the second string of HEADER / SLOT; an "Input:REQUIRE" slot is {"Input:REQUIRE", var, ja,
  en, de, fr}. No '#' labels in this file.
- Rows follow the visible slots: FUN_1010f140(row - 1) walks the same DISP-filtered iterator as the draw (node 22 on
  PC: "My character is stuck." is slot 5, the PS2 one is slot 1). DISP values ours: GENERIC.PLATFORM "win",
  GAME.INFIELD "on" *(inf: the evaluator is not traced)*.
- Pages: a select node with visible slots draws the select page (pads 8 / 20 / 10), other select nodes a leaf page
  (10 / 25 / 15), question nodes the question page (8 / 20 / 15) *(inf: FUN_1010ea10's 1 / 3 not traced)*. Rows at
  text x + 20, slots 10 apart, Execute / Go back / Return 15 apart (Return 30 below the slots without history); a
  question slot's value "[text]" 3 below its prompt at + 20 (cut at the box - 30 with "..."), the slot 20 taller.
  Markers (FUN_10218180): the hand (anc_s, bounds -32..0) at the row's x, framesus 35 at (text x, y + 4) on slot rows
  only; with the field open the hand moves to the field and the prompt keeps its bullet.
- Keys (FUN_1021a240): Up / Down wrap through the row list with SE 0001 every time; Right / Left scroll 150 px;
  Escape moves the cursor to Return (SE 0001 when it moves), never closes; Enter: select page slot follows its link,
  row 0 back, Return SE 0003 and closes with no packet; question / leaf page Return: SE 0003, c2s 0x0D3 type 1, close;
  a field row opens the field (text: the last committed one if it was this row, else empty; reset at every open);
  Execute (FUN_102197f0) does not check "Input:REQUIRE".
- The field's Enter (LAB_102176d0) stores the text in the slot's parameter and DAT_10664550; Escape stores nothing.
- c2s 0x0D4 {u16 counter (never 0), u16 0} at every open. c2s 0x0D3 (FUN_10113410): {u16 type | pktId << 8, u8 seq |
  eos << 7, u8 blocks}, then blocks cut into packets of at most 0x104: position {0, 0x20, opt, zone 0, world 0, the
  actor's position at +4..+0xc and +0x24..+0x2c} (zone / world are never written), version {1, len, opt, u32 dataset,
  u32 per node of the walk *(inf)*}, error codes (none kept), "GROUP.KEY:value" strings NUL-padded to 4
  (FUN_10113a70), lobby history (none kept). Ours sends the walk's EVAL keys and the fields' parameters *(inf)*.
- Execute: GENERIC.CLILANG "1", AREACODE (s2c 0x0B4 @0x12, which LSB leaves 0), SELLANG "0"; GMREPORT.GMCALL -> type
  2 and 7031 0x14; GMREPORT.NOTICE -> 3; else 1; close; EXEC.POLEXIT runs the text command at 0x10376384 (not used by
  this file, not done), EXEC.LOGOUT "/logout", EXEC.RESCUE c2s 0x0F0 {0}.
- Live (Lnxcsfix): root, controls (27), a leaf (28) and Go back, Escape to Return, faqsub back; stuck (22), node 44,
  Q04 with the field ("test call" committed), Return sent type 1 (248 bytes) and closed. Execute not pressed: it
  writes a row in the server's help_desk table.
- Not done: the GM reply page (s2c 0x0B6, gmNotice.fdt, c2s 0x0D5), the language row (area code 2), the mouse.

From the research notes:
- faqmain (vt 0x1033bd58): +4 FUN_102176b0 (+0x2c0 = 1, the bar), +8 FUN_10217c70 (inputs freed, the session deleted,
  busy bit 8 off), +0x10 FUN_10219f70, +0x14 FUN_10217d20, +0x18 FUN_1021a240. FUN_10217a40: layout constants
  +0x26..+0x48, 32 text inputs at +0x2c4 (FUN_101c5be0(8, 150 characters, .., width 0x14a, 0x3c, 0x78), done callback
  LAB_102176d0), c2s 0x0D4 (FUN_10113250, counter DAT_104e1b5c), the script session DAT_104e170c =
  FUN_10112bd0(language, 0, FUN_10115220()) (0x904 bytes, vt 0x10332f50, base FUN_1010a290; language 0 Japanese, 1
  English, 2 / 3 the European ones, from DAT_10456a28 + 8); a session already in state 4 / 5 -> FUN_1010a550(0), 7 ->
  FUN_1010a5f0(0) *(inf: restart / retry)*. Placed: a non-Japanese client sets +0x2bc = FUN_101addc0('wind', 0x183)
  *(inf: a resource for the language row)*; busy bit 8 stays on until the first page shows.
- The script's records: DEF SELECTNODE / QUESTIONNODE n .. END NODE (48 select, 6 question), LABEL (a leading '#' picks
  another page drawer, FUN_10219b80), HEADER ja / en / de / fr, HELP, EVAL "KEY", SLOT k ja / en / de / fr, DISP k
  "VAR" "S:eq" | "S:ne" "value"; DEF LINK n / UP slot from to / END LINK. A slot without a link ends the walk *(inf)*.
  The tree: node 0 -> 1, 22, 27, 38; the question nodes 3 (harassment), 4 (stuck: EVAL EXEC.RESCUE), 5 (general), 6, 7
  (blocked) carry GMREPORT.GMCALL and the kind. EVAL keys: GENERIC.AREACODE / CLILANG / SELLANG / PLATFORM / VERSION,
  GAME.INFIELD / GMTIME, EXEC.LOGOUT / POLEXIT / RESCUE, GMREPORT.NOTICE / GMCALL / HARASSMENT / STUCK / BLOCK,
  GMCALL.INPUT.
- The interpreter: FUN_1010a2d0 load step, FUN_1010a4d0 the current node (vt +0x10 == 1: a question node),
  FUN_1010a420(slot) follow, FUN_1010a4a0 back, FUN_1010a4f0 history, FUN_10110ac0 / FUN_101124b0 slot text and DISP,
  FUN_1010f350 / 510 / 540 / 340 the slot iterator, FUN_10109140 / FUN_1010d5e0 / FUN_1010de90 parameters. Session
  states (+0x8e8): 0..3 loading, 4 a select node, 5 a question or leaf, >= 6 an error, retried every 600 frames
  (FUN_1010a5f0(0)); after 3 tries group 9 0x7e "Data read error." at the text origin.
- The language row (not done): on a question page when a non-Japanese client has area code 2 (0x0B4 @0x12): English
  / French / German (table 0x10385cd8, default the client language); active (+0x20), Right / Left cycle (SE 0001),
  Enter picks (SE 0002, DAT_1066469c), Escape (SE 0003) leaves it and stores GENERIC.SELLANG (1 / 2 by language).
- The mouse (not done; FUN_10218340): hovering a row moves the cursor (SE 0001 when it changed) and sets the pointer
  shape (DAT_104e1d4c + 0x4c = 2); a click on the cursor row posts a click at its centre (FUN_10124700) *(inf: =
  Enter)*. 0x16 / 0x17 scroll 15 px, 0x18 / 0x19 150 px, 0x1b the thumb. With no session only Escape (FUN_1021bb70) and
  a debug error-file viewer ("err_%03d.bin", +0x34a; not traced).
- c2s 0x0D3 blocks: 0 position (FUN_10113940), 1 version (FUN_101139c0, only with a session), 2 error codes (the ring
  DAT_104e1708, 8 x {i16 code, u16 count, u32 time}), 3 the strings (FUN_10113a70), 4 lobby history (FUN_10114b40, up to
  8 x 0x1c); pktId is ++DAT_104e1b64. Execute's close (FUN_1021bb70) puts faqsub's title back to "Help Desk";
  EXEC.POLEXIT is the text command "/pol".
- s2c 0x0B5 (LAB_101131f0): only while the 0x0D4 counter is not 0, 32 bytes to DAT_104e1b44 (RescueCount, params[4],
  Id, Option, Status, RescueTime); no reader found. LSB answers 0x0D4 with {RescueCount 0, params[0] 1, the Id,
  RescueTime 1800}; keeps 0x0D3 GMCall packets until eos (at most 6, one call per 10 s), stores a help_desk row
  (message = GMCALL.INPUT) and passes it to the world server; AddHistory and GMNotice are ignored. 0x0F0 needs the map
  setting SELF_UNSTUCK_ENABLED (a cooldown, a warp to the home point).
- Open: where "Input:REQUIRE" is enforced (SE 0004 *(inf)*); where 9 0x7c "Carry out selected process?" is drawn; the
  parameter evaluation (GAME.INFIELD / GMTIME) and the '#' pages.

## Main menu: the Status comparison, the gauge rules, the Mog House row (2026-10-25)

- The user's retail shot with the persona and level panels at the left was the Status window (statcom2 child 1 help
  0xe 0x1e0 "View your profile including current allegiance and title."), not the bare main menu: FUN_1015ee40 /
  FUN_10140090 open only "menu    menuwind" (SE 0014). Ours matches retail there (checked live side by side).
- Gauges (FUN_101cad00, push_gauge, also the cast bar): a fraction outside [0, 1] counts as 0 (not clamped), the fill
  only when trunc(f * 100 + 0.5) != 0, the frame dim only at 0.
- The Master Level capped test compares unsigned with wrap (next - 1 wraps at 0).
- Row 12 in the Mog House (FUN_10140090 / FUN_10140270 / FUN_1013ff90): the label drawn by code, windowps 44
  "MogHouse" (443, dim, while visiting another's house, the row disabled), title 0xd 9, help 0xe 0x29 (own) / 0x2a
  (visiting); out of the Mog House the layout's "Map". HudState.menu_swap; topbar-shot --menu-swap 12:44.
- Since done: the Monstrosity overrides ("Monstrosity, part 4") and the Synthesis row's rule ("Synthesis: the 23 s
  rule").
- Live: the Mog House door was not reached by !pos this time (the earlier run entered by the zmr0zmr1 rect from the
  sub-area); checked offscreen.

From the research notes:
- FUN_1015ee40 opens the menu only when DAT_1057876c +0x68, +0x59 and +0xc4 are 0, FUN_101b5c90() is false and the
  myroom mode (DAT_106631d4 +0x1c) is 0 (the blockers are not identified); there is no engaged test (inferred).
  Handler DAT_1057823c (ctor FUN_1013fbe0 caches windowps 23 / 44 / 443 at +0x18 / +0x1c / +0x20), vtable
  0x10333ff0: +4 open FUN_10140090, +8 close FUN_10140260 (empty), +0x10 draw FUN_1013ff90, +0x18 events FUN_10140400
  (3 / 4 / 7 / 0x1c open socialme, page 2; 5 Enter; 6 Escape), +0x24 FUN_10140370 (DAT_1057876c +0x74 bit 0,
  inferred: holds the world keys), +0x28 per frame FUN_10140270.
- The open closes the menu at once when FUN_10087070(0) (inferred: an event lock) or the player's +0x170 is 2 / 3
  (K.O.). Child 15 (the caption) state 0x10, children 13 / 14 (the page arrows) state 0xf; window +0x86 = 0.
- Row 12 per frame: enabled (help 0xe 0x29 "Open the Mog House menu.", +0x25 = 1) out of the Mog House, in
  Monstrosity, or when FUN_10097b40 && FUN_101cc0a0 (inferred: one's house). Its label is white away from the
  cursor, 0x80805020 at scale 1 under it (FUN_1011fc80), FUN_10119f80(.., 0x1e, +0x5e) while +0x5e > 0. Whether the
  layout's "Map" sprite also draws under it is not traced (inferred: hidden).
- Registry (place; flags / state / layer / group): menuwind (384, 48) 112x202, 0x2 / 1 / 2 / 0x81; socialme (384,
  48) the same; statcom2 (384, 48) 112x218, 0x220002 / 1 / 2 / 0x81; persona (16, 48) 112x190, 0x1 / 1 / 2 / 0x10
  (0x30 at (16, 16) in Status mode); level (16, 208) 112x88, 0x1 / 1 / 2 / 0x04; titlewin / titlehan (16, 16)
  112x30, 0x8093 / 0x8013, state 5, layer 2 / 3, group 0x20; helpwind (130, 16) 252x30, 0x8093 / 5 / 2 / 0; gaugewin
  (16, 48) 128x44, 0xc03 / 1 / 2 / 0x10; playermo 0x8011c02 / 0x21 / 2 / 0x04. "menu    statuswi" in the DAT is
  unused.
- Who opens persona / level: the Status row (persona +0x1c = 1; FUN_10146ec0 opens level and statcom2); Equipment
  FUN_10133130 (+0x1c = 2 at (16, 48), no level); blue magic sets FUN_101df020 (persona mode 2, bluepoin, bluequip);
  mp_stat FUN_101446f0 (level mode 1 at y + 0x14 with statcom2, or mode 2 at y + 0x34); the Monstrosity menu
  FUN_10142210 (level mode 2).
- Closing: Escape on statcom2 with no page shown closes it (FUN_10148bb0); persona's close (FUN_10146fd0) closes
  level and clears busy bit 0x40. Engaging (FUN_1015f3e0(0x20)) and an event start close every row whose state lacks
  0x04: menuwind, statcom2, persona, level. statcom2's Left / Right link to itself, so the page swap cannot happen
  under it.
- The level panel (DAT_105783e8; ctor FUN_101475b0, vt 0x10334970: open FUN_10147620, close FUN_101479c0, draw
  FUN_101476b0): drawn once the stats are ready (DAT_10485824 bit 0, s2c 0x119); the labels are strings in fontshp
  (FUN_101c9780 left, FUN_101c9b50 right). Colours white / white, or C1 blue 0x802060a0 and C2 grey 0x80404040 with
  0x063 type 2 byte +3 bit 6 (capped or merit mode). Normal: "%s %d" of 0xc 0x56 and the level at (8, 10); 0xc 0x57
  at (0xf, 0x16); EXP right at (0x5a, 0x22); 0xc 0x58 at (0xf, 0x2e); next right at (0x5a, 0x3a); the gauge at (0x16,
  0x48). Master level: 0xc 0x203 and @0x65, 0xc 0x204 at (7, 0x16), 0xc 0x205; u32 @0x68 / @0x6c. Numbers
  FUN_101c9440: groups of three with the separator 0xc 0x5b. Gauge FUN_101cb040 -> FUN_101cad00: fill windowps 97 at
  (x + 4, y + 1), frame windowps 38. Modes 1 / 2 move it down 0x14 / 0x34.
- The level (FUN_101cc5d0) is the player object's +0x40c42 (0x067 kind 2 @0x25), else 0x061 @0x0D. The 0x061 block
  is kept at 0x10485634 (@0x10 = DAT_10485644, @0x65 = DAT_10485699, @0x66 = DAT_1048569a); 0x063 type 2 @8..0xf at
  0x10485826 (FUN_10099270 case 2).
- Ours closes the main menu under Status and brings it back without a zoom; retail suspends menuwind (statcom2 is
  group 0x81) and the walk resumes it with the open zoom (inferred, not checked live).

## Macros while engaged (2026-10-25)

- FUN_101a2e80's gate FUN_101a33e0: in the field (state 0x60), no event (FUN_10087070), not K.O. (+0x170 2 / 3), the
  unknowns +0x59, +0xc4 and DAT_106631d4 clear; then refused only when a window has the focus (FUN_1015edb0, or
  DAT_1057876c +0x68 set *(inf: unknown flag)*) and that window is none of playermo (DAT_10578170, the action /
  battle command menu), DAT_106627a0 / DAT_106627a4 (the palettes) and mp_pmode (DAT_10578250, Monstrosity's command
  menu; reg_all.txt).
- Ours counted the action menu as a blocking window, and combat mode keeps it up while engaged, so Ctrl / Alt + digit
  did nothing in battle (user report). Now the gate takes every other open window (window_over_actions: also the magic
  and ability lists, the macro editor ..., which the old list missed) but not the action menu alone.

## Merit Points and Job Points (2026-10-25)

Ours client/merits.rs, client/jobpoints.rs, dat/merits.rs.
- Tables: file 89 (merit categories) is indexed by list position = record number (FUN_10160f00), u16 @0 is the
  name id (FUN_10161070 reads strings[2 x u16 @0]; for categories it equals @3, the category id); file 88 by merit
  index; files 93 / 94 the job point entries / jobs; 100407 + job the gifts. Names from the d_msg files of language
  slots 0x1d..0x20 (current numbering, resolved through FFXiMain's slot table at UI load). Names by
  position (first assumed) were wrong; names by u16 @0 are right.
- s2c 0x08C (merit records {u16 id = index x 2, bit 0 delete, u8 next, u8 level} from @8), 0x08D (64 x {u16 entry,
  u16 next | level << 10}), 0x063 type 5's per-job (capacity, current, spent) from @0xc are parsed.
- merit1 / levmerit / merit2 (mode switch, c2s 0x0BE {2, flag}) / meritcat (the category list, a category's merits,
  a job's two groups under windowps 592 / 593 headers with their caps) / meritinf / bluehelp (name and wrapped
  description, growing) / merit3 (Raise / Lower) -> sortyn -> merityn (group 10 0x50 / 0x51) -> c2s 0x0BE {3, raise,
  index}. Colours per FUN_101491a0 (grey outside the Mog House or for other jobs, group colours, blue maxed, white
  affordable costs).
- merit2ca (jobs, white at 99) / levmeri2 / jbpcat (page 0 the job's entries with level / max / next, page 1 the
  gifts with thresholds and JP spent; Left / Right switch pages) -> merityn (group 10 0x74) -> c2s 0x0BF {u16 entry},
  30 frames before the next prompt; c2s 0x0C0 on open while no 0x08D came.
- merityn is our Confirm drawn with "menu    merityn"; its Escape only plays SE 0004 (+0x39 = 0).
- Live (Lnxcsfix at 99 with Limit Breaker 606 / Job Breaker 2544, `!setmerits 5`, `!setjobpoints 20`,
  `!setcapacitypoints 1234`, all undone after): every window draws with the right values; outside the Mog House all
  merits are grey with no costs (LSB zeroes next costs outside it). Not tried live: Raise / Lower and spending job
  points (Mog House only; a raise would leave merit rows on the test character), the mouse on jbpcat's page areas
  (children 11 / 12). Not done: Alter Ego Points (fp_cat / fp_cat2 / fp_info, 0x08E).
- statcom2's rows link 1, 2, 12, 3, 4, 5, 6, 10, 11, 9, 7, 8, 13 (wrapping): Merit Points is three Ups from row 1.

From the research notes:
- Records: file 89 (merit categories) 96 x 12: @3 category id, @4 cap (max total upgrades), u32 @8 job mask; file 88
  (merits) 3072 x 12, record = index = cat * 32 + k: @2 cat, @3 k, @4 max upgrades (0 = no merit), u32 @8 job mask;
  file 94 (job point categories) 32 x 0x44: u8 @2 job (0 none), u16[] @4 entry ids (10 used, job * 32 + 0..9, in
  display order); file 93 (job point entries) 768 x 4: u8 @0 k, @3 max (20); 100407 + job: 256 x u16, the JP spent
  needed for gift i (0 none). Names: slot 0x1d merits; 0x1e job points ([2 job] the job, [2 job + 1] its description,
  [2 id] / [2 id + 1] an entry); 0x1f gifts ([2 ((job - 1) * 256 + i)] and + 1).
- Category list order: 1 HP/MP (cap 75), 2 Attributes (105), 3 Combat Skills (152), 4 Magic Skills (112), 5 Others
  (10), 6 Weapon Skills (id 0x1a, cap 15), 7..28 the jobs (ids 6..0x19, 0x1b, 0x1c; cap 10). Positions 32..54 are the
  jobs' second groups (id = job category + 0x1a, cap 10, never listed themselves). 274 merits; the wire id is index x 2
  (Max HP 0x40 = index 32).
- s2c 0x08C: kept sorted by id at session +0x2d000 (count +0x2cffe), a change stamps +0x2d004; a category's spent
  (FUN_10161010) = the levels of the ids with id >> 6 == cat. LSB sends all merits at every zone-in, one after each
  0x0BE. 0x063 type 2: u16 @8 limit points, u16 @0xa merits & 0x7f, bit 13 merit mode usable, bit 15 merit mode on; u8
  @0xc max merits (LSB: bit 13 = level >= 75 and Limit Breaker). 0x08D: slot +0x2d010 + id x 2 = level | next << 6,
  the +0x2d610 callback per job, +0x40db5 bit 0; LSB sends two jobs a packet and answers 0x0C0 only with Job Breaker.
- meritcat colours (FUN_101491a0): the name grey unless in the Mog House (session +0x3c35c bit 0x100; ours myroom
  *(inf: the same zones)*), the main job in the entry's mask and (cat != 0x1a or main level >= 96 with key item 0x80b),
  then the group colours {0x80808080, 0x80909040, 0x80509050}; the cost white only then, with 0x063 type 2 in, cost <=
  merits and the category's spent < cap. Weapon Skills' cap +5 for each of key items 0xc98 / 0xc99, at most 100.
- merit1 child 2 (Mode Switch): disabled in Monstrosity; refused with group 7 0xbb under status 0x8f, 0x101 or 0x10d.
  merit2 greys the current mode's row (bit 15) and swaps on the next 0x063 type 2; LSB's 0x0BE kind 2 writes
  char_exp.mode and sends 0x063 types 2, 3, 4.
- merit3 (not tried live): Raise possible = a 0x08C record with cost != 0 and a white cost cell; Lower = level != 0
  and a name not grey. Neither: it closes at once; per frame it closes with sortyn and merityn once the chosen action is
  no longer possible. Raise: sortyn (help 0xe 0x264, title 0xd 0x82) then merityn (group 10 0x50); Lower: 0xe 0x265
  then group 10 0x51; No returns to merit3. meritcat's Enter on a merit that can do neither plays SE 0004 twice (its
  hook and the list base). LSB's 0x0BE kind 3 (Mog House only): 0x029 MeritIncrease / Decrease, 0x063 types 2 / 3 /
  4, 0x08C for the merit, 0x061, 0x062, 0x119.
- levmeri2: "%d/%d" of the job's capacity points / 30000 at (x1 - 8, y0 + 0x1c); "%d/%d P" of its JP / 500 at (x1 -
  8, y0 + 0x44), blue at 500. jbpcat page 1: the JP spent "%d" at (0x102, 4).
- jbpcat's mouse (not tried live): children 11 / 12 (windowps 332, 15 x 9 at (2, 5) / (338, 5), transparent):
  hovering (msg 9) puts the hand on that child and hides the rows' hand; Enter there = Left / Right. A raise is asked
  only while DAT_1057844c == 0. LSB's 0x0BF (Mog House, an existing entry): 0x063 type 5, 0x08D for the entry (the
  callback rebuilds page 0), 0x029 JobPointsIncrease.

## Linkshell: the Link List and member actions (2026-10-25)

Ours client/linklist.rs.
- Link List (link2 / link3 / link4 row 1, FUN_101e5c50(n)): the search server's group list with the shell's group id
  (exdata u32 @0) in the LS1 or LS2 place; link12 replaces link5 (FUN_101e4570) under link6's header and its close
  brings link5 back (FUN_101e5030). Rows (FUN_101e4e50): only records carrying our group id among their three
  linkshells (search entry type 0xd: three 8-bit ranks, then three 32-bit ids; ours skipped it before): the rank's item
  icon at half size (0x201 holder or other, 0x202 pearlsack, 0x203 pearl), the job / level cell (Num+ the other
  view), the comment-genre icon with flag 0x10, the name (leader / party colours), the short zone name when not ours.
  10 rows of 18 px; "No applicable entries." (7 0x6b) / "Search failed." (7 0x65).
- Enter (FUN_101e4d10) opens the member window by our rank and theirs: we hold it: a holder -> link10 (Tell), a
  pearlsack -> link8 (Tell, To Pearl, Kick), a pearl -> link7 (Tell, To Sack, Kick); we have a sack: link9 (Tell,
  Kick); a pearl: link10. Disabled: rank changes and Kick unless through linkshell 1; the rank change unless the member
  wears it as linkshell 1 *(inf)*; Kick on a holder, on our rank, on ourselves. Tell opens the chat line on
  "/tell Name "; To Sack / To Pearl c2s 0x077 {name, kind 1, change 2 / 3}; Kick asks group 10 0x36 (name, pronoun)
  then c2s 0x071 {0, 0, kind 1, name}. Every action closes link12.
- Not seen live (needs a linkshell on the test character); the record parse has a unit test. Not done: the comment
  fetch on Enter (kind 4), as in scresult.

From the research notes:
- Opening: FUN_1020a9d0(3, ...): the busy check; the old window closed (vt +0x74 = FUN_101e5030); FUN_100e2f10 (kind
  2, callback LAB_1020ac30); no chat summary line; +0x894 = n. Open (+0x70 FUN_101e4f90): cursor windowps 75, 10 rows
  of 18 px, 5 columns at x {1, 18, 156, 160, 270} (DAT_1037f30c); link6 in mode 2 shows the worn shell n (none: 7
  0x71). No header row (vt +0x7c FUN_101d7c90 returns 0), no group rows. link12 shares the list globals with scresult
  (DAT_106644dc / DAT_106644e4, busy DAT_10385a04) *(inf: opening one replaces the other's list; whether retail ever
  shows both is open)*.
- The request: search kind 2 (wire type 2), 5 x u32 @0x10: party 0, alliance 0, LS1, LS2, 0. LSB
  (HandleGroupListRequest): online members with that id as LS1 or LS2, by name, all pages, type 0x82 entries carrying
  0xd (ranks 1 holder / 2 sack / 3 pearl, the ids).
- Not done: the comment fetch on Enter (FUN_1020b3e0 as scresult: kind 4, printed in mode 0xcc when the member has
  flag 0x10).
- Packets: c2s 0x077 (FUN_100e9420, size 0x16): name[15] @4, Kind @0x14, ChangeKind @0x15 (LSB GROUP_CHANGE2 2 / 3:
  the holder only); c2s 0x071 (FUN_100e9220, size 0x1c): u32 0 @4, u16 0 @8, Kind @0xa, name[15] @0xc (LSB
  GROUP_STRIKE kinds 1 / 2: a pearlsack or the holder). Kick's prompt also takes FUN_101cc590(race) *(inf: the
  pronoun)*; with nobody under the cursor SE 0004.
- link9 (FUN_101e6ac0): n != 1 -> row 2 off, then FUN_101e6780(2). Every action closes link12, whose close hook
  reopens link5 and link6 (FUN_101e5030); Escape the same.

## Help Desk: the GM reply page (2026-10-25)

Ours: client/faqmain.rs.
- s2c 0x0B6 SET_GMMSG (LAB_101132b0): msgId u32 @4, seqId u16 @8, pktNum u16 @0xa (0 = the last), text @0xc (244).
  A new msgId starts over; the next seqId of the same one appends (0x400 bytes at most); a repeat or a gap is dropped;
  pktNum 0 completes it (unit test). Retail writes it as "gmNotice.fdt" (DEF SELECTNODE 0, LABEL "NOTICE", HEADER
  "<text>") and the next Help Desk call (faqmain) reads that instead of DAT 5813: ours builds the same one-node
  script in memory, a leaf page whose row 0 reads "Delete this message." (9 0x7b) and sends c2s 0x0D5 {0}, then the
  0x0D3 type 1 report and close, as the other Return paths. The waiting reply is cleared on 0x0D5.
- LSB sends the oldest unread `help_desk.response` at zone-in as 0x0B6 chunks; 0x0D5 marks it read and sends the
  next. Live (2026-10-28, a help_desk row for Lnxcsfix): the reply arrived at zone-in, /helpdesk -> Help Desk showed
  it with "Delete this message." / "Return.", Delete set deleted_at (LSB) and went back to faqsub; the same in the
  modern UI. Not done: netstat's "reply waiting" mark (+0x30 = 2, its drawing not traced).

From the research notes:
- FUN_10115020 (every frame) writes the finished text as "gmNotice.fdt" / "gmNotice.siz"; FUN_10115250 reports the
  waiting reply to netstat (+0x30 = 2, FUN_102014f0; which sprite its states 1 / 2 draw is not traced). The reply
  page's row 0 sends c2s 0x0D5 (FUN_10115280, 12 bytes, u32 @4 = 0: msgId / seq not filled) before the type-1 report.

## Party requests (2026-10-25)

Ours: client/partyreq.rs, search.rs, textcmd.rs, partymenu.rs.

- s2c 0x11D PARTYREQ (LAB_100a2610, asm only): Status 0 a request, 1 stopped; UniqueNo, ActIndex, Flags, Race unused
  (the pronoun call's result is thrown away). Status 0: dropped while the name is on our blacklist or the blacklist is
  not in yet (FUN_100e0a50: 2 also asks for it, c2s 0x03C 0x18 zero bytes, at most every 60 s); else added to the
  history, a line (group 10 0x77, mode 0x87) when new or last asked >= 180 s ago. Status 1: deleted, line 10 0x78
  only when it was there. No sound, no window, no RecruitFlg / config test; an open list is not refreshed.
- s2c 0x041 BLACK_LIST: 12 {u32 id, name[16]} @4, Stat @0xf4 (bit 0 starts over, bit 1 last), Num @0xf5. LSB sends
  it at every GAMEOK (live: stat 3, 0 names). The blacklist test compares the leading letters of both names.
- The history (DAT_10662690): 64 records {name[16], u32 game clock}, newest first. Add (FUN_1018dd40): a known name
  moves to the top with the new time. Delete (FUN_1018de60): the later **names** move up, the times stay in place.
  Clear (FUN_1018df40). Records older than 30 days (0x278d00 s) are left out of the search.
- USER/<id>/pec.dat: the user-file container, version 2, payload 0x500 (the 64 records); read at field entry, one
  non-letter in any name wipes it all; written at logout (ours at every 0x00B, as cmb*.dat).
- View Request (prty1 row 6, prty2 7, prty3 / prty7 12) and /recruitlist [list] (FUN_1020c390): once s2c 0x119 came,
  a search in every area with condition bit 0x1000000: wire entry [11000] after LS / friend, then after the
  condition block u16 n + n x 16-byte names (LSB: trailer at 0x11 + size; only those names, online, by name).
  Results mode 2 (W+0x58): languages on every row. It replaces open results.
- scoption in request-list mode (results mode != 3 and the condition has 0x1000000, so a refine keeps it): child 4
  "Clear History" (windowps 785, help 14 0x3bc) asks 9 0x140 (default No) over scoption, Yes clears (9 0x142) and
  closes the search windows; child 5 "Delete Request" (786, help 0x3bd) deletes (9 0x141), closes, runs View
  Request again. Rows 4 / 5 are never disabled; the "row 5 disabled on ourselves" of an earlier reading is child 2 (Befriend).
- The Request toggle (FUN_10204ee0): turning it on with any history asks 9 0x140 (default No); Yes clears; either
  answer then turns Request on (c2s 0x0DC).
- /recruitlist delete Name (9 0x141 whether or not it was there; a bad name 9 0x65 in mode 0x9d and the command
  fails), clear (0x142). FUN_10077e30 = a line in mode 0x9d (also /pcmd's misspelt names).
- /prcmd add / remove [target] (FUN_1007d9c0): c2s 0x11C {u32 id, u16 index, kind 0 / 1, 0}; add prints 10 0x76.
  Refusals 7 0xc4 (ourselves, an NPC), 0xc5 (blacklisted), 0xc6 (blacklist not in). Not here: a name lookup, the
  found record's id with index 0. Not done: the own actor's +0x124 bits 22 / 23 (0xc6).
- Live (Lnxcsfix, s2c 0x11D injected with LSB's `!inject FILE`, a 34-byte file): lines, the 180 s silence, the
  stop line only for a known name, View Request listing two online bots, Delete Request, Clear History, the toggle
  prompt, /prcmd add / remove to a bot (the bot answered with a party invite).

From the research notes:
- s2c 0x11D (LSB layout): UniqueNo u32 @4, ActIndex u16 @8, Flags u8 @0xa, Status u8 @0xb, sName[16] @0xc, Race u16
  @0x1c; Flags & 1 == 0 calls the pronoun FUN_101cc590(Race), its result unused. The request line wraps the name in 7F
  FC / 7F FB (FUN_100da580) and goes through FUN_10153180 (group 10 0x77) to the log in mode {0x87, 0x01, 0}; the stop
  line has the plain name, mode {0x87, 0x41, 0} (the 0x40 bit changes nothing in FUN_101273c0). FUN_10127990 plays
  sounds only for modes 5 / 0xd / 0xc.
- The history object (0x508 bytes, vtable 0x103368a4; +4 count, +8 64 records of 0x14, index 0 the newest) is made once
  at game start (FUN_10010d20 -> FUN_101a8b50 -> FUN_1018dcd0) and survives zoning. Readers: FUN_100da5b0 (count),
  FUN_100da5c0(i) = FUN_1018df70(i, 1) (NULL past the count or older than 30 days). A repeat within 180 s is silent but
  still moves the name to the top with the new time.
- pec.dat: registered by FUN_101b9f20(version 2, 0, "pec.dat", +8, 0x500, LAB_1018dfd0); read with the USER files at
  field entry (FUN_101ab730 -> FUN_101ba030); a missing file, another version or a bad MD5 zeroes it; on success the
  bytes after each name's NUL and byte 15 are zeroed; written (FUN_101ab7d0 -> FUN_101b9ff0) only at logout / shutdown.
- View Request (FUN_1020c390, W = DAT_10664494): needs the session and DAT_10485824 bit 0 (s2c 0x119 seen);
  FUN_1020a600(1) resets the condition, FUN_10107b40 all areas, FUN_10108010 cond |= 0x1000000, FUN_1020a9d0(2, ..)
  (silent while a query is out, DAT_10385a04 != 4); title slot 2 group 0xd 0 "Search". FUN_100e3130 fills cond +0x390
  char[64][16] / +0x38c count at every send with that bit (refines too), skipping records older than 30 days. The
  /search grammar has a type-0x18 branch (FUN_10104f00), but no keyword maps to it *(inf: not reachable by typing)*.
- The Request toggle (FUN_10204ee0): FUN_10210e30(LAB_10204f40, set, 9 0x140, ..) with the cursor on No;
  LAB_10204f40 clears on Yes (FUN_1020c3e0), then calls FUN_10204c50(set) either way *(inf: Escape answers No)*.
- /recruitlist (0x60, FUN_1007d910; subcommands table 0x10357a54 "list" / "delete" / "clear", exact case) and /prcmd
  (0x61; table 0x10357a74 "add" / "remove"): no argument (for /prcmd) or an unknown subcommand is Ok and does nothing.
- /prcmd add: no player actor 7 0xc4; the player actor's +0x124 bit 23 or 22 -> 7 0xc6 (the bits are not decoded: not
  done). The lines (mode {0x7b, 3, 0}): 0xc4 "You cannot request to join that player's party.", 0xc5 "You are unable to
  request to join the party of someone you have blacklisted.", 0xc6 "You were unable to make a request to join.". c2s
  0x11C is FUN_100e9590 (0xc bytes); not queued, no 10 0x76 line.
- The name-search callbacks (LAB_1007dc00 add / LAB_1007dd40 remove; kind-3 records, strcmp of the normalised name
  with rec+4): add checks the blacklist (0xc5 / 0xc6), then 0x11C {rec+0x18, 0, 0}: queued 10 0x76, refused 9 0x78
  through FUN_10077e30 (mode 0x9d); remove 0x11C {rec+0x18, 0, 1}, refused 9 0x78; no match: silent; no self check on
  this path (LSB refuses self).
- scoption in request-list mode: FUN_1020c540 open, FUN_1020c7a0 draw, FUN_1020c9a0 select; the labels from
  FUN_1020c470's windowps [9] 783, [0xb] 784, [10] 785, [0xc] 786 (child 4 draws [9 + mode], child 5 [0xb + mode]).
  Clear History's callback LAB_1020cc00 (No: back on scoption); Delete Request then runs W vtable +0x74 FUN_1020c010
  (scresult / scoption / acoption closed, title slot 2 off) and FUN_1020c390.
- LSB (c2s 0x11C): refused in an event, Kind not 0 / 1, self, Monstrosity; dropped silently when the recipient has us
  blacklisted; else s2c 0x11D to the recipient (ActIndex only in the same zone, Flags 0, Status = Kind, Race = the look
  race); no RecruitFlg check and no reply to the requester. 0x0DC: InviteFlg and RecruitFlg clear each other;
  RecruitFlg goes to 0x037 / 0x00D Flags3 LfgMasterFlag and is cleared at logout.

## Records of Eminence lists (2026-10-25)

Ours: dat/roe.rs, client/roe.rs, quests.rs. More from the research notes at the end of this entry.

- The objectives and the Objective List are records of the item record store (FUN_1015b9e0, rotated right by 5, valid
  when u32 +0 is the id and byte 0x13ff is 0xff): objectives 0xe000 + n (FUN_1015cb60: +8 repeatable, +0xc goal,
  +0x10 sparks, +0x14 EXP, +0x18 CAP, +0x1c accolades, strings at +0x20: name and two description pages), categories
  0xf200.. (FUN_1015cf20: u16 count @4 (<= 28), children of 20 bytes @8 {u16 id, u16 0, 4 conditions}, strings at
  +0x238), root 0xf200. Strings by language: field 0 the name, the descriptions after 1 (ja) / 4 (en) / 8 (de) / 5 (fr)
  fields; any other count leaves them empty. en: 121 non-empty categories, 1503 objectives in the tree.
- Conditions (FUN_10230f60, all four; byte 3 the type, an unknown type fails): 0 none, 1 objective u16 completed (the
  0x112 bit; needs the whole log), 2 every job of a 24-bit mask has a level, 3 level of job @1 >= @0, 4 zone u16 visited
  (s2c 0x008 bit, < 0x180), 5 skill @2 >= u16 @0 (bit 15 with level 0 fails), 6 0x110 byte [@1] == @0 (needs the log),
  7 Unity leader == @0 != 0, 8 some job 1..22 at level <= @0 (@0 != 0).
- s2c 0x110 @0xc: 8 bytes kept for type 6 (LSB: Unity Shared day % 6, Leader week % 4).
- quest00 rows 2 / 3 / 4 open quest01 in mode 2 Current (slot 63, 42, then 0..29; built again on every 0x111, the
  cursor kept), 3 Objective List (a 5-deep category stack with saved cursors; Left / Right step to the next / previous
  visible sibling, wrapping, itself excluded; the arrows work only with both; the list waits for 0x110, 0x111 and the
  whole 0x112 and builds again from row 0 when one goes), 4 Vana'Bout (slots 43..62; LSB never fills them).
- quest01's open (every mode, modes 0 / 1 too): after a 0x110 (flag bit 0) c2s 0x117 {u32 0}, the flag cleared.
- Rows: keytops3 170 (the "new" bubble) at (0, 1) on an objective never completed and not claimable, else framesus 35
  at (4, 5); the name at (18, 0) wrapped 301; the gauge windowps 97 at (249, 18) scaled by count / goal, frame 38 at
  (245, 18), "%d/%d" in fontshp ending at (312, 15). Colour (FUN_10231140): mode 4 done for good 0x80404040 at the goal
  else 0x80804040; claimable 0x80909040; slot 63 / 42 0x805050a0; taken 0x80509050; all 30 slots taken (rows of mode 3)
  or done for good 0x80404040; else white; the cursor row 0x80803040. A record done for good and not taken shows
  goal / goal (0x802060a0 in the description).
- Description (FUN_102323d0 / FUN_10232090): the name at (50, 20), the text at (40, 50) wrapped 327 ("%s ▼" and the
  page by key function 0x18 or a middle click when a second page exists), "Number Required：" (20, 180) and the count at
  (180, 180), "(Not Repeatable)" (220, 200) 0x80804040, "Rewards:" (20, 200), "%d%s  %d%s  %s  %s" (20, 220) with
  " Spa.", " EXP" and the non-zero "%d CAP" / "%d Acc." packed left. Title slot 2 "RoE" (0xc 0x85).
- Enter opens the description and its prompt at once (FUN_10232770, comyn moved to quest01's bottom + 2): mode 2
  claimable "Receive rewards?" (Yes) -> c2s 0x10E; mode 2 otherwise (not slot 63 / 42) "Remove objective?" (No);
  mode 3 (not timed, not taken, <= 29 slots taken, not done for good) "Set objective?" (Yes) -> 0x10C, the description
  stays; mode 4 (slots 43..52) "Remove objective?" (Yes). Remove (LAB_10232970): Vana'Bout -> the hold prompt 0xc
  0x20d (not done); a count above 0 -> 0xc 0x74 "Your progress will be reset ..." (FUN_10210f10, default No; ours on the
  log *(inf)*); else 0x10D. Bodies {u32 n}. Each send restarts a 30-frame cooldown (DAT_10668edc, also on describe and
  every answer; ours 1 s *(inf: 30 fps)*) and a description goes back to the list (not after 0x10C).
- Battle messages: grammar kinds 0x39 / 0x40 / 0x41 (FUN_100be760) name an objective, id + 0xe000 from the index,
  num or work (704 "You have undertaken \"%s\"."). Since done: kinds 0x36 / 0x45 (706: a key item through FUN_10153ff0, the
  key item store, with its article, in `1e 03`), as the event text does (battle.rs, Ctx.keys).
- Live (Lnxcsfix): the root shows Tutorial and Other; Tutorial -> Basics -> First Step Forward (the bubble, 0/1);
  Set -> 0x10C, LSB's line; Current 1/30 with the green row; Remove (default No) -> Yes -> 0x10D, "No current
  objectives." 0/30.
- "New Challenge" (2026-10-25): the 0x111 handler (0x100990e0, asm only) reads slot 63's id (FUN_100990c0, & 0xfff); one
  that is non-zero and differs from the last seen (u16 DAT_10487eec) sets DAT_104807ec bit 3 (FUN_10087180(1)); the
  id is stored either way. FUN_10093a90 at every zone load clears bit 3, but DAT_10487eec only while the login flag
  (*(PTR_DAT_103601bc + 0x10), game state 5) is set *(inf: once per login)*. Each frame FUN_10087230 (from
  FUN_10096640: zone in, field state) with our model in (+0x120 bit 9) and no event (FUN_10087070(0xff),
  DAT_10487e48) runs file 0xaf0 + 0x396 (table 0x1035b53c by language: ja / en 0x396, fr 0x397, de 0x398) `main` on
  us via FUN_100a9700, no text, and clears the bit. File 3718: jigen_en `newe` (the lettering), `gp` / `glw1`; 330
  ticks, op 0x60 "0046" (se000046, the jingle), op 0x0e feedback blur 0.97. Message 705 ("You have undertaken the
  limited-time ... challenge") does not trigger it. Ours: World roe_timed / new_challenge, roe::timed_seen /
  new_challenge.
- LSB assigns the limited-time record (0x111 slot 63 and message 705, AddActiveTimedRecord) only at a character load
  (login and every zone change, once First Step Forward is done) and on its 4-hour cycle, not when First Step Forward
  completes as retail does: there "New Challenge" follows the memorandoll scene at once (user's retail video).

From the research notes:
- The store (FUN_1015b9e0): a 100-slot LRU; a miss reads the 0x1400 bytes async and returns 0 until loaded (callers
  retry next frame). Ranges (table 0x10372150): e000..eff7 code 0x30 (ja / en / de / fr 55552 / 55672 / 55792 /
  56212), f200..f5ff code 0x31 (55553 / 55673 / 55793 / 56213), f620..f62f code 0x33, the guide pages (55558 / 55678 /
  55798 / 56218; "menu    guide01", id + 0xf620). de / fr read the en file when DAT_10456a28 +0x18 is negative.
- Objective record +4 u32 the date added (yyyymmdd; 0 unused), not read by the lists. en strings are six fields [name,
  0, name, '' or '.', description, page 2]; unused records read ".".
- Root 0xf200's children: Tutorial 0xf210, Combat (Wide Area) 0xf211, Combat (Region) 0xf212, Fishing 0xf213, Crafting
  0xf214, Harvesting 0xf215, Content 0xf216, Achievements 0xf217, Vana'versary 0xf219 (each done(1)), Unity 0xf218
  (done(5)), Other 0xf21b. The en files use condition types 1, 4, 6 (byte 0 the Shared A..F day, byte 1 the leader
  week 0..3) and 7 only; 81 named objectives sit outside the tree.
- 0x111 slots: 0..29 taken, 30..41 counted only in mode 2's total (they would leave empty rows; LSB never sets them),
  42 special (inf: a second limited-time slot), 43..62 Vana'Bout, 63 the timed record. "Current %d/%d" = taken 0..29 +
  (63) + (42). Predicates compare n = (id + 0x2000) & 0xffff with Id & 0xfff; active, progress and claimable need
  0x111, completed and done for good the whole 0x112.
- quest01 (DAT_10668ed0): +0x74 the current category record, +0x78 / +0x7a next / previous sibling, +0x7c u16[5]
  the stack, +0x86 u8[5] saved cursors, +0x8b depth, +0x8c the described id, +0x8e / +0x8f modes 2 / 4 built, +0x90
  the page. Siblings (FUN_102305e0, each draw): none when the parent has fewer than 2 children. The arrows
  (children 9 / 10) take state 5 unless both siblings exist (no kind-4 sprite; ours dims kind 0 at 0x30808080,
  inf); Enter on them = Left / Right.
- Vana'Bout's remove (n in 43..52): the prompt becomes 0xc 0x20d "Deselecting the objective will clear your progress.
  Select and hold Yes to proceed." (FUN_10210f10 with "menu    holdtime", a 150 countdown); unreachable on LSB.
- quest01's draw keeps four empty-list texts by mode (9 0x63, 9 0x64, 0xc 0x72, 0xc 0x87).
- LSB: c2s 0x10C is refused in an event, for a timed record, or for one done and not repeatable; a record it does not
  implement (1085 do) gets "The record #N is not implemented at this time." from "RoE System"; a full log gets
  nothing.

## The block list (blacklist): its readers and /blacklist add / delete (2026-10-25)

- FUN_100e0a50 (1 listed, 2 the list not in yet and asking, c2s 0x03C at most every 60 s; names by their leading
  letters) is read by: s2c 0x017 (LAB_100e37a0 at 0x100e38ed: the line goes when listed, but kind 0x19 and GM lines);
  /tell (FUN_100785a0: group 7 0xb3, nothing sent); the trade on a player (FUN_1013fd30: 7 0xb3); /prcmd and party
  requests (done before); FUN_100a1a00 (below); and FUN_100f8d30 / the asm-only code at 0x100f8f10 / 0x100f9026, packets
  0xa1 / 0xa2 of another session (DAT_104dfd98's) *(not traced: not the map server's)*.
- FUN_100a1a00(name, message, kind): not for our name; kind 0 (s2c 0x009 from a PC, FUN_100a1ab0) only for
  messages 0x59 / 0x5a / 0x64..0x67, kinds 1 (s2c 0x029 / 0x02D, asm 0x1009eaa7 / 0x1009ec45) and 2 (s2c 0x05A
  emotes, FUN_100a0660) always; dropped when FUN_100e0a50 is not 0, so also while the list is not in. The name is
  FUN_100a1770's: party and alliance first, then the actor table, else empty. Ours: partyreq::sender_blocked; for
  0x029 / 0x02D only the printed line goes *(inf: the level-up effect of the same handler still runs)*.
- /blacklist (FUN_1007c6c0): "add Name" / "delete Name" (exact words) look the name up with the search server
  (FUN_1007c740, the name capitalised); not found: group 9 0x75 "Failed to add to blacklist." / 0x77; found: c2s
  0x03D {u32 ID, Name[16], i8 Mode 0 / 1} (FUN_100e0bc0). LSB resolves the name itself and answers s2c 0x042 {ID,
  Name[16]} @4, Mode @0x18 (0 added, 1 removed, 2 failed): ours adds / removes the name and prints 9 0x74 / 0x76, or
  0x75 / 0x77 by the edit asked *(inf: the list update on 0x042)*. Fewer words open "menu    blklist": not done.
- Live (Lnxcsfix): `/blacklist add Nobodyhere` printed "Failed to add to blacklist."; `add Perrin` (a bot online)
  "Added to blacklist.", `delete Perrin` "Removed from blacklist." (char_blacklist empty again).

## Alter Ego Points (2026-10-25)

- statcom2 row 13 (enabled once main level > 98 with key item 0xd21 cipher bracelet): "menu    fp_cat  " (the
  categories of file 98 with an id and a first attribute: HP/MP, Attributes, Skills), "menu    fp_info " (s2c 0x08E's
  points "%d/1000" right at (x1 - 8, y0 + 0x14), blue above 999) and bluehelp (names / descriptions from language
  slot 0x20 at [2 id] / [2 id + 1] for categories and attributes alike); Enter opens "menu    fp_cat2 " (the
  category's attribute ids, max from file 97 byte 3). fp_cat is in fp_cat2's window group: suspended (not drawn)
  while fp_cat2 is up.
- FUN_1014bdb0's row cells take value + 1 (0 = no value): the level shown is upgrades[e], the max max, the cost
  costs[e] (LSB's zero costs show "NEXT 0 P"). Grey with no cost outside the Mog
  House (or before 0x08E); maxed: the level blue, no cost; unaffordable (costs[e] > points): the cost grey.
- Enter on an attribute: outside the Mog House group 7 0xb2 + SE 0004; affordable: group 10 0x7b with (name,
  costs[e]) through merityn, Yes sends c2s 0x0C1 {u16 e}. Opening without 0x08E sends c2s 0x0C2 (LSB: no handler).
  s2c 0x08E: u16 points @4, u8 upgrades[32] @8, u16 costs[32] @0x28.
- Ours: client/aepoints.rs, dat/merits.rs AeTables. Live (Lnxcsfix at 99 with the cipher bracelet, both undone):
  0/1000, the three categories, Max HP / Max MP and STR..CHR at 0/60, grey in Southern San d'Oria. Not tried: a raise
  in the Mog House (LSB does not apply it).

From the research notes:
- Records: file 98 (categories) 8 x 0x24: u16 @0 k, u16[16] @4 entry ids (1 HP/MP {8, 9}, 2 Attributes {10..16}, 3
  Skills {17, 18}); file 97 (attributes) 128 x 4: u8 @0 k, @3 max (60). s2c 0x08E (FUN_100e5140) -> session +0x2d614
  (points, upgrades) / +0x2d638 (costs), the +0x2d678 callback (fp_cat2 rebuilds), +0x40db5 bit 4.
- fp_cat: 10 visible, row step 0x11 from (0, 4) while the layout's children are 16 apart (the rows drift 1 px a row
  from the hand, as coded); Left / Right page only with Ctrl / Alt. fp_cat2: rows from (0, 0x11) under frames 208's
  header band. A raise is asked only while DAT_1057844d == 0.
- LSB: 0x08E at every zone-in and after 0x0C1, points from char_points, upgrades and costs always 0 (every attribute
  "0/60", "NEXT 0 P" white in the Mog House); 0x0C1 checks the Mog House, the cipher bracelet and level 99, then
  re-sends 0x08E unchanged (the upgrade is not implemented in LSB).

## The block list window (2026-10-25)

- Only /blacklist (/blist) with under 3 words opens it (FUN_1007c6c0 -> FUN_101def10; one caller); a second one
  closes and remakes it at the top. "menu    blklist" (frame (16, 48) 366 x 248, 15 rows): the names in list order,
  shape font at (21, 4 + 16 i), 0x80808080; empty: group 7 0x67 "No entries in blacklist." in the game font at (35,
  28), 0x80804040; the windowps 75 band only while it has the focus; no count, no header. client/blklist.rs.
- Keys (the list base, FUN_101f6c70): Up / Down stop at the ends; Left / Right page by 15 with the hand on its screen
  row (at the ends to the first / last row; no modifier needed); Enter opens "menu    blkmain" (nothing on an empty
  list); Escape closes both. blkmain (comwin 0 frame, the windowps 260 Delete button, the Options tab; its layout at
  (384, 48) puts it at the screen's right edge): Enter = FUN_101defc0, c2s 0x03D {ID, Name, Mode 1} at once (no
  prompt, no chat line; the list not in: ask 0x03C and rebuild), blkmain closes; Escape closes it.
- Rows rebuild at open and on every s2c 0x042 (the "changed" byte), top 0; s2c 0x041 never refreshes an open window.
  0x042 now also marks the list loaded, and prints its 9 0x74..0x77 line only for the command's edit (the window's
  Delete clears the pending line). The 0x03C ask is ask_blacklist (60 s from the session's start).
- Fixed: the list now empties at each zone-in (FUN_100e0560 at the session's open); LSB sends 1..11 names in 0x041
  without the reset bit at every game-ok, so ours had appended the same names again in every zone.
- Live (Lnxcsfix, char_blacklist rows for Tuxedo and Lnxtest): /blacklist listed both, Down + Enter opened blkmain
  ("Delete from blacklist."), Enter removed Lnxtest (no line); after !zone 230 the list held Tuxedo once. Rows
  removed afterwards.
- Mouse: hovering a row (not past the count) moves the hand there (SE 0001), a click on the hand row or on Delete is
  Enter, a right click on the window is Escape (live: hover, click, Delete and right click as the keys).
- Not done: the wheel / scroll bar drag, the window groups (blklist group 0x1c suspends gaugewin and the other 0x1c
  lists; blkmain 0x81).

From the research notes:
- Objects: blklist DAT_10663494 (class vtable 0x10338f68, ctor FUN_101dedc0; open FUN_101def10, close FUN_101def70,
  rows FUN_101decc0, frame hook FUN_101deef0, Enter hook +0x5c FUN_101dee40); blkmain's handler DAT_10663498 (vtable
  0x10338f20, select +0x18 FUN_101defc0). Registry: blklist slot 182, layer 2, flags 0x00030000 (0x10000: the cursor
  starts on child 1; 0x20000: showing it closes every 0x40000 window: mcr1pall, mcr2pall, mcr1long, mcr2long,
  cnttime, prvdungp); blkmain slot 183, layer 2, flags 0x00200000 (read only at creation, FUN_101190f0; not traced).
- The window groups (not done): blklist (0x1c) suspends what shares a bit: gaugewin, playermo, money, iteminfo /
  chatctrl and any 0x1c list below it (scresult, msglist, friend, fulllog, the merit / quest / mission / config
  lists); blkmain (0x81) suspends subwindo and the 0x81 menu pages below it, not blklist.
- The wheel and the bar (not done): 0x16 / 0x17 = top - / + 1, SE 0001 when it moved, the hand stays on its child (so
  the selection moves with the rows); the bar (`menu    scroll` at (374, 48, 248), only while count > 15): caps 0x16 /
  0x17, track 0x18 / 0x19 (the Left / Right page code), thumb drag 0x1b (top = the bar's top, SE 0001 at each change).
  A left release over the window off any row: SE 0004 (the window manager).
- Bars: blklist focused: title 0xd 0x7e "Blacklist"; help slot 2 is set from the row's +0x4c on every move, 0 for
  every row, so cleared. blkmain: help 0xe 0x251 "Delete from blacklist." (child 1), title 0x7e; 0xe 0x250 "Remove
  registered person from blacklist." is only the frame's fallback.
- The store (G = DAT_104dfd98): 300 slots of 0x1c at G+0x1a6a4 {i16 next, i16 prev, i16 used (-1 free), u32 ID @+8,
  Name @+0xc (15 bytes)}, a doubly linked list (head G+0x1a6a0, tail G+0x1a6a2), appended with no duplicate check;
  with all 300 used an add is dropped (FUN_100e0680 returns 0). State byte G+0x1a698: 0 not loaded, 1 loaded, 2 being
  walked (FUN_100e0c70 / 0cf0), 3 inside the 0x042 handler; changed byte G+0x1a699 (only 0x042 sets it, FUN_100e0a20
  reads and clears it); last ask G+0x1a694 (seconds). The session's open (FUN_100f9eb0) empties the list
  (FUN_100e0560), its close (FUN_100f9e10) sets state 0 (FUN_100e0a00).
- s2c 0x042 (LAB_100e0770): Mode 0 appends, 1 removes by name (the leading letters, up to 16: FUN_100e0800 /
  FUN_100e09a0), other modes nothing; then state 1 and changed 1 whatever came before (the list update inferred in
  "The block list (blacklist): its readers ..."); then the pending callback G+0x1c78c, if any, is called with
  (G+0x1c790, Mode) and both are cleared. Only /blacklist sets one (LAB_1007c8e0 with 0x75 / 0x77); the window's Delete
  passes (0, 0), which also overwrites a command callback still pending.
- FUN_100e0bc0 returns 0 sent, 1 no packet buffer, 2 list not loaded (then it also asks with 0x03C); not 0 rebuilds
  the rows at once.
- c2s 0x03C: 0x1c bytes, zero after the header, only while state != 1 and more than 60 s after the last ask (none in
  the session's first 60 s). c2s 0x03D {u32 ID @4, Name[16] @8, i8 Mode @0x18}; from the window the stored entry's
  20 bytes. s2c 0x041 (FUN_100e0620): List[12] {u32 ID, Name[16]} @4, Stat @0xf4 (bit 0 empty first, bit 1 last
  packet: state 1), Num @0xf5; it never sets the changed byte.
- LSB (0x03D): blocked in events; resolves the name only (the ID is ignored); Mode 2 {0, ""} when the name is
  unknown, already listed (add) or not listed (delete); no size limit (the client keeps 300).

## Linkshell: a real shell, live (2026-10-26)

- Lnxcsfix, !additem 512: link5 "New Linkshell" -> link1 Name Link -> link11 ("Vanatest", red +3) -> OK: c2s 0x0C4
  {1, active 1, name, rgb}; LSB (0x0c4 EquipOrCreate on item 512) registers the shell and turns the item into 513
  with the name, but does not equip it (only an existing shell is equipped), so the row shows white and Enter opens
  link13; Set as No.1 equips it (green row, header name, chat "[1]< Vanatest: Lnxcsfix >").
- /lsmes sets the message ("Hello from the test (2026. Oct. 26 5:39:40)" in the log); /l talks on the shell.
- Link List (link2 row 1): link12 with our row ([WAR22/ ] Mit, rank 1, the holder icon); Enter -> link10 (Tell),
  help 0xe "Send a chat message directly to this member."; Escape back to link12.
- Create Pearl (link2 row 3): a "Linkpearl Vanatest" row appears, grey (another item of the worn group), the header
  icon follows the cursor to the pearl.
- Removed afterwards (char_equip slot 16, the two items, linkshells row 2). Still not seen: To Sack / To Pearl / Kick
  (need a second member), Unequip and switching shells, a broken shell.

## Merit Raise and a job point spent, live (2026-10-26)

- Lnxcsfix in its Mog House at 99 (`!setmerits 5`, `!setjobpoints 20`, `!setcapacitypoints 1234`, Limit Breaker and
  Job Breaker key items): Combat Skills -> Hand-to-Hand Skill -> merit3 Raise -> sortyn Yes -> merityn Yes: c2s
  0x0BE; LSB answers with 0x08C: the row reads 1 / NEXT 2P, Merit Points 4, Combo Total 1 / 152 (char_merit 192 = 1).
- Job Points -> Warrior -> Mighty Strikes Effect -> merityn Yes: c2s 0x0BF; the row reads 1 / 20 NEXT 2P, Job
  Points 19 (char_job_points jptype0 1, spent 1).
- Everything undone afterwards (rows deleted, level 22 and its EXP back, key items removed, the house left). Not
  tried: Lower (merit3 row 2), the mouse on jbpcat's page areas.

## MacroPalette: the mouse (2026-10-26)

client/macroedit.rs (`pointer`, `generic`, `child_under`, `hit`), esmenu.rs, esedit.rs.
- Every window of the chain records its drawn frame and children each frame (`World.mcr_hits`: mcrselop and mcresmn
  are drawn at offsets beside their rows, the palettes at (dx, dy)). On the focused window (the generic handler, as
  elsewhere): the child under the pointer takes the cursor (SE 0001), a click on the cursor's child is Enter, a right
  click on the window Escape *(ours only over it; retail's message 6 takes any right click, FUN_1015def0)*. Typing
  fields take no mouse.
- The palettes: the pointer over the other one moves the focus there at that column *(inf)*. The slot editor: the
  grid and mcrmogc as above (a picked item limits the grid to its slots), the list's rows as the item list (hover
  moves the row, a click on it is Enter), and the pointer over the other of grid and list sends message 8 (as the
  Equipment screen, FUN_10132c30).
- The main menu's mouse ran under the chain (the walk only hides it): a click on mcrmenu's Edit Macro also picked
  the main menu row beneath (Missions). It now waits for `gu.want` of the menu window, as its drawing does.
- Live (Lnxcsfix): mcrmenu hover and click, the book list, Options and its right-click close, Edit Equip. Set, a row's
  menu, Edit, the grid (Head), the filtered list, Keep same piece. by click, the swap to the list, the right-click
  close back to the set list.

## Status sub-windows: the mouse (2026-10-26)

- jobpoints.rs, aepoints.rs, unity.rs `pointer` (winhits.rs): the focused list as the generic window (merit2ca / jbpcat,
  fp_cat / fp_cat2, ut_menu, quest01's ranking rows); Unity's quest00 rows are code-drawn, so their plates (quest 0,
  320 x 18 at (39, row y)) are recorded as its children.
- Scroll bars: Owner::Points takes the mouse and the wheel for meritcat, merit2ca, jbpcat, fp_cat, fp_cat2 (FUN_101f6c70
  rows: a notch moves the top and keeps the hand's screen row) and Unity's ranking (the paged list, as its Ctrl / Alt
  keys: top and cursor move together).
- statcom2's mouse gate is taken before its sub-windows' handlers run: a right click closing merit1 / ut_menu (both
  drawn over statcom2) had also reached statcom2 the same frame and closed Status.
- Live (Lnxcsfix, raised to 99 for the test and restored): Job Points (hover, wheel, click Warrior -> jbpcat, right
  clicks back), Merit Points (Categories, wheel), Unity (ut_menu, the chooser's plates, the ranking's hover and wheel,
  right clicks back). Alter Ego Points stayed a disabled row (not tried).

## Search results and the Link List: the mouse (2026-10-26)

- search.rs `pointer` (winhits.rs): scresult's code-drawn rows (16 apart from (0, 4), the header first) as its
  children, scoption as the generic window; the results already had their bar (Owner::Search).
- linklist.rs `pointer`: link12's rows (18 apart from (3, 3)) and the member windows link7..10; link12's bar and the
  wheel under Owner::Linkshell (FUN_101f6c70 rows).
- Live (Lnxcsfix, /sea all, 37 people): hover a row, the wheel (3 notches, the hand kept on its screen row), a click
  (scoption), an option hovered, right clicks out. The Link List not tried live (Lnxcsfix has no linkshell now).

## Region Info, the chat mode window, the Help Desk, /check: the mouse (2026-10-26)

- region.rs `pointer` (winhits.rs): the region menu as the generic window; on a map a right click is its Escape
  (FUN_101e8b10's fade out; message 6 takes any right click).
- chatctrl.rs: the generic window (rows 1..7).
- helpdesk.rs: faqsub's code-drawn entries as the generic window's children (each row from its marker at x - 16, its
  lines, clipped to the view); faqmain (the GM call form) only the right click (its Escape).
- inspect.rs: the generic window over the 16 slots and View Wares (the column kept for the keys' View Wares return).
- Live (Lnxcsfix): Region Info hover / click Conquest (the map), right click (the map fades out), right click (the
  main menu back); /helpdesk hover Mentor Search, click Config, right clicks back and out; the action menu's Chat
  (Right) window hover Party, right click; /check on bot Doran (after !goto), hover the ring slot, right click.

## The Adventuring Primer (2026-10-26)

- /guide and /primer (0xa0 / 0xa1, FUN_1007fcb0, flags 0x51 through the state gate) and the Help Desk's row 1
  (FUN_10212aa0: SE 0002) open "menu    guide00" (FUN_10233b80; nothing while open). Its open hook closes the main menu
  / social page beside it and reopens it at close (+0x64 / +0x65).
- guide00: the categories are the contiguous run of records 0xf620.. with topics, at most 8 (FUN_10234010); this
  install has six (Basics 56 topics, Growing Your Character 7, Story Content 14, Early 4, Intermediate 11, Advanced
  11). Rows (LAB_10233dc0): framesus 35 at (4, 5), the name at (16, 0), 0x80803040 on the cursor; built at the 10th
  retail frame (ours hides the rows until then). Up / Down wrap, Right / Left the last / first row, Enter guide01,
  Escape closes. No scrolling, no greying. Title slot 1 group 9 0xc5 "Help Desk", no help.
- guide01 (FUN_10234540): the category's topic ids (record u16 count @6, u32 ids @8; Items::guide_pages), 8 rows at
  pitch 25, the category's name at (60, 10), the bar; plain Left / Right the previous / next category with SE 0001
  always (cursor / top 0), with Ctrl / Alt a page of 8; Escape back to guide00 (its cursor kept); the arrows (children 9
  / 10) as Left / Right.
- A topic's pages (FUN_102342c0 -> FUN_101f7ad0): file (number + 0x83b1) x 3 + page (Japanese 0x82e9), 1..3 pages,
  each a finished 1024 x 1024 illustration (text and the "n / 3" counter baked in), shown by the map window in mode 7
  (map.rs Mode::Primer; FUN_101fb1b0: base (-256, -256), zoom W / 512 x config 0x8a / 1000, so 2x by default, the
  scroll and zoom keys live; FUN_101ef990(0, -70)). Enter / a click: SE 0002, then with more pages the next one after
  the fade-out (LAB_101f7b90, wrapping); Escape / a right click: back to guide01 (LAB_101f7b40: its hand and bar back,
  title slot 2 group 9 0xdd). The map's texture key now carries the file id (all pages name their texture
  "cntguidecg_ew_00").
- Busy (FUN_10087070(0): an event, frozen, charmed, fishing) closes guide00 / guide01 and the page with no callback
  (textcmd::busy, shared with the state gate). A zone change drops them.
- Live (Lnxcsfix): /primer (six categories, "Help Desk" in the title bar), Basics, Ctrl+Right (Logging Out ..
  Healing), Right (Growing Your Character), Enter on Movement (page 1 of 3 at 2x), Enter twice (2 / 3, back to 1 / 3
  after 3), Escape (guide01 with the hand on Movement); the mouse: a row click (PCs and NPCs, one page: a click only
  plays SE 0002), a right click back; /helpdesk row 1 (guide00 over the suspended faqsub; Escape back to faqsub).
- *(inf / to compare with retail footage)*: guide00's rows show through guide01's translucent frame (the base draw
  FUN_10221f50 has no "covered" test, unlike quest00); guide01 drawn above the page image (registry layers); the page's
  first view (ours eases from the image's top-left corner).

From the research notes:
- Unchanged from 2019 (2019 FUN_10229360 opens guide00, FUN_10229380 guide01, FUN_101eebb0 = FUN_101f7ad0).
  Registry: guide00 0x10374fb4, holder DAT_10668ed4 (vt 0x1033c720, ctor FUN_10233c00), flags 0x00030002, layer 2,
  group 0x1c (zoom-animated; suspends faqsub, gaugewin, playermo / money); guide01 0x10374fe0, DAT_10668ed8 (vt
  0x1033c788, ctor FUN_102340c0), 0x0001000a (flag 8: no open / close animation), layer 2, group 0 (never in the
  window walk); mapframe 0x10374564, group 0x5e, layer 0 (it suspends guide00 and faqsub, not guide01).
- Records: categories (parser FUN_1015d310): r+0 id, r+4 u16 (1..6, unused), r+6 u16 count, r+8 u32 topic ids (at
  most 64), strings at r+0x108 ([name, 0, ".", ".", desc]; desc unused); topics (FUN_1015d1c0): r+0 id, r+4 number,
  r+5 image count (39 topics have 1, 42 have 2, 22 have 3), strings at r+8 (the description unused). The record sits
  at object +0xb0 (FUN_1015b9e0). 0xf626..0xf62f are empty (count 0, name "."); 0xf628..0xf62f are never read.
- Layouts (file 39542): guide00 frame (16, 48) 366 x 248, windowps 72, no title or help strings, rows 1..8 at (39, 31
  + 27 (k - 1)) 320 x 18 ("menu    quest" 0), links wrap. guide01 the same frame, rows at (39, 40 + 25 (k - 1)),
  links clamp, child 9 at (9, 11) 18 x 9 ("menu    frames" 25, the left arrow), child 10 at (343, 11) (frames 26);
  both arrows have links 255 (no cursor stop). The row colours (FUN_102225f0, table 0x103860fc): 0x80808080 /
  0x80404040 / 0x80803040 / 0x80804020.
- guide00's open hook FUN_10233c50 closes menuwind / socialme when open (+0x64 / +0x65) and clears help slot 2; its
  close FUN_10233e90 reopens them (a fresh open of the social page). Escape (FUN_10234080) clears faqsub's help slot
  2 and title slot 2. Event start (bit 0x800): guide00 FUN_10233ed0 / guide01 FUN_102344c0 set a flag and the next
  frame closes them; the map in mode 7 closes too (FUN_101fa8e0, bits 0x820). Busy: the map's FUN_101fa900 closes in
  mode 7 and clears its close callback (window +0x7c), so nothing comes back.
- guide00 keys (FUN_10233e30; the paged base FUN_10222150 with total = visible = n): Down / Up wrap on a fresh press,
  but a held auto-repeat stops at the end (FUN_10222110's memory +0x60); Right / Left go to the last / first row; no
  0xa8 test. Enter during the first 10 frames reaches FUN_10233ba0 with the default cursor child 1, so it opens Basics
  *(inferred)*.
- guide01 keys (FUN_10234370): plain Right / Left SE 0001 always, then FUN_10233f90 / FUN_10233fd0 (k + 1 / k - 1
  wrapping, skipping empty slots) and a rebuild even when k' == k; Ctrl / Alt (0xa8, FUN_10123a70(0x3e, 0xa8, 4, -1))
  a page of 8 with SE 0001 when the cursor changed; Enter on children 9 / 10 sends Left / Right (0xa8 tested again,
  so a Ctrl-click pages); hovering an arrow (msg 9) sets list bit 1 (the hand hides, list messages ignored) until a row
  is hovered. Escape (FUN_10234230(1)) gives guide00 its hand and bar back (FUN_10221c70 / FUN_10221c60).
- Mode 7 (FUN_101f9a50(-100, 0, 7, ...)): the gate FUN_101f9a20(7) needs no map image up and FUN_10087650 *(inferred:
  "key items arrived")*; no record lookup (+0xfc = -1), no lift refusal, no place name, points, markers or player
  arrow; +0x14 |= 3 (scroll and zoom keys); zoom min = fit = W / 512, max 4 fit; the view is not reset (the last map
  session's, clamped). The close FUN_101fa420 writes config 0x8a = zoom x 1000 / fit, so the primer's zoom carries to
  the next page and to /map. Enter is also every left-button release (0x8b mode 5, FUN_101fa900); with one image
  Enter only plays 0002. The rest is mode 0's update FUN_101ef0a0 (zoom 0xa4 / 0xa5, reset 0x7d, axes 0x79 / 0x7a,
  the left-drag); no wheel zoom.
- Bars: guide00 / guide01 focused: title slot 1 9 0xc5; slot 2 faqsub's 9 0xdd from the Help Desk, empty from
  /primer; help slots empty. A page up: title slot 2 cleared (FUN_102342c0; mapframe's close FUN_101ee580 again). Back
  from a page: slot 2 9 0xdd (LAB_101f7b40). guide00 closed: slot 2 cleared by FUN_10234080 *(inferred: faqsub sets it
  again only in its open hook)*.
- Open: whether the 8 empty row bars show for the first 10 frames *(inferred: yes, about 1/3 s)*; whether a drag's
  release also flips the page; /primer while it is already up (re-raise or nothing); whether a guide01 arrow click
  plays the generic 0002 as well as 0001.

## arealist modes 1 / 2: the event's area pick (op 0xcc 0x10 / 0x11) (2026-10-26)

- Op 0xcc 0x10 {val@2 tier, val@4 flat} (FUN_1020f1d0): mode 2 if val@4 else 1, the pick flag +0x6d set, +0x70 = tier;
  rows: no top rows, zones that pass the usual filter and are in the level table (DAT_1033b430) with tier <= the
  entry's, mode 2 only those with a max level; mode 1 follows the by-region view (Num+ flips it), mode 2 is flat;
  column 1 "Lv%2d~" (min) / "~Lv%2d" (max). No rows: nothing opens (the pick keeps its value *(inf)*).
- Enter on a zone: +0x6e = the zone, arealist and scsibori close, 0002, no search. Escape folds a region, else closes
  with +0x6e = -1 (set at open). The event start broadcast (0x800) closes arealist unless it is this picker.
- Op 0xcc 0x11 {set@2}: while +0x6d, wait; then FUN_100af310(2, +0x6e) and pc += 4.
- Ours: arealist::Mode::Event, open_event (World.arealist_req from the host, opened with the frame's GameUi),
  World.area_pick, Host::area_pick in the VM; the picker takes the keys ahead of the event.
- LSB uses it: the Feretory's Odyssean Passage (event 5, LSB monstrosity/passage.lua: "Stalk prey as a monipulator.").
  Live (Lnxcsfix by !zone 285): the picker by region (Ronfaure [2], Zulkheim [2], Gustaberg, Sarutabaruta), Ronfaure
  folded out to West / East Ronfaure "Lv 1~"; Escape twice gave -1 and the event went back to its menu, Quit ended it.
  Lnxcsfix's DB rows were restored afterwards (LSB makes her MON there).
- Seen there: the Feretory turns the player into a monster (MON job, the Monstrosity look); since 2026-10-26 drawn
  ("Monstrosity, part 1").

## faqmain and the comment editor: the mouse (2026-10-26)

- faqmain's handler (FUN_1021a240) takes no row clicks: its rows are drawn by code, not children. Its mouse messages
  are the bar's and the wheel's: 0x16 / 0x17 (the caps, the wheel) scroll 15 px, 0x18 / 0x19 (the track) 150 px,
  0x1b (the thumb) sets the offset (FUN_102180b0 / FUN_10218110); message 9 sets a hover flag (+0x4a); a right click is
  message 6. Ours: scrollbar Owner::Faq (faqmain::bar), the bar site while no field is open.
- The comment editor ("menu    comment", FUN_101dde60: messages 1..6, 8, 0xc, 0x11, 0x12) has no children and no bar:
  the mouse reaches it only as the right click, message 6 = Escape (commit, close, send when changed). Ours:
  seacom::right_click; the results window's pointer waits while the editor is open.

## The Linkshell Concierge (event 6100, s2c 0x048, link5 mode 1, lscswin) (2026-10-26)

- s2c 0x048 (0x100a0180), one form: per entry k (0..3) index @4+k: 0xfe clears the 16-slot table (FUN_10093b50, the
  entries before it in the packet too), a signed 0..15 fills slot b = {u16 @8+2k the row's item (its icon; 0 = no
  row), the 24 extdata bytes @0x10+0x18k, u32 attrs @0x70+4k}, anything else (LSB's 0xff) is skipped. LSB's "header"
  (FE FE FE FE) is only the clear. The zone load clears the table (FUN_10093720).
- Attrs: bits 1 / 2 / 5 language J / E / Other (FUN_101e3650: the lowest of bits 1..5), 6..9 members wanted, 14..15
  active tier, 16..31 characteristics.
- Op 0x71 sub 0x40 (FUN_100b8430): busy, the pick cleared, link5 opens in mode 1 (FUN_101e4470) with link6 mode 1
  (group 9 0x119 + val@2, "Linkshells Seeking Members", the Linkshell's icon) and lscswin; sub 0x41 waits while busy,
  then set@2 / @4 / @6 = slot index, GroupId, attrs (0 = cancelled).
- link5 mode 1: the header row (windowps 718 at the row's x - 3), then the slots with an item, by the filter; cells
  {0, 18, 280, 320, 350}: keytops3 0x219 and the item at half scale in the shell's colour, the name fitted (green for
  our linkshell 1's group), "J" / "E" / "?", the members wanted. Enter on the header SE 0002 only; on a shell: the pick,
  the windows close; Escape: cancel. Num+ (and the pointer over lscswin) hands the focus to lscswin (SE 0013): its ring
  of View All / Japanese / English / Other sets the filter 0 / 1 / 2 / 5 and gives the focus back.
- `7f 81 n`: slot num[n]'s shell name (its extdata Flag set).
- Ours: client/concierge.rs (World.concierge slots, concierge_ui, concierge_pick), the VM's op 0x71 0x40 / 0x41 with
  Host::concierge_pick, Ctx.concierge names; the list takes the keys ahead of the event; a right click is the focused
  window's Escape.
- Live (Lnxcsfix at the Bastok Mines concierge, seeded linkshell_concierge rows, removed after): the list with three
  shells and their tints, J / E / ?, the wanted counts; Num+ to lscswin, English filtered to one row; the pick printed
  "PenguinPals, correct?" and "Information for PenguinPals:" with LSB's language / wanted / active rows and the date;
  Back reopened the list (filter reset); hover moved the cursor and handed the focus to lscswin; Escape cancelled to the
  main menu.
- LSB issues to report (not ours to change): the posted date shows 9 hours early (LSB counts from 2002-01-01 00:00
  UTC, the client adds 0x3c307d70 = 2002-01-01 00:00 JST); shell names are letters only (LSB encodes a space as code 0,
  which shows as a backtick in retail too).

From the research notes:
- 0x048 handler registered at 0x10094571; slot = DAT_10488b08 + b x 0x20: +0 u16 item, +4..+0x1b the 24 extdata bytes
  (`u32 GroupId; u16 GroupKey; u16 Color (R, G, B, A nibbles, low first); u8 Flag; u8 Name[15]`), +0x1c attrs; +2..+3
  never written. FUN_10087cb0(n) = &slot n (n < 16), FUN_10087cd0(p) its index or -1, FUN_10087d10 copies the
  extdata. No size or state check; the list rebuilds its rows every frame. Attrs bit 0 (LSB "Active") is never read;
  bits 3 / 4 would show " ". No new c2s packet: every answer is c2s 0x05B.
- Event 6100 (zones 231 / 234 / 239, the same code; message ids below are zone 231's): start params (LSB
  `startEvent(6100, 0, gil, 0, 0, 0, caps, #rows, ls1GroupId)`): L0 the list title index, L1 gil, L5 = Z7 bit 0
  (debug: option 4 and a 4-number line), L8 = Z7 bit 1 (registration allowed: LSB after 45 days of character age), L6
  shell count, L7 our LS1 GroupId. Main menu 19291: 0 Nothing (end 0x40000000), 1 recruiting linkshells, 2 hand out
  linkpearls, 3 Tell me more, 4 the linkshell window (debug).
- Server ops (c2s 0x05B mode 1, option = op | payload << 8, each answered by 0x052): 0 (0x048 x 5); 5 / 6 the picked
  GroupId low / high 16 bits; 15 (0x05C: Z2 time zone 0..1 / days 2..9 / times 10..29, Z3 the posted date, Z9 1 =
  error); 7 receive a pearl (0x05C Z9 0 given, 1 refused + "one per day"); 10 (debug, ignored by LSB); 11 language
  8..9, members 10..13, active 14..15; 12 characteristics 8..23; 13 time zone 8..9, days 10..17; 14 times 8..27 (4 x
  5 bits: weekday start, stop, weekend start, stop; 0 none, 1..24 = 12 a.m. + h - 1). End option (Z1 bits 0..1): 1
  register, 2 pearl received, 3 delist.
- Show list: op 0; no shells -> 19301. `71 40` opens the list, `71 41 L30, L31, L33` = slot, GroupId, attrs; L31 0 =
  cancelled. 19321 "{7f81 num1}, correct?", ops 5 / 6 / 15; L43 language from attrs bits 1 / 2 / 5, L44 bits 6..9,
  L45 14..15, L42 16..31. Choice 19350 "Information for ...": rows 0..8 info, 9 characteristics (read-only choice
  19341 masked by L42), 10 the date, 11 Receive linkpearl / 12 Delist (L31 == L7: our LS1 shell -> Delist shown,
  Receive hidden), 13 Back. Hand out pearls: 45 days (19316), LS1 must be a shell or sack (19308), 500 gil (6610),
  then plain choices for language, members (1..10), active members, days, times (x 4), time zone, characteristics,
  and a review (11 Post -> ops 11..14, Z1 = 1). All plain choices: no window.
- Op 0x71 (FUN_100b7e10): sub 0x40 (4 bytes) sets DAT_10489940 = 1 (busy) and clears DAT_10489934 / 38 / 3c, then
  link5 FUN_101e4470(1, LAB_100b8460, val@2) (ECX DAT_10663520); sub 0x41 (8 bytes) waits while busy. LAB_100b8460
  stores (index, GroupId, slot +0x1c) only when the slot's GroupId != 0 and always clears busy; the close hook's (0,
  0) call only clears busy.
- link5 mode 1 (DAT_10663520): FUN_101e4570 first closes link5, link6, link1..4 and link13; cursor windowps 75, 10
  visible rows of 0x12, inset (3, 3), cb at +0x6c, filter +0x78; then lscswin, the rows, link6 FUN_101e5b50(1, n), link5
  last. Registry: link5 0x30000 (0x10000 opens on child 1, the header), group 0; lscswin 0x80002, group 1. Layout
  (16, 106) 366 x 190, frame windowps 721, title 0xd 0x47, help 0xe 0x126, children 1..10 at (0, 5 + 18k) 356 x 16.
  Rows: header windowps 718 (358 x 16); the icon tint 0x80000000 | (R x 13 + 0x38) << 16 | (G x 13 + 0x38) << 8 | (B
  x 13 + 0x38) (FUN_101f4bb0 case 0x44); the name (FUN_101c8fb0, 20 chars) fitted to the column - 8 (FUN_101ca250),
  0x80509050 for our LS1's group (FUN_100e9730(.., 1)); the language letters FUN_101e36b0; row help 0xe 0. Enter
  FUN_101e48c0 -> FUN_101e4690; Escape -> FUN_101e4380 (cb(0, 0), lscswin closed); Num+ FUN_101e4440 (SE 0013 by
  FUN_10037e90); the pointer over lscswin (FUN_101e4610 with pointer mode 2, FUN_10118c10 *(inferred)*) sends Num+.
  Event 0x800 (FUN_101e43f0) closes link5 only in mode 0: the concierge list survives an event start.
- lscswin (DAT_10663554, vtable 0x10339530, ctor FUN_101e48f0): (384, 48) 112 x 93 anchored right, frame windowps
  714, help 0xe 0x374; children 88 x 16 at (16, 22 / 38 / 54 / 70): windowps 715 View All, 92 Japanese, 93 English,
  574 Other, a ring of links. Open FUN_101e4950 (cursor child 1); its draw FUN_101e4970 marks nothing, so the active
  filter is not shown; select FUN_101e49e0 (jump table 0x101e49cc); no sounds; closed only with link5.
- link6 mode 1 (DAT_1066352c, draw FUN_101e5b20 -> FUN_101e5a80): (16, 48) 366 x 56, frames 3; text group 9 0x119 + n
  at (x + 0x40, y + 0x14), item 0x200's icon at (x + 10, y + 0xc). n = val@2 (LSB 0): 0x119 "Linkshells Seeking
  Members"; 0x11a..0x11e other titles (no use seen).
- `7f 81 n` (FUN_100c1650 asm 0x100c2164 -> FUN_100bda90 -> FUN_101cbac0(slot + 4)): the decoded name, no colour; a
  missing slot (n >= 16, Flag 0) makes the expander return 0 (asm 0x100c298c) *(inferred: the line never shows)*.
- Not traced: what a focus change between link5 and lscswin does beyond FUN_1015db80; whether anything closes the
  list when the server cancels the event (0x052 mode 2; link5 has no hook for it, LSB never does it).

## GM prompts: "menu    gmtell" (2026-10-28)

- s2c 0x017 Kind 0x0c (LAB_100e37a0: byte table 0x100e3de8 -> jump table 0x100e3da0 entry 8, 0x100e3cb7; any sender
  past the block list, GM flag or not) draws no line: FUN_100a40a0 queues the sender (24 bytes) and the text (0x100;
  the packet's text is cut at 150 as every 0x017) in 4 slots of 0x140 at DAT_10485a78. In an event (DAT_10487e48, set
  at an event's start, cleared at the zone load) it answers group 9 0x82 at once; with every slot taken 0x83.
- FUN_100a3d00 (each frame, FUN_10096640 after the K.O. machine): in an event any flagged slot is cancelled with 0x84
  and the window closes; else with no window the lowest flagged slot opens (FUN_100a3f10), else the window's result
  (+0x548, FUN_1014e1c0) is polled: 0xff / negative 0x85, an answer id 0x86. The zone load clears the slots
  (FUN_10093720 -> FUN_100a3cd0).
- FUN_100a3f10: the text split by FUN_100a3fe0 (a word is a quoted run to its closing quote, else up to a space or
  tab; the blanks after it skipped): the first word the question (FUN_1014df50), up to 8 more the answers
  (FUN_1014df90, ids 1..8). No question or no answer: the slot goes with no tell.
- The answers (FUN_100e3570: c2s 0x0B6 to the sender, Kind 3, no log echo; a first lower-case letter capitalised in
  some languages): 0x82 "Currently in an event. This GMTELL was invalidated.", 0x83 "Currently four GMTELL's have
  been received. ...", 0x84 / 0x85 "GMTELL(%s): Question(%s): Result (Canceled due to event activation.)" /
  "(Canceled.)", 0x86 "GMTELL(%s): Question(%s): Result (%s)"; the first %s is the player's shown name
  (FUN_100a3ea0: actor +0x210 ? +0x214 : +0x7c).
- The window: the query's class (FUN_1014dd30, 0x54c; vtable 0x103352c8 vs the query's 0x10335280), the same layout
  (16, 208, 366x88, rows 1..3), registry flags 0x11012 (stacked on the log). Only the key handler differs
  (FUN_1014e550): Down / Up one answer without wrap or pages, the view inside 3 rows, SE 0001 when it moved; Enter the
  cursor's answer; Escape always cancels (0xff, SE 0003). No wheel, bar or row messages.
- LSB (luautils SetCustomMenuContext / HandleCustomMenu) sends `"title""opt1"...` from "_CUSTOM_MENU" (!menu, !quest,
  !mission, !afkcheck, !minigame) and reads the answer from the tell's "Result (" text. Seen live 2026-10-28 (Lnxcsfix,
  both UIs: a pick and a cancel).
- Ours (client/gmtell.rs): an event answers every waiting prompt once with 0x84 (retail repeats the open slot's tell
  each frame while another slot waits, the window already gone); the mouse moves the cursor and a click picks, as in
  the query *(inf: retail's handler takes no row messages)*. The modern UI shows it as a "gm prompt" panel.

## Automaton customization: automato, statpup, pupsibor (2026-10-28)

Ours client/pupset.rs, the modern
view modern/pupset.rs.
- pupequip's Automaton row (FUN_10207670): 0x119 seen and PUP main or sub, else 7 0x57. Opens statpup (16, 48),
  automato (130, 48; cursor remembered), BLU's bluinven / bluehelp fed by the automaton rows, pupsibor on the Element
  row. pupequip stays open under them (registry 0x20000: Num+ does not cycle the log while it or the screen is up).
- automato: head (child 1), frame (5), the 12 attachments row by row (DAT_10385530); the anc_equi box on the cursor
  cell (as the Equipment grid), item icons at (-1, -1) under it; the eight "used/capacity" counts from (39, 148), 60
  apart by e / 3, 14 by e % 3, red 0x80804040 over capacity (capacity = head + frame nibbles + block +0x98 & 0xf).
- Item records 0x2000..0x21ff: ours `resource` is the kind (0 head, 1 frame, 2..9 attachment element + 2), `jobs` the
  element nibbles (Fire, Ice, Wind, Earth, Lightning, Water, Light, Dark).
- The list: heads, frames, Element, (Remove All), attachments (by filter); green = on, orange = picked, grey = does
  not fit (the cursor slot's attachment given back while a slot is picked). Flow A slot first (the list in that
  slot's mode, its item on the top row), flow B item first (automato's cursor held on head / frame, off them for an
  attachment); the slot's attachment again removes it; the same head / frame buzzes.
- c2s 0x102 (FUN_100fcf80 / FUN_100fd100): value @4, block dword 0 @8, the slot byte @0xc + slot (the old byte for a
  removal); Remove All copies the 12 attachments, head and frame 0. One 0x102 a second, the timer shared with BLU's
  (World::ext_job_sent).
- Seen live 2026-10-28 (Lnxcsfix PUP 75 via !changejob, !addallattachments; both UIs): Valoredge head (capacities and
  LSB's stats follow), Strobe in, Strobe out, Mana Booster under the Ice filter, Remove All, Escape back to pupequip
  on Automaton. Not seen: the activated-automaton refusal (7 0xb8; Activate needs an Animator), the mouse.

From the research notes:
- s2c 0x044 PUP block (job 0x12; block +n = packet @(n + 4)): +4 head (item - 0x2000, 1..6), +5 frame (0x20..0x23),
  +6..+0x11 the 12 attachments (item - 0x2100, 0 empty), +0x12 / +0x13 unknown (LSB 0); +0x14..+0x33 owned heads /
  frames (FUN_100fcc50(side, 0x1201, n): bit n = item 0x2000 + n); +0x34..+0x53 owned attachments (0x1202: item 0x2100 +
  n); +0x54 the name (FUN_100fcdc0; 16 bytes, inferred); +0x64 / +0x66 HP / max, +0x68 / +0x6a MP / max; +0x6c + 4i /
  +0x6e + 4i skill / cap (0 melee, 1 ranged, 2 magic; the fourth pair unused); +0x7c + 4i u16 / +0x7e + 4i i16 STR..CHR
  / bonus (LSB: bonuses only while the automaton is out); +0x98 i8 the elemental capacity bonus. FUN_100fcdd0: the first
  block (main, then sub) with job 0x12, which statpup reads. LSB also sends it on attachment unlocks, skill-ups and
  every tick the deployed automaton's update mask is set, so statpup follows the live pet.
- Item records (file 77 en; parser FUN_1015c380): +0x14f4 -> kind, +0x14dc -> the nibbles, +0x14d4 -> slots (1 head, 2
  frame, 3 attachment), +0x14d0 -> level (0). Heads 0x2001..0x2006, frames 0x2020..0x2023, attachments by element from
  0x2101 in steps of 0x20. Head / frame nibbles add capacity (Harlequin Head 0x00222222, Frame 0x33333333, Valoredge
  Head 0x02023203); an attachment's are its cost (Strobe 0x01, Mana Booster 0x20, Mana Tank IV 0x50000000).
- Objects: automato DAT_1066442c (vtable 0x1033b248: init FUN_10207920, close FUN_10207930, draw FUN_10207d10, messages
  FUN_10207e80, frame FUN_10207a40), statpup DAT_10664430 (draw FUN_10208120), pupsibor DAT_10664434 (FUN_102084c0), the
  list source DAT_10664438 (vtable 0x1033b28c: open FUN_10208cc0, rows FUN_10208b60, update FUN_10208f00, messages
  FUN_10209000). The open sets the list's title to group 0xd 0x14 "Equipment". The layout "menu    pupinven" exists in
  39542 but nothing opens it.
- Layouts (registry flags / layer / group): statpup 16,48 112x190 windowps 591 (0x200001 / 2 / 0x1c); automato 130,48
  182x190 framesus 125 (0x20002 / 2 / 0); bluinven 314,48 (0x2 / 2 / 0x81); bluehelp 130,240 (0x3 / 3 / 0); pupsibor
  440,48 56x140, rows 1..8 at (21, 5 + 16k) 32x15, framesus 134 (0 / 2 / 0). automato children: head 1 (24,7), frame 5
  (58,7), attachments at x 24 / 58 / 92 / 126, y 45 / 79 / 113; help 0xe 0x286 / 0x287 / 0x288. Links: columns wrap
  vertically (head up -> 4, frame up -> 8), rows wrap horizontally, head and frame left / right go to each other.
- statpup (only with a PUP block whose name is non-empty; fontshp, from the window origin): name at (4, 7) fitted to
  width - 6; HP "%d" right at (0x45, 0x14), "/%d" left at (0x47, 0x14), MP the same at y 0x21; skills right at 0x4d,
  "/%d" caps at 0x4f, y 0x37 / 0x44 / 0x51; STR..CHR "%4d" at (0x32, 0x60 + 13i), then " %d" in 0x80804040 for a
  negative bonus, " +%d" in 0x80408040 for a positive one.
- automato per frame: a picked head locks the cursor on child 1, a frame on child 5 (window +0x61 = 0); an attachment
  moves a cursor on 1 / 5 to child 2. The capacity counts sit at (x0 + 39 + 60 (e / 3), y0 + 148 + 14 (e % 3)): "%d/"
  right-aligned and "%d" left-aligned at that x. Records not yet loaded are skipped that frame.
- bluehelp for an automaton item: header = the singular name (field 2) with its first letter upper-cased; for an
  attachment, from x1 - 100, nibble e copies of the gaiji EF (1F + e) per element, 16 px apart; body the description
  lines at (x0 + 16, y0 + 20 + 16k); no footer.
- List rows: heads / frames in id order with a half-size icon and the name (field 0); the side's current one green
  0x80509050, the picked one orange 0x80804020. Element row framesus 129, help 0xe 0x289; (Remove All) group 9 0xe3 in
  0x80909040. Fits: free[e] = capacity - used, plus the nibbles of the attachment under automato's cursor while a slot
  is picked; every non-zero cost <= free (signed bytes). pupsibor rows keytops3 420..427; Up / Down wrap; Enter on child
  k sets filter k + 1 and closes it; Escape leaves the filter at 0.
- Activated check FUN_101cc400 (only at a flow's first step): our pet (actor +0x1fa) exists and its name (+0x7c, or
  +0x214 when +0x210 != 0) equals the block's name -> group 7 0xb8, SE 0004. Remove All and Element do not check it.
- Keys: flow B's Enter on a slot plays SE 0002 (or 0004) and then SE 0002 again; Escape on automato with only a slot
  picked, or on the list with only an item picked, does nothing; Num+ with a pick: automato SE 0004, the list nothing.
  Mouse (inferred, as BLU and the Equipment grid): hover moves the cursor, a click on it is Enter, the pointer over the
  other window swaps the focus when nothing is picked.
- c2s 0x102 examples: head Valoredge @4 02, @0xc 02; frame Sharpshot @4 22, @0xd 22; Strobe in slot 2 @4 01, @0xe 01;
  removing Scope (0x42) from slot 5 @4 00, @0x11 42. Remove All copies block bytes +6..+0x13 and is sent even when
  everything is empty. Heads and frames are never removed.
- LSB: no reply while an automaton is out; a head / frame change does not re-check attachments (used can exceed
  capacity: red counts); an attachment already in another slot is refused (retail may move it); no message on a refusal.
- Open: whether flow B's double SE 0002 is heard twice and whether automato's per-frame message 8 under the pointer
  repeats SE 0004 while an item is picked; how unfocused automato draws its cursor while a slot is picked; pupsibor's
  starting cursor (FUN_10118870's memory or child 1).

## The Friend List and PlayOnline messages (2026-10-28)

- LSB's xi_profile stands in for PlayOnline (below): TLS 51220, one request per connection (hello {u32 account, the
  login's session hash}, ProfOpenData, ProfOpenAns 0x81, ProfSendReqData {kind 2, command, sub, size}, body;
  ProfRecvAns 0x83 {error, size} + body), and TLS 51240, an IRC-like session (USER, NICK U<scrambled id>, the
  profile-available notice, PING / PONG, notices as polcore base64 of a 0x48-byte header). polcore's checksum, line
  checksum and base64 (alphabet TSG8IncW..., pad T) are in net/profile.rs, checked against vectors derived from
  LSB's codec.
- Ours: net/profile.rs (requests, FriendInfo, MsgHeader, the IRC thread); MapLogin carries the account id and hash.
  client/friends.rs: in game (first zone-in) the IRC sign-on and LoadMyStatus / LoadFriendList / LoadHandleNameList /
  LoadCharacterList; ChangeMyStatus {character found, slot} once signed on and in a zone; /away /online /hide (and
  olstat) as ChangeMyStatus 1 / 0 / 4; status notices update a friend's status (Status - 1) and character, newer ages
  only; the friends' characters from xi_search wire type 1 (ID_LIST, u16 count + u32 ids, 20 a query) every 60 s
  (record and "fresh"); a dropped IRC session comes back after 30 s.
- Mail: at sign-on and on a new-message notice the mailbox (GetFileList O/m/) is downloaded (ReadFile),
  kept in <data>/mail/<account>/unread and deleted on the server (RemoveFile); read messages move to .../read. A
  friend's +0xfc bit 1 (unread mail) from the unread folder. A message's body is ours: title and text as Shift-JIS,
  each ending in NUL *(polcore's format unknown: retail clients' messages will not read right)*. Header Date = unix
  seconds *(inf)*, SenderName = our character.
- Windows (client/friendlist.rs, polmail.rs): commenu child 1 -> flistmai (commenu suspended under it, back on
  Escape); To List -> "menu    friend" (rows FUN_101eb0d0: category 4 block list, 3 pending, 2 status 4, 0 status
  1..3, else 1, by name; bars windowps 324..327 / 343, "[Hidden]" on a folded one; cells at wx + 4 + {0, 18, 138, 175,
  265}: the status icon keytops3 64 / 65 / 66 / 177 or the mail bubble 158, "(Handle)" fitted 106, "menu    contents"
  sprite 0, the character fitted 82, the zone when not ours; band windowps 75; "No friends registered." 7 0x66);
  flmes (Tell / Send Message / View Messages with FUN_101eb880's rules; the handle and its id text over them); olstat
  (marker keytops3 101 under the status in force, anc2s hand; its layout anchors it right); titlehan (our handle and id
  while the list or msglist is up; the id text is polcore's 8 base-36 digits of the nick *(inf: slot 0x1db)*).
  msglist (the windowps 275 header, From / To / type label / FUN_101c8fd0 date, unread only, by Date); a read prints
  "From: %s", "Title: %s", "Message: %s" (0x10385260..48) in mode 0x12 and opens mes2frnd (FWT) or mes1rcv; Reply,
  Accept (the "Friend's Name:" box, 9 0x22), Decline, Ignore Sender (prompt 9 0x1a, default No), Leave Unread, Exit
  (9 0x19). msgline at (16, 410), the chat line's width + 14, 15 / 300 characters; the log gives it its input row.
  One operation at a time (7 0x7a). /friendlist, /befriend (exact name, then FUN_101ffa20; ourselves or not found: 7
  0xa2; listed: 7 0xa1), the search results' Befriend (dim only on ourselves; listed: a plain message).
- Sends: request = StoreFriendList set {first free index, our list name} + WriteFile FWT "Let's be
  friends!" with the character's name, 9 0x14; accept = store + FOK, 9 0x15 (LSB clears both pending flags); decline =
  FNO, 9 0x16; reply / plain = NRM with 9 0x1f / 0x1c titles, 9 0x12 / 0x11; ignore = store set black, 9 0x18; failures
  10 0x2d / 0x6f.
- Modern: flistmai and olstat as menus in the window panel, the list and msglist as people lists with flmes /
  mes1rcv / mes2frnd beside the cursor row, msgline as a line over the chat window.
- Live (lnxtest01 = account 1000, handle "Tuxedo"; bots' accounts 1003+ played by DB rows): the loads, sign-on,
  ChangeMyStatus (in game, Away, Online); the list with Offline / Pending / the block list and the mail bubble; flmes;
  msglist; Accept (LSB cleared pending, FOK in the bot's mailbox), Ignore (block list + FNO), Reply, Decline, Exit;
  /friendlist; /befriend on ourselves (7 0xa2); both UIs. Not seen: a friend online with a character and zone (needs
  a second account signed on), the request flow on a live bot (no bot in game), netstat's mail page.
- netstat (FUN_102014f0 / FUN_10201180): page 0 the mail (windowps 2 "PlayOnline" + envelope, 418 with a system
  message; the unread count at (+0x6c, +0x10), 0x60808080) for 60 ticks (DAT_10385270), page 1 the network for 120
  (DAT_10385272), held on page 1 while nothing is unread; the modern top bar the same with its envelope. Seen live
  in both UIs.
- Done since: netstat's Help Desk reply mark, its second count (never non-zero in this build) and the busy strip bit
  0x10 (MODLOG "netstat: the Help Desk reply mark", "netstat: the second count", "The busy strip's 0x10").
- Not done: deleting / unblocking / reordering (retail has no in-game way: the user's call), Away back to Online at
  login *(inf, below)*.
- Also: the K.O. windows (dead, mp_dead) drawn 8 / 4 px larger (ours, the user's call, as the raise prompt).

From the research notes:
- Profile requests (command / sub, from LSB's source): LoadHandleNameList 0x00 / 0x09, LoadCharacterList 0x01 / 0x03,
  SearchPolId 0x01 / 0x0B, LoadFriendList 0x02 / 0x03, StoreFriendList 0x02 / 0x06, ReadFile 0x03 / 0x00, WriteFile
  0x03 / 0x01, RemoveFile 0x03 / 0x02, GetFileList 0x03 / 0x03, ChangeMyStatus 0x04 / 0x05, LoadMyStatus 0x04 / 0x06.
  ProfRecvAns errors: 0 ok, 0x01 refused, 0x7E not found. A bad header, a kind other than 2 or a body of the wrong
  size or checksum gets no answer (the connection closes). LSB never checks ProfSendReqData's signature (zeros). Which
  polcore slot is which request is inferred from use.
- Checksum (polcore's sqCalcChecksum): the wrapping u32 sum of the bytes as little-endian u32 words, a 1..3-byte tail
  folded in from the top (tail = tail >> 8 | byte << 24). An IRC line is the text, 4 characters ((sum >> s) & 0x3f) +
  0x3f for s = 26, 20, 14, 8, then CR LF. The POL ids in a notice header are XORed with 0x1C273E4567891133.
- Status notice (header type 31): +0x10 connected (2, 1 profile available, 0 closed), +0x11 Status (1 offline, 2
  online, 3 away), +0x12 bit 0 playing, +0x1c where the receiver lists this friend, +0x30 u64 age in ms (a notice older
  than the last applied is dropped); then an 8-byte extension (flag 0x08: a character primitive follows, u64 charid at
  its +8).
- polcore's friend entry (300 x 0x100 at DAT_104df770 + 0xa90): +0x08 bits 13-15 the status (1..3 "Online Friends"
  with keytops3 64 / 65 / 66, 4 "Ignore List" with 177, 0 and 5..7 "Offline Friends"), bit 16 playing, bits 17-19 the
  active character slot, bit 28 pending. How polcore maps the notice's Status into it is unknown: ours Status - 1
  *(inf)*. What 3 (Busy?) and 4 are, whether the Ignore List category is ever reached, and whether the block-list
  category (windowps 343, a bar without a label) shows on retail need polcore or the original client on LSB.
- Who sees whom (LSB): A and B are visible when each lists the other (friend list, not pending) and neither blocks the
  other. A as B sees it: offline when not signed on or Invisible, else online / away; playing only while A's last
  ChangeMyStatus said in game and A has a map session (accounts_sessions). No notice for a zone, job or level change
  (xi_search has those), nor when the map session appears without a ChangeMyStatus: send it after the session exists.
- A friend playing FFXI (FUN_101eaec0; not seen live): no search record yet (+0xfc bit 0 clear) or another world: cell
  5 "<World>", kind 6 (FUN_100db7b0 gives no string, so nothing is drawn *(inf)*); else cell 5 the zone name when not
  our zone and cell 4 the character name when the record has one, kind 5 (the only kind flmes' Tell allows). Job and
  level are never shown. The list is a snapshot: only its open and a header toggle rebuild it.
- Requests on LSB: accept = store + FOK, and LSB clears pending on both rows in one transaction, then both get status
  notices; a decline (FNO) deletes the requester's pending row (by LSB's note retail keeps it pending). Every
  StoreFriendList carries the whole order tables (head 0x130: friendOrder[200], blackOrder[100], u16 count). Removing
  = StoreFriendList op 2 {Num} (the other side keeps its row and sees us offline); blocking = set {isBlack 1}. Retail
  has none of these in game: commenu's help 0xe 0x14a sends the player to the PlayOnline viewer.
- Mail engine: FFXiMain's one polcore event handler (LAB_100f28b0, slot 0x120) takes only type 0, a new message:
  FUN_100f27e0 drops duplicates, downloads it (slots 0x113 / 0x114), marks the sender's entries (+0xfc bit 1), saves it
  to local folder 7, deletes it on the server (0x118 / 0x119), counts it (engine +0xc / +0xa / +0x10 / +0x12; type 30
  SYS apart) and trims folder 7 to 200. Engine start (DAT_104df908, FUN_100f1f00): every +0xfc bit 1 cleared, folders
  7 / 8 / 6 counted (unread / read / sent *(inf)*), the server list (<= 16 headers) fetched and each queued. Types
  (header +0x3e bits 7-11): 0 NRM, 1 FWT, 3 KNK, 9 FOK, 10 FNO, 0xe..0x13 GRP, 0x1e SYS; LSB takes 0, 1, 9, 10. LSB's
  limits: 100 messages a mailbox, 10 from one sender, 50 unread sent; data <= 1024 bytes; SenderName one of the
  sender's characters; a blocked sender's message is answered ok and dropped.
- The message body (slots 0x110 encode / 0x10f decode: title <= 50, text <= 300, an attachment) is opaque to LSB; one
  message sent from the original client and read back from accounts_messages.data would settle the format. The
  handle-id text (slot 0x1db) is unknown too; titlehan draws only while polcore's mode byte *DAT_10456a28 == 0x60
  *(inf: signed on)*.
- netstat page 0: windowps 2, or 418 (red) with unread SYS, or fontshp 118 "GM"; with a GM-call count windowps 36
  "Help Desk". Page 1 is held only while there is neither mail nor a GM count. A count that grows (FUN_100f6f30, <=
  200, and FUN_100f6f00) plays SE 0039 when config 0x48 is on (default 1).
- Busy strip bit 0x10: set while msglist's list job, a read (FUN_100f75f0) or a msgline send runs; cleared at the
  job's end (result 1, the engine closed, only clears it). Every setter in MODLOG "The busy strip's 0x10".
- Our status at login: s2c 0x00A (LAB_100facf0, LoginState @0x80 in {1, 2, 0, 6}) sets Away back to Online with a
  0x0DC clear *(every zone-in: item 140)*; FUN_100daf30 state 4: FUN_100f7960 re-reads and re-sends our status with
  FUN_100e46a0(1, status == Away). At character select (FUN_100ee160) retail sends ChangeMyStatus(handle, character
  index, 0, -2 keep, -1, 1).
- FUN_101ffa20(rec, flag) (/befriend flag 1, Befriend 0): key = id & 0xffff | world << 16 | (id & 0xf0000) << 8,
  SearchPolId, then our lists; result 10 (not listed) msgline mode 2; 0 with flag 1 7 0xa1, with flag 0 msgline mode 0
  (a plain message); 1 silent; else 10 0x70 "Unable to send. (%d)". Knocks (msgline modes 3 / 4: scoption child 1 with
  search flag 0x400, once per 30 s; type 3, 9 0x13) are refused by LSB.

## Macro fields: the caret (2026-10-28)

- The macro editor's title and lines, the book name (mcrselec) and the equip set name (mcres20) take the chat line's
  keys (FUN_101ac4e0 / FUN_101ac520 Left / Right, Home / End, FUN_101abef0 / FUN_101abf40 Backspace / Delete): typed
  or pasted printable ASCII goes in at the caret up to the field's bytes (title 8, lines 60, names 15). Before, the
  fields only appended and popped.
- The caret moves by units of the field's Shift-JIS bytes: a phrase block (FD .. FD, 6 bytes), a 1e / 1f code and a
  double-byte char are one unit each, as the chat line's (FUN_1018fb00 / FUN_1018fa80).
- The fields are drawn decoded (Shift-JIS, phrases written out) instead of as UTF-8, so macros made in retail with
  auto-translate or Japanese show their text. Typing phrases into a field (Tab) is not done.
- Classic: the caret bar at the prefix's width; modern: egui's width of the prefix, the line scrolled so the caret
  stays in view. Seen live in both UIs on Lnxcsfix (Ctrl 1's line and Book01's name edited mid-text and restored).

## Help Desk: Execute seen live (2026-10-29)

- Live (Lnxcsfix, modern UI): /helpdesk, Help Desk, "I can't move my character or log out of the game.", "My character
  is stuck.", "I am stuck and need to get out ...", the question page "A GM will be called." with the text field
  ("vana-client test call, please ignore"), Execute: c2s 0x0D3 type 2 in two packets (244 + 112 bytes), group 7031
  0x14 "Your call has been placed in the queue." in the log, faqmain closed. LSB stored it as help_desk row 3 for
  charid 5 with the text (removed after the check). The EXEC.LOGOUT / EXEC.RESCUE paths are on nodes this walk does not
  reach (not pressed).
- Lamp Lights correction: a lamp copying a data light carries no colour, and an own-light lamp keeps its first one, so
  the pulsing glows no longer change the list (and re-apply the lamps) every second; the counts log once per zone.

## The search server pages: "more" requests (2026-11-01)

- Captured (the original client on the PlayOnline search server; decoded with the keys of "Search: the search
  server client and name lookups"): an auction list (type 0x15, extra 1) is answered one page per request. After each page not
  flagged last (+0x0a bit 7) the client sends the "more" packet (type 0x10, dlen 0x10, no payload) and the server sends
  the next: a 95-item category came as 5 pages (4 of 0x10c, the last 0xcc) after the request and 4 "more" packets. A
  price history (type 5) is one packet. LSB sends every page at once, so ours read on until the last flag; the
  PlayOnline server waited for "more" and every list timed out after 30 s.
- One session word for every request of the session (FUN_100e1790 at map login: 0x920ccdfb throughout), and the
  "more" packet is built once with its salt (0x932e6a33 in every one); each request has a new salt. One TCP
  connection per query, the client closing it after the last page. The padding between the payload and the session
  word is stale buffer memory, not zero (i16 pairs), so the MD5 differs from a zero-padded build.
- Ours (net/search.rs): begin_session at map login (the word and the "more" packet), "more" after each page that is
  not the last (query, ah_query; not ah_query_many, whose connection goes on to the next category: LSB's answers to
  "more" come after its last page), at most one search connection at a time. Padding stays zero. Test
  paged_requests_as_captured (the captured request and "more" packet, fields but the padding). LSB: auction_live and
  ah_many_live pass.

## Macro windows: remembered cursors, and the palettes switch on hover (2026-11-03)

**FUN_101262e0 is not a left click.** It is "the mouse is driving the menus": mouse +0x4d == 2 (the pointer is over a
focused window) and no event lock. All 23 callers are per-frame hover tests paired with `FUN_10118c10`, so MODLOG
L10129's "left click" reading is wrong.

- mcr1edit's frame (`FUN_101a47e0`, 0x101a4c3d..) and mcr2edit's twin: the pointer inside the **other palette** calls
  `FUN_101a4540(col)`, which flips the focused palette, sets both columns to that cell and plays SE 0001; the pointer
  inside **mcrbedit** has the palette send itself message 8, i.e. **Num+**. "macro"'s frame does the same for
  mcrledit.
- **Default cursors**: no macro window carries registry flag 0x10000, so `FUN_10118870` restores the cursor the window
  last had (`FUN_10118830` saves it at every hide or close) and clamps below 1 to 1 — child 1 on the first open of the
  session. mcrmenu, mcrselec, mcrselop, mcrbedit, mcrledit and "macro" (child 1 = Prev) all follow that.
- **mcr1edit / mcr2edit override it**: their open and their focus hook vt+0x24 put the cursor on **column + 1**
  (`FUN_101a44b0`), so the edit palettes always come up on the remembered Ctrl / Alt column, and a hover switch
  carries the column across.

Ours opened mcrselec, mcrselop, mcrbedit, mcrledit and the editor on a fixed child and reset the palettes' columns
every time. The macro windows now go through `cursor_recall` / `cursor_keep` like the other windows, and
`World::macro_palette` keeps E's focused palette and both columns across opens. The hover switch between palettes was
already there; hovering mcrbedit or mcrledit now acts as Num+.

## Missions: the held-key header stop (2026-11-03)

miss00's OnKey (`FUN_1022e760`, the Up / Down path at 0x1022e99c..0x1022ea19) classifies the row the cursor landed on
with `FUN_1022df70`: -1 is a header, -2 a blank row. The two cases differ by whether the key is a held repeat
([esp+0x18]):

- **Held repeat on a header** (0x1022e9f4): `FUN_10222150(1 /* Down */, ...)` takes the move back by one row and the
  paged-list base's remembered direction **+0x60 = 2** (Up). In the base, +0x60 == 2 at the top edge limits the move
  instead of wrapping through the count, and +0x60 == 1 does the mirror at the bottom. So a held Up that reaches the
  "Current:" header sits on the row under it and stays there.
- **Fresh press on a header, or a blank row**: the move repeats in the same direction (skip over it) and +0x60 = 0, so
  a fresh Up from the first row still wraps to the last.

SE 0001 plays only when the cursor ended on another row, which ours already did. `List.dir` is the remembered
direction, and `World::key_repeat` carries the repeat flag into the handler the way `key_shift` carries Shift.
*(inf: the edge test is modelled as "no wrap"; retail moves by one page there)*

## Macro palette: a set change fades the palette out and back in (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch12.md item 78): the "flip" MODLOG called a zoom is
  a fade. A set change through the play palette's handler 0x101a3960 (Up / Down while it is open) refreshes the cells
  at once (0x101a3d00(1)) and sets +0x29 = 1. Each frame (0x101a3a92..0x101a3b09) then drives the frame part's fade
  (the generic part tick 0x10119707..):
  - +0x44 = 2 for 20 ticks: alpha 0.05 x the ticks left, so 1 to 0;
  - +0x44 = 1 for the frame that sees the end: hidden;
  - +0x44 = 3 for 20 ticks: alpha 1 - 0.05 x the ticks left, so 0 to 1.
  The cells and titles are the part's children and take its alpha *(inf)*.
- Ours: Up / Down on the open palette start `World::palette_flip`, and the palette's draw (frame, cells, titles,
  hand) is faded by `palette_flip_alpha` over 40 ticks at 60 a second. The one hidden frame is folded into the turn.
  `UiBatch::fade_from` fades what was drawn since a mark (alpha, and the colour of the additive glyphs).
- The fields' Shift-JIS byte limits (15 / 8 / 60) were already built (macroedit.rs `limit`).
- Not built: the editor palettes mcr1edit / mcr2edit run the same flip on their +0x48 (0x101a4cc3.., 0x101a53bf..).

## Game Master window (ours) (2026-11-06)

Ours, not retail: the retail client has no GM menu. Needs config `gm_window` (off by default; no Settings row, only by hand) and
a private server whose GM tools speak these packets; without them nothing is sent and the window never shows.

- At each zone-in, on a private server (never a PlayOnline session) with `gm_window` on, the client sends c2s 0x1F0
  {u8 Version = 1, padding}; a server without the extension logs it as an unknown packet, hence the setting. The server answers with s2c 0x1F0 pages:
  u8 Version @4, GmLevel @5 (the real `m_GMlevel`, not the 0x037 badge, which reads 0 while hidden and the same
  for levels 4 and 5), u16 Total @6, First @8, u8 Count @0xA, Flags @0xB (bit 0 last page), then entries of
  u8 Permission, NameLen, ParamsLen, the name and its cmdprops parameter string. Only commands at or below the
  level come; the server sends a fresh list when the level changes. `client/gm.rs`.
- The Command Menu gains a last row, Game Master, while that level is above 0 (`modern/command.rs`).
- The window (`modern/gmwin.rs`): groups down the left with counts, the commands 9 to a page with a search, the
  chosen command's fields at the right with its line, Run and Clear, and the server's replies. Fields, labels,
  groups and the risky commands' second press come from `client/gm_fields.txt`, from each command's usage line
  (no description text: a row shows its fields); a command the server lists but the file doesn't gets plain fields
  from its type string. The line is checked as lsb's parser reads it: fields in order, split on spaces, `i` fields
  numbers. Pickers so far: Use target (mob/NPC ids), Use my position (x/y/z), augments folded away.
- Run sends c2s 0x1F1 {u16 RequestId, u8 Length, padding, the line without '!'}, not a chat line. s2c 0x1F1
  {u16 RequestId, u8 Result (0 ran, 1 failed, 2 refused), Flags (bit 0 last, bit 1 cut short), Count, padding,
  lines of u8 length + text} carries what the command printed, shown under Server replies.
- Keys: the fields and the search are typing (`gmwin::takes_keys`), so key functions with mask 0x41 fail for them.
  Enter runs on its press, not its repeat (in the search it ends the search); a risky command's second press is
  taken back by any change of its fields or focus; Up / Down pick a command, Left / Right turn the page.
- The party and zone pickers are rebuilt twice a second, and a field's suggestions and exact match only when its
  text or list changes (`Gm::lookup`; the item list holds every item).
- `vana-client modern-shot --gm` draws a level 5 sample.

## netstat: the Help Desk reply mark (2026-11-02)

- Traced in the unpacked FFXiMain.dll (Ghidra decompile + disassembly). FUN_102014f0 per frame: +0x1c the unread mail
  (engine +0xa, <= 200), +0x20 engine +0xe, +0x2c = FUN_10115250 & 0xffff, +0x30 = 2 when +0x2c != 0, else 1 when
  engine +0x10 is set, else 0. FUN_10115250 is 1 while a GM notice is complete (DAT_104e1710 msgId set, +0x16 zero,
  DAT_104e1718 zero, DAT_104e1720 the written gmNotice.fdt size non-zero; FUN_10115020 writes it, FUN_101133a0
  clears it all): ours, `w.gm_reply` complete with text.
- FUN_10201020 (the page object at netstat +0x1c): sprites +0x18 / +0x1c / +0x20 for states 0 / 1 / 2 = windowps 2,
  windowps 418, keytops3 118 (library table DAT_10662e50: 1 windowps, 0 keytops3); +0x24 = windowps 36.
- FUN_10201180, page 0: with +0x2c >= 1, windowps 36 at (+4, +4), the state's sprite (keytops3 118) at (+0x52, +4)
  scaled 1.6, and the count at (+0x4e, +0x10) in 0x80804040; the mail counts are not drawn. Else the state's sprite at
  (x, y), +0x1c at (+0x6c, +0x10) and +0x20 at (+0x55, +0x10) in 0x60808080.
- Page hold: the network page is held while +0x2c < 1 and +0x20 == 0 and +0x1c == 0; the network page lasts
  DAT_10385272 ticks, three times that when +0x20 != 0 and +0x1c == 0.
- Built: hudtop.rs draws state 2 and holds the network page only with no mail and no reply waiting; the modern top
  bar shows "Help Desk reply" (icons/help, icons/notification) on the mail page. Engine +0xe (+0x20), its count at
  +0x55 and the 3 x network page: below.

## netstat: the second count (engine +0xe) never counts (2026-11-02)

- Traced in the unpacked FFXiMain.dll (decompile + disassembly). netstat +0x20 is FUN_100f6f00: the u16 at +0xe of the PlayOnline message object (DAT_104df908, set to
  &DAT_104df8a8 by FUN_100f76b0). Beside it: +0xa the unread mail (FUN_100f6f30, capped at 200, `inc word [eax + 0xa]`
  per message in LAB_100f2020), +0xc (FUN_100f6ed0 / cleared by FUN_100f6ef0), +0x10 the system messages
  (FUN_100f6f90, incremented in FUN_100f4bf5..100f657c).
- +0xe is written only twice: 0 by the object's init (FUN_100f1ba0, 0x100f1bb0 `mov word [esi + 0xe], bx`) and 0 by
  FUN_100f6f20 (0x100f6f29), which nothing calls directly. No instruction in the PlayOnline code (0x100e0000..
  0x100fffff) adds to it. So in this build the second count is always 0: its number at (+0x55, +0x10) in
  0x60808080 never draws a non-zero value, and the 3 x DAT_10385272 network page (+0x20 set, no mail) never happens.
- The Help Desk count itself is FUN_10115250 (0 / 1, a complete GM notice), drawn as "1" at (+0x4e, +0x10) by the
  reply mark (above). Nothing more to build; hudtop.rs's step_page notes why.

## Records of Eminence: the search, and the modern Journal follows the log (2026-11-19)

Ours (not retail): client/roe.rs (follow_tree, search_all / search_rows / search_pick), modern/journal.rs (roe_search_open),
modern/search.rs (the "roe" list).

- LSB sends the whole log (s2c 0x112, Offset 0..3) on every completion (roeutils::SetEminenceRecordCompletion), and a
  record flagged `retro` in roe_records.lua completes as it is taken when its condition already holds (the Windurst
  mission chain 1355.. does, with its item reward). The four parts land in one frame, so FUN_10231080's wait (flags
  0x110, 0x111 and the whole 0x112, rows built again from row 0 when one goes) never sees the log go, and an open
  category keeps hiding the follow-up a completion opens until it is left and entered again. Retail servers do the
  same: in retail captures (Memoria, 2026-11-17, 9 sessions) 80 of 89 0x112 bursts carry parts 0..3 at one timestamp,
  including both bursts with no 0x110 / 0x111 beside them (7 split by 1-2 ms, 2 at zone-in by 342 / 375 ms). Part 0
  clears the log bit and part 3 sets it (quests.rs), so the stale list is retail's too and the classic window keeps it.
- The modern Journal (ours) follows the log: once built, mode 3's rows are worked out again each frame from the
  current category (FUN_10231000 over its 28 children at most) and replace the rows when they differ, the cursor kept
  on its row (follow_tree, only with the modern UI on; test roe::tests::refollow_keeps_the_cursor_row). This covers
  every condition input (the log, job levels, zones, skills, Unity, the 0x110 bytes). Seen live: Lnxcsfix in Tutorial
  with 937 (Alter Ego: Joachim) not done, completed by a server timer (setEminenceCompleted), and Intermediate came
  into the open list under Basics with the cursor left on Basics.
- The modern Journal's Records of Eminence tab (its entries or any of its lists) is one of the search lists: typing
  searches every objective of the tree, once each. A shown one has its categories as the note ("Tutorial › Basics"); a
  hidden one (a condition failing on its way: the walk tests each condition alone) is greyed with the objective that
  opens it ("after An Eminent Scholar 3", condition type 1) or "hidden"; a set record outside the tree "current".
  A set record the tree hides (a condition that stopped passing after it was set: the rotation, type 6, or the Unity
  leader, type 7, which reads 0 until the recasts come after login) is "current" too and opens Current
  (set_in_current, test roe::tests::set_objective_hidden_in_the_tree_is_current).
  Shown hits rank before hidden ones among equal scores.
- A pick: a set objective opens Current, any other the Objective List with the stack built down its categories (each
  parent left on the row that leads there, for Escape), the cursor on it and its description and prompt as Enter
  (Set objective? on Yes). The open sends c2s 0x117 and clears the 0x110 flag (FUN_100871a0), so the rows come a frame
  or more later: List.want holds the pick until they are built. A hidden one opens the deepest category the list
  reaches on its way, the cursor on row 0. Seen live (Lnxcsfix): "always" found Always Stand on 117 greyed, after An
  Eminent Scholar 3, and Enter opened Tutorial > Intermediate; "first step" found First Step Forward (Tutorial ›
  Basics) and Enter put the cursor on it with Set objective? up.
- LSB refuses a record its Lua lacks: "The record #N is not implemented at this time." (RoE System, NS say); the
  user's log showed 1064 taken three times for that reason.

## Help Desk: the evaluators, the '#' page, 9 0x7c, "Input:REQUIRE" (2026-11-08)

- The parameter evaluators are registered by FUN_10114b60 (FUN_1010fc50(group, key, callback)) when the session is
  built: GENERIC.PLATFORM "win" (LAB_10114cf0); GENERIC.VERSION (LAB_10114d00): "JP/" for language 0 else "EN/", then
  "S%08x/C%08x/" with S = DAT_10456a28 + 0x14 (the lobby's content bits 1..31, FUN_100ed7e0 step 0xf) and C = + 0x10
  (the installed mask), then the string at DAT_10662dcc + 0x10 *(inf: the client version)*; GAME.INFIELD "off" when
  session flag 0x100 is set (S+0x3c35c, FUN_100fc160; set with 0x200 / 0x2000 / 1 by FUN_100fa9f0 on 0x00A: our
  room_flag) else "on" (LAB_10114dc0); GAME.GMTIME "1" when the UTC minute (time() through gmtime FUN_101c8d10, tm_min)
  % 10 < 5, else "0" (LAB_10114df0); EXEC.LOGOUT / POLEXIT / RESCUE and GMREPORT.NOTICE / GMCALL / HARASSMENT / STUCK /
  BLOCK "on" (LAB_10114db0). No callback for GENERIC.AREACODE / CLILANG / SELLANG (Execute sets them) or
  GMCALL.INPUT (the field). This also answers "session flag 0x100": the room flag.
- The '#' pages: in session state 5 a non-question node whose LABEL starts with '#' is drawn by FUN_10219b80 instead
  of the leaf page: the text 9 0x7c "Carry out selected process?" (the only place 9 0x7c is drawn), row 1 9 0x7d
  (Execute), row 0 Go back (9 0x79) with history, row -1 Return (9 0x7a). +0x14 starts at 0 (no row marked). DAT 5813
  has no '#' labels, so nothing in today's script reaches it.
- "Input:REQUIRE": FFXiMain has neither "Input:" nor "REQUIRE" among its strings, so the client does not parse the
  keyword at all and nothing enforces it (any check is the server's). The err_%03d.bin viewer (str_err_bin*) is a
  debug path, not built.
- Ours (faqmain.rs): Env::of / value (the evaluators, taken when the page opens), Page::Confirm (rows [1, -1] plus Go
  back with history; Enter on 1 runs Execute; the cursor starts on Execute without history *(ours: retail's 0 there
  would be the GM reply's row 0)*; leaf pads *(inf)*). Not seen live (no '#' node; INFIELD "off" only in a Mog House).

## Primer, Help Desk hand, automaton refusal, log refill, auction slots at zone-in (2026-11-11)

<!-- dll-build: 30261102_0 -->

Modlog-gaps queue rows 34, 37, 51, 52 and 56: the points the batch 8 / 10 notes traced that ours still lacked.
Addresses are 30261102_0 (the notes carry 30261006_0).

- **Adventuring Primer (row 51).**
  - guide00's frame hook win_guide00_v28 (0x10235300) only counts while +0x8c < 10; on frame 0 it empties the paged
    list. The row build FUN_10235500 then sets rows 1..count to state 0 and **rows count + 1..8 to state 0x10**
    (FUN_10119ff0), inert but drawn. So the eight row bars always draw, empty during the wait and past the count.
    Ours hid every bar without a row; `primer::draw_cats` now hides none.
  - /primer with the Primer up (menu_guide00_open 0x10235190 -> the window open on an open window): the open hook
    win_guide00_v04 (0x10235260) runs again. It finds the main menu and the social page closed, so +0x64 / +0x65
    become 0 and neither is reopened at the close, and +0x8c = 0 restarts the ten-frame wait. guide00 is raised
    with the focus; guide01 stays open under it *(inferred: both are layer 2)*. Ours: `primer::open` on an open
    Primer (`Primer::over`).
  - guide01's arrows: a click is Enter on child 9 / 10. The generic key layer plays SE 0002 (guide01's open clears
    only the move sound, window +0x85), then win_guide01_onkey (0x10235980) re-sends it as Left / Right with SE
    0001: both sounds in one frame, 0002 alone with Ctrl / Alt held. Ours played 0001 only.
  - A drag's release: the generic left release sends Enter only with no bar drag in progress and on the cursor
    child, which is the generic handler ours already runs. Nothing changed.
- **Help Desk hand (row 52).** The entry marker draw FUN_10217de0 (faqsub and faqmain's pages) keeps its own
  counter at entry +0x2c: the frame drawn is (counter >> 2) % 6 and the counter steps once a drawn frame, wrapping
  at 24. Each of the six anc_s frames holds four retail frames (8 ticks); the generic hand holds 3 ticks. Ours:
  `GameUi::faq_cursor`. The header against row 0 and the keyword box's place were already as traced; the field's
  frame is still unsettled (footage).
- **Automaton customization (row 56).** automato's frame hook win_automato_v28 (0x10209050) sends itself message 8
  on every frame the pointer drives the menus (FUN_10127770) and rests inside bluinven (FUN_1011a0a0).
  win_automato_onkey (0x10209490) case 8: nothing picked -> the focus to bluinven with SE 0013; a pick -> SE 0004
  and the focus stays, so the 0004 sounds again every frame. Ours repeated it only when the pointer moved; it now
  sounds every retail frame (33 ms) while the pointer rests there with a pick. Flow B's two SE 0002 start in one
  frame, as ours' do. pupsibor has no registry flag 0x10000, so it opens on its remembered row, as ours.
  Still open: the cursor box of an unfocused automato. The generic draw FUN_10118c60 highlights the cursor part
  while window +0x63 is set, and nothing in automato clears +0x63, but the animated box's own gate was not found.
- **Log windows (row 37).** The history refill FUN_1012a520 calls FUN_10163b30(logwindo, 1) for each row it
  writes, whichever ring it fills: window 2's open (FUN_1012aa60(8, ..)) refills up to 50 rows and each keeps
  **window 1** open one more period, capped at its max lines. Ours: `LogWin::refill_rows` / `refilled`, run when
  window 2 opens. Game state 0x40 (the front end) closing both logs and registry flag A 0x10 having no reader
  needed nothing.
- **Auction house (row 34).** The map session setup FUN_100fa000 runs for every zone and zero-fills the whole
  character data block (0x103ba dwords), the parcel store with it, so the eight slots start empty in each zone.
  Ours kept them across zones; the ZoneIn handler now clears `ah_slots` (Sales Status asks again with its
  LotChecks). The category menus' focus hook (FUN_101dbce0, vtable +0x24) zeroes the list's remembered row on
  every focus gain; ours opens each list at row 0 and keeps the list only under the price history, which is the
  same thing.
- Row 31 (Linkshell Concierge) needed no change: the hand-off between link5 and lscswin is the window manager's
  deferred raise and focus, whose only effects are the hand, the help line and the pointer put on the new cursor
  child. That last step is the manager's for every focus change (FUN_1015e850 -> FUN_10124b70) and ours does it for
  no window: queue row 163.

## Friend List: our status at a zone-in, the status job (2026-11-11)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 140 ("Friend List: Away back to Online at login *(inf)*; deleting / unblocking / reordering; polcore's
message format and status mapping"). Addresses are 30261102_0 (MODLOG "The Friend List": LAB_100facf0 -> FUN_100fae40,
FUN_100f7960 -> FUN_100f7aa0, FUN_100e46a0 -> FUN_100e4710, FUN_100f7a90 -> FUN_100f7bd0, FUN_100ee160 ->
FUN_100ee2a0). Decompiled with Ghidra; the 0x00A branch, its jump table and the job's answer checked in Rizin.

- The reset is not a login step: it runs at every zone-in. The s2c 0x00A handler FUN_100fae40 takes the packet only
  in connection state 2 (S+0xc; `cmp byte [ebp + 0xc], 2` at 0x100faeb4, then 3), and the connect of every zone
  (FUN_100fa000) zeroes the whole session object and sets state 1, the login datagram's build (FUN_100fb980) 2. The
  older note "only the first 0x00A" was wrong.
- By LoginState (u32 @0x80, jump table 0x100fb790 on state - 1): 1 MYROOM (0x100faf3c) and everything else but 3..5
  (0x100faf9b: 2 GAME, 0, 6 and up) read our open status (FUN_100f7bc0, status object DAT_104e0abc +0xc) and, when
  it is 1 (Away), call FUN_100f7bd0(0) (Online) and FUN_100e4710(1, 0) (c2s 0x0DC, away flag off). Online and
  Invisible (4) are left alone and nothing is sent. So /away, olstat's Away and an Away set in the PlayOnline viewer
  all end at the next area change.
- 3 POLEXIT, 5 POLEXIT_MYROOM (zone flag 0x200) and 4 JOBEXIT (0x2000) do not reset. They start FUN_100daf30 (called
  each frame through FUN_10016580): state 0 waits for a mode outside 0xb / 0xc / 0xe / 0x15 and the flag without
  its done bit (0x400 / 0x4000), then asks for the fade (DAT_104840ce = 1); 1 waits for it; 2 waits for the PlayOnline
  jobs (FUN_100f1230 == 0) and closes the mail engine (FUN_100f7810(0)); 3 saves the item caches and gives the
  process to the viewer (FUN_10017670: FUN_10010520, DAT_10457b78 = 1, main loop flag off); 4, once DAT_10457b78 is
  0 again, sets flags 0x400, 0x4000 and 1, calls FUN_100f7aa0 and FUN_100e4710(1, status == Away). FUN_100f7aa0
  reads polcore's slots +0x330 and +0x338 (the status) into both blocks of the object, puts -1 in the fifth field
  and sends once: the status the player left the viewer with, and the away flag set or cleared to match. LSB sends
  only LoginState 1 and 2.
- The status object (0x48 bytes, built by FUN_100f78d0): six dwords in force at +0 (handle, character, slot +0x330's
  value, open status, -1, FUN_100f1a90's word), the same six pending at +0x18, the job at +0x30, a dirty byte at
  +0x34; a second job at +0x40 for the handle record's low two bits (+0x38 / +0x3c). FUN_100f7bd0(open) does nothing
  when the status in force is already `open` or the job is busy (job +1); else it writes the pending status, sets
  the dirty byte and queues the job (FUN_100f7b40 -> FUN_100f1480, answer FUN_100f7b00).
- The job sends twice. Its request FUN_100f1a10 passes the six dwords in force to polcore's ChangeMyStatus
  (FUN_103116a7), not the pending ones, so the first request repeats the old status. The answer FUN_100f7b00 with
  the dirty byte set copies pending over in force (`rep movsd` from +0x18, 6 dwords) and clears the dirty byte, but
  not the job's busy byte (job +1), so the runner FUN_100f1230 runs the job again from step 0 and it now sends the
  new status; that answer finds the dirty byte clear and clears the busy byte, which ends the job. FUN_100f7b00
  returns 1 on every path, so the runner never frees the job itself (`FUN_100f1200` is skipped): the busy byte
  decides. A failed request (result < 0) copies nothing and clears nothing, so the job runs again. Inside one run
  FUN_100f12a0 tries a failed request again each frame up to 0x32 times (counter +0x28) for results above -0x800
  other than -0x14cc; after that, or for other results, it reports the error (FUN_100182e0) and hands it to the
  answer, which leaves the job busy: retail never gives up. FUN_100f7aa0's send has the dirty byte clear: one
  request.
- Dead in this build:
  - "menu    oplev" (menu table row 0x103740ec, handler DAT_1066484c with vtable 0x1033ade8): its key handler
    FUN_101ed350 sets the handle record's low two bits to child - 1 (FUN_100f7c70 -> FUN_100f1730, polcore slots
    FUN_103115b5 / FUN_103115c0) and its open puts the cursor on them (FUN_101ed1e0). Nothing opens it (the name
    has no code reference) and no DAT in ROM..ROM9 holds a menu of that name.
  - Config 0x19 (registered with no callbacks, kind 5, 0..1): FUN_101ac550 (set: FUN_100f7b90(v != 0)) and
    FUN_101aa0f0 (load: FUN_100f7b60) would put it in the object's fifth field, but neither has a caller, a
    pointer or a table entry anywhere in the DLL, and no config window shows the id. The field stays -1.
- olstat's table (0x1038308f + child: 0, 1, 4, ended by 5) and its handler FUN_101ed2e0 are as built: FUN_100f7bd0,
  then the away flag set for Away and cleared for the rest.
- Ours (client/friends.rs): `zone_in` at every 0x00A with `net::pol_return` (LoginState 3..5), settled once
  LoadMyStatus is in and the session is signed on (retail has polcore's status before the game starts). A plain
  zone-in: Away -> `set_status(0)` and c2s 0x0DC away off (`zone_reset`). A return: LoadMyStatus again,
  ChangeMyStatus with it once, then the away flag by it; ours has no viewer to hand over to, so the return is at
  once and the fade and the wait are not made.
  `set_status` (`change`) drops a change while the status job runs and sends the old status then the new
  (`change_sends`). Without xi_profile it only keeps the status, so a zone-in still clears an /away there. With
  xi_profile but before the session can send (not signed on, the loads not in, our slot unknown, or within 30 s
  of an IRC drop) it holds the change and `poll` sends it once it can, so the next LoadMyStatus does not undo it.
  The return's read-and-send runs on the status job too (FUN_100f7aa0) and is skipped without a ready session, as
  is any send with no slot (a ChangeMyStatus without one would tell xi_profile the character is not in game).
  A failed ChangeMyStatus is tried again a frame later, as retail tries results above -0x800 0x32 times a frame
  apart and then runs the whole job again, without end (`change_retried`): ours after a connection or I/O failure,
  not after xi_profile refused it (`transient`; a close at the open and a failed TLS handshake count as refusals),
  a game frame (1/30 s) apart. A logout (Friends dropped) stops the tries, so an old change cannot
  land after the next login. Before, the status was not kept
  without a session and nothing ran at a zone-in.
- Tests: zone_in_resets_only_away, a_change_repeats_the_old_status_first, change_decision, settle_gate,
  retries_only_io, dropped_friends_stop_their_jobs, pol_return_states. Not checked live.
- Still open:
  - polcore's own side is in "Friend List: polcore's notice status and message format" (2026-11-11).
  - Deleting, unblocking and reordering: retail has none in game (commenu's help sends the player to the viewer);
    still the user's call.

## Friend List: polcore's notice status and message format (2026-11-11)

<!-- dll-build: 30261102_0 -->

The rest of modlog-gaps item 140 ("polcore's message format and status mapping"), from polcore.dll itself (the US
viewer's POLCore.DLL, PDB path ...\POLCore\MasterUS_UNICODE, 1,066,240 bytes, not packed; Ghidra project and
decompile in re-notes/builds/polcore). FFXiMain addresses are 30261102_0. polcore's shifts and the notice handler
checked in Rizin (Ghidra folds the 64-bit shifts into `__allshl` and missed 689 functions that only the tables
reach).

- The function table FFXiMain calls (DAT_10457bdc, from IPOLCoreCom::GetCommonFunctionTable) is polcore's
  DAT_100c4180; MODLOG's "slot n" is offset n x 4 in it. Used here: +0x30c ChangeMyStatus (FUN_10019b90), +0x338 our
  open status (FUN_10018ec0), +0x438 make header (FUN_100150e0), +0x43c read data (FUN_10015400), +0x440 write
  data (FUN_10015260), +0x490 turn a header round (FUN_10015050), +0x10bc a type's title (FUN_10015820), +0x10c0
  set a title (FUN_10015730).
- Status notice -> friend entry (FUN_10017560, called through FUN_1001c9b0 from the notice handler at
  0x100160a0..; polcore's entry is 200 x 0xb0 at DAT_10109288, the same +8 / +0xc words FFXiMain reads). The
  handler passes the block (header +0x10) only when the extension's flag byte has bit 0, and only for a notice
  newer than the entry's age (+0x10, u64; an equal age is dropped). Then:
  - +0x10 connected: 0 clears entry bits 11 and 12, 1 sets both, 2 sets 11 and clears 12; any other value clears
    both and leaves the rest of the block unread.
  - +0x11 Status: bits 13..15 = (Status - 1) & 7, and 5 or more becomes 0 (0x1001762e `dec eax; and eax, 7`, then
    `cmp ecx, 0xa000`). So 1 offline -> 0, 2 online -> 1, 3 away -> 2, as ours had it; 0 and 6 up are offline.
    Nothing in this build sends 4 or 5 (entry 3 and 4, FFXiMain's third online icon and its "Ignore List" bar).
  - +0x12: bit 0 -> entry bit 16 (playing), bits 1..3 -> bits 17..19 (the character slot). +0x13 low nibble ->
    +0xc bits 11..14; +0x14 u16 & 0x3ff -> +0xc bits 1..10.
  - Extension flag 8: a 16-byte character primitive, kept in the entry's record of the active slot (+0x18 + slot x
    16, bit 0 "present"); flags 0x10 / 0x20 / 0x40 carry more blocks (16, 0x68 bytes) FFXiMain's list does not show.
  - The header's ids are XORed with 0x1C273E4567891133 and a session value (FUN_100148e0, DAT_100ffa30); the
    receiver id is left alone for type 17.
- Message data (FUN_10015260): the title up to its NUL (at most 0x80 bytes), 0x07, the text up to its NUL (at most
  0xfff), NUL, then an attachment (at most 0x100000). The reader (FUN_10015400) ends the title at 0x07 (at most 0x7f
  bytes, or the header's length) and the text at the NUL; nothing after the title, or no NUL, returns 0 and
  FFXiMain's read job reports error 0x10.
- What FFXiMain puts in it (FUN_100f3190(title, text, attachment, size, n)): the title through FUN_100f2a10(title,
  n), the text through FUN_100f2ad0 (300 bytes), both never ending on half a two-byte character. n = 0x32: at most
  50 bytes. A smaller n: exactly n bytes, the title over n spaces. n is 0x10 for a friend request (FUN_100f3ba0,
  type 1) and for an accept (FUN_100f39a0, type 9), 0x32 for the rest (FUN_100f3670 / 3730 / 3800 / 38d0).
  - Request (msgline mode 2): title = polcore's title 1, text = the other character's name; the typed name is only
    the entry's name, and a 0x07 typed into it ends it. English "Let's be friends!" is 17 bytes, so the data says
    "Let's be friends"; the Japanese title is 16 bytes exactly.
  - Accept (mode 7): title 9 in 16 bytes ("Friend registrat"), an empty text; the job also builds a second data
    with title 1 and an empty text (kept at the engine's +0xa8.., sent by a later step of the job table 0x10363218;
    not followed further).
  - Decline (FUN_10201690): title 10, text = msgline's buffer. Plain and reply: FFXiMain's own titles (group 9 0x1c /
    0x1f) and the typed text.
  - polcore's titles (10 x 0x80 at DAT_100c8970, by type through DAT_100c8e78: 1, 9, 10, 11, 12, 14, 15, 16, 18,
    19) are Japanese in the file; the viewer sets its language's through +0x10c0. Ours are xiloader's English.
- The header (FUN_100150e0): ids, sender (15 bytes), title (15 bytes, half a two-byte character dropped; +0x42 bit
  12 when the title given was longer), +0x30 a running counter (FUN_10015f00), +0x34 the time (FUN_10052050: the
  sign-on's clock plus elapsed seconds), +0x38 the data's length, +0x3c / +0x3d the two handle numbers *(inf)*, +0x3e
  type << 7 with bit 15, +0x42 bits 1..7 FUN_10012920's value *(inf: the area code)*. The title FFXiMain gives it
  is cut from the data itself
  (FUN_100f4ff0(out, 0x20, data)): bytes up to the first NUL, every run of bytes at or under a space, the 0x07
  among them, as one space, at most 31 bytes: "Let's be friends Bob" in the list reads "Let's be friend". An accept
  or a decline does not build a header: +0x490 swaps the ids and the handle numbers of the request's own header,
  stamps the counter and the time, and FFXiMain sets the type and the length; the title stays the request's.
- Ours (net/profile.rs, client/friends.rs): `encode_body` / `decode_body` are polcore's layout (data this client
  wrote before, title NUL text NUL, still reads), `body_title` and `sjis_cut` FFXiMain's limits, `header_title` the
  list title with its cut flag; requests and accepts send 16-byte titles, an accept an empty text (ours sent the
  typed name), titles and names go out as Shift-JIS; an accept's or a decline's header keeps the request's title.
  `entry_status` caps the status; a notice changes the status only with extension flag 1 and a connected byte of
  0..2, the character only with flags 1 and 8 together (FUN_1001c9b0 stores the primitive inside the status
  block's branch, 0x1001c9f6 `je 0x1001ca7f`), shown only while the playing bit is set; an equal age is dropped.
  Ours keeps one character per friend, not one per slot.
- The type-31 handler's gates (FUN_100160c0; header +0x18 handle number, +0x19 extension, +0x1a message,
  +0x1b legacy, +0x1c list index), built in `profile::notice`:
  - +0x1b set: the sign-on only when +0x10 == 1 and +0x18 == +0x1c == 0xff (LSB's profile-available notice sets
    exactly these); otherwise the header's status block applies to entry +0x1c with no extension (FUN_1001c970,
    newer only, through the same FUN_10017560). Ours took any +0x10 == 1 as the sign-on, so a friend's
    "connected 1" never reached the status.
  - +0x1a set: a message notice for the viewer (title up to 0x07 and text to callback 1); no entry change.
  - The extension only with +0x19 bit 0, +0x1a and +0x1b clear and a length under 0x158. Its flag byte, then 7
    bytes, then the blocks in order: flag 2 16 bytes, flag 4 8 bytes, flag 8 the 16-byte primitive (the character
    id at its +8: 0x10, or 0x18 after a flag-4 block), flag 0x10 16, flag 0x20 0x68. Flag 2 sends the notice to
    FUN_100200a0 and not to the entry.
  - An index of 200 or more changes nothing (polcore's list is 200 entries). With the list loaded (DAT_10111c30)
    polcore also needs the entry's account and handle number (entry bits 13..18 == +0x18) to match; ours matches
    the account and index (client/friends.rs `notice`).
- Older builds: a client from before this change splits message data on NUL, so it shows the new data's
  `title 07 text` as the title and no text. This build reads both.
- Tests: message_body, title_from_data, notice_status, notice_paths. Not checked live.
- Not built: the legacy path's data block (FUN_1001acf0, a length 1..0xae); flag 2's FUN_100200a0; the accept's
  second data; the handle numbers and the area code in ours' header (zero); the counter
  (ours: the clock's nanoseconds).

## Celestite windows: fe_main, fe_equip, fe_inven and s2c 0x08F (2026-11-15)

<!-- dll-build: 30261102_0 -->

Queue rows 153 and 155 to 159, left open by "Re-baseline to 30261102_0" (2026-11-10). They are one feature: the
Status menu's row 13 no longer opens Alter Ego Points directly but a new menu, with the points list as its first
row and six celestite sets under it. Row 152 (list cell kind 0x4d) found the last piece of it. Built in
`client/celestite.rs`. All addresses are build 30261102_0. Row 154 (the Mog House layout's Move keys,
FUN_101cf930) is not part of this and stays open.

**statcom2 row 13 (row 153).**
- FUN_1014a0b0 (statcom2's frame) enables child 13 once the main job's level is above 98 (DAT_104867f1 > 0x62) and
  key item 0xd21 or, new in this build, 0xd2f is held (FUN_10097e80).
- Enter on it (FUN_1014a1e0, k 12) opens "menu    fe_main" where 30261006_0 opened fp_cat, and shows no page.
- The row's sprite is windowps 845, "Trust Ascension".

**fe_main (row 157).** Object DAT_105795f4, vtable 0x10335680, made in FUN_10147740 with the other Status windows
and freed in FUN_10148100. Layout (384, 48) 112 x 122, in statcom2's place, seven children 16 apart with help
strings 1096 and 1100..1105 (group 0xe); registry flags 0x20000, group 0x81 (so statcom2 is suspended under it).
- Open hook FUN_1014caa0: every child disabled (FUN_10119ff0(5, n)), then, with the level above 98, child 1
  enabled with key item 0xd21 and children 2..7 with 0xd2f (FUN_10119ff0(0xb, n)).
- Key handler FUN_1014cb50, message 5 only: child 1 opens fp_cat, children 2..7 call FUN_10117360(set 0..5). The
  rows read Alter Ego Points, Tank, Melee Fighter, Ranged Fighter, Offensive Caster, Healer, Support (windowps
  843..858). Message 6 is not handled: the generic close with SE 0003, as the registry flags lack bit 2.
- The close hook FUN_1014cb40 closes "menu    fe_main" by name, which does nothing by then.
- The other class the row names (vtable 0x10335638, DAT_10579600, destructor FUN_101480d0) is fp_info, the
  points / 1000 window of Alter Ego Points (draw FUN_1014d780). It is the previous build's class (vtable
  0x10334538 there) at a new address and is already drawn by `aepoints.rs`.

**s2c 0x08F (row 155).** FUN_100e5290 copies 0x2b dwords from the packet's +4 to session +0x2d67c, calls the
callback at +0x2d728 when one is set, and sets bit 5 of +0x40e65. The session's table set-up FUN_100e4340 and its
two resets (FUN_100e4420, FUN_100e44e0) zero the block and clear the bit, so every map connection starts without
it. The block, as its readers use it (FUN_10117af0 returns it only while bit 5 is set):
- +0x00, 8 dwords: bit n is set when celestite n (item 0x72f0 + n) is owned (FUN_10118110).
- +0x20, seven 0x14-byte records by set number. FUN_10117b10 maps set 0..5 to record 1..6; record 0 is never
  read. A record is ten slot bytes (FUN_10117a90: 0 a closed slot, else the slot's label) and the ten celestites
  worn (FUN_10117a30, 0 = none).

**c2s 0x0C5 and 0x0C6 (row 156).**
- 0x0C6 (FUN_100e5260, 4 bytes, no body) asks for the block. fe_equip's open sends it while bit 5 is clear.
- 0x0C5 (FUN_100e5200, 0x10 bytes): the record number (set + 1) at +4, ten celestites at +5, a zero byte.
  FUN_10117b70(set, slot, n) builds it from the block's record: with n not 0 the first slot already holding n is
  emptied, then the slot takes n (0 takes the celestite off). It fails without the block. Nothing changes on the
  client until the next 0x08F.
- Both are queued with FUN_100fc510(id, 1, 1).

**fe_equip (row 158).** Object DAT_104e2d20, vtable 0x10333fe8, constructor FUN_101170f0 (which also makes
fe_inven). The generic list class (FUN_101f7de0): ten rows shown, two cell columns from DAT_1036d18c (x 0 and 36),
rows 18 apart from y 0x13, the cursor band keytops3 428 at y 0x15 drawn whether or not the window has the keys
(+0x49 = 0). Layout (16, 48) 182 x 206, help 0xe 1106, title 0xd 201; registry flags 0x30002, group 0x1c.
- FUN_10117360(set) stores the set (+0x58), opens bluehelp at (16, 256), then fe_inven, then fe_equip on top.
- Open (FUN_101173d0): c2s 0x0C6 as above; +0x50 = sets may change, true in the Mog House (FUN_101cd640(0)) and
  not in Monstrosity (FUN_10097d50); +0x54 (the slot picked) = -1; title 0xd 0xc9.
- Each frame (FUN_101174b0 and FUN_10117580): the ten rows are rebuilt. A row with a slot byte holds cell kind 0xe
  with keytops3 565 + the byte (a 32 x 16 label) and cell kind 0x19 with item 0x72f0 + the celestite worn, both
  0x80808080; its help is 0xe 0x452 + set (FUN_101179d0). The list's count is the number of open slots. With the
  keys, bluehelp shows the cursor row's item (FUN_101ed8c0) or nothing (FUN_101ed990). The draw hook FUN_101176e0
  puts the set's caption, frames 211 + set, at (5, 2).
- Keys (FUN_10117750 under the list handler FUN_101f8280). Left / Right page only with Ctrl or Alt held (+0x47 =
  0), and the pre-filter FUN_10117980 takes Alt+Right / Alt+Left (key functions 0xb5 / 0xb6) for the next /
  previous set, (set + 1) % 6 and (set + 5) % 6, without a sound. The tenth child's Down link is child 1, so Down
  wraps there. Enter: a closed slot is the buzzer. With no celestite picked in fe_inven, the slot is picked, its
  celestite becomes fe_inven's wanted row (+0x54 there) and fe_inven takes the keys (SE 0002). With one picked, a
  change is refused outside the Mog House (system message 0xb2, buzzer); else 0x0C5 goes with that celestite, or 0
  when the slot already wears it, the pick is dropped and fe_inven takes the keys. Escape drops fe_inven's pick
  and hands it the keys (SE 0003), or closes the window. Message 8 (Num+, and the pointer over fe_inven while the
  mouse drives the menus, FUN_10127770) hands fe_inven the keys with SE 0013 when nothing is picked on either
  side, else the buzzer.
- Close (FUN_10117480): bluehelp, the title and fe_inven go.

**fe_inven (row 159).** Object DAT_104e2d24, vtable 0x10334058, constructor FUN_10117c30. The same list class:
eleven rows shown, columns from DAT_1036d194 (x 0 and 18), rows 18 apart from y 4, the band at y 6 only with the
keys (+0x49 = 1), Left / Right always page (+0x47 = 1). Layout (200, 48) 182 x 206; registry flags 0x10002, group
0.
- Rows (FUN_10117e60, see "List cell kind 0x4d"): one per owned celestite n = 1..0xff. Cell 0 is kind 0x4d, the
  half-size icon of item 0x72f0 + n; cell 1 is kind 0x19, its name. The name is 0x80804020 on the picked row (+0x50
  is the row's position), 0x80509050 when the current set wears n (FUN_10118150), and otherwise 0x80808080 only
  when fe_equip's +0x50 is set, the item's level byte (the first byte of its record's +0x14 block) is not above
  the main job's level (FUN_101181a0) and bit set + 1 of the block's second byte is set (FUN_101181d0); else
  0x80404040. A wanted celestite (+0x54) moves the cursor to its row (FUN_101f8690) once.
- Keys (FUN_10118260). Enter: refused outside the Mog House (message 0xb2, buzzer); a grey row is the buzzer. With
  no slot picked in fe_equip the row is picked, the celestite becomes fe_equip's wanted one (+0x60, the cursor
  goes to the slot that wears it) and fe_equip takes the keys. With a slot picked, 0x0C5 goes for that slot with
  the celestite, or 0 when the slot already wears it, the slot pick is dropped and fe_equip takes the keys. Escape
  with nothing picked closes fe_equip (and so both); with a slot picked it drops that pick and hands fe_equip the
  keys. Message 8 hands fe_equip the keys with SE 0013 when nothing is picked.
- bluehelp in item mode (FUN_101edad0) draws the item's description lines from (4, 4), 16 apart, in a frame 16 a
  line + 8 high and at least its layout's height.

**Ours.**
- `net.rs` reads 0x08F into `CelData`; the zone-in handler drops it with the party roster, as the session's zeroing
  does. `celestite.rs` sends 0x0C6 and 0x0C5.
- `status.rs`: child 13's gate takes either key item, and Enter opens fe_main. With game files older than
  30261102 there is no fe_main layout and the row opens fp_cat as before.
- fe_main, fe_equip, fe_inven and bluehelp are drawn from their layouts with the rules above; the mouse follows
  the other list windows (hover moves the cursor, a click is Enter, a right click Escape). The pointer anywhere
  over the other list is message 8 every frame (FUN_101174b0 / FUN_10117d90, FUN_10127770, FUN_1011a0a0), resting
  or not, as retail: after Num+ the keys come straight back, and with a pick held the refusal buzzes each frame.
- The modern layer shows the same state as a panel (docs/modern-ui.md, "Trust Ascension").
- Tests: the block's layout, 0x0C5's body, the name colours, both pick orders, the refusals, the cursors and set
  switch, and the layouts in the game files (`layouts`, real files only).

**Open.** LandSandBoat registers 0x0C5, 0x0C6 and 0x08F but answers nothing yet, so the lists stay empty on it and
the windows were not checked against a server. Which key (if any) besides Num+ and the pointer sends message 8 to
these two windows was not traced further. What the fifteen slot labels (keytops3 566..580) say is drawn, not read.

## Find Member: Refine over the party menu (2026-11-22)

<!-- dll-build: 30261102_0 -->

- The party menu's row handler (FUN_102074e0 / FUN_10207720) runs Find Member (FUN_10206270) and leaves `prty*`
  open: the condition is built by FUN_1020bc10 (status 0x8020 through FUN_10107fc0), searched with mode 1
  (FUN_1020bfe0), and the results take title 0xd 0x13. Nothing closes.
- Enter on the results header (scresult's handler FUN_1020d860) opens `menu    scsibori` for modes 1 and 2
  (FUN_1015f920) over what is open, so the party menu, the results and Refine are all up at once.
- The classic UI drew them that way already. The modern window panel drew the party menu and returned, so Refine had
  the keys but was never shown; now the party menu yields the panel while Search is refining.
- Not traced: a results row of type 2 opens sccomite / sccompar / sccomls (refine by comment genre, mode 2).
- Not checked in game.
