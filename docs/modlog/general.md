# General

Standing requirements, the FFXiMain baselines and copied tables, open notes.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Requirements from the user (standing)
- A straight clone of the official client in look and feel first; improvements (graphics settings, UI
  overhaul) after. Everything from the decompiled client, not guessed.
- Mouse support better than retail from the start.
- Character creator like the original: models walking, running, sitting, race-specific motions, cutscenes.
- Zone changes fade out, load, fade in.

## Retail FFXiMain 30261006_0 as the baseline; tables found by signature (dat/tables.rs) (2026-10-22)

- The client reads its FFXiMain tables by content now: each has a short hint, unique in both the 2019 base and
  30261006_0, confirmed by an MD5 over the table (or its stable start). Found once per build (keyed by length and
  sampled bytes). Hints and MD5s from lab/current/signatures.py. Every address found matches the hand mapping
  (lab/current/remap.py) in both builds.
- Fixed distances, true in both builds: model key 1 = key 2 - 0x328 (a second copy of key 1 exists further on);
  the seven mode tables are the lowest L at [L+0x400, L, L+0x800, L+0xc00, L+0x1000, L+0x1400, L+0x1800]; the
  eleven filter tables are filter kinds + 0x400 + i * 200 (30261006_0 lists them at file offset 0x343a4);
  count formats at COUNT_FMT - 0x24 k.
- Language slots (FUN_10250e50 -> retail FUN_1025b580, table global DAT_10623ed4 -> DAT_10669464): SE inserted
  slots. 2019 slot s maps to s for s < 0x20, +1 below 0x29, +2 below 0x55, +3 below 0x97, +4 after. From both
  tables' file ids; checked on retail callers (0x3b -> 0x3d, 0x57 -> 0x5a, 0x5a -> 0x5d, 0x5c -> 0x5f).
- Title loby2win draw is retail FUN_10240030 (2019 FUN_10235810). It still formats "- %d" / ",  %d" with the
  year (0x1038869c / 0x10388694) but no longer draws the digit sprites; the art reads "(c) SQUARE ENIX" with no
  year. Button sprites (0x103885a4 / ac) and logos (0x103885b8) are unchanged.

## Tables copied from FFXiMain, ported to 30261006_0 (2026-10-22)

Functions matched across the two decompiles (17,194 pairs), data addresses taken from matched instructions,
tables compared over their full length with pointers resolved (lab/current/tables_port/). The current decompile
needs FixVt.java after analysis (3,478 vtable-only methods, 17,877 functions in all).
- Group 0xb (client messages) gained labels: 2019 id -> current: below 6 same, 6..=39 +2, 40..=123 +4, 124.. +5.
  Groups 1, 7, 8, 9, 0xa, 0xd, 0xe, 0x1b unshifted; 0xc +1 from 0x7a.
- Log window tabs (FUN_10138800, list built by FUN_10138700 in .data 0x1036f940): 11 sprite pairs at 0x10333b4c;
  pairs 7 / 8 are filters 9 / 10 (Assist J / E, inferred from /assistj 9, /assiste 10 in the channel table
  0x10355588), drawn 7 then 8 only in Japanese.
- cfilter 0x10379a28, 55 rows: no mask bit 51 (was 49), no hold bit 11 (was 9), system level r - 51. New rows mask
  bits 49 / 50, hold bits 9 / 10. conf11s 0x10379ef8..: window-mask bits 12 / 13. Font Colors 0x10379b50..: 13
  rows in category 0, new config ids 0xcb / 0xcc. k1assign 0x1037a128 (labels only), k2assign 0x1037a218: 29 rows,
  row 28 = key function 0xb4, config 0x86, default DIK 0x10. fxfilter labels from 153; yes/no text 0x8f.
- Misc. 4 (FUN_1019bdd0): children 4 / 5 / 6 set 0xce = 1 / 2 / 0, 1 and 2 kept only while FUN_101bced0() > 0:
  the chat word filter's lists loaded (FUN_101bd820: prohibited.txt / allowed.txt), not a gamepad count (corrected
  2026-11-03). configwi row 13 and lobycwin child 13 start the external gamepad config tool (FUN_101bcb60, see
  "Gamepad"): not done; ours sets the pad in Settings and config.json.
- Title music: SEQUENCE 0x10351718 adds (34, 7740, 108); FUN_102455a0 adds (bit 0, entry 6); TITLE_MODE 0x1033cc48
  8 entries. FUN_100377a0: newest = pick 5, random = timeGetTime % 6. lobycwin child 12 = track 7.
