# Chat, the log and text

The log windows, the chat line, text commands, auto-translate, the message formatter, in-line codes.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Text commands (2026-10-23)

From the text command spec (scratchpad textcmd/SPEC.md); client/textcmd.rs.
- FUN_10080dc0(line, mode): mode 0 menus, 1 typed, 2 macro, 3..7 sub-target re-runs. Trim; a line without '/' gets the
  chat mode's prefix; the tag pass (FUN_10076ab0); a 150-byte cut (FUN_100769f0, never inside a character); tokens
  (FUN_10076830: spaces, tabs too outside typed lines, quoted tokens run to the matching quote and lose it, at most 17);
  the name looked up exactly and case-sensitively in the table at 0x10355408 ({char name[0x14], i16 id, u16 flags},
  first entry "/ver", then "/say"; 277 entries ending with an empty name, id 0x1d4, then a negative id). There is no
  /y (only /yell); /h is /help. An unknown command prints nothing; a handler failure prints ">> expanded line" + group 9
  0x78 (menu lines only 0x78), log mode 0x9d.
- Flags: 0x02 allowed with the sub-target cursor up, 0x08 name tags, 0x10 UI free (group 7 0x42 while the full log is
  open), 0x20 dead, 0x40 mounted, 0x80 event, 0x100 target command (<t> <me> <bt> <pet> <scan> <ht> <lastst> <ft> stay
  literal for the resolver), 0x1000 no gate. State gate FUN_10081230: group 7 0x4f dead, 0x4b mounted, 0x4d fishing,
  0x43 event. Status gate FUN_101cc0d0(mask): 0x10 healing 0x51, 0x20 sitting 0xa0, 0x01 mounted 0x4b, 0x02 fishing
  0x4d, 0x04 synthesis 0x4e, 0x08 zone flag 0x100 0x44.
- Target resolver FUN_1007a1c0(text, fallback, wide): the tags, then a name normalised by FUN_10077c30 (3..15 ASCII
  letters -> Xxxx) over PCs 0x400..0x6ff only (NPCs and monsters can't be named), with `wide` also 0x700..0x8ff when
  ours / the party's (inf: +0x12c bit 22 / FUN_1008e260), a numeric server id in internal modes, else with `fallback`
  the current target.
- /ma /nin /so (FUN_1007b710, gate 0x7f): spell name case-insensitive exact (55702), type filter 4 / 5, learned bit
  (s2c 0x0AA, 128 bytes) and FUN_1022b7d0's level rule, then the target (no fallback, wide); 0x01A category 3, u32
  spell id @0xc, ground offset floats @0x10. /ja /pet (FUN_1007b900): ability records 0x200..0x3ff (not +0xe
  hidden) then 0x400..0x5ff, category 9, param id - 0x200; a job ability must be in 0x0AC's job ability bits (bit =
  id - 0x200; pet bits are LSB id - 496, not checked: inf). /ws (FUN_1007b820): engaged only (group 7 0x52), records
  0..0x1ff, no learned check, category 7; retail sends ids above 0xff as id + 0x2000, LSB reads the id as is, ours
  sends it unchanged. /attack on|off|<target> (group 7 0x95 not attackable, 0x0F when engaged), /assist (0x0C, nothing
  while engaged), /target, /check /checkname /checkparam (0x0DD kind 0 / 1 / 2), /ra (0x10), /help (5 on self),
  /random (0x0A2), /echo (mode 0xce), /sit (0x0EA). Echo: linkshell "[1]<Name> text", yell "Name[Zone]: text".
- Spell records: file 81 chunk 0x49, 1024 x 100 bytes; ability records chunk 0x53, 0xb00 x 0x30 bytes; each record
  unmasked by FUN_1021e870 (rotate by (popcount b2 + b12 - b11) % 5; bytes 2, 11, 12 untouched). Spell: +0 id (= its
  record index and name index), +2 type (1 white .. 8 trust, ids 896..1023), +4 element, +6 targets, +8 skill, +0xa
  MP, +0xc cast, +0xd recast, +0xe 24 x i16 job levels (job 0..23, -1 none), +0x5c job point mask.
- LSB's !addalltrusts adds with sendUpdate false: no new 0x0AA until the next zone-in, so the client refuses them
  until then (retail would too). Trusts can't be called in towns (the server refuses).

## /jump (2026-10-23)

- /jump (id 0x35, FUN_1007c4f0): needs SendResRdy sent (FUN_100882c0) and status gate 0x77; status 0 or 1 sets our
  actor +0x13c bit 22, else the handler fails. Per frame FUN_1008b410 (called from the actor update FUN_1008e9a0)
  turns bit 22 into bit 21 and, for our actor, sends c2s 0x11D {u32 UniqueNo, u16 ActIndex} (0xc bytes,
  FUN_100a2720). s2c 0x11E (LAB_100a2760, ActIndex @4) sets bit 22 on that actor. FUN_100c63d0 sees bit 21, clears
  it, and when no jump runs sets draw actor +0x8bc = 32.0 ticks (+0x8b6 = 1, the landing step flag); it counts down
  by the frame ticks. While it is >= 0, FUN_100c8930 (LAB_100c8dde) replaces the stand / walk motion with "jmp*"
  (status 1) or "jmp " at rate 1.
- LSB pushes 0x11E with CHAR_INRANGE_SELF, so the jumper gets it too; by the logic above that would send 0x11D
  again every time, so ours ignores our index *(inf: retail's server likely does not echo)*.
- Ours: Actor.jump, the motion "jmp" (prefix); the landing flag is not used. Live: Lnxcsfix in the Mog House,
  /jump twice, "idl -> jmp -> idl" after 32 ticks.

## Chat log fixes, first batch (2026-10-23)

- Talk (FUN_1007bf30): mounted (FUN_101cbe50 / FUN_101cbe60) refuses with group 7 0x4b before anything else; out of
  range (6.0, _DAT_1032cf50) prints system message 9 "Target out of range." (FUN_100a1ab0, file 7031). It printed
  battle message 9. Invisible (own +0x128 bit 6, 7031 0xac) not done: we do not keep that flag.
- /party (FUN_100e3400): fewer than 2 in the party (FUN_100e8f70(5)) prints 7031 0x24 "There are no party members."
  and sends nothing; the caller still echoes the line. /linkshell (7031 0x25, FUN_100e9730) not done: the
  equipped linkshell (s2c 0x0E0) is not kept.
- MsgShift (inferred): ids outside the matched segments take the nearest segment's delta (a gap of up to 8 just
  before one takes the next one's). Every zone's table is delta 0 for this install, and 263 LSB ids in 147 zones
  were dropped (zone 101: 141 "Nothing happens...", 6409, 6417 "Obtained: <item>.", 6420 now show).

From the research notes:
- The audit listed every client-side printer call, the text command table 0x10356e30 and the refusal table 0x103763b0.
  The MsgShift losses by LSB message: ITEM_CANNOT_BE_OBTAINED 144, NOTHING_HAPPENS 32, ITEM_OBTAINED 23, GIL_OBTAINED
  23, KEYITEM_OBTAINED 22, and others (263 ids in 147 zones).
- /linkshell's 7031 0x25 applies to the chat kinds 5 / 0x1b / 0x1e (FUN_100e3400); the packet is not sent and the echo
  still prints. That the invisible refusal (our +0x128 bit 6, 7031 0xac) means invisibility is inferred.
- /equip refusals: group 7 0x8e (FUN_1007b390), 0x8b / 0x98 / 0x99 (FUN_101327d0).

## Treasure pool lines: s2c 0x0D2 / 0x0D3 (2026-10-23)

- 0x0D2 (LAB_100ecb30; LSB 0x0d2_trophy_list): Gold @0xc > 0 prints 7031 0x13 (actor us, target TargetUniqueNo
  @8, Para0 the gil). TrophyItemNo @0x10 != 0 fills slot TrophyItemIndex @0x14 (G+0x19520 item, +0x1956c the source
  actor) and, with a TargetUniqueNo (LSB sends 0 for the pool resent at zone-in), prints 0x10 "You find X on Y."
  or, IsContainer @0x16, 0xda "You find X in the Y." (actor none, target the source, Para0 the item). Item 0 clears
  the slot.
- 0x0D3 (LAB_100ecf80; LSB 0x0d3_trophy_solution) by JudgeFlg @0x15: 0 a lot, 1 won, 2 won but refused, 3 lost.
  The lot line (0 and 1, when EntryPoint @0x12 is not -1 / 0 and sLootName2 @0x26 is set): 0x11 (0x82 without
  EntryUniqueNo @8) "X's lot for the Y: N points.", string slot 2 the points ("%d", 0x10352ff0), slot 3 the lotter's
  name. Won: then 0x12 (0x83 without LootUniqueNo @4) "X obtains Y.", slot 2 sLootName @0x16. Refused: 0x0f with the
  winner, else 0x1f. 1..3 clear the slot; 3 prints nothing in the client. FUN_100a1ab0's message: +0 actor, +4
  target, +8 id, +0xc Para0, +0x20 / +0x30 string slots 2 / 3.
- Not done: the treasure pool window, lot / pass (c2s 0x041 / 0x042), the pool's timers.

## s2c 0x017 chat lines and our echoes (2026-10-23)

- Handler LAB_100e37a0 (registered all.c 167487, no C body) -> printer FUN_100d9b20 (all.c 161041) -> FUN_10127c00
  with the kind's mode. Layout: Kind @4, Attr @5 (bit 0 GM: "[GM]", skips block list and spam filter; bit 3 a
  window, not the log), Data u16 @6 (yell zone; assist: mastery, mentor rank), name @8 (15), text @0x17 (150).
- Kinds (byte table 0x100e3de8, jump table 0x100e3da0) -> line, mode: 0 / 0x18 "%s : %s" 9; 1 the same, 10; 3
  "%s>> %s" 0xc (and 0x15) feed the tell history; 4 "(%s) %s" 0xd; 5 / 0x1b / 0x1e "[1]" / "[2]" / "[3]<%s> %s"
  0xe / 0xd6 / 0x79 (no prefix in PvP, FUN_100e3750); 6 / 7 "----== SystemMessage ==----" then the text, 0xc8; 8
  "%s %s" 0xf; 0x1a "%s[%s]: %s" 0xb (zone from the place names, else group 9 0x40); 0x21 "{%s} %s" 0xd4; 0x22 /
  0x23 rank icon 0xEF (mentor x 10 + mastery + 0x24, 0x2f..0x4c) then "%s(J) : %s" / "(E)", 0xdc / 0xde; 0x19 "%s :
  %s" or the text alone; NS kinds 0xd..0x10, 0x1c the text (9 / 10 / 0xd / 0xe / 0xd6), 0x11..0x17, 0x1d, 0x1f,
  0x20 the text, 0x79. Dropped: 2, 9..0xb, 0xc (the GM prompt menu), past 0x23.
- Echoes (all.c 90072..90740), our name and the text: say "%s : %s" 1, shout 2, yell "%s[%s]: %s" 3, tell
  ">>%s : %s" 4, party "(%s) %s" 5, linkshell "[1]<%s> %s" 6, linkshell 2 0xd5, unity "{%s} %s" 0xd3, assist
  "%s(J) : %s" 0xdb / "(E)" 0xdd, emote "%s %s" 7. Colours by mode through the mode table; config 0xcb / 0xcc are
  colour ids 0x70 / 0x71 (FUN_10129f80).
- Not done: the block list (FUN_100e0a50), config 0xce's spam filter (kinds 1, 0x1a, 0x22, 0x23), PvP (s2c 0x0B4
  u16 @0x10), the echoes' rank icon, the profanity mask, the line cut at a control byte, Shift-JIS text (we decode
  UTF-8), c2s 0x0B5 / 0x0B6 at 150 bytes (ours 127).

From the research notes:
- The printed name is 7F FC + name + 7F FB (FUN_100da580, strings 0x10331808 / 0x1033180c); the pair draws nothing
  *(inf: it lets the log find the name)*. The block-list check skips kind 0x19 and GM lines.
- Spam filter (not done): kinds 1, 0x1a, 0x22, 0x23 only (byte table 0x100e3d7c by kind - 1), not for GM lines.
  FUN_100da5e0(name, text) reads config 0xce (1 hide, 2 replace, 0 off) and tests the text with FUN_101bceb0: 1 drops
  the line; 2 replaces the text with group 9 0x159, and the filtered formats put the icon 0xEF 0x4D before the name:
  "%s%c%c%s : %s" (shout, printed through FUN_100d9e50), "%s%c%c%s[%s]: %s" (yell), "%s%c%c%c%c%s(%c) : %s" (assist
  with a rank icon, else "%s%c%c%s(%c) : %s").
- Printer FUN_100d9b20: prints only in game states 0x60 / 0x70 (the value at DAT_10456a28) and returns 1 either way.
  Mode byte 1 is a flag byte: 0x80 the Attr GM bit, 0x40 for the NS and system kinds, 0x20 when a 0x22 / 0x23 line holds
  0xEF 0x2f..0x4c *(inf: read by the log; not traced)*. Kinds 6 / 7: FUN_10127c00 drops modes 200..201 while
  FUN_101d29c0(mask) is true (the mask is lost in the decompile). Kinds 9..0xb are consumed with nothing printed; 0x1e
  (linkshell 3) has no case in FUN_100d9b20: mode 0x79, flag 0x40.
- Profanity mask (not done): FUN_101ba200 -> FUN_101ba350 masks words in place from vulgar2.dic ("Vulgar", object
  DAT_10662db8, FUN_101ba390) while that object's mode (+4) is 0 *(inf: the profanity option)*; on the kinds with a
  speaker (0, 1, 3, 4, 5, 8, 0x1a, 0x1b, 0x21, 0x22, 0x23) from the line's first ':' or ' ', on the NS kinds 0xd..0x10
  and 0x1c the whole line, others not.
- The line cut (not done): for every kind but 0x22 / 0x23, FUN_1018fc40 cuts the formatted line at the first byte
  FUN_1018fa20 rates 2 or 3: 0x1E, 0x1F, 0xEF, any other byte below 0x20 but 0, '\n' and '\r', and 0x7F not followed
  by 0xFB / 0xFC; 0xFD auto-translate blocks stay. Lines with an icon (filtered shout / yell, assist) sanitise only
  the name and the text.
- Mode -> colour id (config): 1 / 9 0x54 (0x1b), 2 / 10 0x55 (0x1c), 3 / 0xb 0x6c (0x9b), 4 / 0xc 0x56 (0x1d), 5 /
  0xd 0x57 (0x1e), 6 / 0xe 0x58 (0x1f), 7 / 0xf 0x59 (0x20), 0xd3 / 0xd4 0x6d (0xb0), 0xd5 / 0xd6 0x6e (0xb3), 0xdb /
  0xdc 0x70 (0xcb), 0xdd / 0xde 0x71 (0xcc), 0x79 0x6a (0x31), 0xc8 / 0xc9 0x51 (palette only).
- Echoes use our name (G+0x3c3a4) and the typed text (not the converted send buffer), printed with
  FUN_10127c00(line, {mode, 0, 0}, 0, 1, 0) only when FUN_100e3400 returns 1; an empty converted text sends and echoes
  nothing. Command 0xe (no name in the table, FUN_10079000) sends kind 0x18 and echoes "%s : %s" in mode 1.
  /linkshell and /linkshell2 send kind 0x18 in PvP (which skips the linkshell check) and echo without the "[n]".
- The echoes' rank icon (not done): only when our mentor rank (G+0x40deb, s2c 0x01B @0x65) and mastery rank
  (G+0x40dec, @0x66) are both non-zero and FUN_100e47c0(8) (s2c 0x0B4 byte 7 bit 1, MentorFlg): "%c%c%s(J) : %s" /
  "(E)" with 0xEF R, R = mentor x 10 + mastery + 0x24 kept in 0x2f..0x4c, else 0x2f; an echo has no GM part.
- c2s 0x0B5 (FUN_100e3400): kind @4, 0 @5, text @6, at most 150 bytes. Kinds 5 / 0x1b / 0x1e with no such linkshell
  (FUN_100e9730(0, 0, 0, n) != 1) print system 0x25 and return 1 without sending (the echo still prints).
- The tell (FUN_100785a0): more than 2 arguments; a bad name (FUN_10077c30) prints group 9 0x65; c2s 0x0B6
  (FUN_100e3570): byte 4 = 3, byte 5 = 0, name @6 (< 16 bytes), text @0x15 (<= 150); a non-Japanese client
  capitalises the name's first letter (a..z) in place, and the echo shows that name; after the echo FUN_1018d6e0 adds
  it to the sent-tell list. Incoming kinds 3 and 0x15 feed the tell history FUN_100e3e10 (FUN_1018dba0, 8 x 16 bytes,
  most recent first).

## s2c 0x027 / 0x043, zone text colours, 0x009 keys (2026-10-23)

- Current handlers (FUN_10094190, all.c 114176..114187): 0x036 100a0ef0, 0x043 100a1070, 0x02A 100a12a0, 0x027
  100a1dc0, 0x053 100a2000; 0x009 LAB_100fbd40 (FUN_100f9b20, all.c 183449). Older MODLOG addresses for these are
  the 2019 build's.
- 0x027: UniqueNo @4, ActIndex @8, MesNum @0xa, Type u16 @0xc, Flags @0xe, Num1[4] @0x10, String1[32] @0x20,
  String2[16] @0x40, Num2[8] @0x50. Zone dialogue by MesNum as 0x036; String1 -> string slot 0, Num1 -> num 0..3,
  Num2[4..7] -> num 4..7 (Num2[0..3] unread). Prefix "%s : ": bit 15 clear String1's, or with String2 / Flags 1 the
  NPC's name (a PC id: String2); bit 15 set: String2 when set and Flags 2. LSB: messageName (Type 4), fishing
  catches (Type 0), caskets / treasure / assault / nyzul loot. E.g. 236 #7164 "Lnxtest caught a moat carp!".
- 0x043: UniqueNo @4, ActIndex @8, MesNum @0xa, Type u8 @0xc, sName[16] @0x10 -> string slot 0; else 0x036's path
  (LSB: fishing's monster / large box).
- Every zone line's mode: Type below 8 by table 0x1035b944 (8e a1 90 91 92 a1 94 95), else 0; a `1f xx` in the text
  overrides it. Bit 15 clear needs the speaker here with that id and index, else the line is dropped (ours keeps a
  0x02A line that names its speaker). Not done: the event-lock drop ((DAT_104808fc | DAT_1047fb40) & 0x40).
- 0x009 Data @0xd: keys found anywhere (strstr): CasUniqueNo, TarUniqueNo (stored over CasUniqueNo), Para0..3, Mode
  (atoi), string2 / string3 (24 bytes to a space / tab / NUL). 7031 line: actor from Cas (none for 0), target none,
  work Para0..3, string slots 2 / 3. /random: 88 "Dice roll! X rolls N!". Not done: the block list (Attr 0x10),
  SysMesFilterLevel (s2c 0x0B4 ConfData byte 1 bits 3..4 against table 0x1035b950), the Mode key.

From the research notes:
- 0x027 (handler 0x100a1dc0): with bit 15 clear the line needs ActIndex < 0x901, an entity there and its id ==
  UniqueNo != 0, else it is dropped. DAT_104804cc (the talking actor) = 0, so no talk motion (inf); the line goes
  through FUN_100ad660 with no name (+0xc10 empty), so `{speaker}` (code 0x09) and 7f 93 get nothing. The String1
  prefix is replaced (when String2 is set or Flags & 1) by the speaker's name: an NPC / mob id (& 0xff000000) by
  FUN_100a1d50 (entity by id, else the zone NPC list DAT_10487e60, else ""); a PC id by String2, else FUN_100a1770
  (the roster, then the entities); cut at 31 characters. Slots 1..3 and work[5] are left stale (use empty / 0).
- 0x043 (0x100a1070): bit 15 clear sets DAT_104804cc = ActIndex and prints with the speaker (FUN_100ad5e0); bit 15 set
  prints with no prefix, the object's name being the entity's at ActIndex, else sName, else none. String slots 0..1
  are saved and restored around it.
- The event lock: DAT_1047fb40 = the event's Mode (G +0x40d94, set at the event start), DAT_104808fc set by event ops
  (FUN_100b6180); both 0 outside events; the same test in 0x036 / 0x043 / 0x027.
- Queue entry FUN_100c3060 +0x47 (p5): 0 prints to the log (FUN_10127c00); non-zero puts the text in DAT_10489108 with
  DAT_104898f8 = 1, read by the event op at thunk_FUN_100b25f0 as a choice window's text (inf). 0x009's Mode key feeds
  p5; LSB never sends it.
- 0x009's block list: Attr 0x10 drops a line whose UniqueNo FUN_100e0b20 finds on the list (G = DAT_104dfd98, the list
  at G +0x1a6a0; while it is not loaded (G +0x1a698 != 1) it asks c2s 0x03C and shows the line); FUN_100a1a00 drops
  MesNo 0x59, 0x5a, 0x64..0x67 when the actor's name (not ours) is on the list (FUN_100e0a50). The builder
  FUN_100a1ab0 returns at once while DAT_104859e4 != 0.
- SysMesFilterLevel (FUN_100a19b0): MesNo < 0x146 is dropped when table 0x1035b950[MesNo] (signed) < (G +0x2cfd9 >> 3)
  & 3 (SAVE_CONF, from s2c 0x0B4 @4, sent back by c2s 0x0DB). Entries other than 3: 7, 8, 35, 118..121 -> 2; 89, 264
  -> 0; 90, 91 -> 1. Level 0 drops nothing.
- LSB's 0x009 with four Para values sizes the packet (0x10 + strlen / 2) & 0xfe, shorter than its text, so the tail is
  cut on the wire; with a character and any other message id it sends no Data.

## The server message: c2s 0x04B / s2c 0x04D, /servmes (2026-10-23)

- FUN_100955d0 (all.c 114627) runs "/servmes" once per lobby login, on the first zone (DAT_10487e90 per zone, and
  *(0x1048fe10 + 0x10), set on the lobby -> game step, cleared by a zone change or logout), from the zone set-up
  (FUN_10094190, EventNum 0) or the event's end (FUN_100ae3f0). /servmes and /smes (id 0x107, flags 0x61) ->
  FUN_10080340 -> FUN_100a3040: a transfer unless one runs (DAT_10487f08), kind 1, a 0x400 buffer, language 2.
- c2s 0x04B (FUN_100a2aa0), 0x18 bytes: Command (1 first, 2 the rest), Result 0, kind 1, language 2, i32 timestamp,
  size_total, offset, data_size (0xec pieces). After the first reply up to 4 pieces at once (FUN_100a2b20); a piece is
  asked twice at most, again after 3 s; 450 ticks without a reply start over, twice at most, then silence.