- Chat: /assistj /aj /assiste /ae (list 0x1037ade8), 0x0B5 kinds 0x22 / 0x23 (FUN_10078be0 / FUN_10078d80; the name
  to handler link inferred from the handler table 0x10356e34 order).
- PC model slot ranges (pointers 0x1035f378, FUN_100d2f60): 48-byte records, 6 ranges; armour gained 64 models, main
  / sub a 300-model range. Item ranges (0x10372150): new 0x7800..0x7c00, General reader, files 55555 / 55675.
- Key functions: 0xbb (callbacks 0x1036db18); 0xb7..0xba test a second pad word (inferred: gamepad).
- Config ids (FUN_10195460): 202; new 0xcb..0xce; defaults changed for 0x0f, 0x13, 0x33 (0x1800), 0x47, 0x86, 0x8b,
  0x8c, 0x8f, 0xb7, 0xc0, 0xc2, 0xc3; 0xaf max 8; 0xab default computed from the desktop size (inferred; kept 0).
- Unchanged: motion, effect, audio (atrac3, mixer), dancer, inventory, map, HUD, weather, title buttons and logos,
  message group -> slot table (0x10371da8), name vtables, language tables.
- The updater now patches code files too; the start-up check also compares code files against the stamped
  manifest, so installs patched data-only get the current FFXiMain. (Changed 2026-11-03: only FFXiMain.dll, kept in
  the data dir; see "Updates: signed releases, pre-release order, manifest paths".)

## Fix the build after the event-op merges (2026-11-02)

- The conflict fixes made while merging #43 to #50 kept both sides of each conflict in `event_vm.rs`, `client/event.rs`
  and `dat/event_ops.rs`, so master stopped compiling: an unclosed `game_time` in the test host, tests spliced into
  each other, a half-kept 0x78 arm still reading the removed `State.time`, the old 0x5f sub 2 arm left open, and
  duplicate op table rows for 0x5f, 0x95..0x98, 0xc1 and 0xc2.
- Rebuilt from the feature branches merged in the same order: every test from each PR is back as its function,
  0x78 both restores the server weather held by op 0x77 and resets op 0xae's blend, and each op row keeps its newest
  description. No behaviour beyond what the PRs added.

## Retail FFXiMain 30261102_0 as the baseline; what changed from 30261006_0 (2026-11-10)

The November 2026 retail update replaced FFXiMain.dll. Addresses below are 30261102_0, with the 30261006_0 address
in brackets where the function existed. Both builds were unpacked, analysed in Ghidra (functions reached only through
pointers and unreferenced code defined as functions too) and compared function by function: blanked instruction bytes
for every function, every address checked through an old -> new map, tables and data compared byte for byte.

- Size of the change: 23,632 functions in .text before, 23,679 after. 23,379 are identical; 231 differ only in constants
  (a struct grew, below); 14 pairs were flagged as changed, of which 8 are real (the rest: the same code compiled in
  another order, offsets moved only, or table bytes decoded as code); 51 are new (45 functions and six decode
  fragments), 4 gone (one thunk, three decode fragments). .text grew by 0x1600 bytes, .rdata and .data start 0x1000
  higher. 45 identical `sub ecx, 0x30; jmp f` thunks were placed in another order by the linker (their vtable slots
  follow them: no change).
- The session object (DAT_104e0f48 [DAT_104dfd98]) grew by 0xb0 bytes at +0x2d67c: everything after moved up, which is
  all that changed in 223 functions (flag byte +0x40db5 is now +0x40e65; the object is 0x44c64 bytes, cleared as 0x11319
  dwords in FUN_100f9a80 [FUN_100f9940]). FUN_10004060..FUN_10004452 hold three copies on the stack (+0x210).
- New s2c 0x08F: FUN_100fa1a0's table set-up FUN_100e4340 registers FUN_100e5290 after 0x08C..0x08E. The handler copies
  0x2b dwords from packet +4 to session +0x2d67c, calls the callback at session +0x2d728 when one is set, and sets bit 5
  of session +0x40e65 ("received"). FUN_100e4340, FUN_100e4420 [FUN_100e43f0] and FUN_100e44e0 [FUN_100e4490] clear the
  block, the callback and the bit with the 0x08C..0x08E state.
- New c2s 0x0C5 (FUN_100e5200, 0x10 bytes: +4 u8 set, +5 ten slot bytes) and c2s 0x0C6 (FUN_100e5260, 4 bytes, no
  payload: asks for the 0x08F data; sent by fe_equip's open when the bit is clear).
- Three new menus, rows added to the menu table (the inserted bytes start at 0x1037557b): "menu    fe_main " (object
  DAT_105795f4, 0x14 bytes, vtable 0x10335680), "menu    fe_equip" (DAT_104e2d20, 100 bytes, vtable 0x10333fe8, built by
  FUN_101170f0) and "menu    fe_inven" (DAT_104e2d24, 0x60 bytes, vtable 0x10334058, built by FUN_10117c30). The window
  set-up FUN_10147740 [FUN_10146340] creates them and FUN_10148100 [FUN_10146c60] deletes them. New code: 0x101170f0 to
  0x1011842d (37 functions; the shared one-instruction stubs FUN_101171b0.. moved in between them), FUN_1014caa0,
  FUN_1014cb40, FUN_1014cb50, and a deleting destructor FUN_101480d0 for the class at vtable 0x10335638.
  - fe_main: vtable +4 FUN_1014caa0 (run at open, as read) disables children 1..8, then at main level above 0x62
    (DAT_104867f1) enables child 1 with key item 0xd21 and children 2..7 with key item 0xd2f (FUN_10097e80). Vtable +8
    FUN_1014cb40 loads the menu, +0x18 FUN_1014cb50 takes its events: event 5 on child 1 opens "menu    fp_cat  ",
    children 2..7 call FUN_10117360(0..5), which stores the set in fe_equip +0x58 and opens fe_inven and fe_equip.
  - fe_equip reads the 0x08F block through FUN_10117af0 (session +0x2d67c once received): six sets of ten slot bytes at
    block +0x2a + set x 0x14 (FUN_10117b70 builds the 0x0C5 packet from them); FUN_10117580 fills ten list rows of 0x54
    bytes (cell kinds 0xe and 0x19, item id = slot value + 0x72f0); FUN_10117750 is its key handler (events 3 / 4 step
    the set mod 6, 5 picks a slot and hands over to fe_inven, 6 backs out).
- statcom2's frame FUN_1014a0b0 [FUN_10148be0]: child 0xd is enabled (FUN_10119ff0(0xb, 0xd)) at main level above 0x62
  with key item 0xd21 or, new, key item 0xd2f.
- List cells: FUN_101f60f0 [FUN_101f4b20] accepts kinds up to 0x4d (was 0x4c), and the draw FUN_101f6180 [FUN_101f4bb0]
  has a 78th case (jump table 0x101f7b98, case at 0x101f7b57): FUN_1015d340(u16 value, x, y + 2, 0.5, 0, the cell's
  colour, 0).
- In-line colour code 9 (`1e 09`) is 0x60404040 (table 0x10336510 [0x103353c8] + 0x24; was 0 = the line's colour). The
  client reads this table from the DLL; its signature covered all 17 entries and missed the new build, so chat colours
  fell back to none there. It is signed over codes 0..8 now.
- Mog House layout, Move keys FUN_101cf930 [FUN_101ce360]: the 0x8d / 0x8e steps of +0x20 (0..3) are skipped while
  FUN_101d01b0 is set (bit 0 of the byte at *(this + 0xf0)); the re-centring after a step (FUN_101cf520, FUN_101cf360,
  FUN_101ce720) now runs before the FUN_101d01d0 test, not inside its failed branch.
- No behaviour change, checked in the decompile: FUN_100d7240 and FUN_10169520 [FUN_10167f50] (same code, other
  instruction order); FUN_100ec2d0 [FUN_100ec190] and FUN_100f9ce0 [FUN_100f9ba0] (offsets moved by 0xb0 only);
  FUN_1012da60 [FUN_1012c660] and FUN_1020a170 [FUN_10208b60] (two side-effect-free getters called in the other order
  before being added).
- Data: every other initialised byte of .rdata / .data is equal once moved, pointers included, except the build date
  strings and the PE timestamp. All 29 table signatures of `dat/tables.rs` are found in both builds.
- Ours: nothing of the 0x08F / 0x0C5 / 0x0C6 feature is built (LSB has stubs for the three packets).

## TODO later: stale effect handles and the inferred notes (2026-11-15)

- User, after the Ru'Avitau cutscene showed bugs the opcode audit missed: mark these for later.
- Stale handles in fx: elements and instances are referred to by slot index with no generation check
  (`parent_elem`, `driven` and the like), so a reused slot hands a dead owner's role to another effect (the violet
  stars, "Effects: a burst's parent belongs to one update"). Add a generation check to every such handle.
- The `*(inf)*` notes in this file (683 of them): each is a guess that may steer code. Check each against the
  decompile, subsystem by subsystem, and fix or confirm it (the event-area sub-area rule was one, and wrong: "Ro'Maeve's
  spring in an event area: the sub-area trigger").