- s2c 0x04D (LAB_100a2f70 -> FUN_100a2dd0 for Command 1 / 2): Command @4, Result @5, kind @6, language @7, timestamp
  @8, size_total @0xc, offset @0x10, data_size @0x14, data @0x18; any check failing (timestamp, kind, language, the
  piece's offset, size_total over 0x400) ends it silently.
- FUN_100a3160: group 0xa 0x22 "<<< Welcome to %s! >>>" (the world's name), then the text by FUN_100a3240 (segments
  ending after BEL / CR / LF), all mode 200; printed every time, no "seen" check. LSB: one 236-byte piece per
  request, a repeated offset unanswered (servmesLastOffset_).
- Ours: the request also waits for the message tables; real time for the timeouts (retail counts ticks, at least
  one a frame).

From the research notes:
- The transfer is a generic "fragments" task (vtable 0x1032d6d4, 0xf0 bytes, one at a time in DAT_10487f08). Its
  other user is kind 2, the fishing ranking (FUN_100a3310 from the event op FUN_100bbaf0; not done): chunk 0xb4, a
  0x28-byte header at +0x18 and data at +0x40, status-only replies Commands 10..13 -> FUN_100a2d20.
- DAT_10487e90 is cleared only by the zone-load reset FUN_10093720 (every 0x00A load). `*(0x1048fe10 + 0x10)` is set
  in top-level state 5 (lobby -> game, FUN_10011a00) and cleared in states 0xb (logout to the lobby), 0xc (zone
  change), 0xd (title): "first zone since the lobby" is our name for it (inferred). If the login event zones before it
  ends, no message.
- /servmes 0x10356d40 and /smes 0x10356d58 (id 0x107, flags 0x61: 0x20 dead ok, 0x40 mounted ok, no 0x80 so refused
  with 7 0x43 in an event). FUN_10080340 returns success whatever happens.
- Language FUN_100a30e0: config language L (DAT_10456a28 + 8; with +0x18 bit 7, 2 / 3 become 1): 0 -> 1, 1 -> 2,
  2 -> 3, 3 -> 4, else 1. LSB answers an empty message to anything but 2.
- Task (ctor FUN_100a2790): +0x34 idle ticks, +0x38 starts left (2), +0x3c timeout 450, +0x40 sends per slot (2),
  +0x44 resend after 3 s, +0x48 the block (DAT_104808b0), +0x50 / +0x54 done / fail callbacks, +0x58 state (1 first,
  2 the rest, 0xe finished), +0x5c timestamp, +0x60 size_total, +0x64 chunk, +0x68 assembled, +0x6c requested, +0x70 4
  slots x 0x20. Per frame FUN_100a2840; resends FUN_100a2a20 (whole seconds, `now - sent > 3`); a slot out of sends
  adds 450 to idle, which forces the restart / fail branch next frame.
- Data reply FUN_100a2dd0: header FUN_100a2c30 (ts > 0, size_total >= 0, Command == state, kind, language), range
  FUN_100a2c70 (assembled <= offset <= requested, all within the 0x400 buffer), slot FUN_100a2be0 (same Command and
  offset). So a message over 0x400 bytes (NUL included) shows nothing; a stray or duplicate reply or a changed
  timestamp fails the whole transfer; an empty message (size_total 0) prints the header only; Result @5 is not
  checked. Done FUN_100a29b0, fail FUN_100a29f0 (callback LAB_100a3130 prints nothing).
- Header FUN_100a31d0: the name is the world-list record `DAT_104df770 + 0x13840 + world * 0x8c` (FUN_100efcc0; the
  name at +0 inferred). Printed with FUN_10127c00(.., {200, 0, 0}, 0, 1, 0): param 5 = 1 expands auto-translate
  phrases.
- Lines FUN_100a3240: a segment also ends at 0x7ff bytes; a Shift-JIS lead byte with no room for its trail byte is
  cut. Each segment keeps its terminating byte; what the log does with it is not traced (ours strips it, inferred).
  "a\r\nb" gives "a\r", "\n", "b": the lone "\n" is probably an empty line (inferred).
- Mode 200 is colour id 0x51 of table 0x1036e888 and is not timestamped by FUN_101273c0. FUN_10127c00 drops modes
  200..201 while DAT_1066318c & 8; the only setter in this build is FUN_101d2260(0x1000, 0) (inferred: a debug
  switch, never set).
- LSB's offset dedupe: a retail resend of the same offset gets no answer, nor does a restart at offset 0 when 0 was
  the last served, so the transfer fails; a multi-chunk transfer that dies keeps its last offset stored, and a later
  request for that same offset is ignored until another offset is asked. LSB sends data_size = min(236, size_total -
  offset), ignoring the asked size; size_total counts the NUL.

## The log opens full at login (2026-10-23)

- Log window 1 (logwindo, name getter FUN_101618a0 in 30261006): its setters for the max lines, min lines and
  seconds per line (FUN_10162e60, FUN_10162ea0 and siblings) end in FUN_10162ef0: open ticks (+0x34) = ticks per
  line (+0x54) x max lines (+0x4e). The settings are applied at login, so the log comes up at its full height and
  shrinks from there (user-confirmed on retail). Per line FUN_10162560 adds one period (capped); Escape
  FUN_101624b0 takes one off.

## Auto-translate: the dictionary and the phrases in the log (2026-10-23)

- Dictionary: language slot 0x18 (English file 55665, ROM/168/25.DAT), loader FUN_101bb7a0: groups of a 0x4c-byte
  header (kind 2, language 2 for English, group id, 0, title[32] "【Greetings】", completion[32], u32 count, u32
  bytes) then entries (kind, language, group, phrase id, u8 length, text; languages 1 / 4 add a second string).
  42 English groups, 2685 phrases; @A / @C / @J / @Y texts name a place (group 0x14), spell, job (group 0x12) or
  ability by hex id. Ours: dat/autotrans.rs, loaded with the battle messages.
- A block in text is FD kind lang hi lo FD (kind 2 a phrase: group, id; 0 the group itself; 7..0x12 items, 0x13..
  key items, 00 bytes written as FF with kinds +1 / +2 / +3; 6 a variable block). Resolver FUN_101bc100 ignores
  the language byte (the client's dictionary answers). The log (FUN_10127c00 param 5 -> FUN_101ac990) shows a block
  as its text between EF 27 / EF 28 (the green / red brackets); an unknown block cuts the line there. Ours keeps the
  four inner bytes as U+100000 + 0x100 x position + byte through decode_sjis / encode_sjis and expands chat lines
  in push_chat_mode.
- Not done: input (Tab completion, menu fep, the category list), the item / key item groups built at run time, the
  coloured form in the line being typed, kind 6.

From the research notes:
- Slot 0x18 by language (FUN_1025b580(0x18), tables FUN_1025b510; group language byte in brackets): ja 55545
  (ROM/168/24.DAT, 1, every entry with a kana reading), en 55665 (ROM/168/25.DAT, 2), de 55785 (ROM/176/96.DAT, 3), fr
  56205 (ROM/178/35.DAT, 4, with unaccented forms). ja has the same 42 groups / 2685 ids. A fifth name kind, `@M`
  (region names, group 0x13), is never used by the English file (237 @A, 311 @C, 22 @J, 713 @Y).
- Loader FUN_101bb7a0 keeps a group when its language byte is the dictionary's (D+4 = client language + 1) or its kind
  is 1, at most 0x41 groups. Group object 0x1f0 bytes (vtable 0x10337b4c), load method FUN_101baac0: the group is
  itself word 0 (text = title, key = completion, a 6-byte `FD id FD` copy at +0x2c); words array +0x18 (count +0x1c),
  so phrase id N is words[N] (FUN_101bae40 indexes directly); sorted array +0x20 (count +0x28) by key:
  case-insensitive in English (FUN_10325d40, a strnicmp *(inf)*), strncmp in Japanese, FUN_101c88a0 (accent folding
  *(inf)*) in German / French. Entries of kinds 7..0x12 never have the second string.
- Word record (FUN_101bc740, 0x18 bytes, vtable 0x10337ba0): +4 text, +8 its length, +0xc key, +0x10 its length, +0x14
  the 4-byte id. FUN_101bc520 builds the global sorted list (dictionary +0xc, count +0x14) of every group's words,
  titles included, minus empty words and 6-byte words starting 0xFD.
- The two built-in groups (not done here), rebuilt by FUN_101bb740 whenever the root category list opens (Tab with an
  empty word and no category, FUN_101bba90), then the global list:
  - Items (FUN_101bb2b0): header kind 7, group / id bytes 0, title / key group 0xb 0x91 "〔Items〕" / 0x92 "items".
    Entries from the 200-slot item record cache DAT_10601468 (0x294 bytes a record, name +0x1b4, lock byte +0x1b3;
    FUN_101bb130 counts, FUN_101bb1a0 writes), skipping empty slots, names starting '.', and ids 0x7400..0xfffe
    (FUN_101bb100). The cache holds the item records last looked up (bags, equipment, shops) *(inf: what fills it;
    round robin by DAT_10621814)*. Ids avoid 00 bytes: `07 LL hi lo`; id 0 `08 LL FF FF`; hi 0 `09 LL FF lo`; lo 0 `0A
    LL hi FF` (LL the language byte).
  - Key items (FUN_101bb680): header kind 0x13, title / key 0x93 "〔Key Items〕" / 0x94 "key items". Entries from the
    key item table (FUN_101549e0 count, FUN_101549f0(i) id, FUN_10154550(i) name) that FUN_1022aff0(i) accepts *(inf:
    owned)*, stopping at the first id 0x181..0x183 *(inf: why)*, at most 0xfe (FUN_101bb430, FUN_101bb4b0); kinds 0x13
    / 0x14 (id 0) / 0x15 (hi 0 -> FF) / 0x16 (lo 0 -> FF).
  - The category list (no word, or no match) is every group's title in load order: the 42 file groups, then Items and
    Key Items *(inf: the order of the two)*.
- Blocks: detection is only byte == 0xFD (FUN_101ad1b0); the closing FD is not checked and a block is always 6 bytes
  (FUN_1018fa80). FUN_101acf60 normalises kinds 7..0x12 to 7 and >= 0x13 to 0x13; any kind <= 5 is a phrase. Kind 6
  (not done): `FD 06 .. .. .. nn <nn bytes> ..`, consumed as nn + 7; its contents may hold blocks and are expanded
  recursively, without braces at its level (FUN_101ac5e0). The input code never makes one *(inf: from servers /
  scripts)*.
- Resolver FUN_101bc100: with no dictionary loaded the text is the Japanese literal at 0x1037c9cc ("dictionary not
  loaded"); an item with no record (FUN_1015bc40) or a text that does not fit gives -1, and the line ends there.
- Expander FUN_101ac990(out, cap, src, len, braces, colour): the block's language byte is replaced by the client's
  (*(E+0x3c)+4) before resolving; that is the whole "translation". Param 7 wraps the text in 7F 69 .. 7F 64 (inside
  the braces when both are set).
- Callers with braces: the log add FUN_10127c00 when its param 5 is 1 (every chat line, the tell echo ">> %s : %s",
  most system chat); FUN_100d9b20 (s2c 0x017, and 0x0CA, the bazaar / inspect message *(inf: LSB's name)*);
  FUN_101dd780 (linkshell message lines, chat mode 0xcc, 40 bytes a row, each row expanded alone *(inf: s2c 0x0CC)*);
  FUN_101ddcb0 (41-byte texts in the same module *(inf: the linkshell message window)*); FUN_101a5af0 (the macro
  editor's lines); FUN_100da5e0 (a copy of incoming chat handed to FUN_101bceb0 when config 0xce is 1 / 2; purpose
  unknown). Colour without braces: FUN_101b5470 (the line being typed). Neither: the candidate list (FUN_101b4910),
  the shared one-line entry popup (FUN_101c5be0 / 5e50 / 5ec0 / 5f30), a text command argument (FUN_10076ff0 case
  0x1f, so `/ma <Cure phrase> <t>` works), the macro runner's `/wait` check (FUN_101a2480: strstr "<wait" on the raw
  line first), the outgoing line (FUN_101ad4b0).
- No 0xFD handling was found on the event message path: NPC text has no phrases *(inf: absence)*.
- Macros: mcr*.dat lines are raw bytes and may hold blocks; the runner sends them raw (FUN_10080dc0 -> FUN_101ad4b0).
  The editor shows them with braces and edits them in the popup FUN_101c5be0 (kind 9, max 60, titles 8; FUN_101a54f0)
  *(inf: Tab completion works there; its open flags not traced)*.
- Packets carry the blocks as typed: c2s 0x0B5 (FUN_100e3400) `+4 kind, +5, +6 text`; 0x0B6 (FUN_100e3570) `+6 name (<
  16; a lower-case first letter is upper-cased when DAT_104e0af4+4 > 1), +0x15 text`; at most 150 bytes, NUL
  terminated. LL is the sender's language (2 English). Examples: "Nice to meet you." `FD 02 02 01 01 FD`; item 0x1010
  `FD 07 02 10 10 FD`; item 0x1000 `FD 0A 02 10 FF FD`; item 0x0050 `FD 09 02 FF 50 FD`; key item 0x0045 `FD 15 02 FF
  45 FD`.
- Open: which window FUN_101ddcb0 is and the s2c 0x0CC chain to FUN_101dd780; FUN_101bceb0 (config 0xce); what
  FUN_1022aff0 tests and why ids 0x181..0x183 end the key item scan; the French / Japanese second key in FUN_101ba830.

## Auto-translate input: Tab completion and menu fep (2026-10-23)

- The chat line (English direct path, FUN_101b5d10): Tab / Pause opens the list on the word at the end of the line
  (after the last space, FUN_101b7c20). Candidates (FUN_101b6ee0 -> FUN_101bba90 / FUN_101bbe60): the words whose
  key starts with the word, ignoring case, sorted by key, a text once, then the typed word and the names starting
  with it (tell history, party: FUN_1018d7f0); no word or no match: every group's title. Open: Tab / Space / Down
  next, Shift+Tab / Up back, PgDn / PgUp 7; Enter deletes the word (FUN_101ad0d0) and puts in the candidate (plain
  text, or the block as one unit when the line stays within 120 raw and 120 expanded bytes; a category reopens the
  list on its phrases); Escape / Backspace / Delete: from a category back to the root list, else close.
- With the list closed, Backspace on a phrase leaves its plain text minus the last letter (FUN_101abf40). The line
  draws phrases in the 7F 69 colour without brackets (FUN_101b5470). Submitting (FUN_101ad4b0): the first word's
  phrase is expanded; a chat command (table 0x1037ab98) keeps the rest's blocks, other commands get plain text.
- menu fep (FUN_1018f550): width the widest row, 90..200 + 12; "▲" at (+5) and "%d/%d" at (+0x23) on the header;
  seven rows 16 px apart; a row too wide cut with "...". Ours places it above the chat line at the word *(inf)*.
- Not done: the cursor inside the line (ours edits at the end), the item / key item groups (the 200-record item
  cache), the line history (Up / Down), macros' editor.

From the research notes:
- The text input object FSTEXTINPUT (DAT_10662d40, vtable 0x10337a98), T: dictionary D = T+4 (FUN_101bafc0 /
  FUN_101bb7a0; D+4 = language + 1); edit buffer E (FUN_101abb40, E+0x3c = D): E+0x6c4 raw bytes (Shift-JIS and
  blocks), E+0x888 raw length, E+0xa58 caret (byte offset), E+0x88c the expanded copy (no braces or colour), E+0xa50
  its length, E+0xa54 the max (default 0x78; the chat line opens with vt+0x28(4, 0, 5, 0x78, 0, 0, 0, 10), e.g.
  FUN_101b5760); E+0xc2c a pending block, E+0xc70 / +0xc74 its raw / expanded lengths; E+0 "category chosen", E+1..4
  that category; navigation stacks E+0x38 / +0x70 / +0xa4 (12 each).
- T+0xf0ec is the client language (object at T+0xf0e8, FUN_101b4570): 0 (Japanese) takes the IME composition path,
  English / German / French the direct path. T+0x8c81 list open, T+0x8c84 selection, T+0xec28 candidate count (cap
  0x3fc = 1020), candidates at T+0x8c88 + 0x18 i (word records), T+0xec2c the 4-byte category filter (0 none),
  T+0xf11c completion enabled (input states 2 / 3 / 4; state 5 only for input kind 0; FUN_101b5850).
- Keys reach FUN_101b5d10 as Windows VK codes from DIK through table 0x1037c3e8 (FUN_101aff00); its third argument is
  a modifier flag (Shift *(inf)*). Enter / NumLock: empty -> callback(0, "") and close, else callback(0, raw buffer)
  (FUN_101b6e40); Esc: callback(1 / 2) and close. Typing on the direct path (FUN_101b6810) does not re-filter an open
  list, and Space is never inserted while it is open (FUN_101b6810 returns -1). FUN_101abc50 turns Shift-JIS 0x8140
  into a space.
- The word being completed ends at the last space or after a `7F xx` code (FUN_101b7c20; FUN_101ad0d0 deletes it).
  Enter on a phrase (FUN_101b6c00 -> FUN_101acc30) puts `FD id FD` in at the caret, which moves past it
  (FUN_101acfb0); one that would break a limit closes the list with nothing put in. Back from a category: query(NULL)
  clears the filter and restores the last root word (DAT_10662d58, 64 bytes) and selection (DAT_10662d54).
- Query FUN_101bba90(word, len, filter) stores the word (D+0x30, length D+0x1f4) and filter (D+0x1f8); FUN_101bbc60
  binary-searches the global list (no filter) or the group's sorted list for the run of keys starting with the word.
  FUN_101bbe60 skips texts starting with ' ' and texts already listed (FUN_101bc900), at most cap - 1; a filter group
  that is not found gives one word "エラー" (0x1037c9b4), no dictionary "メモリーエラー" (0x1037c9bc).
- FUN_1018d7f0 then adds names of 1..15 characters (FUN_10325d40 compare, duplicates skipped by FUN_1018db10): the
  tell history (DAT_1066268c, 16-byte entries at +0x8c, count +0x88; FUN_1018d6e0 adds a name when a tell is sent),
  the name FUN_101598b0 returns (+0x214, or +0x7c when +0x210 is 0; *(inf: the reply target)*) and the 18 party /
  alliance names (FUN_10202c90(i)). At the root, when the word changed, the remembered index is restored if in range,
  else 0.
- Candidates show their text expanded without braces (FUN_101b38a0 vt+0x18 -> FUN_101b56d0 -> FUN_101b4910): titles as
  "【Greetings】", "〔Items〕".
- menu fep (class vtable 0x103368f0, layout FUN_1018f3a0): at most 0x8c wide in Japanese; the header "%d/%d" or "0/0"
  (0x10357fbc / 0x10377cb8) by FUN_101c9780 and ▲ (SJIS 0x81A3) in 0x80808080; rows "%s\x06%s", the part after 0x06
  (IME notes) in 0x80404040; the cursor FUN_10118db0(0, sel % 7 + 2); a click (FUN_1018f080 case 9) selects the row.
  Opened / refreshed by FUN_1015e350("menu    fep", 0, 0), closed by FUN_1015e910; frame and position from the menu
  DAT layout.

## The log window's animation, as retail steps it (2026-10-23)

- FUN_101626e0 (all.c 277148) each frame, ints in whole ticks (stock retail 30 fps: 2 a frame, FUN_10014cf0 whole, at
  most 20): fill; open -= t to min x T unless kept; slide -= t x speed (speed from the last frame); vis = ceil(open
  / T), lines drawn vis + 1 (- 1 typing); frame height eased 8 px a frame while more than 16 away, then 2, toward
  134 + (vis - 8) x 16 (6 with none; FUN_10162cc0, per frame, not per tick); offset ((slide % 20) x 16) / 20; the
  displayed line (+0x2c, the bottom row) moves one line toward the newest a frame while slide / 20 < the lines
  waiting, else slide = slide % 20 + 20 n; over 64 waiting jumps; speed 20 from 5 waiting; the frame background
  fades out over 20 ticks with no lines and in again. FUN_10162560 per new line: open + T, capped, rounded up to a
  period; slide + 20; the displayed line stays. FUN_101622e0 draws from the displayed line up at (x0 + 4, y1 + off -
  16 - 16 k), whole pixels, nothing with no visible lines.
- Ours had drawn from the newest line with a fractional offset (older lines jumped 16 px whenever two lines came
  close together) and float counters by real time; now logwin.rs runs FUN_101626e0 in frames of 2 ticks with the
  fraction carried. While typing retail moves the offset up 16 px as well as the clip (y1 and off), leaving a
  row empty above the chat line (confirmed on a retail screenshot, 2026-10-23); ours does the same.

From the research notes:
- Log window 1 = DAT_1062193c (vtable 0x10335410, "menu    logwindo", base ctor FUN_10161ed0), window 2 = DAT_10621940
  (0x103354d0). Fields: +0x18 the 100-line ring (newest +0x14, oldest +0x16; FUN_101292e0 walks older); +0x1c / +0x20
  two message children whose rows (<= 4) push the clip top down 16 each and take lines off; +0x24..+0x2a the layout
  rect (logwindo 134 high); +0x2c the displayed line; +0x2e the offset; +0x30 lines to draw; +0x31 visible lines;
  +0x32 text width (the frame + 14); +0x34 open ticks; +0x38 a counter only ever 0 (so the height step's p3 is 0);
  +0x3c slide; +0x40..+0x46 the clip; +0x48 speed (1.0 / 20.0); +0x4c an event input line open; +0x4e / +0x50 max /
  min lines (8 / 0); +0x54 ticks a line T (config 0x11 x 60; < 1 -> 20).
- The frame tick: the limiter (FUN_10011a00) spins until the measured ticks reach the divisor DAT_104568fc+0x30 (2
  from FUN_10010700; FUN_1008a0e0 sets 2 or 4); +0x28 = ftol(the average of the last 4 x 0.25), at least the divisor,
  20 above 20 (0x10329ce4 0.25, 0x10329ce0 20.0); FUN_10014cf0 returns max(+0x28, 1.0): always whole.
- Keep: flag 0x1000 windows, the message children, and typing (FUN_1011ba40 only, not +0x4c) while open <= 2 T (asm
  0x1016280f..0x10162833). Escape (key 0x95, FUN_10123a70(0x3b, 0x95, 1, -1)) -> FUN_101624b0 (skipped when
  FUN_1015dce0, or with the keep unless +0x59): open -= T, at least min x T, rounded up to a period; slide = max(slide
  - 20, 0).
- Height step FUN_10162cc0(cur, target, p3): |d| <= 16 -> ((10 - p3) x sign x 16) / 60 (int: 2), else 8 x sign; it
  snaps when closer than a step. The rect keeps its bottom (y = window +0x40 - h) and width text + 14 (FUN_1011a5a0).
  With no lines the target is 6.
- The offset ((slide % 20) << 4) / 20 for slide % 20 = 0..19: 0 0 1 2 3 4 4 5 6 7 8 8 9 10 11 12 12 13 14 15 px. One
  new line at 30 fps: 14 12 11 9 8 6 4 3 1 0 over 10 frames; a backlog of 5 or more falls 40 a frame, one line a frame
  (30 lines a second).
- The frame fade: element 0 (FUN_10118220 on +0x08) goes to state 2 (fade out, count 20) when vis == 0 from 3 / 0, to
  state 3 (fade in) when vis > 0 from 2 / 1; FUN_10119550 counts down by t, alpha 1 / 0 / count x 0.05 / 1 - count x
  0.05 (0x1032a3e0); hidden frames are not drawn (FUN_101144b0). Init (FUN_10162d60): slide 0, displayed = newest.

## Message formatter (FA 40 codes) and /clock (2026-10-24)

Ours dat/msgfmt.rs; more detail at the end of this entry.
- FUN_10153150 / FUN_10153180 -> FUN_10153a40 -> FUN_10153310 over group 8 / 10 strings: Shift-JIS pairs copied,
  `FA 40 <code>` interpreted: 0x82 choice (index arg, u14 count, end, offset table from after the code), 0x83 signed
  compare, 0x84..0x8a jumps (always / eq / !eq / gt / lt / ge / le, signed byte), 0x8b decimal, 0x8c string arg
  (0-based), 0x8d choice end, 0x8e item name (a / an + singular, or the plural), 0x81 nested group 0 (unused in
  English). Args (FUN_101531d0): `01 n` ints[n - 1], `02 n` literal, `03 lo hi` 14-bit. Padding and 12-hour forms are
  written in the strings (0x3f / 0x41). FUN_10153180's 5th argument = the number of leading string args; the int
  count is the XISTRING entry's i16 @+6 (not flags).
- Date / time rows by config 0x95 (date order: rows 3b/4d/48/43, 3c/4e/49/44, 3d/4f/4a/45; tables 0x1037d31c) and
  0x96 (24 / 12 hour: 3e/3e/4b/46/40, 3f/3f/4b/46/40; 0x1037d34c), both kind 2 and 0 by default. FUN_101c8fd0 = Earth
  local time (flags 1 long date with the month name g10 0x60 / 0x61, 2 date only, 8 no seconds); FUN_101c92b0 = the
  Vana'diel date (t / 0x12fc00 + 886, month, day) and time (0x46).
- /clock (FUN_1007cba0, command 0x3f): sprintf(g10 0x42 "Vana'diel: %s, %s, %s\n              %s (%d%%)", date,
  weekday (group 0x10), time, moon phase (group 0x11), moon percent) and g10 0x3a "Earth: %s", mode 0x8c; then a bare
  /clock flips the compass clock (DAT_10666e84 +0x2e: its time, day orb, weather badges), "on" / "off" set it.
  Moon percent (FUN_10103ba0): d = (t / 3456) % 84, v = (d - 4) * 2.3809524f rounded, d < 4: -v, d <= 46: v, else
  200 - v. Live: "Vana'diel: 1515/5/2, Earthsday, 2:47 / Waxing Crescent (21%)", "Earth: 2026, Oct. 23 20:40:18"; the
  compass clock went off and came back with "/clock on".
- Not done: event text codes 7f ab / 7f ac (dates through these builders), /playtime (g10 0x2e / 0x2f), the other
  callers (party join, merit prompts, auction house, level sync, /sea counts).

From the research notes:
- Files (English): group 0 = 63, group 8 = 48, group 10 = 50. FUN_10153100 reads DAT_10578548[group]; only slots 0, 8
  and 10 are filled (FUN_10152ff0 in FUN_10153af0 / FUN_10153b30 / FUN_10153c10). At most 16 string arguments.
- XISTRING table: entry i is 12 bytes at 0x38 + 12i: u32 offset, u16 length, i16 argc (+6), u32 0. FUN_101530c0: a
  header i16 @0x0a below 2 is an older layout (4-byte entries, i16 offsets); every current file is 2.
- Interpreter edge cases (FUN_10153310): FUN_10153130 takes lead 0xFA with any valid trail; every string uses FA 40.
  0x81: id = s[p] & 0x7f, its second byte ignored, args by group 0's argc for that id. 0x82: the offsets count from
  after the code; an index outside 0..cnt goes to end. 0x8d: end is per call (no nested choices). Unknown codes are
  skipped, printing nothing; a malformed argument reads nothing and leaves the value. Numbers (FUN_10153230): decimal,
  no width, pad or sign (a negative int prints one wrong character; never in practice). A piece that does not fit is
  dropped (return -1, callers ignore it).
- 0x8e in English (*(DAT_10456a28 + 8) == 1): item = FUN_1015bd40(obj) (name cache DAT_10621808); count 1: "a " / "an
  " (FUN_102589b0: first character in "aieuoAIUEO") + the vt+8 name unless noart; count != 1: vt+0x10 (vt+8 / vt+0x10
  = the singular / plural log names, inferred). Japanese vt+4; German / French their grammar engines (FUN_10259480 /
  FUN_1025afd0).
- Codes used in the English data: 82 83 84 85 86 89 8b 8c 8d 8e; 81 87 88 8a nowhere. Group 0 (7 strings, reachable
  only by 0x81): "%d hour(s)", "minute(s)", "second(s)", "day(s)", his / her / their, a 2-digit pad, the month
  abbreviation.
- Group 10 date / time rows (i1.. the ints, str = strs[0]): 0x3a "Earth: %s"; 0x3b i1, str i2 ("2026, Oct. 23"); 0x3c
  str i2, i1 ("Oct. 23, 2026"); 0x3d i2 str, i1 ("23 Oct., 2026"); 0x3e i1:pad2(i3):pad2(i4) (24 h, i2 unused;
  "19:45:12"); 0x3f 12 h with am / pm ("7:45:12pm", (0, 12, 5, 9) -> "12:05:09am"); 0x40 pad2(i1):pad2(i3); 0x41 12 h
  H:MM am / pm; 0x42 the /clock line 1; 0x43 / 0x44 / 0x45 the Vana'diel date Y/M/D, M/D/Y, D/M/Y; 0x46 = 0x47 the
  Vana'diel time i1:pad2(i2); 0x48 / 0x49 / 0x4a long-date blanks; 0x4b / 0x4c "--:--:--" / "--/--/--"; 0x4d / 0x4e /
  0x4f the short Earth date (i1 = year % 100); 0x60 = 0x61 the month abbreviations by choice (0 "dummy", 1..12 "Jan."
  .. "Dec.", "May" without a dot). pad2(x) compares x with 10 and prints "0" first when x < 10.
- Format keys (DAT_10456a28 + 0x18): bits 1..2 the date key (config 0x95: (v << 1) & 6), bit 0 the 12-hour key (0x96:
  v & 1); the only writer is the config callback LAB_101aa650; init clears bits 0..6 (FUN_10015760). Both are kind 2
  (PlayOnline-wide, keys "LPOL1WDY" / "LPOL1WSC"); where retail gets them is not traced (without PlayOnline they stay
  0). A date key of 3 has no row: FUN_101c8fd0 prints blank literals (0x1037d4c8 / 0x1037d4d4 / 0x1037d4bc);
  FUN_101c92b0 would read a NULL row (a retail crash; ours prints the blanks).
- FUN_101c8fd0: FUN_101c8d10 = MSVC localtime (DST) after folding times past 0x7fe8177f back by 28-year steps
  (0x34aadc80 s), adding 28 n to the year; unix 0: blanks. hour12 = hour % 12, 0 -> 12. flags 4 picks row 0x61 for the
  month. FUN_101c92b0 with raw == 0 turns an Earth time into Vana'diel seconds (t += FUN_101039e0() - time(), clamped
  at 0).
- Example (keys 0 / 0): Earth 2026-10-23 19:45:12 CDT (unix 1792802712, Vana'diel t 782991912) prints "Vana'diel:
  1515/5/1, Firesday, 3:50" / "Waxing Crescent (19%)" / "Earth: 2026, Oct. 23 19:45:12"; with 0x95 = 1 and 0x96 = 1
  "5/1/1515" and "Oct. 23, 2026 7:45:12pm"; with 0x95 = 2 "1/5/1515" and "23 Oct., 2026 19:45:12". Moon percent
  checks: d 0 -> 10, 3 -> 2, 4 -> 0, 46 -> 100, 47 -> 98, 83 -> 12.
- /clock's toggle: argc (DAT_1047d490) 1 -> FUN_1021ee40 (flip), 2 with "on" / "off" (exact) -> FUN_1021ee50(1 / 0),
  else no change; the lines print in every case. The compass clock object DAT_10666e84 (FUN_1021eeb0; +0x2e = 1 at
  creation; its draw FUN_102201f0 skips the time text, the weekday orb (table 0x10385ee8) and the weather badges
  (0x10385ef8) when it is 0) is made by FUN_102217a0 at each world set-up (FUN_10010d20) and freed by FUN_100108b0:
  not saved *(inf: once per entry into the game, not per zone)*.
- Callers (31: 9 x FUN_10153150, 22 x FUN_10153180): /playtime FUN_1007cab0 (g10 0x2e / 0x2f), /clock FUN_1007cba0,
  party join requests FUN_1007d9c0 / FUN_100a23a0 (0x76..0x78), the event text expander FUN_100c1650 (7f ab n Earth =
  FUN_101c8fd0(work[n] + 1009810800, 1); 7f ac n Vana'diel = FUN_101c92b0(work[n], 1, 1)), the merit / job point /
  alter ego point prompts FUN_10149ad0 / FUN_1014b580 / FUN_1014c0f0 (0x50 / 0x51, 0x74, 0x7b), the auction prompts
  FUN_101d73a0 / FUN_101d7490 / FUN_101d9330 (0x1c..0x1f), the linkshell removal FUN_101e6620 (0x36), the invites
  FUN_10203a30 (0x03 / 0x04), level sync FUN_10204af0 / FUN_10204e50 (0x71 / 0x72), the /sea counts FUN_1020a9d0 (0x05
  / 0x06 / 0x35), linking a character to a handle FUN_1023f560 (g8 0x4e). FUN_101c8fd0 also serves the item info
  FUN_1013d790, the auction history FUN_101d9000, list cells FUN_101f4bb0 (types 3 / 4 / 0x47; type 5 Vana'diel),
  msglist FUN_102007c0, the lobby FUN_1023c560, the log FUN_10128ce0 and FUN_10080350 (unidentified).
- Not traced: FUN_10080350's message source and FUN_10128ce0's flags; FUN_101f4bb0's lists with date cells.

## Text commands: toggles, /ver, /playtime, /chatmode, /localsettings (2026-10-24)

Handlers, flags and group 9 lines per command at the end of this entry.
- Config toggles through `cfg` (set, save with cnf.dat, cfgapply): /ignorepet 0x97, /ignorefaith /ignoretrust 0xaa,
  /aoe 0xc0, /hidetrust 0x99 bit 5, /emotetrust bit 9 (set = not linked), /furcc bit 6 (set = off), /layoutctrl 0xc1,
  /statusparty 0xc2, /statustimer 0xc3, /gtst 0xc4 (atoi, 1..100), /battlebgm bit 0, /bellsw bit 1, /yellsw
  /assistjsw /assistesw chat filter bits 0x2e / 0x31 / 0x32. Two argument styles: on / off with a report when no
  word (FUN_10079170), and /battlebgm /bellsw /blockhelp /blockaid /mutebgm /mutese compare the word only when it is
  the one argument (token count 2).
- /blockaid: c2s 0x01A category 0x18, param off 0 / on 1 / else 2; LSB answers with its lines (live: "Blockaid is
  currently active." then "... inactive.").
- /names (FUN_100790e0): session state, cleared at zone-in (inf); off hides every plate, "otherpc" (the last word)
  only other players'.
- /mutebgm /mutese: session factors multiplied into the configs 10 / 9 volume (DAT_103517f8 / DAT_103516fc).
- /ver: "version %s" in mode 0xbf; retail reads patch.ver, ours prints the lobby version string (30261006_0).
- /playtime: s2c 0x00A u32 @0xA0 plus the seconds since it came; group 10 0x2e or 0x2f (with days), mode 0x8b. Live:
  "Total time played is: 2 hours, 48 minutes and 21 seconds."
- /chatmode (FUN_10080830): the prefix for a line with no command (was always "/say "); tell needs a name (name_case,
  else group 9 0x65 and failure); no argument prints "(chatmode : prefix)" in mode 0x9d.
- /hide: the away flag cleared (as /online) and Msg std 0x79. /localsettings: shadows 0x3a, charanum 0x3c (25..50),
  distance 0x3e (N * 2, 0..25), footeffect 0x3f, hidearmor 0xa5 (0xff / 0x100), blureffect 0xc8 (0x145 / 0x146).
- Ours, not retail: a /say whose text starts with '!' (LSB GM commands) skips the K.O. / mounted / event gate.
- Not done: the consumers for /ignorepet, /ignoretrust, /hidetrust (our entities carry no pet owner or trust flag),
  /battlebgm (party battle music), /bellsw (scheduler op 0xb3), /furcc (furniture collision); /displayhead,
  /partyinfo, /jobmasterdisp, /focustarget, /autotarget.

From the research notes:
- Handler table 0x10356e30 (12-byte rows {id, fn, word}, to id 0x1d4); name table 0x10355408 (277 names; flags u16
  @0x16: 0x20 dead ok, 0x40 mounted ok, 0x80 event ok, 0x10 UI free, 0x100 target command, 0x02 allowed while the
  prompt is up). A row's third word is 1 only for /shoot, /attack, /item, /ma, /ws, /ms, /mount, /nin, /so, /ja, /pet,
  /bstpet: while DAT_1047d498 is set (the tag pass's dry run, FUN_10081440) a command with 0 returns at once. Flag
  0x2000 (only /?) echoes the line in mode 0x9d first.
- Commands (id, flags, handler; group 9 lines): /names 0x1a8 0x61 FUN_100790e0 (DAT_1047d694 hidden, DAT_1047d695 = 4
  for "otherpc", matched case-insensitively; read by the name draw FUN_100d0510; no line); /ignorepet 0x1a9 0x61
  FUN_100791d0 (on 0xea, off 0xeb, report 0xe8 / 0xe9); /ignorefaith /ignoretrust 0x1aa / 0x1ab FUN_10079270 (0x10d /
  0x10e, report 0x10b / 0x10c); /areaeffect /aoe 0x1ac FUN_100793a0 (0x129 / 0x12a; read by the target prompt's area
  display FUN_101582f0, not modelled); /partyinfo 0x1ad FUN_10079310 ("showtp" only, no line); /displayhead 0x64 0x51
  FUN_1007ddc0 (no line).
- More: /hidefaith /hidetrust 0x65 / 0x66 0x51 FUN_1007de50 (0x111 / 0x112, report 0x10f / 0x110); /emotefaith
  /emotetrust 0x67 / 0x68 FUN_1007dee0 (0x14b linked / 0x14c not; the consumer at asm 0x100a094c skips emotes 0x7a /
  0x7c for our trusts and was not traced further); /furcc 0x84 0x11 FUN_1007e9b0 (0x12d / 0x12e, report 0x12f /
  0x130); /layoutctrl 0x85 0x01 FUN_1007ea40 (type1 / type2: 0x131 / 0x132, report 0x133 / 0x134); /statusparty 0x86
  0x141 FUN_1007eae0 (0x138 / 0x139); /statustimer 0x88 FUN_1007ec10 (0x13c / 0x13d); /groundtargetst /gtst 0x89
  FUN_1007ec90 (atoi clamped 1..100: 0x13e; none: 0x13f; read by FUN_10159a20, the ground-target cursor's step, not
  modelled); /jobmasterdisp 0x8b FUN_1007ede0 (0x143 / 0x144).
- More: /yellsw /assistjsw /assistesw 0x91..0x93 0x121 FUN_1007f0e0 / FUN_1007f1a0 / FUN_1007f260 (0xf9 / 0xfa, 0x153
  / 0x154, 0x155 / 0x156); /blockaid 0x95 FUN_1007f3e0; /blockhelp 0x96 FUN_1007f480 (the session flag DAT_10578175,
  cleared by FUN_1012ad30; 0xf7 blocked / 0xf8); /battlebgm 0x97 FUN_1007f500 (0xf2 own battles only / 0xf3 any
  member); /bellsw 0x98 FUN_1007f5c0 (0xf4 / 0xf5); /mutebgm /mutese 0x99 / 0x9a 0x161 FUN_1007f680 / FUN_1007f750
  (0x147 / 0x148, 0x149 / 0x14a).
- The config store: FUN_10193850 get, FUN_10193830 set (an unchanged value is a no-op except 0xce; FUN_10196040
  range-checks); bits FUN_101938b0 / FUN_10193910, config 0x99's FUN_10193890 / FUN_101938f0; the chat filter pair
  {0x32, 0x33} (FUN_101939a0 / FUN_101939d0): bits 0..0x1d in 0x32, bit b >= 0x1e is 0x33 bit b - 0x1e. Word tables
  for FUN_1007b6a0: {"off", "on"} at 0x10357aac / 0x10357ab8 (off 1, on 2), {"type1", "type2"} at 0x10357aa0.
- /mutebgm /mutese: DAT_103517f8 (music, 1.0 at the sound init FUN_100355f0) multiplies every BGM volume; DAT_103516fc
  (SE) multiplies the ambient loop, the effect channels and the stream (FUN_10035fb0 / FUN_10036050 / FUN_100360a0 /
  FUN_100360f0); FUN_100372e0 / FUN_10035ec0 store them and re-level what plays; never saved. A word other than on /
  off prints the state without a change.
- c2s 0x0DC (FUN_100e46a0(which, set), 0x14 bytes, LSB GP_CLI_COMMAND_CONFIG; SetFlg @0x10 1 set / 2 clear): which 0
  @4 |= 4 anon, 1 |= 2 away, 2 |= 1 invite, 3 the language ((b & 0xef) | 8), 5 @5 |= 0x40 AutoTargetOff, 6 @5 |= 0x80
  AutoParty, 8 @7 |= 2 Mentor, 9 @7 |= 4 NewAdventurerOff, 10 @7 |= 8 DisplayHeadOff, 0xb @7 |= 0x20 Recruit. The
  toggles read the 12-byte mirror at session +0x2cfd8 (FUN_100e47c0 / FUN_100e4520), written by the s2c handler at
  0x100e4f20 *(inf: s2c 0x0B4)*.
- /ver (FUN_10078170): the string is read at start from "patch.ver" (FUN_101bf8b0, 0x120 bytes, converted by
  FUN_103114a2) into the file-system object DAT_10662dcc +0x10; without it, "psfiles date[%d:%d:%d]" from bytes +0x14
  / +0x13 / +0x12 of "/config/data/winfiles.h" *(inf: a date)*; kept in DAT_1047d240.
- /playtime (FUN_1007cab0): t = PlayTime (zone +0x2d67c, from the 0x00A) + now - the clock at that 0x00A (+0x2d680);
  days FUN_10103c50, hours FUN_10103c60, minutes FUN_10103c80; with no zone object nothing prints (success).
- /chatmode's words (table 0x10357ac8): say / s 2, shout / sh 3, tell / t 4, party / p 5, linkshell / l 6, emote / em
  7, message / me 8, unity / u 0xb, linkshell2 / l2 0xc, assistj / aj 0xe, assiste / ae 0xf; an unknown word does
  nothing. FUN_101ad670 keeps the previous mode (+0x10c, prefix +0x88) unless the current one is shout or message;
  prefixes (FUN_101adc30): 2 "/say ", 3 "/shout ", 4 "/tell " + name, 5 "/party ", 6 "/linkshell ", 7 "/emote ", 8
  "/message ", 9 "/yell ", 10 "//worldmes ", 0xb "/unity ", 0xc "/linkshell2 ", 0xe "/assistj ", 0xf "/assiste ".
  FUN_1012d2b0 *(inf: the log window's chat-mode menu)* and FUN_101b83e0 (back to say) set it too.
- /hide (FUN_1007e120) also sets the PlayOnline friend-list status object DAT_104df90c to 4 (FUN_100f7a90; /online 0,
  /away 1). /localsettings (FUN_100808e0, table 0x10357b80): shadows normal / off / high -> 0x3a 0 / 1 / 2; charanum
  -> 0x3c clamped 25..50; distance N -> 0x3e = ftol(clamp(2N, 0, 25)); footeffect on / off -> 0x3f 0 / 1; hidearmor on
  / off -> 0xa5 1 (9 0xff) / 0 (0x100); blureffect on / off -> 0xc8 1 (0x145) / 0 (0x146); hidearmor and blureffect
  alone toggle; values only with exactly 3 tokens; anything unmatched fails.
- Unnamed handler rows (nothing but FUN_10080dc0 reads the table, so they cannot run): 0x0 and 0x10a FUN_10078140
  (no-op), 0x10b FUN_10078150 (9 0x67 "Cannot use yet."), 0x0e FUN_10079000 (a chat send of kind 0x18; inf: a retired
  channel), 0x1f FUN_1007a9d0 (c2s 0x01A category 0xf; inf: an old /attack switch), 0x31 FUN_1007c1d0 (the talk
  action), 0x4b FUN_1007d1a0 (inf: linkshell).

## Chat line history (2026-10-24)

- FSTEXTINPUT (DAT_10662d40, built once, freed at shutdown) keeps the history at input +0x7ed8: 10 slots of 0x97
  bytes, slot 0 the working copy, 1..count the sent lines newest first, count at most 9; not a ring (a push shifts
  and the oldest falls off).
- Only the chat line's submit (mode 4, FUN_101b6e40) records: every non-empty Enter, no duplicate check, commands
  too, recorded before the command runs. Raw bytes kept (auto-translate blocks, Shift-JIS).
- Up (FUN_101ac2c0) / Down (FUN_101ac3d0): no sound, no wrap, Shift / Ctrl the same, Alt nothing (WM_SYSKEYDOWN is
  not passed on). A move first stores an edited line (dirty flag +0xc78) into the slot it came from: the half-typed
  line comes back on Down, an edited recall stays edited. Kept across logins (ours: moved between the App and the
  World).
- Live: two Ups recalled "/echo one".

From the research notes:
- FSTEXTINPUT DAT_10662d40 (0xf2f8 bytes, vtable 0x10337a98; built in the app's init state, FUN_10010d20 state 1 ->
  FUN_101b8e70 -> FUN_101aff70 -> FUN_101b5210; freed at shutdown, FUN_100108b0 -> FUN_101b92b0) serves the chat line
  and every other text field. Its line buffer at input +0x7e30: +0x6c4 the raw text (Shift-JIS, auto-translate blocks
  FD k l hi lo FD), +0x888 raw length, +0x88c the plain expansion, +0xa50 its length, +0xa54 max (0x78), +0xa58 caret;
  +0xc78 the dirty flag, set by any edit (FUN_101abc50, FUN_101abf40, FUN_101abe90, FUN_101acfb0) and cleared only by
  a recall and at construction.
- The history object at buffer +0xa8 (vtable 0x10337210, ctor FUN_101a1400): +0x004 the slots, +0x5ec u32 length[10]
  (strlen + 1, 0 empty), +0x614 count, +0x618 index. FUN_101a16b0 reset (index 0, slot 0 cleared); FUN_101a1580 store
  into slot[index] (cut at 0x96, Shift-JIS safe); FUN_101a1470 push; FUN_101a1660 / FUN_101a1690 index + 1 / - 1;
  FUN_101a1500 fetch (at most max + 1 bytes, cut by FUN_1018fdf0); FUN_101ac580 record (reset, store slot 0, push "").
  Nothing else writes count or the slots.
- Recording: only FUN_101b6e40 (submit) in mode 4 (input +0xf108 == 4). Enter (FUN_101b5d10 case 0x0d / 0x6c): with
  the candidate list open it puts the candidate in; raw length 0 -> callback(0, "") and close, returning -1: not
  recorded and no SE (FUN_101b29f0 plays SE 0002 only on 1); else recorded, sent (LAB_101b7e90 -> FUN_10080dc0(text,
  1)), closed (mode 3), SE 0002. The raw buffer is stored (the expansion only when it is longer than max, not normally
  reachable). The /chatmode prefix is added later (FUN_101ad4b0 -> FUN_101ad820) and not stored. Never recorded:
  macros (FUN_101a1cc0 -> FUN_10080dc0(line, 2)), menu commands (FUN_10080dc0(.., 0)), other text fields (mode 5: Up /
  Down reach their owner as callback codes 3 / 4).
- Keys: the arrows come as WM_KEYDOWN through the window proc FUN_100016c0 -> FUN_101b29f0 (every VK but 0x0d / 0x1b /
  0x6c, which come from DirectInput); with the candidate list open Up / Down pick the previous / next candidate; else
  FUN_101b5d10(0x26 / 0x28) -> FUN_101ac2c0 / FUN_101ac3d0, then on success vt+0x5c (FUN_101b3ae0, an IME composition
  cancelled) and the owner's vfunc 0 (FUN_101b91b0). Held keys repeat at Windows' typematic rate *(inferred)*. No
  gamepad path. Numpad 8 / 2 with NumLock off arrive as VK_UP / VK_DOWN *(inferred)*.
- A recall: fetch, re-expand (cap 0x1c3); an expansion longer than max replaces the line, cut to max; caret at the
  end; dirty 0.
- The index goes back to the working slot (count and entries kept) on: every open of the chat line (SetMode(4),
  FUN_101b4360 -> FUN_101b5850 -> FUN_101abbd0 -> FUN_101abbf0: the line cleared, the history reset; an open with text
  then sets dirty); the channel shortcuts and R while typing (strip, close, reopen with "%s%s"); sending; Escape with
  text (FUN_101ac250: the line cleared and the history reset, and the line stays open; Escape on an empty line closes
  it; SE 0003 both times); Escape at the candidate list's root or out of a category (FUN_101abe50: index 0 and slot 0
  emptied, but the line keeps its text, a quirk); SetMode(2) from some windows (FUN_1019cff0, FUN_1019d3b0,
  FUN_1023fe40, FUN_102450e0).
- Tell-name cycling (Ctrl / Alt + R) is a separate store: DAT_1066268c, a most-recent list of 8 x 16 bytes
  (FUN_1018dba0; FUN_1018dc70(i) = name i mod count); R steps DAT_10662c38 when the last shortcut was R (0x1037ade4,
  set each frame by FUN_101ae3e0).
- While typing key functions 0x00..0x03 are dead (mask bit 0x01) and the camera axes 6 / 7 off; 0x2b..0x2e pass the
  typing test, but only windows read them.
- Not matched by ours (mod.rs): retail's Escape with text clears the line and keeps it open (a second Escape closes;
  ours closes at once); retail's Enter on an empty line closes silently (ours plays Select).

## Chat mode window: chatctrl (2026-10-24)

More at the end of this entry.
- Right (or the mouse hold) on the action menu's Chat / Tell row runs FUN_1012aae0: "menu    chatctrl" (vtable
  0x10336420; registry flags 0x21202, group 0x08), the action menu stays under it. Rows 1 Say, 2 Tell, 3 Party,
  4 Linkshell, 5 Linkshell 2, 6 Unity, 7 Shout (keytops3 label sprites), child 8 the tell-name arrow; Up / Down wrap
  7 <-> 1. Init (FUN_1012ccd0) puts the cursor on the current mode's row (2 / 7 / 8 / 0xa -> 1, 3 / 9 -> 7, 4 -> 2,
  5 -> 3, 6 -> 4, 0xb -> 6, 0xc -> 5) and disables 4 / 5 without linkshell 1 / 2 and 6 without a Unity faction
  (s2c 0x061 u32 @0x58 & 0x1f, FUN_100a3600).
- Enter (FUN_1012d2b0): SE 0002, the mode through FUN_101ad670, then the chat line opens empty (the prefix is added on
  send) and the window closes; a disabled row SE 0004 only. Tell by the selector: the current tell name (no change),
  the target, a sent-tell name; none: SE 0004 and no mode. Right on Tell cycles the selector silently, Left closes
  silently, Escape with SE 0003. Bars: help 0xe 0x253 "Set your default chat mode.", title 0xd 0x81 "Chat".
- FUN_1012ce90: the tell name at (+100, +23) in fontshp (current 0x80509050, target 0x80909040, history white); each
  linkshell's icon at (+0x4f, +0x34 / +0x44) tinted from extdata u16 @6 (each nibble x 13 + 0x38) and its name
  (FUN_100ed650 of extdata +9) at (+0x5f, ..) in 0x80806060, else group 0xc 0x55 "No Linkshell"; the Unity at
  (+0x50, +0x56): group 0xc 0x1a2 + faction, 0x80803040 for none, grey 0x80404040 outside the Unity chat (@0x60 bit 0).
- subwindo in mode 0 (FUN_1014f960 case 0): windowps 283 "Chat Range" at (+5, +8) and the cursor row's range at
  (+15, +26): Say 284 Vicinity, Tell 285 Target only, Party 286, Linkshell 287, Linkshell 2 709, Unity 710, Shout 289
  Wide area; stacked like the MP Cost box.
- FUN_101ad670(mode, name) keeps the previous mode unless the current one is shout or message; FUN_101adb80 restores it
  after each channel send, so Shout lasts one line. Tell sets "/tell Name " and the current tell name; other modes
  clear it. Sent tells (FUN_1018d6e0) go to the front of an 8-name list (retail saves it in acq.dat; ours keeps it for
  the session). /chatmode goes through the same function.
- The log's channel caption follows the chat mode (FUN_10161990 by the prefix's first word). The action menu's Chat /
  Tell Enter opens the line with "/tell <target> " on a target (FUN_1012b880 cases 3 / 4).
- Disabled children: the hand is drawn on one under the cursor (FUN_10118870 does not skip them), for every window.
- Live (Lnxcsfix, F1 then the action menu): the window with No Linkshell twice and No Unity, Chat Range / Vicinity over
  the target window, the Chat bars; Party -> "hello" gave "There are no party members." and "(chatmode : /party )",
  the log caption Party, the action menu still up; Tell showed "Lnxcsfix" in yellow and set "/tell Lnxcsfix ".
  Shout was not tried (it reaches the zone).

From the research notes:
- The handler object (0x1c bytes; registry row 64, handler 0x1057818c, state 1, layer 2): +0x14 i16 the tell selector,
  +0x16 i16 the last cursor row, +0x18 u8 "init re-run done". Vtable 0x10336420: +4 init FUN_1012ccd0, +8 close
  FUN_1012ce30 (closes subwindo, unfreezes the tell names), +0x10 draw FUN_1012ce90, +0x18 message FUN_1012d2b0, +0x28
  update FUN_1012ce60 (runs init once more on its first call, then sets subwindo's range from the cursor row, not the
  mode).
- Messages, after FUN_10118260's generic part: 1..4 follow the child links (SE 0001 on a move, nothing on a self link);
  5 Enter SE 0002, or SE 0004 on a disabled child and the handler is not called; 6 Escape SE 0003, passed on (flags bit
  1). Child 8 (81, 23) 18 x 12, frames 26 (the red arrow) has no links: the mouse only, as Right.
- Enter: Tell's name by the selector: >= 0 history FUN_1018d950(i); -1 the target's name (entity +0x214 when u16 +0x210
  != 0, else +0x7c); -2 nothing; -3 SE 0004 and nothing. Linkshell / Linkshell 2 are re-checked. Then DAT_10662d40 vtbl
  +0x24 = FUN_101b5760(""): a closed input line opens empty, an open one has its IME composition and text cleared.
- Layout (39542): (130, 192) anchor 2, 252 x 120, frames 195, cursor anc_s, strings ["595", "129"]; children 1..6 at (5,
  5 + 16 k) 72 x 16, 7 at (13, 101) 72 x 15; keytops3 sprites (kind 0 / kind 4): Say 28, Tell 31, Party 34 / 330,
  Linkshell 37 / 331, Linkshell 2 518 / 519, Unity 520 / 521, Shout 43. Party has a dim sprite but chatctrl never
  disables it.
- Linkshell n equipped (FUN_100e9730): slot G+0x9808+n and bag G+0x980f+n from s2c 0x0E0 (@4 number, @5 index, @6
  category; G = DAT_104dfd98) and an item in that record. The Unity word counts only while DAT_10485824 bit 0 (set by
  the s2c 0x119 handler FUN_10099430).
- PvP flag FUN_100e3730 = s2c 0x0B4 u16 @0x10 (LSB sends 0): non-zero enables rows 4 / 5 and the linkshell lines show
  the team by our entity +0x1ff (2 "San d'Oria", 3 "Bastok", 4 "Windurst", else "------------"; table 0x1035ba98) in
  0x80806060 at (+0x4f, +0x36). Not modelled.
- The mode object DAT_10662da4 (FUN_101ad290): +8 prefix[0x80], +0x88 the previous prefix, +0x108 mode, +0x10c the
  previous mode (both start 2). Modes (FUN_101adc30): 1 custom, 2 say, 3 shout, 4 tell, 5 party, 6 linkshell, 7 emote, 8
  message, 9 yell, 0xa "//worldmes ", 0xb unity, 0xc linkshell2, 0xe assistj, 0xf assiste. FUN_101adb80 runs after each
  of the 12 channel sends. Game state 0x40 (FUN_1015f3e0(0x200) -> FUN_101b83e0) sets Say again *(inf: leaving the
  game)*.
- Tell names DAT_1066268c (FUN_1018d640): +4 count, +8 8 x 16-byte names, loaded from the per-character file acq.dat
  (FUN_101b9f20 kind 1, 0x80 bytes; names of up to 15 letters) *(inf: saved like cnf.dat)*. FUN_1018d6e0 on a sent
  tell's echo (">>%s : %s"); FUN_1018d980 copies the list each frame to the snapshot (+0x88 count, +0x8c names) unless
  frozen (+0x10d, while chatctrl is open). +0x10e the current tell name (set by mode 4, cleared by any other). The
  snapshot, then the target, then the party feed Tab name completion (FUN_1018d7f0).
- Selector: the first value FUN_1012d1d0 is -2 with a current tell name, else -1 with a target, else 0 with names, else
  -3. FUN_1012d210(step, wrap): -2 kept only with a current name, -1 only with a target, i < count; past the end with
  wrap -3, then once more from -2; without, back to the first value.
- subwindo mode 0: windowps table 0x10371b6c (index 3 is 290 "Bid", unused here); tint 0x80808080; placed as the MP Cost
  box (region 2, flag 0x4000).

## The chat line's 120-byte limit (2026-10-24)

- FUN_101abc50 inserts typed or pasted text only when the raw line (E+0x888) and the expanded line (E+0xa50) stay
  within E+0xa54 (0x78 for the chat line); else nothing goes in (a whole paste is refused, not cut). Ours applied it to
  auto-translate only, so a typed line could reach 150 bytes; LSB's GP_CLI_COMMAND_CHAT_STD takes packets of 6..136
  bytes and dropped those (seen with a 133-char !exec, "Bad packet size ... got 140, expected [6, 136]"). The sender's
  cap (FUN_100e3400, 0x96) stays.
- Test tool: the script's `type:` step now sends one Text event a character, as typing does.
- Live (Lnxtest): "/echo" + 125 digits stopped at 120 characters and echoed.

## The chat line's caret (2026-10-25)

The keys of FUN_101b5d10 (English direct path, list closed; the input object in "Auto-translate input"); ours
client/fep.rs, World.chat_caret.
- Left / Right (VK 0x25 / 0x27, FUN_101ac4e0 / FUN_101ac520): one unit, a phrase block crossed in one step; Home /
  End (VK 0x24 / 0x23): the caret (+0xa58) to 0 / the raw length. Typing and pasting go in at the caret
  (FUN_101abc50, the 120-byte limits as before); Backspace / Delete (FUN_101abf40(1 / 0)) take the unit before / at
  the caret, a phrase becoming its plain text minus its last / first letter. With the candidate list open the four
  keys move the Japanese composition cursor (FUN_101b4fc0 / FUN_101b5020): nothing in English.
- Tab still completes the word at the end of the line (FUN_101b7c20); the candidate goes in at the caret.
- Every new line (open, history recall, Ctrl / Alt channel prefixes, /tell from a menu) starts with the caret at the
  end.
- Drawing: a line wider than the box keeps the caret in view, the text before it cut at the left and the rest cut at
  the right *(inf: msgline's scroll not traced; the event input window does the same)*.
- Before this the line had no caret: Left / Right did nothing while typing (user report) and Delete was ignored.
- Live (Lnxcsfix): "/echo abcdef", Left x3, X, Right, Backspace, Delete, End, "!", Home, Right x6, "<" echoed
  "<abcXf!"; a Helldive phrase crossed by one Left ("QHelldiveZ").

## The chat line's channel tab (2026-10-25)

- The chat line is "menu    inline" (registry 0x103723b4, layer 6, no open animation), not msgline (the event input).
  Its draw FUN_101b7fd0 puts a "menu    fep" tab at (x0, y0 - 12) = (16, H - 50): the full log's unselected tabs,
  label baked in (Say 10, Shout 11, Tell 12, Party 13, Linkshell 14, Linkshell 2 16, Unity 17, Assist J 29, Assist E
  30; FUN_101b8cc0). Linkshell / Linkshell 2 add the shell's half-size icon at (x0 + 66, y0 - 14) and name at (x0 + 82,
  y0 - 12) or "No Linkshell"; Unity the Unity name at (x0 + 66, y0 - 12), as chatctrl draws them.
- The mode is picked every draw (FUN_101b8c80 / FUN_101ad840): the line's prefix with its trailing space
  ("/say " "/s " "/tell " "/t " "/party " "/p " "/shout " "/sh " "/linkshell " "/l " "/linkshell2 " "/l2 " "/unity "
  "/u " "/assistj " "/aj " "/assiste " "/ae "), any other leading "/" = mode 1 (no tab), else the default chat mode.
  Tell shows no name. Emote / message / yell modes have no tab.
- Opening the line (inline init FUN_101b7f00) runs FUN_10162560 twice on the log: two periods open, 40 to slide, no
  line pending; the log keeps 2 lines under the open line, its text gliding up into place. The event input window
  does not. The full log while typing moves its lines up 16 more (FUN_10138020 offset -16), the hand with them.
- Live (Lnxcsfix): Say on open, none on "/", Party on "/p hi", Linkshell 2 + "No Linkshell" on "/l2 x". The user's
  retail shot showed the Say tab.
- Since done (side findings in the same draw): the line's text origin (x0 + 2, y0 + 3), its width (log width - 86),
  the blinking '|' caret.

From the research notes:
- inline: registry flags 0x0a (8: no open / close animation), group 0; layout (16, 410) 366 x 22, anchor 2, windowps 37;
  width log +0x32 + 14 on open. Handler object (0x38 bytes, FUN_101b8e70; vtable 0x10337a40): +0x1c FSTEXTINPUT, +0x20
  caret blink, +0x24 reopen flag, +0x28 scroll, +0x2c tab mode, +0x30 tab sprite (0 none), +0x34 text width (log +0x32 -
  0x56). vt+0x40 broadcasts: 8 closes inline (+0x24 = 1), 4 reopens it, 0x200 sets the mode back to Say, 0x400 / 0x2000
  FUN_101c6870(0). The event broadcast 0x800 is not handled: the line and its tab stay up in events. Open sets +0x2c = 1
  and close (FUN_101b7fb0) clears +0x30, so a line opened holding "/" stays tabless.
- FUN_101ad840 compares case-sensitively, n = strlen(word) + 1 (the prefix with its space), only when the text is at
  least n long: "/p" and "/P " show nothing, " /p x" (leading space) the default mode. The default mode is DAT_10662da4
  +0x108 (2 at start, FUN_101ad290).
- Tab sprites are 64 x 12 grey tabs with the label baked in (no font call). fep 15 is a 16 x 16 IME icon, not a tab:
  mode 0xd (LS 3) has none and its branch in the draw is dead. The layouts insay / inshout / intell / inparty / inlink
  (fep 10..14) are never opened (their names are not in FFXiMain).
- Linkshell extras (FUN_100a3800): no shell: group 0xc 0x55 "No Linkshell" 0x80808080; PvP flag: the team name in
  0x80806060; a shell: its icon at scale 0.5 tinted 0x80000000 | (lo(ext[6]) * 13 + 0x38) << 16 | (hi(ext[6]) * 13 +
  0x38) << 8 | (lo(ext[7]) * 13 + 0x38), the name (ext + 9) in 0x80806060. Unity: group 0xc 0x1a2 + faction (> 11 -> 0,
  "No Unity"), 0x80803040 for 0, 0x80404040 when s2c 0x061 u32 @0x60 bit 0 is clear, else 0x80808080.
- With the Tab completion list open the tab follows FUN_101b7d00's preview text (inferred, not seen). UI hidden (key
  0x56) draws neither line nor tab. Closing the line leaves the log alone, so its text drops 16 px at once (inferred
  from the missing call). Log window 2 gets the same nudge but its vtable +0x4c returns 0: its text does not move.
- Visible width: FUN_10190280 with inline +0x34 and the scroll +0x28 (inferred: cuts or scrolls the line to that width).
  Caret: drawn as '|' after the piece before the 7F FF marker; +0x20 counts 0..25 per draw, on for 10..24.

## Chat line text, width and caret (2026-10-25)

- FUN_101b7fd0 draws the line at (x0 + 2, y0 + 3); FUN_10190280 cuts and scrolls it to inline +0x34 = the log text
  width - 86 (its fifth argument). The caret is a game-font "|" put after the text before the 7F FF marker, not
  counted in the width, drawn while inline +0x20 (0..25, one a draw at 30 fps) is 10..24. Ours drew a 2 x 14 bar on a
  1 s blink, the text at (+4, +2), cut at width - 20.

## Chat line: the auto-translate phrase colour (2026-10-25)

- FUN_101b8dc0: 7F 69 switches the line to mode 0xcf (colour id 0x46, 0x60405080: a light blue), alpha forced to
  0x7f; window fields (FUN_101c6790) use the same mode. Confirmed by the user's retail screenshot ("/p Hello!": the
  phrase light blue, the rest white). Replaces the inferred 2019 log table entry 0x69 (pink-violet) of
  "Auto-translate".

## Chat line: selection, copy, cut, paste (ours; 2026-10-25)

- Retail has none of it: the chat line keeps a caret only; FFXiMain's reachable clipboard write is the party-request
  list's copy option (FUN_10001d20, CF_UNICODETEXT, from 0x10138e1d); the CF_TEXT writer's callers at 0x10001634 /
  0x1000165c sit in unreachable debug blocks; there is no GetClipboardData. FUN_10188060 (2019; key function
  0x35's "Shift selection") is a list widget whose Shift pages, not text. Added on the user's call, always on.
- Shift + Left / Right / Home / End grow a selection from where the caret was (unit bounds: an auto-translate phrase
  is one unit); Ctrl+A selects the line; typing or a paste replaces it (when the result fits the 120-byte limits);
  Backspace / Delete remove it. While typing, Ctrl+C copies it (phrases written out) and Ctrl+X cuts it; Ctrl+X
  without a selection is still retail's /linkshell2 line, Ctrl+C outside the line still /check. Ctrl+V pastes through
  egui-winit's clipboard (arboard). Drawn as a blue box behind the selected text (fep::selection, World::chat_anchor;
  the copy goes out as egui's CopyText command after the frame).

## The toggles' consumers (2026-10-25)

- /ignorepet (config 0x97), /ignoretrust (0xaa): FUN_10083430 steps 3 / 4 in every candidate scan (Tab, F8..F10,
  Enter, the mouse): skip a charmed non-PC (kind 0x100) without bits b30 / b31, not hostile (FUN_101cc220, ours
  target::hostile) and not our pet; and a trust outside our alliance (kind & 0xc == 0). A held target is not dropped.
  On LSB charmed monsters and trusts carry b30, so /ignorepet skips avatars, wyverns, automatons and jug pets only.
- /hidetrust (0x99 bit 5): FUN_1008e4d0 takes the model of every trust outside our party (not alliance), so its
  plate and targeting go too; the radar dot stays. Ours: event::hidden, outside the event's actors.
- /battlebgm (0x99 bit 0, default clear): the party battle flag (FUN_1008db40): a monster with a model claimed by our
  alliance (us included) within 45 starts the battle music while we stand idle; the slot is 2 for a party of one, else
  3 (our `party: 1` was hard-coded, so slot 3 never played). Ours: client::party_battle, MusicContext::party_battle.
- /bellsw (0x99 bit 1, default clear): scheduler op 0xb3 (only in the /bell note schedulers em00..em07) ends at once
  when clear, else it is op 0x0a (a sound at actor 1). So every /bell is silent by default. Actors::bells.
- /displayhead (c2s 0x0DC which 10, +7 bit 3): on / off / toggle from s2c 0x0B4 byte 3 bit 3; the server answers
  (0x009 260 / 261, 0x051 with head 0). /autotarget (which 5, +5 bit 6): no word prints the state 7031 0x7f / 0x80,
  on / off send and print; the server re-targets (0x058). /jobmasterdisp: config 0x99 bit 8 (set = hidden), c2s 0x11B
  {u8 show} and 9 0x143 / 0x144 on a change; at every zone-in the world start sends 0x118 {config 0xb2} and 0x11B.
  /partyinfo showtp on / off / toggle: config 0xae bit 0, ours also the `party_tp` setting (saved), no line.
- Live (Lnxcsfix): every command's line came back ("Bell sounds have been enabled.", "Auto-target: ON.", "Your
  headgear is now hidden.", "Job mastery display is disabled.", ...). Not seen live: a bell note (the /bell emote
  did not run for Lnxcsfix), /ignorepet / /hidetrust (no other players' pets or trusts near).
- Since done: /furcc ("Mog House furniture").

From the research notes:
- Readers (current [2019]): 0x97 / 0xaa FUN_10083430 [FUN_10081d40]; 0x99 bit 5 FUN_1008e4d0 [FUN_1008cdc0]; bit 0
  FUN_10093e50 [FUN_100926a0]; bit 1 FUN_10057fb0 op 0xb3 [FUN_10057000]; bit 6 FUN_1016b1d0 [FUN_101643b0]; bit 8
  FUN_10095630, the zone-in 0x11B [FUN_10093e80]; 0xae bit 0 FUN_10202530 / FUN_10202720 / FUN_10202960 (party,
  alliance, pet rows) [FUN_101f9560 / FUN_101f9750 / FUN_101f99a0]; /displayhead and /autotarget have no client
  reader. Getters FUN_10193850 / FUN_101938b0 / FUN_10193890 [FUN_1018c7d0 / FUN_1018c830 / FUN_1018c810]. The 0x0B4
  mirror (session +0x2cfd8..+0x2cfe3) is read only by FUN_100e4520, FUN_100e47c0, FUN_100e48d0 (+0x2cfd9 bit 3) and
  the /displayhead handler.
- FUN_10083430(actor, own_pet, inc, exc, skip_self) callers: FUN_10083b40 / FUN_10083d00 (Tab / Shift+Tab, Num0),
  FUN_10083620 (the nearest in front), FUN_10083f20 (nearest by kind: F8..F10 and /targetpc etc.), FUN_10083750 (the
  mouse; skip_self 0 when inc has 0x200). own_pet = FUN_101cc510 = entities[own +0x1fa]; inc / exc = the target
  object's +0x60 / +0x64 (0xffffffff / 0 with no prompt). Steps: kind & exc rejects; then kind & inc, or ally-like
  (FUN_101cc1d0) with inc & 1, or hostile (FUN_101cc220) with inc & 0x10; then the two rules; then the usual (dead or
  despawning, self, +0xb2, layout furniture +0xc0 == 2, FUN_10084580, +0x8c < 0). Others' +0x1fa (pet index) is 0x00D
  u16 @0x3C (0 on a despawn); ours does not parse it.
- FUN_101cc220 (hostile): in PvP (both kind 0x400) the same Ballista side {0x28, 0x2a} / {0x29, 0x2b} false, both 99
  true, teams differ true; else, for an actor without 0x100 that is not an allied NPC (FUN_1008e150: non-PC, no 0x100,
  +0x1ff == 1): MonsterFlag, a charmed PC (+0x12c bit 13) or a Monstrosity player (+0x210, not us); false for every
  pet and trust outside PvP. FUN_101cc1d0 (ally-like, counts as a PC): not hostile, an allied NPC or kind 0x100,
  +0x128 bit 3 and +0x130 bit 20 clear.
- Packet bits: +0x12c b13 CharmFlag = 0x00E u8 @0x27 bit 3; b22 TrustFlag = u8 @0x28 bit 0; b30 = u8 @0x28 bit 6 (LSB:
  trusts and every mob at normal status); b31 = u8 @0x2B bit 1 (LSB never); +0x120 b13 MonsterFlag = u8 @0x20 bit 0.
  On LSB, BST-charmed monsters carry b30, so /ignorepet does not skip them; retail's charmed monsters are unknown here
  *(inf)*.
- /hidetrust: skipped for actors held by the current event (+0x120 bit 8, inf); bit 23 makes the model scheduler
  FUN_10095900 call FUN_10092900 (the model actor destroyed) instead of FUN_1008f740; client-made furniture (+0x130
  bit 3) is spared. It hides the other alliance parties' trusts too. It runs every frame (from FUN_1008e9a0, which
  clears bit 23 first) and after a model is made (FUN_1008f740).
- Music slots (FUN_10093e50, every frame and at the world start): 6 the Mog House (DAT_10482f44 and not DAT_1048098d),
  5 KO, 4 mounted (when the zone has one), 7 fishing (own status 0x26 / 0x39, unless own +0x10c & 0xfff == 0xc;
  nothing changes without a slot 7), battle (own status 1 or the party battle flag; FUN_100e8b80(0) counting 1 -> 2,
  else 3, empty 3; the flag cleared first outside the field or with 0x99 bit 0), else 1 at night (hour < 6 or > 17),
  0. DAT_10480aec is cleared every frame before the entity loop (FUN_10096640) and set (FUN_1008db40, asm:151886) for
  a modelled monster or Ballista team 8..9 past the name colour's early returns (no event colour, not a door / lift /
  ship, we not KO, not a team colour, GM level < 3), claimed (+0x188 != 0, not Ballista 0x28..0x2b; or FUN_1008e920),
  with no owner (FUN_1008e180: no loaded non-trust actor with it as pet +0x1fa or fellow +0x2a0), its claimer in
  FUN_100e8b80(5), +0x130 bit 22 clear and a 3D distance under 45.0 (_DAT_1032d6bc).
- Op 0xb3 (200 ops) is only in the /bell emote schedulers em00..em07 of the race emote folders (hm_e, hf_e, em_e,
  ef_e, tm_e, tf_e, mt_e, gl_e; ROM/220/42, 78, 103, 106, 109, 112, 115, 118 and ROM/223/84..107), sounds be01..be08
  (Hume male: SE 6142..6149 and others); e.g. hm_e/em03: tick 0 op 0x05 `bel?` and op 0x89, tick 92 op 0xb3 `be04`.
  The same in 2019. Only the local config matters: no party, distance or own-actor test.
- /furcc's test (FUN_1016b1d0, after the zone mesh): FUN_1016c5d0 tests the furniture's mesh triangles, not a box: the
  segment into the model frame (FUN_1016bdf0), 9-float vertices, u16 strip indices with alternating winding
  (FUN_1016cb60), the inside test FUN_1016c390, a hit kept when <= the best. The same test serves the ceiling ray
  FUN_10181370 and FUN_101815d0 (a segment, then a floor probe 100 down for surface 9; its caller FUN_10177730, inf:
  the fishing cast check).
- /partyinfo showtp: the TP at (+0x30, +10) through FUN_10202900, 0x80606060 or 0x802060d0 above 999; not on trust
  rows (FUN_10201eb0), only on rows in our zone; the pet row's TP (DAT_10482f34, FUN_10087610) is skipped for pet
  models 0xb22..0xb31 (FUN_10098320).
- /displayhead with LSB: 0x051 when headgear is worn, 0x009 260 / 261, then 0x0B4 and 0x037; the head goes as
  GrapIDTbl[1] = 0 in 0x00D / 0x00A / 0x051; others see it at their next look update (LSB sends UPDATE_HP only).
  /autotarget (LSB CAttackState::UpdateTarget): while engaged, when the target becomes invalid and the flag is clear,
  the first spawned monster that is attacking, in front (facing 64), within 10 and a valid enemy becomes the target
  (s2c 0x058, battle message 234 "Auto-targeting the <target>"); else the target is cleared.
- /jobmasterdisp toggles from our +0x13c bit 7 (0x037 u8 @0x58 bit 7; others 0x00D u8 @0x33 bit 6); LSB answers 0x037
  + 0x067 to us only, and JobMasterFlag needs SUPERIOR_LEVEL 5.

## /autogroup, /recruit, /mentor, /itemsearch (2026-10-25)

- /autogroup (FUN_1007d740, solo only), /recruit (FUN_1007d870), /mentor (FUN_1007f320; a window up: group 7 0x45):
  exactly "on" / "off" set / clear c2s 0x0DC which 6 / 0xb / 8, another word sends nothing, other token counts flip
  the flag from s2c 0x0B4 (byte 1 bit 7, byte 3 bits 5 / 1). No line. Not modelled: the /recruit refusal while a
  party request operation is pending; the /mentor window test is ours (the main or action menu up).
- /itemsearch (FUN_1007b0a0): c2s 0x02C {Language 1 English @4, Name[0x40] @8 = the first token}; s2c 0x049 {ItemNo
  @4, Flag @6, ItemName @8}: Flag set is an auto-translate lookup (no line); else no item or none held 7031 0x11d,
  else 0x11c with the item and each bag holding it in table 0x1032c9c8 order (bag 3 not searched).
- Live (Lnxcsfix): "No instances of that item were found." for a Bronze Sword; "Instances of Hume tunics were found
  in the following systems:" and "Inventory".

From the research notes:
- Ids and flags: /autogroup /ag 0x5e 0x41, /recruit /rec 0x5f 0x41, /mentor 0x94 0x111, /itemsearch 0x23 0x61.
  /autogroup runs only when FUN_10201690() == 2 (a party object and no party; inf: solo). /recruit fails while the
  party object exists and DAT_106643a6 is set *(inf: a party request pending)*. /mentor's window test is DAT_105781e4
  +8; group 9 0xcc / 0xcd are the Help Desk window's rows, not printed here. The toggles read session +0x2cfd9 bit 7
  (AutoParty), +0x2cfdb bit 1 (Mentor) and bit 5 (Recruit) (FUN_100e47c0 / FUN_100e4520).
- LSB: 0x0DC clears InviteFlg when RecruitFlg is set and the other way round; MentorFlg applies only with
  hasMentorUnlocked().
- /itemsearch: c2s 0x02C built by FUN_100ec350 (0x48 bytes; Language from DAT_10456a28 +8, 2 / 3 -> 1 when +0x18 bit
  7), the callback LAB_1007b0f0 kept at session +0x3c148. Flag != 0 puts the name into the input line buffer
  DAT_1047d3a8 when DAT_103579ea == 0x11 *(inf: an auto-translate / completion request)*. The bag table 0x1032c9c8
  {u16 bag, u16 7031 line}: 0 0x114, 1 0x115, 9 0x124, 2 0x116, 4 0x117, 5 0x118, 6 0x119, 7 0x11a, 8 0x11b, 10 0x12f,
  11 0x130, 12 0x131, 13 0x13f, 14 0x140, 15 0x141, 16 0x142, 17 0x143 (to bag 0x12); a hit is tested with
  FUN_101f01e0.

## Text commands: targets, linkshells, /fish, /automove, /follow, /returntrust, /volunteer (2026-10-25)

- /targetpc /targetnpc /targetbnpc /targetopp (FUN_1007a600..6c0): nothing while engaged; the nearest PC, non-PC or
  monster in front (opponents only in PvP: nothing). No line.
- /makelinkshell[2] (FUN_1007d110 / d1d0): trading -> group 7 0x53; else c2s 0x0C3 {State = the number, Linkshell
  1 / 2}. /breaklinkshell (FUN_1007d160): a valid name only, c2s 0x071 kind 1 with the name.
- /fish (FUN_1007abf0): silent in a Mog House or engaged, the status gate 0x75 prints, else c2s 0x01A category 0x0E
  on ourselves (the water-in-front test FUN_10177730 is left to the server *(inf)*; no fishing state yet).
- /automove (FUN_1007e170): autorun on, forward as we face *(inf)*.
- /follow (FUN_1007e190): a target that is not us (else the command fails), dead or without a model group 7 0xa5;
  then autorun steers at it every tick; the target gone / dead / modelless, or autorun ending any way (Num7, events),
  ends it with group 9 0x41 "Follow canceled.". World::follow.
- /returntrust /returnfaith (FUN_1007bd80): nothing while engaged, mounted 7 0x4b; "all" or a trust of ours by name:
  the talk action (c2s 0x01A category 0) with param 1 each (LSB releases it). Ours: our trusts are our party rows from
  index 0x700 *(inf: retail tests the owner index +0x2a4)*.
- /volunteer (FUN_10079810): the line from the first word, "%s T1 %s" with the target's name; c2s 0x01E.
- Live (Lnxcsfix in Southern San d'Oria): /targetnpc picked Rumoie, /follow <t> ran to it, Num7 printed "Follow
  canceled.".
- /translate (FUN_10079b30): letters J 0, E 1, G 2, F 3 (one letter the target, two from and to; ours English);
  c2s 0x02B {From, To, 0, Name[64]}; s2c 0x047 {ItemNo @4, From @6, To @7, FromString @8, ToString @0x48}: printed
  in mode 0x79 through printf (FUN_10129e80, plain %s): no item group 10 0x67 (name, letters); else the item block FD
  k (to + 1) hi lo FD (k 7; 9 with hi 0, 10 with lo 0, the zero byte written 0xff) with 0x69 when from == to, else
  0x68 (names and letters) then 0x6a. Live: "{Hume tunic} has been added to your Auto-Translate dictionary.", the
  missing-item line, and Hume Tunic (E) to its Japanese name (J).
- /nominate /propose (FUN_10079420): a channel word (say / s 5, shout / sh 6, party / p 1, linkshell / l 2,
  linkshell2 / l2 3) and the rest, or the chat mode's channel and the line; tell / unity / assist / emote 7031 0x69.
  c2s 0x0A0 {Kind, Str, NUL} padded to whole words (variable length: LSB refuses more than 136 bytes; ours first sent
  a fixed 160 and was dropped). /vote (FUN_100798e0): [name] [1..8], a lone number for the last proposer, not a
  blacklisted name; c2s 0x0A1 {Index, Name[15]}. s2c 0x078 (LAB_100f8ee0): the 7031 proposal line by Kind with the
  name (1 0x65, 2 0x66, 3 / 4 0x121, 5 0x92, 6 0x64), the text in the Kind's mode, the name kept for /vote; s2c 0x079
  (LAB_100f8ff0): current / final results by Kind (0x97 / 0x98, 0x99 / 0x9a, 0x122 / 0x123, 0x93 / 0x94, 0x95 / 0x96),
  then the text and, while active, " i[votes]". Live: "Lnxcsfix's proposal to all (cast vote with command: "/vote
  ?"):", [Lunch?] 1:yes 2:no; "/vote 1" gave "Current poll results:" 1[1] 2[0]; a second /nominate closed it with the
  final results.
- /seacom N ["text"] (FUN_1007efb0): search comment line N set or cleared (not while the editor is open), nothing
  sent. /seacomup [type] [n] (FUN_1007f020): expparty 0, battlecontent 1, mission&quest 2, item 3, linkshell 4,
  lookingforfriends 5 (n 1), others 6 (n 3, the default); msgType (type + 1) << 4 | n; c2s 0x0E0 when changed (as the
  editor's close); group 9 0xe1 "Registration successful.". Live: both printed the line (set, then cleared again).
- /bstpet (FUN_1007b9d0, gate 0x7f): the known abilities of type 0x12 (record +2) in the ability list's order
  (FUN_10223c90: aix.dat merged with s2c 0x0AC's bits, magic::ability_rows). No word: FUN_102230d0 prints "[%d]%s %s"
  (n, name, group 9 0x135 "Charges required: %d." with record +6) in mode 0x9d, failing with none; a 1..99 of one or
  two characters is the n-th (FUN_10223040), else a name (FUN_10222e20 type 0x12); then the target (no fallback, not
  wide), id < 0x700, c2s 0x01A category 9 param id - 0x200 (as /pet). The third %s is inferred (the decompile drops
  the argument). LSB fills the bits for a jug pet with BST main 25+ (BuildingCharPetAbilityTable). Live (Lnxcsfix
  as BST 75, !exec player:spawnPet(21)): [1]Lamb Chop Charges required: 1. .. [4]Sheep Song; /bstpet 1 <me> sent
  param 689, LSB "Unable to use job ability." in town; an unquoted two-word name fails as /ja does.
- Since done from part D: /monsterskill ("Monstrosity, part 9").

From the research notes:
- Packets go through FUN_100fc3c0(id, key, ..) and thunk_FUN_100ddd20; 0x01A through FUN_100780a0 -> FUN_100780d0 ({id
  @4, ActIndex @8, category @0xa, param @0xc, 3 x f32}).
- /targetpc 0x18, /targetnpc 0x19, /targetbnpc 0x1a, /targetopp 0x1b (flags 0x51): the nearest in front within 50
  (FUN_10083f20): pc FUN_10083ec0(-1), npc FUN_10083ee0(-1), bnpc FUN_10083f00(0x10), opp FUN_10083ec0(0x10) (PvP /
  Conflict opponents, inf); then FUN_10157b40(actor, 1, 0), the key pick (nothing while locked).
- /makelinkshell 0x48 / /makelinkshell2 0x49 (flags 0x41): trading is DAT_10578484 +0xc0 (refusal index 0x11); c2s
  0x0C3 {u8 State @4, u8 Linkshell 1 / 2 @5}, 8 bytes; LSB requires State 0 and the pearlsack rank. /breaklinkshell
  0x4a: the argument must pass FUN_10077c30 (3..15 letters), else nothing; c2s 0x071 {UniqueNo 0 @4, ActIndex 0 @8,
  Kind 1 @0xa, Name[15] @0xc}, 0x1c bytes (the party kick layout); no LS2 form (id 0x4b FUN_1007d1a0 has no name).
- /fish 0x36 (flags 0x01), in order: zone flag 0x100 without DAT_1048098d, or engaged or Conflict: silent; the status
  gate 0x75 (costume 0xb1, sitting 0xa0, healing 0x51, mounted 0x4b, synthesis 0x4e); FUN_10177730 (DAT_10631f24 ->
  FUN_101815d0; inf: water in front), the session and zone != 0xd3, else 7 0x49 "You cannot fish here." (refusal index
  7); already fishing (DAT_10487e49): done; FUN_1009fb50: FUN_100956c0(0xff) *(inf: rod or bait missing, nothing
  sent)*, else 0x01A 0x0E, then DAT_10487e49 = 1, the model's position / rotation copied into our actor and
  FUN_101590a0 (the target cursor closed).
- /automove 0x5a: FUN_100a6070(1) (DAT_10487f81, key 0x1c's flag). /follow 0x5b (flags 0x141): the target through
  FUN_1007a1c0 -> FUN_1007e220; followable = FUN_10098210(1) (actor +0xee kind 0 / 1 / 2 / 6 / 7 / 8, not +0x120 bits
  14 / 15 / 18, the mounted rules, not hidden by +0x130 bits; inf); the follow ref 0x10487f74; per frame the autorun
  vector DAT_10487f64 toward the target (all.c 124380..124640); status 2 / 3 also cancels.
- /returntrust 0x30 / /returnfaith 0x2f (flags 0x101): "all" = each actor 0x700..0x8ff with +0x12c bit 22, +0x124 bit
  12 clear, +0x120 bits 7 / 8 clear and FUN_1008e240 (owner index +0x2a4 == ours); FUN_1007bf30(t, 1, k, 1, 0) is
  refused mounted (7 0x4b) or with our +0x128 bit 6 (7031 0xac), has no distance test, skips a target in status 2 / 3,
  and queues with key k *(inf: keeps the per-trust packets apart)*.
- /volunteer 0x11 (flags 0xc3): the text is the line from argv[1] on; the target's name is +0x214 when +0x210 != 0,
  else +0x7c; c2s 0x01E {Command[0x96] @4}; LSB only runs its OnPlayerVolunteer hook. /translate 0x15: the letters
  come from group 12 0x5e..0x61, G / F only while config +0x18 bit 7 is clear; the reply callback sits at G+0x3c140;
  other token counts than 2..3 fail.
- /nominate 0xf (flags 0xc3): the text through FUN_1018fb30; c2s 0x0A0 {u8 Kind @4, Str (<= 0x97 + NUL) @5}; LSB reads
  Str[128] as "question" "opt1" "opt2" ...; with no channel word the chat mode decides (FUN_101ad830: 3 shout 6, 5
  party 1, 6 ls 2, 0xc ls2 3, 4 tell -> 0x69, else say 5). /vote 0x10: argc 2 with a number 1..8 votes for the last
  proposer (DAT_104df910), else a name (<= 15, starting with a letter) with index 0; FUN_100e0a50(name) must be 0
  *(inf: not blacklisted; 2, the list not loaded, also refuses)*.
- s2c 0x078 {UniqueNo @4, AllNum @8, ActIndex @0xc, sName[15] @0xe, Kind @0x1d, Str @0x1e}: a blacklisted name is
  dropped; the text's mode by Kind 1 0x0f, 2 0x10, 3 0x1c, 4 0x1f, 5 0x0d, 6 0x0e. s2c 0x079 {AllNum @4, VoteNumTbl[9]
  u16 @8, Kind @0x1a, State @0x1b (0 active, 2 closed), QuestionNum @0x1c, sPropName[15] @0x1d, Str @0x2c}; " %d[%d]"
  (0x10362320) for i = 1..QuestionNum - 1 while active.
- /seacom 0x8f: N = atoi - 1 must be >= 0; FUN_101ddb30 stores line N (0x29 bytes, filtered). /seacomup 0x90: the type
  words (table 0x1037f050) are English or Japanese. /befriend 0xd (FUN_1007a020; not done): a search-server lookup
  (FUN_100e2990 -> FUN_100e1b90, kind 0x14) of the exact name; no result 7 0xa2; a match goes to the Friend List add
  request FUN_101ffa20 (7 0x7a while busy).

## Text command /? (2026-10-25)

- FUN_1007ffa0: no word lists every command name with flag 1 or 4 and none of 0x1e00 (FUN_100800a0), "normal"
  (exact) those with flag 1, in the command table's order (0x10355408, 0x18-byte rows); each name a mode 0x9d line
  (FUN_10077e30). Else the word, '/' put in front when missing and cut to 18 characters, is looked up exactly
  (FUN_10077ad0, strcmp: case matters): not found -> every command whose name contains it without the '/'
  (FUN_10080140, strstr, flags & 7, none of 0x1e00); found with id != 0 and != 0x10b -> its help (FUN_10080210).
  Never fails. Retail sets +0xda of a log object to 1 around the lists (FUN_1018ee20) *(inf: holds the log's scroll)*;
  ours does not.
- The help (FUN_10080210): ids below 0x1d4; the entry from table 0x1032cbb0 ({i16 command id, i16 entry}, 216 rows
  to a -1, first match; none -> entry 0, which is empty); file FUN_1025b580(0x24) = this build's language slot 0x24,
  55687 in English: a d_msg with fixed 0x300-byte records (no table), field 0. 0x07 in the text is a line break
  (FUN_10077e30 splits there), 0x81a8 the arrow. Ours: dat::tables::text_help, textcmd::help_text.
- Live: "/? sit" printed the /sit help with its Subcommands block on separate lines, "/? lock" listed /clock
  /lockon /locker /blockaid /blockhelp /lockstyle /lockstyleset.

From the research notes:
- /? is id 0x103 (flags 0x2061): flag 0x2000 (name table byte +0x17 bit 5, only /?) makes the dispatcher FUN_10080dc0
  echo the line ("%s", mode 0x9d) before the handler runs. Id 0x10b (no name, FUN_10078150) is a disabled-command stub
  printing 9 0x67 "Cannot use yet." *(inf)*. The help text is decoded by FUN_10257bc0 / FUN_10257d00.

## Trust party lines: grammar kinds 0x87 / 0x88 / 0x8a (2026-10-25)

- LSB's trustPartyMessage sends s2c 0x02D message 711 with the line id in work[0] (page * 100 + offset, e.g. 11201).
  711 is `( 01 01 10 ) 20 01 05 88 82 80 80 80 7f 31 00 07`: the name, then a grammar block of kind 0x88. We printed
  only "(Valaineral) ".
- The expander's code 0x01 (FUN_100c1650, asm near 0x100c1700) sends kinds with the top bit (char < 0) to
  FUN_100bdc50 (kind - 0x81) instead of the grammar switch FUN_100be760. Case 6 (0x87): num -> table +0x788; case 7
  (0x88): work -> +0x858; case 9 (0x8a): work -> +0x8c0; each FUN_101c8450 (a cached message table), the text
  appended as is. The expander's constructor (asm 0x100bd895) loads +0x7f0 = file 0xd8b2, +0x788 = language slot 0x1c,
  +0x858 = slot 0x22, +0x8c0 = slot 0x1b (FUN_1025b580: this build's slot numbers; English 55688 / 55693 / 55692).
  55693 entry 11201 is Shantotto II's summon line. Ours: BattleText::tables, num read as work. Cases 0..5 and 8 are
  not done (no message seen using them yet).

## /garden and /mutelist (2026-10-26)

- /garden (FUN_1007e8d0): the Mog House gate as /layout's up to the busy window (no furnished-room check, no visitor
  check), no moogle -> 7 0x48 (index 6); then FUN_101d3380(2, -1, 1): bankmenu (FUN_101d6c90) with the callback
  LAB_101d3bf0 (asm 0x101d3bf0): cancelled -> FUN_101d3380(0, -1, 1) (leave; mode 0 reopens "menu    myroom"), picked
  -> the list object DAT_10664420 vtable +0x58(container), then FUN_101d3380(3, -1, 1) (the list in layout context).
  Ours: layout::garden enters layout mode with bankmenu up and no rmlo window; cancelling it leaves. Mode 2 itself
  does not call FUN_101d3f60 (the layout camera); ours has it from the start *(inf: the camera retail shows there)*.
  myroom's row 4 (Gardening) runs /garden.
- /mutelist (FUN_1007ca40): FUN_1020a600(0) (a fresh condition with the zone), FUN_10107b40 (the area cleared),
  FUN_10107e70(cond, 0x20000000) (flag 0x40, cond[0x18] = the status), FUN_1020a9d0(1, ..): the search in every area
  (nothing while a query is out).
- Live (Lnxcsfix in its San d'Oria house): /garden showed bankmenu over layout mode, Escape left (the moogle menu
  back); /mutelist: "Search result: 0 people found in all known areas." with the empty results window.

## SysMesFilterLevel and the PvP word (s2c 0x0B4) (2026-10-26)

- FUN_100a19b0(id), called by FUN_100a1ab0 (every 7031 standard line: s2c 0x009, the client's system lines) and
  FUN_100a1860 (the moogle's lines): with a session, a line with id < 0x146 whose level in table 0x1035b950 is below
  SysMesFilterLevel (0x0B4 ConfData byte 1 bits 3..4, 0..3) is dropped (return 1); no session drops it too. The table
  (0x146 bytes) is 3 except 7 / 8 / 0x23 / 0x76..0x79 = 2, 0x5a / 0x5b = 1, 0x59 / 0x108 = 0. Ours:
  textcmd::sys_filtered on system_line, combat::on_message_std and moogle::line, with a unit test.
- LSB keeps those bits as `unused11` ("PS2: SysMesFilterLevel") and never sets them: level 0, nothing dropped there.
- The PvP word (0x0B4 u16 @0x10, G+0x40e2c, FUN_100e3730; LSB `unknown00` "PS2: GmLevel", sent 0): Ballista-era
  team lines in chatctrl and no prefix on some chat kinds. Dead on LSB: not built.

## Log lines: in-line colours and indents (2026-10-26)

- `1e xx` stays in the line through the expander (FUN_100c1650) and is drawn by FUN_10162140 (both logs, rem4line,
  spoolmsg, the op 0x24 options): the running colour becomes FUN_10161fd0(xx), xx < 0x11 from the 17-entry table
  0x103353c8 (0 = the line's colour: 1e 00 / 01 / 09..10), else the colour-id table; the code colour replaces, only
  the alpha comes from the draw. Codes have no width (FUN_10128950 / FUN_10128ae0 hide them while wrapping), and each
  wrapped line starts with `1e <the last code>` (FUN_1012a4f0), so a colour carries over a wrap and a page break.
- The English grammar wraps names (FUN_100be680 / FUN_100be690), after their article: items (0x20..0x2a) `1e 02`,
  key items (0x30..0x36, 0x42..0x45) `1e 03`, Records of Eminence objectives (0x39 / 0x40 / 0x41) `1e 08`, each closed
  by `1e 01`. "Obtained: Potion." shows the name green.
- Continuation indent: FUN_10128ce0 wraps a log entry with wrapper mode 1 when the mode table row's flag byte (+3) is 1
  (FUN_10127870): chat 0x01..0x12, NPC talk 0x8e..0x91, 0x96, 0x98, 0xd2..0xd8, 0xdb..0xde. In mode 1 every line after
  the first, whether wrapped or after a 07 / 0d / 0a break (FUN_1025be40), starts with 81 40 (DAT_1036f120) and is
  narrower by its width. Battle and system modes (flag 2) do not indent.
- Event message pages (FUN_10126c60) only measure lines; a page after the first starts at its line with `20 20` (none
  for mode 0x97) and `1e <colour>`. The message's mode is 0 (msg+4 from FUN_100c2e20) unless a 1f code sets it:
  mode 0 has no colour (white) and no indent.
- Ours: dat/font.rs keeps `1e xx` / `1f xx` as one char (CODE_BASE U+100400) through decode / encode, glyphs() maps them
  to -0x100 - xx / -0x200 - xx, layout_line switches the colour (Font.codes from tables::code_colours); GameUi
  wrap_indent / wrap_spans carry the colour and indent; ChatLog keeps an indent bit per line (BattleText::indents); the
  event VM's messages take the Ctx of event::text_ctx (dates, roster, point names: they were missing there) and their
  mode, sounds and pages (cut_pages).
- Since done: `1e` from 0x11 (the colour-id table FUN_10129d00 with the config text colours, 0x80808080 when absent)
  and `1f xx` inside a line (mode xx's colour from there on, FUN_10129c70; not carried over a wrap): dat/font.rs
  `set_code_tables`, BattleText::code_tables, rebuilt when the text colour settings change. Not modelled: the log
  add's mode-2 flag (every line indented).
- Live (Lnxcsfix): "Obtained: Potion." with Potion in the code-2 green; the Home Point's line white as before.

From the research notes:
- The 1e palette 0x103353c8 (u32 x 17, no other reader): 00 / 01 / 09..10 = 0 (the line colour); 02 0x4040c000
  (green), 03 and 04 0x604040a0 (blue), 05 0xffa02080 (magenta), 06 0x60108080 (cyan), 07 0x60c09060 (pale yellow),
  08 0x80804020 (orange); alpha bytes are ignored.
- The expander copies `1f xx` through too and sets msg +4 = xx. FUN_10128ce0 stores each wrapped line in a 0x800-byte
  ring record: a 0x3c-byte header (byte 0 = the mode, u16 count @0x10, time @0x38), then u16 glyphs at +0x3c from
  FUN_101284f0: a char >= 0, `1e xx` -0x100 - xx, `1f xx` -0x200 - xx, `7f xx` -xx (2 bytes long for 31 / 32 / 33 / 37
  / fb / fc, 3 for 34 / 35 / 36, 4 for 38, else 1).
- Draws: the small log FUN_10162510 and the full log FUN_10138020 -> FUN_101622e0 -> FUN_101620f0 (the line colour
  FUN_10129c70(mode byte), recomputed every draw, so old lines follow a text colour change too, against "new lines
  only" in the config notes; worth a retail check) -> FUN_10162140. Gaiji (0x2115..0x2143) draw 0x80808080 whatever
  the colour; `7f` entries are skipped with no advance; a `CMP AX,0x200` at 0x101621e0 can never match (dead).
- Width: FUN_10128950 moves every `1e / 1f / 7f` code into a side list (8 bytes each) and leaves one 0x04 a byte;
  the wrap (FUN_1012a4f0 -> FUN_1025b6e0, fit FUN_1011d380, width FUN_1011cf70) treats 0x04 as zero width;
  FUN_10128ae0 puts the codes back. The wrapper state (+8 = 0x1e, +9 = the colour, 1 from FUN_1012a360 /
  FUN_1012a3b0, or the caller's pair via FUN_1012a420) is prepended to each line. On raw text an xx >= 0x20 would
  measure as a character.
- The same rules in rem4line / rem4li2 (FUN_10136670 builds, FUN_10136b40 draws), spoolmsg / splmsg2
  (FUN_10136fd0 / FUN_101370f0, up to 5 lines) and the event query window (vtable 0x10334dc0: title FUN_1014df50,
  rows FUN_1014df90, draw FUN_1014e220, the line colour mode 0x99's, id 0x5b).
- The colour-id table 0x1036e6e8 ({u8 id, 3 pad, u32}, ends at id 0, first match wins) is overwritten for ids
  0x54..0x6a / 0x6c / 0x6d / 0x6e / 0x70 / 0x71 by the config text colours (callback 0x1012a260, registered by
  FUN_101aa300 for configs 0x1b..0x31, 0x9b, 0xb0, 0xb3, 0xcb, 0xcc). Mode -> id: table 0x1036e888 ({u16 mode, u8
  id, u8 flag}).

## The default chat mode's setters (2026-10-26)
- FUN_101ad670 (set the chat mode) has three callers in 30261006_0: /chatmode (FUN_10080830), the Chat window's Enter
  (chatctrl, all.c line 228303) and FUN_101b83e0's message 0x200 (mode 2, Say). A channel command with text ("/p hi")
  does not change the default mode; the line after it goes to the old mode. The modern UI (ours) keeps the last of
  Say, Party, Linkshell, Linkshell 2 and Unity as the default; tells, shouts and emotes do not stick.

## The full log's tabs and the log filters (2026-10-26)
Decoded from 30261006_0 (tables read raw from the unpacked DLL).
- Tab list .data 0x1036f940 (built by FUN_10138700, filtered at each open by FUN_10138800): eleven (filter, fep pair)
  entries; English order Window 1 (filter 0), Window 2 (8, only with config 0xb4), Say (3), Tell (4), Party (1),
  Linkshell (2), Linkshell 2 (7), Assist E (10), Assist J (9), Unity (6), Shout (5); Japanese swaps the Assist pair.
  There is no "All" tab: Window 1 is it while the second window is off. logwin.rs's "Filter 0 (all)" comment holds
  only then.
- The filter (FUN_101299f0, jump table 0x10129b10) by the line's mode byte (record byte 0, the colour's): Party 5 /
  0xd / 0xd2 (trusts), Linkshell 6 / 0xe, Say 1 / 9, Tell 4 / 0xc, Shout 2 / 0xa / 3 / 0xb (Yell included), Unity
  0xd3 / 0xd4, Linkshell 2 0xd5 / 0xd6, Assist J 0xdb / 0xdc, Assist E 0xdd / 0xde (own echo / others'). Emotes,
  messages, NPC talk, battle and system lines, the linkshell message (0xcd / 0xd9 / 0xda) and /echo show in no
  channel tab.
- Windows 1 / 2 (FUN_10129b40 / FUN_10129b80) use config 0xb9 / 0xba and 0xbb / 0xbc (the Log page's bits via the
  mode's colour id, FUN_10129bb0); window 1 shows everything while the second window is off, and the 0x017 GM bit
  always. Rows reach the small windows only through their filter (FUN_10128ce0); every row goes to the history store.
- Key function 0x11 (Num+, Ctrl / Alt + F) is the full log's next tab (message 8, wrapping, SE 0002); no previous;
  it opens on Window 1. Channel tabs gather about 50 rows back from the store *(inf: wrapped rows)*.
- Resolves "filters 1..8 not decoded" in "Top bar fade, menu titles" (hud.md) (the 2019 FUN_10125940).

From the research notes:
- Window 1's filter (FUN_10129b40): everything while config 0xb4 is 0 (no second window; the window-2 object's +0x4d,
  set by the config apply FUN_101aaa90 case 0xb4), else GM lines (record byte 1 bit 7, from s2c 0x017 Attr bit 0 by
  FUN_100d9b20), else FUN_10129bb0(mode, default shown, 0xb9, 0xba). Window 2's (FUN_10129b80): GM lines hidden, else
  FUN_10129bb0(mode, default hidden, 0xbb, 0xbc).
- FUN_10129bb0: the mode's row of 0x1036e888 {u16 mode, u8 colour id, u8 indent flag} (FUN_10129cd0, first match),
  colour id -> bit (FUN_1012a120), bit -> the 64-bit mask {low 0xb9 / 0xbb, high 0xba / 0xbc} (FUN_10193a10). No row,
  or a colour with no bit: the default. Defaults (FUN_10195460): 0xb9 = 0, 0xba = 0xffffffff, 0xbb = 0xffffffff,
  0xbc = 0, so a second window takes chat and window 1 battle, system, unmapped modes and GM lines.
- The bits are the Config > Log page (conf11s) rows (tables 0x10379ef8 / 0x10379f68 / 0x10379fd8 / 0x1037a048
  {group 0xb label, bit}). Bit: label (colour id): modes. 0 Say (0x54): 1, 9. 1 Tell (0x56): 4, 12. 2 Party (0x57): 5,
  13, 0xd2. 3 Linkshell (0x58): 6, 14, 0xcd. 4 Linkshell 2 (0x6e): 0xd5, 0xd6, 0xd9. 6 Unity (0x6d): 0xd3, 0xd4. 7
  Emotes (0x59): 7, 15, 0xd0. 8 Messages (0x5a): 17, 18. 9 NPC conversations (0x5b): 0x8e..0x99, 0xbe. 10 Shout
  (0x55): 2, 10. 11 Yell (0x6c): 3, 11. 12 Assist J (0x70): 0xdb, 0xdc. 13 Assist E (0x71): 0xdd, 0xde. 33 HP/MP you
  recover (0x5c): 30, 31. 34 HP/MP you lose (0x5d): 28. 35 Beneficial effects you are granted (0x5e): 56, 81, 101. 36
  Detrimental effects you receive (0x5f): 57, 82, 102. 37 Effects you resist (0x60): 59. 38 Actions you evade (0x61):
  29, 70, 84, 104. 39 HP/MP others recover (0x62): 22, 23, 24, 27, 34, 35, 42, 43, 162, 165, 187, 188. 40 HP/MP others
  lose (0x63): 20, 25, 32, 40, 163, 185. 41 Beneficial effects others are granted (0x64): 60, 64, 86, 91, 106, 111,
  175, 178, 183. 42 Detrimental effects others receive (0x65): 61, 65, 87, 92, 107, 112, 174, 176, 182. 43 Effects
  others resist (0x66): 63, 67, 68, 69, 170, 189. 44 Actions others evade (0x67): 21, 26, 33, 41, 71, 72, 89, 94, 109,
  114, 164, 173, 181, 184, 186. 45 Battle Messages (0x68): 50..52, 55, 58, 62, 66, 80, 83, 85, 88, 90, 93, 100, 103,
  105, 108, 110, 113, 122, 168, 169, 171, 172, 177, 179, 180. 46 Calls for help (0x69): 8, 16. 47 Basic system
  messages (0x6a): 121, 127..140. No bit (the default): 36..39, 44, 53, 54, 123..126, 141, 154..161, 166, 167, 191,
  200, 201, 204, 206, 207, 209, 215, 216, 218 and any mode not in the table. Bit 5 and bits 14..32 are never produced.
- The small windows only use filters 0 and 8 (FUN_10128ce0 picks by the window's vtable +0x58; FUN_10129980 maps 0 ->
  FUN_10129b40, 8 -> FUN_10129b80, else FUN_101299f0). Every row also goes to the buffer's history store
  (FUN_10128740 -> FUN_1018ed80): pages of 50 rows in 20 rotating files "%d_%d.log" *(inf: about 1000 rows)*.
- The full log (vtable 0x10333b68: open FUN_101376a0, draw FUN_10138020, messages FUN_10138230, update FUN_10137840)
  rebuilds its view with FUN_101295d0: Window 1 / 2 page through the whole store; a channel tab scans at most 121
  store entries a frame and stops past 49 rows; its row count (capped at 100, FUN_101281f0 / FUN_10129490) is the
  scroll bar's total. Tabs have no mouse hit test *(inf: none found)*; the mouse only scrolls; no key goes back a tab;
  the list is rebuilt at each open, so a change of 0xb4 shows on the next open.

## Log window 2 (2026-10-28)

Retail (FUN_10161b80 class, FUN_10161c70 placement, routing FUN_10127c00 ->
FUN_10128ce0 -> FUN_10129980, region 0 FUN_1015f980). Ours: client/logwin.rs (`LogWin::second`, `Route`, `mode_bit`,
`second_rect`, `caption_1`), the world's `log2`.
- Config 0xb4: 0 off, 1 above window 1 (same x, bottom on window 1's top), 2 right of it (left edge on window 1's
  right, bottoms aligned; unclamped, so at 100 % widths it runs off-screen as retail's). Its 0xb6 fixed, 0xb7 max,
  0xb8 min, 0xc5 width, 0xc6 seconds (the -1s follow window 1 once, cfgapply::normalise); every setter fills it.
- Routing at print time: window 1 takes everything while window 2 is off, GM lines (s2c 0x017 Attr bit 0), and the
  modes its mask {0xb9, 0xba} allows or that have no bit; window 2 never GM lines, only modes its mask {0xbb, 0xbc}
  allows. Mode -> bit: table 0x1036e888 -> FUN_1012a120 (MODLOG "The full log's tabs and the log filters"). Defaults: chat, emotes, NPC talk
  to window 2; battle, system and modeless lines to window 1. A route change (0xb4, the masks) or a reopen rebuilds a
  window from the log newest first through its mask until more than 49 rows (FUN_101295d0).
- Window 2 runs window 1's rule with its values, held at its max by window 1's Num+ focus, never moved for the
  chat line, shrunk by the same Escape; captions 740 "Window 2" and, with it on, window 1's "Window 1:Say" (733..739;
  Yell keeps 278). Window 1 draws after it (later in the window list). Region 0 (flag 0x1000 windows, the compass,
  the party icons, the Timers window) is window 2 while it is up above window 1, else window 1; faded, they sit on
  its bottom (GameUi::log_bottom).
- Lines now carry their print mode: event text its mode (pages 0x98, the queues' writer FUN_10136670), battle
  messages BATTLE + their relation mode (the modern Battle tab tests combat::is_battle), chat lines their GM flag.
- Window 1 fixes: 0x9c fills it like the other setters; seconds per line under 3 are 3 (FUN_10162ea0);
  timestamps are added as lines come (a change of 0xb5 shows on new lines only).
- Seen live 2026-10-28 (Lnxcsfix, 0xb4 1 with 0xc5 60 and 2 with 40): /say and NPC-style lines in window 2, the echo
  and system lines in window 1, the GM prompt stacked on window 2 (mode 1) or window 1 (mode 2). Not done: rem4line /
  rem4li2 (page overflow) and spoolmsg / splmsg2 (Chat Filters Hold), for both windows; the full log's tab switch
  (Num+, message 8).

From the research notes:
- Objects: window 1 handler DAT_1062193c (ctor FUN_10161850, vtable 0x10335410, buffer DAT_10578158), window 2
  DAT_10621940 (ctor FUN_10161b80, vtable 0x10335470, buffer DAT_1057815c); children +0x1c spoolmsg / splmsg2, +0x20
  rem4line / rem4li2. Slots that differ (1 / 2): init FUN_10161910 (also DAT_10621938 = its menu, the kaipage owner) /
  FUN_10161c20; draw FUN_10161990 / FUN_10161d60; message FUN_10161aa0 / FUN_10161e40 (nothing); update FUN_10161970 /
  FUN_10161c70 (place, then the rule); +0x4c "primary" 1 / 0 (runs the open sync, takes the typing shift); +0x58 filter
  0 / 8.
- Fields: +0x4d should be open, +0x4e max, +0x50 min, +0x52 configured width, +0x32 text width, +0x54 ticks per line,
  +0x56 stamps, +0x58 reactive, +0x59 Escape passed down, +0x5a focused.
- Config callbacks (LAB_101aaa90; at registration and on each change): 0xb4 (help 0xe 0x381 / 0x392 / 0x393); 0xb7
  FUN_10162e20 (4..24, else 24; default 10, range 4..20; min follows when above it or not reactive); 0xb8 FUN_10162e60
  (reactive ? v : max, no clamp to max); 0xc5 / 0xc6 -1 replaced once by 0x9c / 0x11 and stored (per character), so
  later changes of those do not reach window 2. FUN_10162ea0: under 3 s -> 3; T = ftol(secs x 60), T <= 0 -> 20.
- Width (FUN_10161e50 as window 1's FUN_10161b10): +0x52 = clamp((W - 512) x pct / 100 + 352, cap W - 160 first, floor
  352); +0x32 = min(+0x52, W - 160), the rect +0x32 + 14 wide; each window wraps at its +0x32. The layout is
  logwindo's: (16, 298) 366 x 134, anchor 2.
- Place (FUN_10161c70, each frame before the rule, only while window 1's menu exists): 1 -> FUN_10119110(A.x0, A.y0 -
  h2), 2 -> (A.x1, A.y1 - h2). Windows update head to tail, so after a reopen or Num+ raise window 2 places itself on
  window 1's previous-frame rect *(inf: a one-frame lag, not observed)*.
- The open sync FUN_10162f60 (window 1, each frame) opens or closes window 2 to match +0x4d; when it changed, window 1
  is closed and reopened (FUN_10162f30), rebuilding its ring through its filter, with its open zoom. Mask edits
  (LAB_1019a220, 0xb9..0xbc) close and reopen that window, then fill it.
- Global opens: the field entry (FUN_1015f3e0(4)) opens every A & 0x80 window, logwin2 whatever 0xb4 is (closed again by
  window 1's first update *(inf: not visible)*); zone out / logout (FUN_1015f3e0(8)) closes both logs, rem* and spool*;
  FUN_1015f3e0(0x200) (game state 0x40, screen unknown) closes both; events and battle keep them. Registry rows 31 / 32:
  both A 0x00000093, B 0x00000125 (layer 1, group 0); A 0x01 skipped by the focus walk, A 0x02 not closed by the generic
  Escape *(inf)*, A 0x10 not traced; no 0x40: hidden with the UI.
- An open (FUN_101295d0(8, 0, 0, 0)) clears the ring and walks the history store newest first through filter 8
  (FUN_10129090) until more than 49 rows; every printed row reaches the history store, even while window 2 is closed.
  Keyed event messages (0x96 / 0x97) go into both message queues; each queue's writer FUN_10136670 prints its pages to
  its window only (DAT_104e2150 window 1, DAT_104e2154 window 2).
- Window 2's rule (FUN_101626e0) apart from its values: no sync; fill = window 1's +0x5a (held at max while window 1 has
  the Num+ focus); kept also while the chat line is open with open ticks <= 2T; the chat line opening (FUN_101b7f00)
  gives both windows two periods and 40 to slide; no typing shift; each window polls Escape (key function 0x95) itself,
  so one Escape takes a line off both, both blocked by FUN_1015dce0 (window 1's rem4line narration, or the UI hidden);
  every +0x59 setter writes both.
- rem4li2 and splmsg2 wrap and size at window 1's +0x32; splmsg2's close (FUN_10136f50) closes "menu    spoolmsg", not
  itself, so the full log's open leaves splmsg2 up *(inf: the visible effect)*; FUN_10136f00 opens splmsg2 for every
  held line even while window 2 is off.
- Window 2 takes no key, focus (registry flag 0x1) or mouse; Num+ (key function 0x78, FUN_10157e20) cycles window 1 ->
  the buff window -> none. The full log reads window 1's buffer in window 1's frame (16, 48, +0x32 + 14, H - 64). The
  chat line and the event input take window 1's width; with 0xb4 = 2 window 2's bottom 22 px stay uncovered.
- Regions (&DAT_1062193c, &DAT_106643a8, &DAT_10578478, &DAT_1057845c, &DAT_10621940; flags 0x1000, 0x2000, 0x4000,
  0x10000000, 0 at 0x1037629c): FUN_1015f980 maps region 0 to window 2 when 0xb4 != 2 and window 2 is open. Flag-0x1000
  windows sit at y = region.y0 - h - 2, or region.y1 - h while its frame fades or is hidden, at least 16 (FUN_1015f790).
  Also on region 0: the compass (FUN_1021ee20), the party member icons (FUN_10228440, x0 + 200), the party window's
  extras (FUN_102041d0: the pet block FUN_10202960 and a second block FUN_10202a40 *(inf: which actor, FUN_101cc560)* go
  left of the party window when the logs leave room). Not on it: the chat line, the event input, the IME windows, the
  map preview point FUN_101f9a50, the full log.
- Captions at (x0 + tw - 352, y0), 0x80808080, only while visible lines > 0; window 1 tests config 0xb4, not +0x4d.
  Stamps are baked in at print time, before wrapping (FUN_101c8fd0(time, 8 + 8 x (mode != 1))).
- Open: game state 0x40's screen; registry A 0x10; whether rows rebuilt by FUN_10129090 count toward the open ticks.

## Full log: the tab switch (2026-10-28)

Key function 0x11 (Num+, Ctrl / Alt + F) sends message 8
to the open full log (FUN_10138230 case 8): the next tab of the list (English: Window 1, Window 2 only with config
0xb4, Say, Tell, Party, Linkshell, Linkshell 2, Assist E, Assist J, Unity, Shout), wrapping, from its newest row, SE
0002. FUN_101299f0 filters: Window 1 / 2 by the windows' masks, the channels by mode (Party 5 / 13 / 0xd2, Linkshell
6 / 14, Say 1 / 9, Tell 4 / 12, Shout 2 / 10 / 3 / 11, Unity 0xd3 / 0xd4, Linkshell 2 0xd5 / 0xd6, Assist J 0xdb /
0xdc, Assist E 0xdd / 0xde). The strip (FUN_10137b80): the selected tab's sprite advances 64, the others 30. Every
open starts on Window 1. Ours: logwin.rs `full_tabs`, `next_tab`, `tab_shows`, `LogWin::prepare_tab` (a channel tab
keeps its newest 100 rows *(inf: retail ~50 at the switch, up to 100 while open)*). Seen live 2026-10-28.

## charlnk (the full log's menu on a player's line) and acoption (2026-10-28)

- Records (FUN_101273c0): a line's 60-byte record has its mode at +0, flags byte 1 (0x80 GM, 0x40 the "NS" text-only
  kinds and event speakers, 0x20 an assist line whose text holds the rank icon 0xEF 0x2f..0x4c, FUN_100d9b20), kind
  +0x15 low nibble = 1 for modes 1..0xf, 0x87, 0xce, 0xd0, 0xd3..0xd6, 0xdb..0xde with no 0x1f / 0x40 flags (a
  player's line), and the name at +0x18 parsed from the text between codes 7f fc / 7f fb (FUN_101284f0): the speaker,
  a tell's recipient on our tell. Ours: ChatLog `who` (name, flags) for s2c 0x017 kinds 0 / 0x18 / 0x19 / 1 / 3 /
  4 / 5 / 8 / 0x1a / 0x1b / 0x21 / 0x22 / 0x23 and our echoes.
- Full log (FUN_10137c70, each frame): the cursor row's record when its kind is 1 (+0x28); +0x2c / +0x2d = 1 / 1 for
  our modes 1..7, 0xd3, 0xd5, 0xdb, 0xdd; others' 9..0xf, 0xd4, 0xd6, 0xdc, 0xde give +0x2d = 1 and +0x2c only for an
  emote (0xf) naming us. Child 1 (the cursor row's rect) takes keytops3 538 (a 174 x 16 blue band, alpha 85, from menu gauge) when
  +0x26 (a player's row, but not another's line naming us), else windowps 332 (alpha 0: nothing). Ours draws the band
  under the text *(inf: the order)*; seen live on our say row.
- Enter (FUN_10138230 case 5, focused): no player's row -> the buzzer (FUN_10037c50); else charlnk (DAT_105781e4)
  gets the record (+0x14), +0x54 / +0x55 = +0x2c / +0x2d, the text from the cursor row to the line's end (the rows of
  one serial joined, a continuation's first glyph skipped, glyphs 0x2115..0x2143 left out) and opens.
- charlnk (vt 0x10333bb0; layout (384, 48) 112 x 170, windowps 839; rows top to bottom 1 Tell, 4 Request, 5 Cancel
  Request, 9 Copy to Clipboard, 2 Search, 3 Target, 6 Warn Player, 8 Thumbs Up, 7 Mute Player, wrapping):
  - open FUN_101389c0: the name at the top (+0x458, "%s") is ours on our line (+0x54), else the record's; draw
    FUN_10138e60 fits it to 100 px (FUN_101c9d50) at (+4, +6), 0x80808080. Our line: rows 1..8 disabled, 9 on.
    Else all on, 9 off unless +0x55; 6 / 7 / 8 off unless the record has a name and mode 0xdc / 0xde (an incoming
    assist line); then not a mentor (FUN_100e47c0(8) = MentorFlg, 0x0B4 byte 3 bit 1) -> 6 off, and 7 off too unless
    GM rank >= 3 (actor +0x128 bits 11..13 = 0x037 flags0 bits 29..31) or mastery rank >= 6 (+0x40dec, 0x01B @0x66);
    8 and 6 off unless the speaker is ranked (flags 0x20) and we are a mentor or +0x40dea (0x01B @0x64,
    can_thumbs_up_mentor) is 1..3.
  - picks FUN_10138b50 (5, row), only with a name but 9: 1 "/tell Name " into the chat line; 2 a name search in every
    area (FUN_1020a9d0(1, cond, 1, 0, 0, 0)), the full log and charlnk close; 3 "/target Name", 4 / 5
    "/partyrequestcmd add / remove Name" as commands (FUN_10080dc0); 6 / 7 / 8 comyn (FUN_10210e30, default No) 0xe
    0x417 "Issue a warning?" / 0x419 "Add to the Mute list?" / 0x418 "Give a thumbs up?", Yes (LAB_10138f50 / 70 / 90)
    -> c2s 0x0B7 kind 0x25 / 0x26 / 0x24; 9 the text to the clipboard (FUN_1011dee0 -> FUN_10001d20). Only Search
    closes charlnk.
- c2s 0x0B7 (FUN_100e3650): {u8 Kind, u8 0, name (<= 15, a lowercase first letter raised for English), at +0x15 " "
  NUL}, nothing for an empty name. LSB (0x0b7_assist_channel): 0x24 Give Thumbs Up (once a day, not while muted), 0x25
  Issue Warning (mentor), 0x26 / 0x27 Add to / Remove from the Mute list (mentor with mastery rank 6); a refusal is Msg
  std "An error has occurred.".
- acoption (vt 0x1033ba20, layout (384, 48) 112 x 26, one row "Delete" windowps 260 / 810, help 0xe 0x416): the
  search results' Enter on a person (FUN_1020c250) opens it instead of scoption when the results are a mute-list
  search (FUN_1020c440: mode 1, condition flag 0x40, status 0x20000000: /mutelist) and the person has flags1
  0x20000000 (LSB char_flags.muted). Open FUN_1020cc90: Delete disabled with help 0xe 0x41c "You do not have the
  ability to remove someone from the Mute list." unless mentor, GM rank >= 3 or mastery rank >= 6. Enter
  (FUN_1020cd00): comyn 0xe 0x41a "Remove from the Mute list?" (default No); Yes (LAB_1020cd60) -> 0x0B7 kind 0x27, then
  the results' vtable +0x74 (FUN_1020c010) closes scresult / scoption / acoption.
- Ours: client/charlnk.rs, search.rs (`ac`, `option_window`, `option_on`), Confirm::Assist(kind); modern: a click on a
  player's line in the full log opens charlnk as a panel beside it (modern/charlnk.rs; the modern full log has no row
  cursor), the search panel's options follow acoption.
- Live (Lnxcsfix, classic): our assist echo -> only Copy lit; the tell back from ourselves -> rows 1..5 and 9
  lit, 6..8 off; Tell opened "/tell Lnxcsfix "; Search closed the full log, "Only one person found in the entire
  world."; /mutelist with char_flags.muted 1 -> acoption, Delete off with 0xe 0x41c; after !togglegm (GM icon) on,
  Yes sent 0x0B7 0x27 and LSB answered "An error has occurred." (not a mentor), the search windows closed. Modern: the
  click opened the panel. The clipboard is not checked live (an unfocused test window cannot own the Wayland
  selection). Not seen: rows 6..8 lit (needs another player's ranked assist line).
- Also: tskill2 (the craft skills beside synthesis) and mcr1long / mcr2long / mcr1edlo / mcr2edlo are the Japanese
  client's (FUN_101e0e30 opens tskill2 only with DAT_10456a28 +8 = 0, the language; the window-name resolver at all.c
  274990 swaps mcr*pall for mcr*long only with +0xb5 = 0).

## rem4line / rem4li2 and spoolmsg / splmsg2: the log's page overflow and Hold (2026-10-28)

- Corrects the older note under "Event text" (2019 build): rem4line is the event message's window, open (invisible)
  for the whole message; it shows only when lines push the page off a full log.
- Records carry a print mark (+0x12): 1 the open event page (FUN_10136670 prints pages with it; each advance unmarks
  the pages before, FUN_10126a90), 2 a held chat line (FUN_101273c0, config 0x34 bit by mode: 0 say 1/9, 1 shout and
  yell 2/3/10/11, 2 tell 4/12, 3 party 5/13, 4 linkshell 6/14, 5 emote 7/15, 6 0xd2, 7 unity 0xd3/0xd4, 8 linkshell 2
  0xd5/0xd6, 9 assist J 0xdb/0xdc, 10 assist E 0xdd/0xde; our echoes in a held channel are held too). Ours:
  ChatLog `marks`, World `page_from` / `rem_open_at`.
- Show (FUN_10162560 first loop, per printed row after the page printed): the log at its max lines, draw > 0, the row
  min(draw, max) - 1 older than the new one still the page's -> the rem shows: at the log's top-left, the log's width,
  rows x 16 + 4, its rows at (x0 + 4, y0 + 2 + 16 k), the kaipage arrow after its last row while the page waits; the
  page's rows in the log are no longer the page's (the log's arrow, after the page's newest drawn row, goes). It
  stays until the message ends. Ours runs the test per new row of the frame (a frame's rows come together), and shows
  the current page *(inf: retail draws from its list head +0x58, stepped 4 rows by the message handler; the handler's
  double run (below) is not modelled: one page per Enter as ours always did)*.
- Spool: a held line goes into the spool (per window, of the lines it takes) with the log's period (config 0x11 x
  60 ticks); caught (+0x14a = 1) when it scrolls to or past the visible rows of a full log (walk max + 6 rows back,
  lim = vis - shown rows); the reached rows (<= 4) pinned at the log's top-left, newest at the bottom (x0 + 4, y1 - 18 +
  slide - 16 k), the frame eased +8 / -2 px a frame, 8 to slide (-4 a frame), a 20-tick fade; expired entries go, the
  newest 8 kept. Closed at the full log's open and a zone change.
- The log under them (FUN_101626e0): r = max(rem rows, spool rows) <= 4 rows off its top (the text area starts 16 r
  lower); kept open while the rem shows, the spool shows, or a waiting held line is the oldest visible row.
- Live (Lnxcsfix, a fixed 4-line log: 0x0e 1, 0x0f 4, 0x11 30): `!exec player:startEvent(60)` in Southern San
  d'Oria (Daggao's line) with a timer printing 6 system lines 7 s later: the page pinned at the top with its arrow, the
  newest 3 rows under it, gone at the message's end; with Say on Hold (0x34 1): "Bob : held" (printToPlayer type 0) and
  our held say echoes pinned while 5 pushes scrolled, gone after the 30 s period; with both, the rem drawn over the
  spool. Classic UI only: the modern chat has no such limit.
- SE 0015 (FUN_10037f50, "0015") on every Enter or click that advances a waiting page, the last too (FUN_10126880).
- Op 0xb4 sub 5 (FUN_100b0a00 case 5, byte@2: 0 on, 1 off) sets the rems' +0x60: their update (FUN_10136cd0) then
  sends message 5 every frame, each waiting page going on (SE 0015 each) until the message closes (FUN_10136ab0 clears
  it); ours event::State auto_advance. Its one site: Reisenjima (291) event_ffff @0x1f, after a 21600-tick event timer
  (subs 0xa / 0xc / 0xb). Not seen live.
- A 0x97 message's pages (op 0x48) print as mode 0xbe (asm 0x1013669b); 0x96 / 0x97 / 0x98 / 0xbe share colour id 91
  and mask bit 9, so only the record's mode differs.
- The frames' magenta tint (windowps 43, below): never drawn (MODLOG "rem4line / spoolmsg: the magenta plate is never
  drawn").

From the research notes:
- The four windows (layout (16, 298) 366 x 70, one frame element): rem4line / rem4li2 (handlers DAT_105781cc /
  DAT_105781d0, owners window 1 / 2 +0x20, registry A 0x12 / B 0x0405, layer 4), spoolmsg / splmsg2 (DAT_105781d4 /
  DAT_105781d8, owners +0x1c, A 0x11 / B 0x0305, layer 3). The frame's sprite is windowps 43, a 366 x 70 newtex cell
  coloured (128, 65, 128, 169) where the log's windowps 0 is (128, 128, 128, 192): magenta and a little more
  transparent (inf: that the ref sprite's colour reaches the screen; our frame() ignores element refs; check one
  retail screenshot). Neither has A 0x40 (hidden with the UI) nor A 0x100 (closed at zone-out).
- Event message queues (FUN_10126790, DAT_104e2150 / DAT_104e2154): modes 0x96 (ops 0x1d, 0x2b, 0x49, 0xb0; s2c 0x03B,
  which LSB never sends) and 0x97 (op 0x48) are not printed but pushed to both; the push writes page 1 at once and
  opens the rem. Page flags: bit 0 waits for a key, bit 1 timed, 0x4000 drops the rem's rows at the next advance (7f
  32 / 7f 33), 0x8000 has no reader. Page 1's keyed argument is always 0 (no arrow in the rem for page 1). Each Enter
  pages both queues (FUN_10126840). FUN_10127ea0 cancels both (DAT_10488208 = 2; from the event runner, the choice
  window's close and zone-out).
- The unmark serial: FUN_10126a90 unmarks rows from entry +0x10 (record +0xc), the spool from +0x50; neither is ever
  written, so the real range is unknown (the visible result must be that earlier pages lose their mark).
- The rem's message handler FUN_10136bf0 runs FUN_10136c30 twice (asm 0x10136bff / 0x10136c1a; the 2019 build too):
  each moves +0x58 4 rows on when the list holds more than 4 and pages both queues, so one Enter on a keyed page whose
  next page is also keyed shows it and advances again (pages two at a time after page 1; a 5..8-line message ends on
  one Enter); read, not seen. Escape only while cancellable (DAT_10485a70: op 0x2e sets, 0x42 clears): SE 0003, its
  queue cleared, DAT_10488208 = 2.
- Enter / Escape reach the rem through the generic path (FUN_1015dd00 -> FUN_10118260), blocked by placed narration
  (FUN_1015dce0) or the hidden UI; a left click (key function 0x8b released, FUN_10123a70) advances it whenever it is
  focused and the UI shown, placed narration included. While a rem is open DAT_104e1d4c +0x87 = 1: a click over no
  element plays no 0004.
- The log keeps its size (no decay, no Escape shrink) while the rem shows, or while its oldest visible row is an event
  row and such rows are no more than the rem's row count (+0x24); the same for held rows and the spool.
- Spool quirks: splmsg2's close closes spoolmsg (the full log's Enter closes spoolmsg twice and splmsg2 stays, inf);
  splmsg2 wraps at window 1's width with window 2's serials; it collects while window 2 is off and its entries just
  expire. At most 64 entries; the width is window 1's + 14 (frame element +0x22, inf); +0x5c is refreshed only at a
  reach (stale after expiries, inf).

## Chat line: the system IME (2026-11-02, ours)

- Not retail (the English client takes no IME input: the Windower and Ashita IME plugins add it). Ours takes the
  desktop's input method while the chat line is open (both UIs): the frame's platform output carries an IME area at the
  caret (classic: the line's caret in GameUi units over ui_k and pixels per point; modern: chat.rs input's caret rect),
  so egui-winit allows the IME and places its candidate window there; with the line closed there is no area and the IME
  is off, so it never takes game keys.
- Ime::Commit inserts at the caret as typed text does (fep::insert); Ime::Preedit is drawn at the caret, underlined,
  over what follows it; while a preedit is up the line ignores key events (the IME's Enter, Backspace and arrows).
- Seen: with the IME allowed, the desktop's input method sends an empty preedit nearly every frame (egui-winit sets the
  cursor area whenever there are events); harmless.
- Live: a committed 日本語 (script step `ime:`) in both UIs, sent with /echo and printed in the game font and the modern
  one. A real composition (preedit and candidate window from a Japanese input method) not tried.

## Message formatter: loops stop (ours, 2026-11-02)

- FUN_10153310 (30261006_0) follows the jump codes 0x84..=0x8a to `p + 4 + (signed byte)` with no check, so a string
  whose jump goes back to or before itself (`A FA 40 84 FB`) loops for ever there too; only the caller's output
  buffer bounds what it writes.
- msgfmt::format (ours): where the formatter goes next depends only on the position, the compare flags and the
  choice end (`ints` and `strs` never change), so after each backward jump it records that state and stops at the
  first repeat, returning the output so far. A string that ends never repeats a state, so strings format as before.

## The chat line during events (2026-11-03)

- FUN_101ab630 (Space, WM_CHAR) opens the chat line when the game is in the field (*DAT_10444110 == 0x60) and the
  input is idle (FUN_101adc00: +0xf108 == 3), then through the input's +0x40 method (not traced) and FUN_101ad790
  mode 4 (held off by the window manager's +0xae flag); '/' (FUN_101aa930) likewise. Neither tests an event; the
  pad's RB (FUN_1015dce0) is the one an event holds. Ours had every key go to the event while one ran; Space and '/'
  now open the chat line first, and while it types it takes the keys, so its Enter sends the line and the event's
  message stays. Retail's per-command event refusals (group 7 0x43 for a prompt, the 0x80 command flag) still apply.
- Seen live (Lnxcsfix, a signpost's event 115 by !exec, auto-advance off): "hello from a cutscene" sent during the
  message, which stayed until the next Enter.

## LAN voice chat (ours, 2026-11-03)

- Not retail. Hidden by design: no menu row; Ctrl+Alt+Shift+V in the world opens and closes its window (taken in
  `window_event` before egui and the Lua mods see it; a script's synthetic chord reaches the world key loop instead).
  The window and the talking list are Lua window models (client/voicechat.rs), so both UIs draw them as a mod's
  windows (modwin::panel, Window::draw_classic). Settings live in config `voice` and persist; on, the engine starts
  on entering the world and stops when the World goes.
- LAN only: packets go to and are taken from private, loopback and link-local IPv4 addresses only (wire::lan); the
  multicast TTL is 1. No NAT traversal or relays.
- Discovery: every 2 s a hello ("VVC1", kind 1, session u64, name, channel) from the voice socket (an ephemeral port)
  to 239.255.70.88:54390, to 255.255.255.255:54390, to each address typed in (port 54390 unless given) and to every
  known peer (keeps both ways open where the beacons don't reach). The beacon port is bound with SO_REUSEADDR so
  several clients on one computer share it. A peer's address is the hello's source; 7 s without one and it goes; kind 3
  says goodbye.
- Audio: kind 2, a u32 sequence and 480 samples (10 ms of 48 kHz mono 16-bit PCM, 977 bytes), to every peer on the
  same channel (case-insensitive; empty is a channel too). No codec: about 770 kbit/s per talker per listener, fine on
  a LAN. A frame from an unknown session or another address is dropped.
- Microphone: cpal input (any rate, linear to 48 kHz), the gain, then voice activity (opens at the threshold, held
  400 ms, the 30 ms before the first loud frame sent too) or push-to-talk (mouse 4 / 5, right Ctrl / Alt / Shift,
  backquote, Caps Lock; raw winit input, never taken from the game).
- Noise Suppression (2026-11-06, on by default; voice `noise_suppression`): RNNoise (the nnnoiseless crate) on each
  10 ms frame before the gain, then a fade to -25 dB while its voice probability stays under 0.6 (open at once, held
  200 ms, falling over about 150 ms). PipeWire hands over the microphone raw: the user's idle mics read about -40 dB
  at 150% (hiss and the room, jittering 2 dB a frame), enough to open voice activity at -34; Windows' capture reads
  lower. Steady hiss comes out more than 25 dB down; synthetic speech with the same hiss keeps its level (-25.0 to
  -25.2 dB). Test voice::mic::denoise_takes_out_hiss.
- The microphone is open while voice chat is on and not muted, and closes 10 s after a mute (2026-11-04). User
  report: voice on dropped a Bluetooth headset from A2DP to HSP/HFP (low quality, a buzz): WirePlumber's
  bluetooth.autoswitch-to-headset-profile switches when any recording opens, so it is unavoidable on the headset's
  microphone; another Microphone Device avoids it. (Opening it only while someone on the channel was there was tried
  and dropped: the user wants it open at once.)
  Listing the devices opens nothing (cpal's ALSA enumeration reads hints and ctl info only). Seen with pactl: Firefox
  (Roll20) and KDE's microphone test switch the same headset 1 s after they start recording, back 2 s after.
- Microphone Device lists the default host's inputs only, less those that are outputs too (PipeWire lists every sink
  as recordable), monitors and the host's default entry: on the user's PC 4 microphones instead of 40 entries
  from three hosts. A new device reopens the microphone; the engine (and its session) stays. Names lose PipeWire's
  " via USB" and "[Microphone]" parts (unless two would then read the same); the modern Choice row ends a name too
  long for it with an ellipsis (kit::elide) instead of clipping both ends.
- Playback: its cpal output on the game's device (so the game's Sound Off and focus muting don't silence it);
  a jitter buffer per sender (starts at 3 frames or 60 ms, a lost frame is silence or skipped, past 8 frames the oldest
  go); mixed, then linear to the device's rate.
- Test hooks: FFXI_VOICE_MIC (tone, tone:HZ or a 16-bit WAV) replaces the microphone, FFXI_VOICE_REC records what is
  heard; test runs' null audio opens no microphone. The hidden `voice-probe` command is a windowless peer.
- Seen live (Lnxcsfix with a probe on the same computer, both UIs): found in 1.4 s by the beacons, each side's tone
  heard whole (1.00 s bursts, no gaps, about 40 ms late), the talking list, a channel typed in ending the audio both
  ways. Push-to-talk by a real key, a second computer and a real microphone not tried yet.

## Chat: the assist echoes' rank icon (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch7.md item 21): only the Assist channel echoes have
  it. /assistj (FUN_10078be0, "%c%c%s(J) : %s") and /assiste (FUN_10078d80, "(E)") put 0xEF R before our name when
  our mentor rank (G+0x40deb, s2c 0x01B @0x65) and mastery rank (G+0x40dec, @0x66) are both non-zero and MentorFlg
  (s2c 0x0B4 byte 7 bit 1) is on. R = mentor x 10 + mastery + 0x24, or 0x2f outside 0x2f..0x4c. Otherwise the plain
  "%s(J) : %s" is used. Other echoes have no icon.
- Ours: client/textcmd.rs adds it to the two assist echoes. The R formula is now client/mod.rs rank_icon, shared with
  the received 0x017 lines.

## Chat: c2s 0x0B5 / 0x0B6 text size (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch5.md item 2): FUN_100e3400 (0x0B5) and
  FUN_100e3570 (0x0B6) copy min(strlen, 0x96 = 150) bytes. 0x0B5 is 4 × ceil((len + 7) / 4) bytes, so its NUL is
  always inside; 0x0B6 puts the text at @0x15 and is 4 × ceil((len + 0x15) / 4) bytes, so the NUL after the text is
  left out when it would need another word (150 bytes of text give 172).
- Ours already cut at 150 bytes and the chat line at 120 (fep::MAX). 0x0B6 always counted the NUL, one word over
  retail's size when len + 0x15 is a multiple of 4. client/net.rs tell_packet now sizes it as retail; the padding is
  the NUL otherwise.
- LSB's GP_CLI_COMMAND_CHAT_STD takes 6..136 bytes (MODLOG L9110), so a full 150-byte 0x0B5 is dropped there. Only an
  expanded auto-translate line can go over 129 text bytes.

## Chat: received lines cut at a control byte (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch6.md item 20): FUN_1018fc40 walks the formatted
  line by characters (FUN_1018fa80) and stops at the first byte FUN_1018fa20 rates 2 or 3: 0x1E, 0x1F, 0xEF, 0x7F not
  followed by 0xFB / 0xFC, and any other byte below 0x20 except NUL, LF and CR. 0xFD auto-translate blocks are kept
  whole. Every s2c 0x017 kind gets it except the assist kinds 0x22 / 0x23, whose lines carry an icon; those cut only
  the name and the text.
- Ours: dat/font.rs chat_cut does the walk on the raw Shift-JIS bytes. client/net.rs chat_text cuts 0x017's name and
  text before decoding. Because retail cuts the whole formatted line, a cut in the name drops the text too, except
  on 0x22 / 0x23.
- Not done: MODLOG also counts the filtered shout / yell as an icon line that sanitises only the name and the text.
  Which packet and Kind those arrive on is not traced yet, so only the assist kinds 0x22 / 0x23 are treated that way.
- The cut only drops the text where the formatted line holds the name: the system kinds 6 / 7 and the NS kinds print
  the text alone, so a control byte in their unused name cannot reach the line. Kind 0x19 picks its format from the
  name the packet sent, so a name that is only a control byte still formats with it and loses the text.
- Inferred: a 0x7F 0xFB / 0xFC pair is stepped over as two bytes. FUN_1018fa80's length for it was not read.

## Coded chat lines: message source 9 (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch6.md item 16): FUN_100964a0's table entry 9 is
  FUN_10096440 -> FUN_100bd760 (the expander singleton) -> FUN_100c1620: the record cache at +0x858, language slot
  0x22 (en file 55693, the trust lines; 12,201 entries), the id sign-extended. An id outside the table gives nothing
  and the line is dropped.
- Ours dropped source 9. client/event.rs source_text now reads it from the same slot 0x22 table grammar kind 0x88
  uses (BattleText::grammar_line).

## Full log: Window 1 / 2 scroll back through 1000 rows (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch12.md item 77, handler FUN_10138230): the full
  log's 100 rows are a window over the history store, not the history itself.
  - At the older edge, Window 1 / 2 (tabs 0 / 8) load older rows from the store (FUN_1012a650). The store holds 20
    rotating "%d_%d.log" pages of 50 rows.
  - Channel tabs stop at the rows they hold (at most 100).
  - The wheel moves one row per notch (0x16 older, 0x17 newer), the hand stays on its screen row, and SE 0001 plays
    when the view moves.
- Ours already matched the wheel, the keys and the channel tabs' 100 rows. Window 1 / 2 kept 512 rows; they now keep
  1000 (logwin.rs `KEEP` = 20 x 50). A rewrap (resize, edit, route change) refills up to 1000 rows too; it used to
  refill only the ~50 rows retail loads at an open, which dropped the older history.
- Refilling 1000 rows on every edit and every frame of a resize drag was about 20 times the work (2026-11-04). An edit
  (a folded repeat, a condensed battle line) now wraps only its line again (`ChatLog::edited_since`, the last 256
  edits' lines; past that it refills), and a width change refills 50 rows while it changes and the 1000 once it holds
  still. Only a route change refills at once.
- Not modelled: the store's files on disk (ours keeps the rows in memory for the session).

## Invisible and linkshell refusals (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch6.md item 19): +0x128 bit 6 is InvisFlag (LSB
  Flags1 bit 29). It comes from s2c 0x00D / 0x00E u32 @0x20 bit 29, s2c 0x037 u32 @0x2c bit 15, and at zone-in from
  char +0x40db2 bit 1. FUN_1007bf30 (talk, and the target actions that share it, e.g. /returntrust) refuses with
  7031 0xac "You cannot use that command while invisible." after the mount refusal (7 0x4b) and before the range test.
  FUN_100e3400 refuses /l, /l2 and the third shell with 7031 0x25 when that shell isn't equipped, and /p with
  7031 0x24 with no party; the typed line is still echoed.
- Ours already had the talk refusal, the linkshell and party refusals, and 0x037 as the source of our flag.
  /returntrust and /returnfaith now refuse with 7031 0xac too (client/textcmd.rs).
- Not built: the zone-in source. Which 0x00A field fills char +0x40db2 bit 1 is not traced. LSB sends 0x037 right
  after zone-in, so our flag follows within a frame or two.

## /prcmd add while /anon or /away (2026-11-03)

- Checked in Steven's unpacked FFXiMain.dll (sha256 8097dbf8..., 2026-11-03): the own actor's +0x124 bit 22 is
  Away and bit 23 Anonymous (LSB nameflags AWAY 0x4000 / ANON 0x1000). Writers: s2c 0x037 u32 @0x28 bits 7 / 5
  (FUN_1009d0f0, the normal path), 0x00A u32 @0x20 bits 14 / 12 at zone-in (via G+0x40db0 bits 4 / 3), 0x00D mask 4
  @0x20 bits 14 / 12. MODLOG's "0xc6" is message 7 0xc6, not an s2c packet (no 0x0C6 handler is registered).
- /prcmd add (asm 0x1007da8b..0x1007dab7): with either bit set, 7 0xc6 "You were unable to make a request to join."
  and no c2s 0x11C. The name-lookup path (LAB_1007dc00) does not test them. Ours: textcmd::prcmd from
  `World.self_flags` (0x037 @0x28).
- Other readers, not done here: the name colour FUN_1008db40 (bit 23 -> the anon colour DAT_104e1ba4) and the
  name glyph FUN_10097500 (bit 22 -> PC glyph 0x90, the away icon).

## rem4line: which rows lose their mark (2026-11-03)

Checked in Steven's unpacked FFXiMain.dll (sha256 8097dbf8..., 2026-11-03).
- The mark is log row byte +0x12: 1 a row of the open event page (FUN_101273c0, print modes 0x98 / 0xbe), 2 a held
  chat line. FUN_10129290(threshold) zeroes +0x12 on every row whose serial (+0xc) is >= threshold, marks 1 and 2
  alike.
- rem +0x50 is always 0 (written once at 0x101367d3 from a zero-filled header dword), so its users clear every row
  of the owner log (window 1 for rem4line, window 2 for rem4li2), held chat lines included: the close
  (FUN_10136ab0), Escape while DAT_10485a70 == 1 (FUN_10136c30) and a page advance with page flag 0x4000
  (FUN_10136800).
- The ordinary page advance (FUN_10126a90) passes queue entry +0x10, copied from a print header field nothing
  writes (stack garbage, *inf*): its range is undefined. Ours keeps clearing mark 1 from the message's first page.
- Ours: when the message is over, marks 1 and 2 go from every line (was: mark 1 from the message's first line).
  One line store backs both log windows here, so a held line shown only in window 2 loses its mark too (retail:
  only the owner log's rows).
- The page arrow (FUN_10136b40) never shows on page 1; on later pages only with `7f 31` (queue +0x20 bit 0,
  flags 0x8001); a page with more than 4 rows left draws none.

## Chat: every Shift-JIS byte reaches the font as the server sent it (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch12.md item 76) never converts chat. The bytes go
  from the packet to the log to the screen, and each two-byte pair indexes the font through 0x1011c940 (our
  `sjis_index`, which already matched it, unknown rows included: JIS ≥ 0x9320 gives glyph 0xcb, ＝).
- Ours turns text into a String (`decode_sjis`) and back (`encode_sjis`) before drawing. The quotes 0x8167 / 0x8168
  already came back as themselves (glyphs 135 / 136), so the old '?' note was out of date. But 398 pairs did not:
  - NEC row 13 duplicates (0x8790.. came back as 0x81xx);
  - the NEC-selected IBM rows 0xED / 0xEE (came back as 0xFA..0xFC, which draw ＝);
  - 0xEEDC.., which share glyph indices with the usgaiji codes (came back as 0xEF1F..).
  Single bytes Shift-JIS has no character for (0x80, 0xA0, 0xFD..0xFF) became '?'.
- Now `decode_sjis` keeps any pair whose encoding would differ, as private-use U+F0000 + its bytes, and any such
  byte as U+F1000 + the byte (clear of the chat icons at U+F0000..U+F0FFF), and only 0xEF pairs are read as usgaiji. So decode then encode gives the server's bytes back for every byte
  and pair, which is what keeping the bytes end to end does. Test `sjis_bytes_survive`.
- Left as is: text we type is Unicode and still becomes '?' where Shift-JIS has no character (retail's input line is
  Shift-JIS already).

## Auto-translate in the macro and comment fields (ours, 2026-11-02)

- Retail's English path completes phrases on the chat line only (FUN_101b5d10); the macro editor's fields
  (FUN_101c5be0 modes 8 / 9) and the comment editor's lines (mode 9) do hold phrase blocks (FD id FD), which
  macroedit.rs already drew and kept. Ours: fep.rs FieldFep (field_open / field_key / field_put) reuses the chat
  line's query and list keys for any field; macroedit::complete and seacom::complete route a field's keys to it while
  it is open (World::field_fep), put the pick in place of the word before the caret (macro fields: at the caret;
  comment lines: at the end, they have no caret) and refuse a pick past the field's Shift-JIS bytes (8 title, 60 line,
  40 comment) with SE 0004. fep::draw_list draws the list for the retail windows, modern/chat.rs candidates for the
  modern ones.
- The comment lines now count Shift-JIS bytes (a phrase 6) against the 40, Backspace takes a phrase whole, and both
  UIs draw the lines with their phrases written out (fep::plain).

## rem4line / spoolmsg: the magenta plate is never drawn (2026-11-02)

- Closes "Not done: the frames' magenta tint (windowps 43)" under rem4line / spoolmsg (2026-10-28), from the game
  data and the unpacked FFXiMain.dll (30261006_0).
- The layouts: rem1line..rem4line, rem4li2, spoolmsg and splmsg2 are one element each (366 x 16 n + 6 at 16, 298;
  rem's anchor 0, spool's 2), whose window sprite is windowps 39 + n (40..43; rem4line, rem4li2, spoolmsg and splmsg2
  all 43). Each of those sprites is a single newtex cell in (128, 65, 128, 169): the magenta. Every other window
  sprite's first cell is the grey backing (128, 128, 128, 192) but polwindo's (97, 97, 97, 192) and a few invisible
  windows' (1, 1, 1, 0) (insay .. inlink, chdummy, targetlo).
- The window draw (0x10117b02..0x10117c0d): colour ftol(alpha x 128) << 24 | 0x808080, then, unless window +0x34
  (the registry flags) has 0x20, the style frame (0x10234ab0, that colour, nothing from the sprite) and the window
  sprite with its first cell skipped (0x1011fc80, last argument 1). With 0x20 the frame is skipped and the sprite is
  drawn whole.
- Registry (0x103728dc..): rem4line flags 0x12, spoolmsg 0x11 (logwindo 0x93): no 0x20, so these windows get the
  plain frame and their one cell, the magenta plate, is skipped. Retail shows no tint; ours (logwin.rs draw_over,
  gu.frame) already draws them that way, so nothing changes.

## The chat line with a window open, and the Full keyboard's typing (2026-11-10)

Issue lenonk/vana-client#173.

- The chat line's gate is the input object's vtable +0x40 (vtable 0x1032c3e0; FUN_101a7fa0 in 2019, FUN_101b0060 in
  30261006_0): the UI not hidden and no cinema (FUN_101573f0), the window manager not busy (+0xae), game mode 0x60
  and the zone loaded (FUN_10085930: DAT_10472fe0 clear, DAT_1047054b set at the zone-in's end *(inf: "loaded")*);
  or game mode 0x40 / 0. Space (FUN_101ab630, WM_CHAR) also needs mode 0x60 and the input idle (+0xf108 == 3). No
  window is tested: the line opens over the Items window and every other. MODLOG "Input layer"'s "in the field" is
  the game mode, not the absence of windows; the layout mode note's "no layout window up" was ours.
- FUN_101aa930 on a key down, not typing: nothing with Ctrl or Alt held (DIK 0x1d / 0x9d / 0x38 / 0xb8); VK 0xbf
  opens the line (the '/' that follows is typed); else on the Full keyboard (FUN_101afe20: config 0x42 = 0) a key
  FUN_101ac1b0 takes (VK A..Z, 0..9, 0xba..0xbe, 0xc0, 0xdb..0xdf, 0xe2; FUN_10253940: not Compact 2) opens it and its
  character is typed. The numpad's digits are VK 0x60..0x69: not typed. Ours had no such typing at all.
- Ours: Space, '/' and those keys are taken before every window and event (`chat_opens`: not in cinema mode; ours
  leaves Key Assignment's key wait its keys). The keys are matched by the event's physical key (Shift + 1 is still the
  1 key, as a VK is). winit's key location tells the numpad from the main block (egui maps both to one key); a mod's
  keys go by DIK (0x37, 0x47..0x53, 0x9c, 0xb5); a test drive's keys are the main block's. The modern list search
  keeps the letters it takes (ours); the plain-T Timers toggle (ours) is left to the compact keyboards.
- Review fixes: the numpad test is per key press, not per frame. A frame's presses of the keys egui names the same on
  both blocks (digits, '-', '/', '.' / ',', Enter, the numpad's '+') are queued in order with their source and
  matched to the key events by key, so numpad 8's repeat and a letter in one frame no longer type a stray "8" or drop
  the letter. A test drive's or the controller's '-' counts as the numpad's (the menu on every keyboard type), as
  before. Key Assignment's keys are kept in the modern UI too: its key list is `ConfigUi::m_keys`, not on the stack.
- `chat_opens` also tests the zone loaded (ours: World::in_scene, the zone's scene loaded and stood in), so the Full
  keyboard's letters during a zone-in do not open the line. '/' opens it by position as well as by what it types:
  Shift + '/' ('?') opens it as VK 0xBF does (the '?' typed), and a layout with '/' elsewhere (Shift + 7) still opens
  it by its '/' *(ours: retail's VK 0xBF is that layout's other key)*. Its numpad test is the per-press one too.
- Seen live (Lnxcsfix, classic, Full keyboard): with the Items window open, Space, '/' and H each opened the chat line
  ("", "/", "h") over the window, and Escape closed it with the window kept. Not tried live: the numpad's digits on
  the Full keyboard (a drive cannot press them), the modern UI.

## Auto-translate: the Items and Key Items groups, variable blocks (2026-11-11)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 138 ("Auto-translate: the item / key item groups built at run time (the 200-record item cache);
kind 6; the nested FD 06 block"). Addresses are 30261102_0 (MODLOG "Auto-translate: the dictionary" + 0x15d0 here:
FUN_101bb2b0 -> FUN_101bc880, FUN_101bb680 -> FUN_101bcc50, FUN_101bb740 -> FUN_101bcd10, FUN_101bc100 ->
FUN_101bd6d0, FUN_101ac5e0 -> FUN_101adbb0, FUN_101ac990 -> FUN_101adf60).

- The item record cache (DAT_10602620, 200 records of 0x294 bytes; id +0, lock byte +0x1b3, name +0x1b4). A lookup
  through FUN_1015d210(id) answers a held id from the cache (FUN_1015b580), else the record is read from its file
  into the next slot (FUN_1015b5c0: the index DAT_106229cc steps first and skips locked slots, so slot 1 fills first
  and slot 0 last). The name is the record's first string (parser field +0x14c8 = FUN_10258b20(rec, 0)), copied with
  strncpy(.., 0x20) and cut at +0x1d2: 30 bytes. About 35 functions call it (bags, equipment, shops, the auction
  house, /translate, /itemsearch, the phrase resolver itself).
- Not every record read takes a slot. In 30261006_0 the cache is filled only by FUN_10159ff0, called only from
  FUN_1015bc40 (= FUN_1015d210 above). A second path, FUN_1015b9e0, reads a record into a pool of 100 raw record
  buffers (FUN_1015b970 finds a loaded one, FUN_1015baf0 a free one) and never touches the cache. Message text takes
  that path: FUN_100be760's item cases 0x20..0x2a go through FUN_100be6a0 -> FUN_1015b9e0, and the RoE objective
  names through FUN_1015b9e0(id + 0xe000). FUN_100bdc50 .. FUN_100bf790, the event and battle message formatter,
  makes no FUN_1015bc40 call at all. So items named in battle or event messages do not join the Items group.
- Ours: `dat::items::Items` keeps the ring (`Recent`, ids and names only). `Items::item` takes a slot, and
  `Items::touch(id, name)` counts a lookup that `client::items::ItemCache::item` answered. `Items::peek` and
  `Items::noun` read without a slot. `noun` is the message text path (dialog, battle and system lines). `peek` covers
  the GM picker's scan over every id and every read a mod makes: `ItemCache::peek`, `peek_name`, `names::Peek` behind
  `text.plain`, mod window icons. `ItemCache` keeps the insertion that gave an id its slot and skips the lock while
  fewer than 200 insertions have passed (a slot is reused exactly 200 insertions later). Ours counts every
  `ItemCache::item` call, and about 40 retail functions read through the pool instead (some window code among
  them), so the cache's contents can differ from retail's in detail.
- One item reader: `dat::battle::BattleText` no longer holds a second `Items`. Battle and system lines read items,
  objectives and key items from the client's name tables passed in `battle::Ctx::names` (`battle::Tables`).
- An item phrase's text is that cache name: "Bronze Sword", not the log noun "bronze sword" ours showed
  (`NameSource::item_name`). Resolving one takes a cache slot (30261006_0: the resolver FUN_101bc100, case 7, calls
  FUN_1015bc40), so an item seen in chat joins the Items group.
- An item phrase's text is that cache name: "Bronze Sword", not the log noun "bronze sword" ours showed
  (`NameSource::item_name`). Resolving one takes a cache slot, so an item seen in chat joins the Items group.
- FUN_101bcd10 builds both groups again whenever the root category list opens: FUN_101bd060 (the query) calls it
  only with no word and no category, so a typed word completes against the groups as they stood at the last such
  open, and before the first one there are none. The group count D+0x224 goes back to the file's count D+0x228,
  then Key Items (FUN_101bcc50, slot D+0x218) and then Items (FUN_101bc880, slot D+0x214) each take the next slot
  when they have an entry. So the categories are the 42 file groups, Key Items, Items; a group with no entry is not
  listed. (This settles the order MODLOG left inferred.)
  - Items: every cache slot with an id, minus names starting '.' and ids 0x7400..0xfffe (FUN_101bc6d0); entry =
    4-byte id, length, name; the word's key is its text. Header kind 7, title / key group 0xb 0x91 / 0x92.
    FUN_101bc770 writes the block from the id's low 16 bits (a short read of record +0), so a cached id over 0xffff
    (it passes the filter) would name another item; ours does the same. No record over 0xffff exists in the files
    now (ours reads none: a record's id must match).
  - Ours leaves a group out when its title (group 0xb) did not load, so no blank category or empty brackets show.
  - Key Items: the key item table in file order (FUN_10155fb0 count, FUN_10155fc0(i) id, FUN_10155b20(i) name), the
    owned ones (FUN_1022c600 -> FUN_10097e50: bit id & 31 of DAT_10481068[id >> 5], the s2c 0x055 bits), ending at
    the first owned id 0x181..0x183, 0xfe at most. Header kind 0x13, title / key 0x93 / 0x94.
  - Ids never hold a 00 byte: base kind, + 1 for id 0 (FF FF), + 2 when the high byte is 0 (FF lo), + 3 when the
    low byte is 0 (hi FF).
- A category is found by FUN_101bc640: a file group by its group byte, else a built group by its raw kind byte (7 /
  0x13). The list's Enter (FUN_101ae200) treats a candidate as a category when its id's last byte is 0, which the
  00-free ids above never are. Ours tested `kind < 7` as well, which kept the two built categories from opening.
- Resolver FUN_101bd6d0: the kind is folded to 7 (7..0x12) or 0x13 (0x13..) first (checked in Rizin at 0x101bd73f;
  the jump table's cases 0xb / 0xf with slots D+0x220 / D+0x21c are dead). The id comes from the raw kind: 7 / 0xb /
  0xf / 0x13 both bytes, 9 / 0xd / 0x11 / 0x15 the low byte, 0xa / 0xe / 0x12 / 0x16 the high byte, any other kind 0.
  Item id 0 is the Items group's title only while that group stands, else nothing (the line ends); key item id 0
  the Key Items title while that stands, else key item 0's name. Ours gave the titles always and read kinds past
  0x16 as ids.
- Variable blocks (kind 6), FUN_101adbb0: `FD 06 x x x nn <nn bytes> x`, nn + 7 bytes, nn a signed byte (over 0x7f
  the line ends). The nn bytes are a template copied out as they are; each FD in it starts a 6-byte place. For a
  place the function calls itself on the bytes after the variable block (0x101add61: source + consumed): a block
  there is expanded without brackets or colour in the place and used up; a 6-byte block of kind 6 there is read as
  a variable block whose length byte is FD (negative), so it fails. With no block there the place's four id bytes
  go to the resolver, which reads kind 6 (as any kind under 7) as a phrase by its group and id bytes. A following
  block that fails ends the line, and the template's text before it goes too: the call builds its text in a stack
  buffer and copies it out only when it succeeds, and the expander copies nothing of a failed call. A place's id
  that fails adds the resolver's -1 to that buffer's length (the byte before it in this call's text goes; ours
  removes nothing when the text is still empty, where retail's length wraps and the next byte lands outside the
  buffer). The variable block itself gets no brackets. No code in the DLL writes one (no FD / 06 pair among its
  seven 0xFD stores).
- Ours: `font::decode_sjis` keeps a variable block's bytes one char a byte (so `encode_sjis` gives them back),
  `autotrans::Dictionary::expand` / `variable` expand it; `Dictionary::rebuild` / `built` are the two groups, rebuilt
  by `fep`'s query on the root list.
- Not built: the cache's lock byte (transient, during the scans) and FUN_1015b5c0's second argument (a record handed
  in by the caller reuses its slot). The Japanese / French second keys do not apply to these groups (entries of
  kinds 7..0x12 never have one; key item entries are loaded by FUN_101bbcb0 with the name as text and key).
- Tests: `dat::autotrans::tests::built_groups`, `untitled_groups`, `variable_block`, `english_dictionary` (Bronze
  Sword, the group from the cache), `dat::items::tests::record_cache_ring`, `stamps`, `client::items::peek_tests`,
  `dat::battle::tests::items_from_shared_names`. Not checked live.

## Auto-translate: the open questions; the linkshell message editor (2026-11-11)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 139 ("Auto-translate: what window FUN_101ddcb0 is and the s2c 0x0CC chain to FUN_101dd780;
FUN_101bceb0 (config 0xce); what FUN_1022aff0 tests and why ids 0x181..0x183 end the key item scan; the French /
Japanese second key"). Addresses are 30261102_0 (the row's + 0x15d0: FUN_101ddcb0 -> FUN_101df280, FUN_101dd780 ->
FUN_101ded50, FUN_101ba830 -> FUN_101bbe00). Decompiled with Ghidra, the second key loader and the menu hit test
checked in Rizin.

- FUN_101ddcb0 is the draw of "menu    comment" (ours seacom.rs), the holder of seven blocks of three 41-byte lines
  (MODLOG "Set Bazaar"). A line that is not being edited is expanded with the auto-translate brackets
  (FUN_101b8850(.., 1, 0)), then FUN_10191710, then fitted (FUN_101cb820). Ours wrote the phrases without brackets;
  now `fep::braced`.
- FUN_101dd780 is not on the s2c 0x0CC path: it prints a search comment (MODLOG "Search comments on Enter"; its mode
  word {0xcc, 3} is a chat mode, not the packet). The linkshell message of s2c 0x0CC is printed by LAB_10080390
  (MODLOG "Linkshell message").
- FUN_101bceb0 is the Misc. 4 chat filter (MODLOG "Misc. 4: Chat filter setting"), built in spamfilter.rs.
- FUN_1022aff0 (FUN_1022c600) is "key item owned" (item 138). Ids 0x181..0x183 are the maps of the San d'Oria,
  Bastok and Windurst areas, the first three entries of the table's Magical Maps section (file index 0xb0c, straight
  after the Mog Garden header). Every character owns one of them, so the scan (FUN_101bca00 / FUN_101bca80) ends
  there: the Key Items group holds the owned entries of the seven sections before the maps (Temporary, Permanent,
  Abyssea, Voidwatch, Geas Fete, Mounts, Mog Garden) and never a map, a claim slip or an active effect. Ours already
  did this (item 138); nothing changed.
- The second key (FUN_101bbe00, group loader FUN_101bc090 by the group's language byte): Japanese (1) and French (4)
  entries outside the item kinds 7..0x12 carry a second string after the text. When it holds more than its NUL it is
  the word's key (FUN_101bddc0: text, key), the string completion matches and sorts by: the kana reading in Japanese
  (初めまして。 -> ハジメマシテ。; 1,262 of 2,685 entries), the text without accents in French (Félicitations ! ->
  Felicitations !, Pardon. -> Pardon; 550 entries). French adds a second word per such entry keyed by the text itself
  (param 4), so the word count is FUN_101bbd10's; and a second title word keyed by the title inside its brackets
  (text + 2, length - 4) when FUN_101c9e70 (the accent-folding compare, tables DAT_1037e358 / DAT_1037e3a0) finds it
  differs from the completion. English and German (FUN_101bbfa0) have no second string: key = text. The group's
  sorted array is then ordered by the word's compare (vtable slot 0).
- Ours: `Dictionary::parse_lang(data, language byte)` reads any of the four files with these keys (test
  `second_keys`). The client itself is English only, so the French second words, the per-language compares and the
  Japanese / French candidate lists are not built.

The linkshell message editor (found on the way, then corrected: the submenus carry registry flag 0x200000, so their
open puts the caption in state 0x10, it never takes the cursor, case 4 never runs and nothing opens the editor's
mode 3. The caption bullets below are wrong and ours does not do them):
- The comment window's mode 3 edits the linkshell message (blocks 3 / 6). menu_comment_fn (FUN_101e7530) opens it
  (+0x16 = 3, +0x17 = 0x73) from case 4 of the holder's and the pearlsack's submenus (link2 / link3,
  menu_link2_fn / menu_link3_fn). MODLOG "Linkshell menu" called that case dead code because child 4 is the caption.
  It is not: every child of a layout is the same kind of part (FUN_1011ad60, type 1), and the mouse hit test
  FUN_1011a140 takes any type-1 part whose state is not 0x10, in its box moved by the layout's offset (head 0xe /
  0x10: the caption's (0x13, -3)). The hover handler FUN_1015f360 wants the mouse inside the window frame
  (FUN_1011a0a0), so the lower six rows of the caption take the cursor (FUN_1011a240, message 9) and a click there
  is Enter on child 4 (FUN_1015f420, message 5). In link1 / link4 / link13 that only closes the submenu.
- With the cursor on a caption an arrow key does nothing: FUN_1011c6b0 reads the link as a signed byte (movsx at
  0x1011c6f0), so 0xff is -1, and FUN_101196f0 skips the move (`test di, di; jl` at 0x101197a3). The cursor stays
  on the caption and Enter still opens the editor. (Corrected after the post-merge review; the first version moved
  ours to 0xff.)
- While the editor is open link5 stays up under it but takes no mouse (the editor has no children, only the right
  click); ours gates linkshell::pointer on the editor being closed, as the search window's pointer already was.
- Mode 3 (win_comment_v04 / v08): flag 0x1000, line 0 edited, help 0xe 0x32, no title, the lines at x0 + 4 as in
  mode 0. On close, when the lines differ from the last-sent block: all blank sends "" and clears the sent block's
  first line; else the lines that have a first byte are joined by a line feed (FUN_101dec20, DAT_10351e4c = 0A 00)
  and the sent block takes them. Then, with linkshell 1 worn (FUN_100e9870(.., 1)), c2s 0x0E2 with flag 0x40
  (FUN_100eae20), the packet /lsmes set sends. Nothing fills the lines from the server; only the holder's
  constructor clears them.
- Ours: `Store` for block 3 / 6 (`World.ls_edit_msg`), `linkshell::set_message`; a link of 0xff leaves the
  cursor where it is (`linkshell::link_to`); link5 has no wheel, scroll bar or cursor focus while the editor is
  open (`linkshell::has_focus`). Nothing opens mode 3 yet.
- Not built: FUN_10191710 on the drawn lines; the caption taking the mouse cursor in the other windows of the game
  (the hit test is generic; our other pointers skip parts whose links are 0xff); the modern UI has no way to the
  linkshell message editor.
- Tests: `client::seacom::tests::ls_message_text`, `dat::autotrans::tests::second_keys`,
  `client::linkshell::tests::caption_links_stay`, `client::linkshell::tests::editor_takes_focus`. Not checked live.

## In-line colour code 9: what draws it and what uses it (2026-11-15)

<!-- dll-build: 30261102_0 -->

Queue row 151, from the 30261102_0 re-baseline: that build gave in-line colour code 9 (`1e 09`) a colour, and the row
asked which retail text uses it and whether the client draws it. It was an audit. The client already drew it and
nothing changed in the drawing; two tests now hold it. All addresses are build 30261102_0.

**The table.** 0x10336510 holds 17 D3DCOLOR values, one per code `1e 00` .. `1e 10`:

| code | value | | code | value |
|---|---|---|---|---|
| 0, 1 | 0 (the line's colour) | | 6 | 0x60108080 |
| 2 | 0x4040c000 | | 7 | 0x60c09060 |
| 3, 4 | 0x604040a0 | | 8 | 0x80804020 |
| 5 | 0xffa02080 | | 9 | 0x60404040 (was 0 through 30261006_0) |
| | | | 0xa .. 0x10 | 0 |

Code 9 is blue, green and red all 0x40, half of the font's full 0x80: a half-bright grey.

**The one reader.** FUN_101635a0 (code) is the only function that touches the table (one data reference, at
0x101635af; nothing addresses the entry at +0x24 on its own). It takes the code's absolute value, returns the
table entry below 0x11 and FUN_1012b190 (the colour-id table, 0x80808080 when the id is absent) from 0x11. Its only
caller is the log line drawer FUN_10163710 (glyph words, count, line colour, x, y, alpha, cursor flag, window):

- the alpha argument replaces the alpha of every colour the draw uses, 0x80 when it is 0 (FUN_101635c0), so the
  table's own alpha byte (0x60 for code 9) is never drawn;
- a word in -0x1ff ..= -0x100 is `1e xx`: the running colour becomes FUN_101635a0's value, or the line's colour
  when that value is 0;
- a word below -0x1ff is `1f xx`: chat mode xx's colour (FUN_1012b100);
- a word in -0xff ..= -1 (a `7f xx` code) draws nothing and changes nothing.

The words come from FUN_1011e640 (the same conversion is at 0x10129980), which turns the bytes `1e xx` into
-0x100 - xx. FUN_1012b980, the log's line wrapper, starts each wrapped line with the last `1e xx` seen (`1e 01`
at first), so a code 9 run carries over a line break like any other code.

**Ours.** `Font::layout_line` is FUN_10163710's colour rule, `Font::code_colour` the same rule for the runs the
modern UI draws, and the modern chat's `line_job` reads the same 17 entries; all three take the table from the
FFXiMain.dll in use (`dat::tables::code_colours`, signed over codes 0..8 since the re-baseline), keep the draw's
alpha and fall back to the line's colour on 0. `GameUi::wrap_indent` carries the last code over a wrap. So with a
30261102_0 DLL code 9 draws 0x404040 at the line's alpha, and with 30261006_0 it leaves the line's colour, as retail
did in each build.

**What uses it: nothing the client holds.**
- The DLL writes a `1e` code itself in four functions only, through FUN_100be680 (buffer, code): 0x100be060,
  0x100be760, 0x100bf3e0 and 0x100c0500, the message formatters. The codes they pass are 2, 3 and 8 (and
  FUN_100be690 writes `1e 01`, the way back). FUN_100c2bf0 copies a code it is given. None writes 9, and the DLL's
  data has no string with `1e 09` in it.
- The dialog files (1,288 files, text XOR 0x80), counting every `1e xx` pair in their text: codes 1 (6,367), 5
  (6,259), 4 (78), 2 (30) and 7 (30). None uses 9.
- The d_msg files (259) hold no `1e` code from 0 to 0x10.
- A scan of all 53,024 DAT files of the 30261102_0 install for `1e 09` before text, plain and under each text
  coding the client has (XOR 0xff, XOR 0x80, the seven bit rotations), finds only texture and vertex data.

So in this build nothing the client holds puts code 9 on screen. The log draws it for any line whose bytes hold
`1e 09`. s2c 0x017 chat cannot bring one (FUN_10191210 cuts a chat line at its first 0x1e), which leaves other
text the server sends. Whether a retail message carries it, and which, needs a retail capture; the client side is
complete without it.

**Tests.** `dat::tables::tests::found_in_the_installed_build` takes 0 or 0x60404040 for code 9 and 0 for codes
0xa..0x10. `dat::font::tests::colour_code_9` lays out `a 1e09 bc 1e01 d` with the installed font and checks the
glyph colours (the table's colour at the line's alpha, then the line's colour again) and that the codes take no
room.

## Auto-translate in a non-English client; the client language (2026-11-19)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 162 ("Auto-translate in a non-English client: French second words, the second title word, the
per-language word compares, how the resolver finds phrase id N when French doubles the words; German FUN_10191710").
Addresses are 30261102_0. Decompiled with Ghidra; the word builders' `this` pointers, the title words and the quote
gate checked in Rizin.

The client language:
- DAT_10457bd8 +8 (0 ja, 1 en, 2 de, 3 fr). PlayOnline fills it: FUN_100157d0 hands the host &DAT_10457b58 and
  FUN_100157e0 copies the block's +0x28 (DAT_10457b80) to +8, and the block's +0x4c bit 0 (DAT_10457ba4) to +0x18
  bit 7, the flag that makes German and French read the English files and compare as English (FUN_1025cb90,
  FUN_101b67e0, FUN_101bde00). A debug switch (FUN_101d3fe0, flag 4) can name it ("japanese" .. "french") or step it.
- Ours: config.json `language` ("ja" / "en" / "de" / "fr", default "en"), set process-wide once, as the game data
  loads and before the dictionary does (dat::lang; App), so the dictionary, its blocks and the quotes agree. The flag stays clear (ours has no install without the European files). No Settings row.
- The language tables: FUN_1025cb20 picks DAT_1038bbd0 (ja), DAT_1038b610 (en), DAT_1038b450 (de), DAT_1038b7d0 (fr);
  slot 0x18 of each is 55545 / 55665 / 55785 / 56205. tables.rs had the German and French tables' names swapped (the
  index was right); fixed.

The dictionary in the client's language:
- FUN_101b67e0 sets the dictionary's language byte to the files' language + 1 (FUN_101bc590) and FUN_101bcd70 reads
  slot 0x18 of that language, keeping the groups of that byte or of header kind 1 (no file has one). The built Items
  and Key Items groups and their blocks carry the same byte (FUN_101bc880 / FUN_101bcc50 / FUN_101bc770 /
  FUN_101bca80); ours wrote 2 (English) everywhere.
- A category's words (FUN_101bc090): title words first, then the entries'. Entry words: FUN_101bbfa0 (English, German):
  one word keyed by its text. FUN_101bbe00 (Japanese, French): a second string follows each entry outside the item
  kinds 7..0x12; longer than its NUL it is the key (FUN_101bddc0), and French adds a second word keyed by the text
  (FUN_101bdd80), so a French entry with a second string is two words (550 entries). Words go in order (the `this`
  of each call steps by one word, 0x101bbf04 / 0x101bbf4e). An item kind's word keeps its NUL in its length.
- Title words: the title keyed by the completion; in French (FUN_101bbd10, header language 4) a second one keyed by the
  title inside its brackets (text + 2, length - 4, 0x101bc265) when the title from its third byte differs from the
  completion over the completion's length under FUN_101c9e70 with DAT_1037e358 (an ordering table that keeps accented
  letters apart): nine groups ("【Réponses】" / "Reponses" ...). The Items group can have one too; Key Items cannot (the
  pairs path, FUN_101bbcb0).
- `@` texts (FUN_101bbba0): `@A` group 0x14 in Japanese and English, 0x15 in German and French; `@M` is group 0x13
  (ours lacked it; no file uses it); all names in the files' language.
- Compares (FUN_101bde00 for keys, FUN_101bded0 for texts): Japanese _strncmp, English _strnicmp (FUN_10327340),
  German and French FUN_101c9e70 with DAT_1037e3a0 (accents off; FUN_101c9d70 folds A..Z, a..z and the 0x85 letters
  through the table, a signed difference). The word order (vtable slot 0) compares the other key with the word's over
  the word's key length.
- Sorting: each category's entry words (not its titles; not Key Items, which stay in table order) and the merged array
  of every category's words (FUN_101bdaf0: titles in, empty texts and a lone 6-byte block out) are selection-sorted by
  that order. Ours sorted a merged list by Unicode lower case.
- Look-up (FUN_101b84b0 -> FUN_101bd060 / FUN_101bd230 / FUN_101bd430): the typed word has its hiragana turned to
  katakana (FUN_10191360), then a binary search of the merged array (or of a category's sorted words) with the
  compare over the typed length, walked out to the whole run; the run is listed (at most 0x3fb looked at) without
  texts starting with a space and without a text already listed (same length, the text compare). A category the
  finder (FUN_101bc640: file groups by group byte, then built groups by kind) does not know lists "エラー"
  (DAT_1037da7c). An empty category or no match lists the categories' titles.
- The resolver (FUN_101bc410): words[id] in every language but French; in French the scan from words[id] to the first
  word whose id byte is the id (the doubled words push entry N past index N). Every file's entry k has id k, so
  ours' look-up by id gives the same text.

German's quotation marks (FUN_10191710; language 2 and the flag clear): each lone `"` (a one-byte character by
FUN_10191050 / FUN_10190ff0, called with second byte 0) becomes 85 44, the next 85 53, by turns (*inf: German's „ and “; the font's glyphs not checked*); a line of
half the caller's buffer or more is left alone. Callers: the log (FUN_10129090, lines whose mode word's second byte has
no low five bits, 0x800), the chat line (FUN_101b9c30, 0x968), the macro editor's lines not being edited
(win_macro_v10, 0x98), the text field (FUN_101c76b0, 0x41a, 15 windows), the search comment printer (FUN_101ded50,
0x52) and the comment window (win_comment_v10, 0x200).

Ours now:
- dat::lang (client / files), Config.language.
- autotrans: Word (text, key, lengths, id), title_words / entry_words, the compares (strncmp / strnicmp / fold_cmp with
  FOLD_ORDER / FOLD_ACCENTS), select_sort, search, listed, kana; Dictionary::load_lang; the built groups and the merged
  array made again together, and only when the built groups changed (the selection sort takes 20..40 ms; its compare
  reads over the second key's length, so no other sort orders the same); blocks with the dictionary's language byte
  (id_block, phrase_block, the Lua blocks). A Japanese or French group whose last entry ends at the group's end has no
  second string: the entry keeps its text as its key.
- `res.autotranslate` with a group lists all its entries (the word is not used) and an unknown group gives none; the
  game's own list keeps retail's "エラー" row.
- font::german_quotes_str (char_len = FUN_10191050): only the quotes change, no Shift-JIS round trip. Chat lines take
  them as the classic log draws them (retail keeps them in the log; ours keeps the quotes as typed for the mods,
  copying and search), the chat line being typed (in place, nothing done outside German), the comment window (its
  lines and live box), the macro editor (lines, live title and line).
- Tests: `dat::autotrans::tests::{fold_tables, compares, search_finds_the_run, french_words, japanese_words,
  german_places}`, `dat::font::tests::german_quote_marks`.

Not built (new queue row 174): every other language-dependent part of the client (133 reads of DAT_10457bd8 +8: the
message files of each language slot, item / key item / spell names, the "a" / "an" articles, number and date formats,
the faq / help areas, /itemsearch's language byte, ...); while only the dictionary follows `language`, the built Items
and Key Items words take their names from the English name tables. German quotes on the other text fields
(FUN_101c76b0's other callers), on log lines outside push_chat_line, and in the search comment printer (ours has no
equivalent of FUN_101ded50 yet). Not checked live (no German or French account to test with).

Found on the way (new queue row 175): the macro editor draws a line that is not being edited with the auto-translate
brackets (win_macro_v10: FUN_101b8850(.., 0x98, 1, 0), the same call the comment window makes); ours draws it plain
(macroedit::shown). Search with a typed word inside a category (FUN_101bd060 with both) is built in the dictionary,
but the candidate list only asks a category with no word, as before.

Review notes: typed accented letters are not found because ours encodes é as `?` (encode_sjis has no 0x85 row; the
European text encoding is part of row 174); typing the word without accents finds it, as the folded compare does. A
typed word inside the Key Items category is searched over an unsorted list, as retail does (FUN_101bd230 on
FUN_101bc480, which FUN_101bbcb0 leaves in table order). The modern layer draws German's marks as „ and “.
