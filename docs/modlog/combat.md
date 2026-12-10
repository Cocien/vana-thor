# Combat, jobs and trusts

Battle messages and actions, the action and magic menus, skillchains, engaged state, status effects.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Combat: battle messages, 0x028 actions, combat motions, the action menu (dat/battle.rs, dat/sched.rs, net/action.rs, client/combat.rs, combat-shot)

Ghidra copy for this work: ~/ffxi/lab/combat/proj (mk.sh / q.sh beside it). Handlers registered at 0x10092e00:
0x028 FUN_1009caa0, 0x029 FUN_1009cf70, 0x02D FUN_1009d1b0 (all `LAB_`s in the original dump).

### Battle message text ("msg basic")
- 0x029 / 0x02D text = FUN_10094d20(5, MessageNum). FUN_10094d20(kind, id) calls table 0x10322430[kind]: 1 DAT_10476f00,
  2 DAT_10475450, 3 DAT_10475454, 4 DAT_1047545c, 5 DAT_10475460, 6 DAT_10475468, 7 DAT_10475474, 8 zone dialogue.
  FUN_10093c80 fills them from language slots (FUN_10250e50): kind 2 = slot 0x60, 3 = 0x61, 4 = 0x62, 5 = 0x63, 6 = 0x65,
  7 = 0x66. English files: 0x60 7021 (combat skill names), 0x61 7023, 0x63 **7027** (ROM/27/72.DAT), 0x66 7035.
  Same format as the zone dialogue DAT (FUN_10094aa0). 7027 has 1024 entries (10-bit ids).
- Ids are **not shifted**: LSB `MsgBasic` ids match the installed text through 777 (checked 1, 6, 8, 9, 15, 264, 282,
  718, 777 and the comments of ~40 more). 240 entries are blank (`7f 31 00 07`), among them every Master Level
  message from 809 (809..828): the install predates them; those lines print nothing.
- Packet fields (offsets with the 4-byte header): 0x029 @4 caster id, @8 target id, @0xc Data, @0x10 Data2, @0x14/@0x16
  ActIndex caster/target, @0x18 message, @0x1a type. 0x02D @4/@8 ids, @0xc/@0xe indices, @0x10/@0x14 data, @0x18 message.
  Data / Data2 become work[0] / work[1] (DAT_10474618, copied to message +0xc50 by FUN_100c0e70); caster / target
  index go to message +0xbfe / +0xc00.
- Expander codes used by battle messages (FUN_100bf790, English FUN_100bc8a0):
  `01 len 10` caster name, `01 len 11` target name, `01 len 13 a` status name of work[a] (FUN_1021d5f0),
  `01 len 20..28` items (form k%3 name / article / plural, source k/3 index / num / work; grammar argument
  FUN_100bbd20); `12 n` work[n] "%d"; `10 n` spell name of work[n] (slot 0x5a = 55702); `16 n` work[n] < 0x100:
  ability (slot 0x5c = 55701), else kind 7 entry work[n] - 0x100; `05 n` kind-2 name; `7f 8f n` ability work[n] + 0x200;
  `7f 84 n` kind-3 names (n * 0x20 + bit) of the set bits of work[4], space separated; `14 n` h:mm:ss; `1f xx` sets the
  message mode (level up uses 0x79).
  `7f 88 n [The /]` article of actor n (0 caster, 1 target): PC (id < 0x01000000) picks alternative 99 = none;
  NPC picks 1 when FUN_10089300(index) (no article) else 0; an absent entity picks 0. `7f 87 n [hits/hit]`: 1 when
  FUN_10089350(index) (plural). `7f 86 n [/s]`: 1 when work[n] != 1.
- Name flags: DAT_1046ad78[ActIndex] bit 2 / bit 3, set by the 0x00D (0x10098ea6) and 0x00E (0x1009ab3b) handlers from
  u32 @0x24 bits 29 / 30 (LSB flags2 NamedFlag / SingleFlag; mob name_prefix bits 0x20 / 0x40, "Ding Bats").
- d_msg name files come in two layouts: indexed (table size @0x1c) and fixed records (table size 0, record size @0x20,
  count @0x28: 55701 abilities 0x50 bytes, 55702 spells 0x8c). The XOR-0xFF flag is byte @0x0a (1 in 55651 / 55725,
  0 in the plain 55701 / 55702); dat/msg.rs read it from @0x2c before. Status names: 55725 (1024 entries "KO",
  "weakness", "sleep"...); its language slot was not found (inferred from content).

### Chat mode and colour
- FUN_1009cda0(caster index, target index, message) returns a mode byte from one of seven 1024-byte tables in .data:
  target is us 0x1034d360, caster is us 0x1034cf60, caster in party 0x1034d760, target in party 0x1034db60, caster in
  alliance 0x1034df60, target in alliance 0x1034e360, otherwise (or caster / target missing) 0x1034e760; checked in that
  order. 0xC8 = not shown. "hits" (1): ours 0x14, on us 0x1c, others 0x28.
- Line colour (log record setup ~0x101237f0): FUN_10126010(mode) finds {u16 mode, u8 colour id, u8 group} in the
  zero-terminated table 0x10362b50; FUN_10126040(id) finds {u32 id, u32 colour} in 0x103629c0, 0x80808080 if absent.
  Colour bytes are B, G, R, A at 0x80 = 1.0 (the font's MODULATE2X): on us 0x5d = (2c 30 a0 70) red, system 0x68 =
  (10 80 80 60) yellow, our hits 0x63 = (80 80 c0 58). The chat filter test (FUN_100abf20 -> FUN_100ac450) and the
  blacklist (FUN_100a00a0) are not modelled. These .data tables are raw in the installed (packed) DLL too.

### 0x028 action packet
- Client reader FUN_10185a20: bit stream LSB first from packet byte 5 (FUN_10185dd0 at +4, FUN_10185530 skips WorkSize),
  FUN_10185550(n). Header 32 actor, 6 target count, 4 res_sum, 4 category, 32 cmd_arg, 32 info; per target (at most
  0x40) 32 id, 4 result count; per result (at most 8) 3 miss, 2 kind, 12 animation, 5 info, 5 scale, 17 value,
  10 message, 31 bit, 1 + (6 kind, 4 info, 17 value, 10 message) proc, 1 + (6, 4, 14, 10) react. Identical to LSB's
  GP_SERV_COMMAND_BATTLE2::pack (packBitsBE is LSB-first despite its name); round trip in net/action.rs tests.
- FUN_10186150 / FUN_101861b0 keep 0x34-byte records: one target -> one record per result; several targets -> each
  target's first result only. Record +0xe animation, +0x14 value, +0x18 message, +0x1c bit, +0x24 proc value,
  +0x28 proc message, +0x2e react value, +0x30 react message.
- FUN_1009c730(action, record, which 0/1/2) prints main / additional effect / reaction messages with work =
  [cmd_arg, value, proc value, react value, bit] and the same caster / target relation.
- Category dispatch (FUN_1009caa0): 1, 2 -> actor vtable +0x2b4; 3..6, 0xb, 0xd..0xf -> +0x2c0; 7..10, 0xc ->
  +0x298(cmd_arg). For PCs (vtable 0x10324320) +0x2b4 = FUN_100ccff0 -> +0x298 = FUN_100cce00: runs the type-7
  scheduler named by cmd_arg (melee "atk0") from the actor's files (FUN_100cc440), else globally (FUN_10071510).
- Effects are not shown yet. They load in FUN_100a78c0 (+0x2c0): file = FUN_100a7380(category) + animation id:
  3/14/15 0xd48, 4/8 0xaf0, 5/9 0x1330 (0xdca5 above 99), 6/10 0x113c, 7/11 0xf3c (0xc1ef from 0x200, 0xe739 from
  0x600, 0x14b07 from 0x800), 13 0xc0ef; FUN_10072130 loads it, LAB_100a7640 runs it. Skeleton actors with
  category 3/14/15 go through FUN_100d0570(animation, 0/1/2) instead.

### Combat schedulers and motions
- Type-7 scheduler: op stream at u32 @16, length in ticks u32 @0x1c; ops {u8 op, u8 length/4, u16, u16 wait @4};
  the next op runs after this op's wait (cumulative waits add up to the header length: ati0 24+12+44 = 80).
- Model 0 (file 1300, orc) "atk0": op 03 "hwat" (DAT 0: three op 0x75 = weapon draw schedulers "!w01".., FUN_100d3cc0),
  op 57 "vatk" (op 0x3d..0x3e random voice "atk1".."atk4", op 0x0a = SeSep sound), op 0x24 (FUN_100d4600: pick the
  swing scheduler), op 0x32.
- FUN_100d46f0 picks the swing: 4cc pattern byte 0 'a' (b/c/d by FUN_10185ea0 for multi-hit), byte 1 "t123t123"[flags],
  default 't', byte 2 'i' (monsters) or 'f'/'r'/'b'/'l' (actors with +0xf8 set, PC type), byte 3 any; random among
  the matches (FUN_100cc740 counts them), avoiding a repeat. Orc: ati0 / ati1 / ati2.
- ati0: op 05 "at0?" (motion; '?' = all regions; u16 @6 = 80 ticks, f32 @0x10 speed 1.0), op 03 "aloc" wait 24, op 0a
  "skaz" wait 12, op 03 "dada" wait 44: the hit (DAT 0 "dada": atpr, crtl, op 2b = FUN_101857f0 flushes the action,
  dam0) runs at tick 36. ati1 hits at 56 (106 long), ati2 at 50 (80). at00 is 31 frames at speed 0.75 = 83 ticks.
- Damage reaction FUN_100cbd20 (scheduler op 0x25): "dfi?" (front) / "dbi?" (back) when +0xf8 is clear, "dfm?" /
  "dbm?" when set; guard FUN_100cbe30 "gdi?" / "gdm?"; speed param x 1.0/2.0/.. by hit level; played by FUN_100cb8e0.
- "dead": op 05 "ded?" (u16 @6 0x6f), op 03 "vded" wait 60, op 78 wait 51, op 05 "cor0" at tick 111 (corpse loop).
- 0x038 (GP_SERV_COMMAND_SCHEDULOR @4 caster, @8 target, @0xc 4cc, @0x10 / @0x12 indices) "kesu" before LSB's despawn
  (3 s later, CDespawnState): DAT 0 "kesu" op 29 fades the actor over 90 ticks to colour 0x808080 alpha 0.
- PCs: the race skeleton files (Hume M 7072..7076) and weapon part files (sounds "skaz" "sinr" only) hold no
  "atf?" / "btl" schedulers or motions. Where PC battle motions load from is **not traced**.

### Action menu and engaging
- PC action menu (opened with the confirm key; the PS2 "battlemo"/"attackmo" menus are not referenced by the PC
  client): FUN_10127790 picks a layout from 0x10363648 (8 x 13 bytes, 0x1c ends): engaged (+0x16c == 1) 6, a target
  that FUN_101c26a0 accepts (attackable) 2 * 2 = 4, another target 1 * 2 = 2, none 0 (+1 for chocobo statuses).
  FUN_101275b0 filters each command with FUN_10127230. Windows "menu    actionm1".."actiom10" (0x103636b0) by row count.
- Commands 1..0x1b (0x103634f8 + 12 * c: u16 sprite, u8 library, help id in group 0xe): 1 Attack (keytops3 0x10, help
  31 "Start auto-attack."), 2 Call for help, 3 Disengage (0x16, 32), 4 Chat (1, 22) / 5 Tell, 7 Abilities (4), 8 Magic
  (7), 9 Items (0xa), 0xa Examine / 0xb Check (0x13, 29 / 30), 0xc Treasure, 0xd Fish, 0x12 Switch target (6, 37),
  0x13 Trade, 0x19 Trust (0x1f9, 718). Library 1 (commands 6, 0x10, 0x11, 0x13, 0x14, 0x1a, 0x1b) is not traced.
  combat-shot renders layout 4 as Attack, Magic, Abilities, Trust, Items, Check and layout 6 as Switch Target, Magic,
  Abilities, Trust, Items, Disengage, Check: the decode matches the help texts.
- Row draw FUN_101276a0: highlighted label tinted 0x80805020, others 0x80808080. Row rects (21, 5 + 16 n) 88x16 are
  taken from the PS2 battlemo layout (inferred; actionmN is 8 + 16 n high, consistent).
- "/attack" is key function 0x3b (FUN_101a6110 binds it to the text "/attack"); its handler FUN_10079490 sends 0x01A
  action 2 on the target, 0x0f (change target) when engaged on another target, 4 (disengage) when engaged.
  0x01A layout as in the event entry (FUN_10077120). LSB answers an invalid target with 0x029 446 "You cannot attack
  that target." (mode set by `1f 8d`). Check = c2s 0x0DD {UniqueNo, u32 ActIndex, u8 kind 0}.

### Client (verified with unit tests and offscreen renders; live only partly)
- dat/battle.rs: BattleText (7027 + names + mode / colour tables from FFXiMain), expander; tests expand real messages
  ("Tuxedo hits the Wild Rabbit for 5 points of damage.", "Ding Bats hit Tuxedo ...", "Tuxedo casts Cure." /
  "Tuxedo recovers 12 HP.") and check modes and colours.
- net/action.rs: reader plus LSB's packer; client/combat.rs test replays LSB-built 0x029 / 0x02D / 0x028 sub-packets
  through the client parsers into chat lines and colours. `vana-client combat-shot --out P [--layout 4|6]` renders
  the same replay in the log window with the target window and the action menu.
- Motions (client/combat.rs): melee plays the chosen ati?/atf? scheduler's op-05 motion once and prints the results and
  starts the target's dfi/dbi (or gdi) reaction at the "dada" tick; other categories print at once. Inferred: front /
  back from the attacker's side of the target; the reaction pose (dfi0 has 2 keys) is held 24 ticks. Death (status
  2/3) plays "ded" for the dead scheduler's length, then the existing "cor" loop. "kesu" hides the actor after 90 ticks
  (no fade). npc-shot --model 0 --anim at0 / dfi / ded shows the poses.
- Live (Tuxedo, N. San d'Oria 231): Enter opens the action menu (layout 0: Chat, Magic, Abilities, Trust, Items),
  /attack with no target prints "[no target]" and sends nothing (as FUN_10079490), clean logout. Tuxedo spawns in a
  walled 3-unit pocket at (-59.2, 50.4) and cannot walk out; no NPC within Tab range (30), so no live 0x028 / 0x029.
- Not done: effect files, PC battle stance / swing motions, multi-hit "b/c/d" swing schedulers, party / alliance
  relations, the chat filters, the target cursor for Switch target, the kesu fade itself.

## Combat motions: swing holds, reactions, the kill, lock camera height (2026-10-23)

From the combat spec (scratchpad combatmo/SPEC.md).
- Every swing scheduler holds both actors from swing start: op 0x59 on the attacker (u16 @6, about hit + 30: no hit
  reactions, server status changes wait) and op 0x20 on the target (until hit + 4). Status changes (0x00E / 0x037)
  apply to the applied status (+0x170) only when the hold ends; death, target drop and the sheath read it. So the
  mob falls at hit + 4 and the target / lock drop then; our disengage waits for the swing to finish, then out N runs.
- Reactions (FUN_100cbd20 / FUN_100cbe30): a hit reacts only at hit distortion (result scale & 3) above 0; a miss
  plays nothing; guard / block gdi, parry pyi; none while dead / riding or in the reactor's op 0x59 window.
  Retail mixes them as overlays in regions 5 / 6 at 25 / 50 / 100 % by the level (2 cycles, 24-tick fade); ours still
  plays a full-body one-shot (not done: the overlay layer).
- A newly started scheduler motion wins over a running one-shot (ours restarted the swing from frame 0 when out N
  started mid-swing: the "double" last swing, and the sheath hidden behind it).
- Locked camera (FUN_1001ee60): the target height is a snapshot at lock-on of the actor's look point (+0x8a8: init op
  0xad's, else point 7), x0.8 for a Tarutaru player *(wrong, corrected in "Camera audit against retail",
  2026-11-04)*; the player's attach point 13, posed, every frame. We read bone 5
  / bone 13 every frame (bats bobbed the camera).
- Not done: multi-hit rounds replay the swing per hit; the weapon attach switch on sheathing.

## Magic and ability menus, the target prompt (2026-10-23)

From scratchpad magicmenu/SPEC.md and icons/SPEC.md; client/magic.rs, target.rs (Sub), textcmd.rs (`<st>`).
- Windows: mgcmenu (main menu child 3: 8 categories, list mode, Trust row 8), magselec (cast mode, no Trust), abimenu
  (child 5), abiselec (action menu Abilities), "menu    magic" / "menu    ability" (12 rows at children 1..12, icon at
  the child, name at + 18; colours 0x80808080 / 0x80404040 refused / 0x80803040 cursor row), subwindo (magic "MP
  Cost" 9 0xe6 / "Next" 9 0xe7 "%d:%02d" right-aligned at +0x69). Openers: action menu 8 Magic (all but Trust, cast
  mode), 0x19 Trust (type 8), 7 Abilities (abiselec); Ctrl / Alt + M (list mode, no Trust), J / W / B (job abilities,
  weapon skills, pet commands). Empty: 9 0x4a "No spells learned." / 0x4b "No spells available.". Help bar: the row's
  description (55734 spells / 55733 abilities), title 0xd 76 "Magic List" / 68 "Abilities".
- Rows: known spells (0x0AA) / abilities (0x0AC, bit = table index) in id order (retail's order with no mix.dat /
  aix.dat; not read yet). Cast mode (FUN_1022c3a0) needs 0x119 seen (DAT_10485824 bit 0), FUN_1022b7d0, SCH / GEO main
  for record +0x44 bits 8 / 0x20; blue magic left out (needs s2c 0x044's set spells, not read).
- Icons (FUN_10220d40 -> FUN_10220cf0 table DAT_10666e88): kind 5 "menu    magiconw" (file 39551), kind 6 "menu
  magico2w" (file 39560, loaded by FUN_10010080). HD (config 0x99 bit 2 clear, the default) and the HD value
  (spell +0x42, ability +4) not 0xffff: kind 6 (value - 1000) from 1000, else kind 5 (value); otherwise kind 5 (spell
  +0x40, ability +3). 16x16 units, drawn 0x80808080, never greyed.
- Enter (FUN_1022c7a0): FUN_1022cf30's line (fishing 0x4d, mounted 0x4b, healing 0x51, sitting 0xa0, zone flag 0x100
  0x44, recast 0x59 / trusts 0xbf, 0x119 missing or job / level 0x57, MP 0x58), then the prompt for record +6's target
  flags (failure 0x16), the list hidden; confirm runs `/magic "<name>" <id>` (mode 0) and closes the list, cancel shows
  it again. Abilities (FUN_102241a0): +0xe != 0 opens that sub-type list; traits 0x5e; recast 0x5c; WS not engaged
  0x52, TP < 1000 0x5f; target failure 0x1b; `/weaponskill` (type 3), `/monsterskill` (0x14), else `/jobability`.
  Esc on an ability sub-list reopens its parent type (table 0x10386159). Spell recasts: our 0x028 category 4, header
  info seconds, 0 = record +0xd * 15 ticks. 0x119: 31 x {u16 seconds, u8, u8 timer id, u16, u16}.
- Target prompt (FUN_10159440): DAT flags -> include / exclude kinds by table 0x103720c0 (1 self 0x200, 2 0x100, 4
  party 4, 8 alliance 8, 0x10 PC 1, 0x20 monster 0x10, 0x40 NPC 2, 0x80 NPC minus 0x1800 pets / trusts); first pick
  the current target if it fits (not an enemy when self is allowed), else us, else the nearest candidate; the target
  and lock are saved and restored. Keys: Enter confirm (SE 0009), Esc cancel, Tab / F8..F10 among candidates of the
  kinds, F1 / F7 us (inc 0x200), F2..F6 / F11 / F12 slots (inc 4 / 8); works locked on. Arrows: the saved target's as
  usual, the pick's 10 px higher tinted by range (spell +0x45 via table 0x103644a8; red past range + 0.5 or at 25,
  yellow past range - 0.5, blue), forced flash unless red. Bars: helpwind slot 2 0xe 0x4f / 0x51, title the name.
- Text tags: `<st>` 0x7f, `<stpc>` 0x1d, `<stnpc>` 0xa0, `<stpt>` 5, `<stal>` 0xd in a target command (or flag 0x08)
  open the prompt with the text before the tag; confirm re-runs it with the pick's server id (quoted name for flag
  0x08); refused in an event (7 0x43) or zone flag 0x100 (0x44); nothing fits 0x46 and a macro stops. While the prompt
  is up a typed line needs flag 0x02 (else 7 0xa4), macro lines wait. A /ma line's dry run gives the arrow its range.
- Not done: mix.dat / aix.dat order and the sort windows, the Right-key magselec pop-out, blue magic sets, mouse in the
  lists and prompt, the mount list, subwindo pet lines and charges, the cast bar. (`<stpt>` / `<stal>`: see "Party-list
  cursor" (hud.md); correction: they do not open this prompt, and their flags 5 / 0xd are never read.)

## Hit reactions as overlays (2026-10-23)

- Ours now follows FUN_100cdd60 / FUN_100cde70 / FUN_100cdf00 (combatmo spec section 2): the reaction goes into an
  overlay layer (Actor.overlay, actmotion::Overlay) over whatever motion plays: a hit at 0.25 / 0.5 / 1.0 by hit
  distortion (record scale & 3), 2 cycles, in over 1 tick, out over 24; guard / block / parry 1.0, 4 cycles, 16.
- GPU (render/anim.rs): the job header grew to 32 words: 26 overlay animation offset, 27 frame, 28 weight. For each
  bone the overlay keys (FUN_1001a420's regions 5 / 6), the local transform of both the current and the blended-from
  pose slerps / lerps toward the overlay's by the weight before chaining; unkeyed bones are untouched.
- Not done: two overlays at once (a new one replaces the old), the CPU pose for the locked camera ignores it.

## The mid-fight "flinch" (2026-10-23)

- Cause (ours): a swing one-shot runs for its scheduler length (op 0x05 u16 @6), which can exceed its animation: an
  Elvaan's dagger at0 is 110 ticks over a 46-frame (92-tick) motion, at1 100 over 46 frames. During the swing the frame
  clamps, but when the stance took over, the blend's "from" pose evaluated the finished swing as a loop, so it jumped
  back to frame 9 / 4 (the wind-up) and blended into btl over 8 ticks: a swing starting and stopping at once, after
  every at0 / at1, never after at2 (56 frames, 112 ticks) nor on Hume swings (all within their animations). Retail's
  queue (FUN_1001a8e0) holds the last frame of a region < 3 entry whose count ran out; the from pose now holds it too.
- Also from this hunt: hit reactions were not the cause (reactions fire only on hits; misses play nothing).

## Multi-hit melee rounds (2026-10-23)

- A 0x028 category 1 with several records (double attack, dual wield, kicks): retail's "atk0" plays the swing for
  record 0, then op 0x32 moves actor2 to the next record's target and jumps back: one full swing, its dada (message,
  reaction) per record, each starting when the previous swing's call returns. Ours (combat::on_action) splits the
  round into one-record actions, plays the first and queues the rest (World::rounds) to start when the attacker's swing
  one-shot ends; a new round flushes a queued remainder at once. Not seen live yet (no double attack in the test fight).

## Magic / ability sort windows and the order files (2026-10-23; spec: scratchpad magsort/SPEC.md of that session)

- Order files are USER files registered by FUN_101b9f20(version, ...): mix.dat version **2** (0x884: bits[0x80], u16
  order[0x400], u32 count; count >= 0x400 reads as all zero), aix.dat version **4** (0x1764: bits[0x160], u16
  order[0xb00], u32 count; count >= 0x700 zero), eix.dat / moix.dat version 1 (emote / mount order, not ours yet).
  Container as the macro files (u32 version, u32, MD5, payload). Our reader took only version 1, so it never read a
  retail mix.dat / aix.dat; read_file / write_file now take the version.
- Read once at field entry (FUN_101ba030, with the macro files), merged in place with the known bits on every list
  build (FUN_1021e550), written only when leaving the field (FUN_101ab7d0 -> FUN_101b9ff0; mix.dat not in
  Monstrosity). Ours: Macros.mix / Macros.aix (macros::Order), merged before saving on Zoning / Logout.
- Sort windows at (384, 48), shown unfocused beside the list: mgcsortw (Auto-sort, Manual Sort) for main menu
  Magic lists (mgcmenu, list mode: FUN_1022c3a0 tail), blusortw (with row 3 Blue Magic) for type 6; abisortw
  (Manual Sort only) for abimenu's Job Abilities / Weapon Skills, passed on to sub-lists and the Escape back to the
  parent. Cast-mode lists (action menu, magselec, abiselec) have none. Num+ (message 8): list (rows, not in Manual)
  to the sort window and back, SE 0013; Escape on the sort window back to the list.
- Auto-sort: sortyn 0xe 0x50 "Sort list?" (16 px lower under blusortw, inferred), Yes = FUN_1022c070: every known id
  by record +0x3e (SE's family order) with the other types zeroed, then the other types' ids refill the holes in
  their old relative order; count kept; no packet, no write. Manual Sort: Enter picks (state 2, the row in
  0x80804020), Enter on another row takes the picked id out and inserts it there (FUN_1022c8e0, not a swap); Escape
  drops the pick, then returns to the sort window. Help 0xe 8 / 9 (magic), 0xa / 0xb (abilities); sort rows 0x15a /
  0x3f, 0x10e / 0x40, blusortw row 3 0x283 / 0x8d (disabled look without 0x119 and BLU: keytops3 89 at 0x30808080,
  refused with group 7 0x57; the set screen is not done).
- Num+ also fires key function 0x78 (log focus cycle). FUN_10151550 skips it, with no focus yet, while a window
  flagged 0x20000 / 0x20000000 in the window registry (0x103722f8: 0x2c-byte entries, flags u32 @4, name @0xc) is
  open: mgcmenu 0x20001a00, abimenu 0x20201200, magselec, abiselec, sortyn 0x20001002, money, persona, iteminfo,
  the party windows, many others (inventor 0x10000, magic / ability 0x80002 are not). Ours skips it while a list,
  category window, item window or prompt is up (the item windows: inferred). Before, Num+ in the magic list put the
  focus on the log and the next Enter opened the full log.
- Not done: cursor memory per type (+0x74 / +0x98 / +0x70 tables), the mouse on the sort windows, emotes / mounts.
- Live (Lnxcsfix, White Magic after !addallspells): Auto put Cura after Curaga V and Raise later; Manual moved Cure
  two rows down (Cure II, Cure III, Cure).

## Engaged state: the battle set, the gauge window, the lock-on cone (2026-10-24)

30261006 addresses.
- No separate battle mode: the window manager update (FUN_1015ef60) watches our applied status; turning 1 outside an
  event runs FUN_1015f3e0(0x20): the sub-target prompt is cancelled, every window without the battle keep bit (B bit 2
  in the registry) closes (main menu, item / magic / ability lists, config, shops, ...), then the flag-0x400 windows
  open focused: playermo (the action menu), gaugewin, targetwi. Leaving 1 runs 0x40: gaugewin, playermo, magselec,
  mp_pmode close. An event start closes them; they don't come back at its end. Ours: combat::battle_frame.
- The action menu rebuilds its rows every frame (FUN_1012b4b0 -> FUN_1012b2d0; the actionmN layout follows the count).
  Engaged layout 6: Switch Target, Magic, Abilities, Trust, Items, Disengage (Call for help while toggled by Right,
  FUN_1012acc0), Treasure (while the pool holds items), Sprint (area rule, not done), Check. Escape engaged doesn't
  close it (FUN_1012bd10: autorun off, else the log takes a line off); out of battle SE 0003 and close. Attack, Call
  for help, Disengage, Abilities, Magic, Check, Switch Target, Trust keep it; Chat / Tell / Talk close it; Items
  closes it and brings it back when the list closes (FUN_101336d0). Switch Target goes through the sub-target prompt
  over monsters (flags 0x20) and "/attack <id>". Right on Magic opens magselec. Hidden under a sub-target prompt; the
  hand only while it has the focus; drawn beneath the lists it opens.
- The main menu opened while engaged (- ; engaging closes it) is newer than playermo and has the focus: menuwind's
  group 0x81 and playermo's 0x04 share no bit, so both stay drawn; the action menu takes no keys and draws no hand
  until the main menu closes (Escape). It took every arrow key before (user, 2026-10-25).
- Battle music after a kill: DAT_10480aec is set inside FUN_1008db40, the name colour pick, which runs for every actor
  with a model (+0x120 bit 9) but returns early for a dead one: FUN_10097a60 (applied status +0x170 is 2 or 3) gives
  the grey (table entry 9) before the claim test is reached. So a corpse never holds the battle music, although LSB
  keeps its claim (m_OwnerID, cleared only in the drop-item callback, no update sent) until it despawns. +0x130 bit
  22 is s2c 0x067 @0x10 bit 2 (Level Sync, 0x1009cf90), +0xee 3..5 the lift / ship model kinds. An earlier note here
  read the flag as status-blind and blamed LSB; the retail client on our LSB server ends the music at the kill (user,
  2026-10-25). Ours (party_battle) skips status 2 / 3 by the server status; live: the field music came back at the
  disengage, not 11 s later with the corpse.
- Title slot 0 while engaged: retail shows group 0xd 5 "Commands" (seen live twice by the user), although FUN_1012b4b0
  reads as 7 "Battle Mode" when +0x170 == 1: that field is not the engaged status (inferred). Ours: 5.
- Choosing Magic / Abilities / Trust / Items closes the battle menu (its close animation plays) and the list opens
  with its animation; engaged, the menu comes back when the list (and any target prompt from it) is done (seen in retail).
- "menu    gaugewin" (16, 48), up only while engaged (draw FUN_101393a0): framesus 8 labels and troughs at (+4, +8);
  windowps 97 fills at (+25, +8 / +18) scaled by HP% / MP%, tints 0x80808080 / 0x8080e080, blend word 8; TP at
  (+25, +28): below 1000 scaled tp / 1000 in 0x800060b0, above a full bar in the pulse colour then (tp % 1001) / 1000
  in the next tier's (0x8000b060, 0x802060d0); numbers "%4d" right-aligned at x + 123, y + 7 / 17 / 27, 0xc0808080,
  TP capped at 3000. Pulse (FUN_10139660, per 2 ticks): crossing 1000 starts 1.0 rising, x1.25 to past 2.0, x0.75 to
  below 1.0; colour = tier base with alpha min(trunc(p 127), 255) - 127. While open the cast bar moves to y 94 and
  the macro palette 130 to the right.
- Region stacking applies through the window's registry name: the actionmN layouts stack as "menu    playermo"; the
  magic / ability lists and category windows (drawn by screens-level pushers) take the offset through
  GameUi::stacked_menu.
- Lock-on camera (FUN_1001ee60 locked branch): the eye may swing atan(4 / (near + d)) either side of the target-to-
  player line (all.c 23071..23080; x3 only in Monstrosity): about 35 degrees at melee range, not 106; near / far by the
  current focal length. With the battle menu focused the arrows move its cursor (camera only with Shift).
- Live: Lnxcsfix on Wild Rabbits in East Ronfaure: the battle menu, gauge and "Battle Mode" bar on engage, Escape kept
  the menu, Down moved it, Magic / Abilities opened over it, all closed at the kill.

From the research notes:
- FUN_1015f3e0 walks the registry's 370 rows by two words, A (the flags u32 @0x24) and B (the u32 @0x28: state byte,
  layer, group; bit 2 = kept in battle). 0x20 (enter): FUN_10157620 leaves sub-target mode; every open window with B
  bit 2 clear, or with A 0x400000, closes (FUN_1015e910); every A 0x400 window opens focused (FUN_1015e350(name, 1,
  1)), A 0x4000000 only in Monstrosity (FUN_10097d50), A 0x8000000 only outside it; then FUN_101594f0 clears a
  pending sub-target prompt (its +0xc8 callback called with (0, 0)). 0x40 (leave): every A 0x800 window closes, the
  same gates. Event start / end run 0x800 / 0x1000 (0x1000 closes only A 0x1000000 windows).
- Rows (A, B): gaugewin 0x00000c03, 0x00100201; playermo 0x08011c02, 0x00040221; mp_pmode 0x04011c02, 0x00040221;
  targetwi 0x02002401, 0x00020225; magselec 0x20001a00, 0x00080201.
- Kept on entering battle (52): inline, keypad*, keyselec, fep, feppalle, helpwind, titlewin, logwindo, logwin2,
  rem4line, rem4li2, spoolmsg, splmsg2, query, gmtell, casttime, eventtim, cnttime, holdtime, titlehan, targetwi,
  partywin, raid1, raid2, link5, lscswin, link6, arealist, bluinven, bluehelp, chocobor, racecard, netstat,
  ut_point, map0, mapframe, mapv3, mapv2, scanlist, mapscan, maplist, passinpu, ranking, evitem, buff, netwait,
  netbar, ok, chdummy. No sound on this path *(inferred: no SE call in FUN_1015f3e0)*.
- playermo is object DAT_10578170 (FUN_1012ab20, vtable 0x10333318): open FUN_1012ada0 (refuses with no player or
  target system, in an event, or dead; clears the Call for help toggle DAT_10578174), close FUN_1012aeb0, draw
  FUN_1012b3c0, message FUN_1012bd10, focus FUN_1012ad40 (target system +0x74 bit 0), update FUN_1012b4b0. Rows:
  table 0x1036f390 (8 x 13 bytes, 0x1c ends) through FUN_1012b2d0 and the filter FUN_1012af30; layout 6 is `12 08 07
  19 09 03 0c 18 0b`. A row-count change swaps the actionmN window and keeps the cursor index (FUN_10118db0). Check
  (0xb) needs a target without +0x1d0 bit 0x100 and !FUN_1008e150().
- Command table 0x1036f240 (12 bytes: u16 sprite, u8 library 0 keytops3 / 1 windowps, u16 help id, the Right
  handler @8): 2 / 3 FUN_1012acc0, 4 / 5 FUN_1012aae0 (chatctrl), 8 FUN_1012ab00 (magselec) *(inferred: the ">" is
  part of keytops3 sprites 7 / 22)*.
- gaugewin's handler DAT_105781ec (vtable 0x103361d8): open FUN_10139350 takes the position once (FUN_10118f70 into
  +0x1c / +0x1e) and sets the previous TP +0x2c = 0; sprites framesus 8 (library slot 4) and windowps 97 (slot 1).
  Data: our party record FUN_100e8b80(0): +0x20 HP, +0x24 MP, +0x28 TP, +0x2c HP %, +0x2d MP %. The numbers use the
  shape font (fontshp; FUN_101c9b50 draws right to left, so x is the right edge). The pulse's alpha byte wraps while
  p < 1 (a short bright flash). The update runs once a call (a frame), not by ticks *(inferred: steps meant for
  2-tick frames)*. The cast bar's test is FUN_1011ba40 on DAT_105781ec (FUN_1012c0f0); the palette shift also needs
  DAT_106218ee == 0 (always when it is 1; its source not traced).
- Lock-on: near / far use the current focal length (FUN_100145d0, config 0x49): near = (7.2 + 0.125 d + s) f /
  1000, far = (8.6 + 0.125 d + s) f / 1000, s = target bounds size x _DAT_10456dac (0 in normal lock). The cone clamp
  is immediate (FUN_10032600), not eased; the cone is x1.5 (_DAT_1032a3ac) when _DAT_10456dac > 0. Lock modes
  (target system +0x5c & 3, FUN_10157660): 1 locked, 2 locked with 5.0 (the x1.5 cone, +5 x bounds distance), 0
  free; no PC caller passes 2 *(inferred: unused on PC)*.
- Not traced: FUN_1013eff0 *(inferred: the pool holds items)*, DAT_106218ee's source, FUN_1015e6e0's exact effect
  under a sub-target prompt (hide or dim), whether a reopened playermo keeps its cursor.

## Skill actions: holds, op reactions, messages, the death after the hits (2026-10-24)

- The 0x028 handler plays no reaction, message or death for categories 3..6, 0xb, 0xd..0xf: FUN_100a9230 raises the
  busy counter (+0x11c) of the caster and every target until the effect file's "main" starts (FUN_100a9500 /
  FUN_100a9610; 1800-tick safety), and main's ops drive the rest: op 0x20 holds actor2 for dur x speed (its
  server status waits: a kill's status 3 applies when the hold ends, about at the message), op 0x59 holds actor1 with
  no reactions, op 0x25 (actor2) / 0x21 (actor1) is the hit reaction at its frame (FUN_100cdd60: amount f32 @8, rate
  @0xc, count @0x10, blend-in @0x14, fade @0x18, side @0x1c; level = the current record's scale & 3; standing dfi /
  dbi by side (0 by position), moving dfm unless side 2), op 0x2b (DAT 0 `mdam`) prints the first record not yet
  printed (FUN_1018c810), and the rest print when the action ends (FUN_1018c620) or its file fails.
- Ours: fx/tasks.rs pushes holds / releases / reacts / action_prints (melee keeps combat.rs's plan); combat::one_action
  holds the caster and targets for skill actions and no longer prints or reacts at arrival; react_op; actmotion
  Overlay rate and blend-in.
- Live: Shoulder Tackle (DAT 33244) killing a Forest Hare: main -> op 0x20 / 0x59 -> op 0x25 at the hit (dfi, weight
  1, count 2, fade 37) -> mdam's line -> ded -> cor. Before: ded at the packet, the reaction once at once.
- Not done: knockback (op 0x5e), guard / parry ops 0x5a / 0x5b, op 0x71, the skillchain burst trigger.
- The action menu's key arm takes only arrows / Enter / Escape (it swallowed Space, so the chat line could not open
  while the battle menu was up).

From the research notes:
- Fields: entity +0x16c the server status, +0x170 the applied one (motions, the death and the target drop read it),
  +0x11c the busy counter (FUN_100a4140 +1 / FUN_100a4160 -1; +0x11e the 1800-tick safety that zeroes it, in
  FUN_1008e9a0), actor +0x80 the no-reaction counter, actor +0x102 knockback running. While busy, +0x16c is not
  copied to +0x170.
- 0x028 dispatch (handler 0x1009e400): categories 1 / 2 -> actor vt+0x2b4 (scheduler "atk0" / "shlg": the reaction
  op 0x21 in the target's `damg`, the message op 0x2b in `dada` at hit + 4, the hold op 0x20 in the swing); 3..6, 0xb,
  0xd..0xf -> vt+0x2c0 = FUN_100a9230; 7..10, 0xc -> vt+0x298(cmd_arg, self).
- FUN_100a9230: a 0x34-byte context (caster, first target, action, file id = base + record 0's animation); busy raised
  by FUN_1018c890 (caster) and FUN_1018c8c0(i) (target i). A skeleton caster with categories 3 / 14 / 15 loads the
  per-race files (FUN_100d25e0(anim, 0 / 1 / 2)); a polling task (vtable 0x1032e7c0) waits for every model (vt+0x1e4),
  starts "main" (FUN_10056c70) and deletes itself. Other casters: LAB_100a8fb0 starts main and drops the counts at
  0x100a910c.
- Combo, Hume M (33243 = 33227 + 16), length 140: t0 op 0x20 dur 100, op 0x59 dur 115, op 0x2e 115; t40 op 0x25
  (amount 1.0, rate 1.0, count 2, blend-in 10, fade 30); t57 op 0x25 (blend 5, fade 30); t80 op 0x25 (blend 1, fade
  42); t100 `mdam`. 33228: hits by local `hit1` / `hit2` (amount 0.5 / 0.7, count 1, side 1 / 2), mdam t80; 33229: op
  0x20 90, a hit at t66, mdam t85; 33259: op 0x20 140, hits t44 / t103, mdam t130. Fire (2944): op 0x20 110, op 0x3d
  {op 0x25 side 1, op 0x25 side 2} op 0x3e (a random front / back pick), mdam t50. Mob TP 3910: op 0x25 and op 0x5e
  at t63.
- Op 0x25 / 0x21 are skipped while the reactor's knockback runs (FUN_1005e5f0). FUN_100cdd60 gives none for a dead
  reactor (applied 2 / 3), level 0, riding, or +0x80 != 0; level > 3 (or no entity) -> 3. Op 0x25 ignores result.miss:
  a WS miss has hitDistortion 0 (LSB sets it only from damage), so no motion.
- Messages: FUN_1009e090(action, idx, which): 0 main (+0x18), 1 proc (+0x28), 2 react (+0x30); op 0x2b stores the
  printed index at action +10. Action freed (FUN_1018cea0, refcount 0) -> FUN_1018c620.
- LSB's kill: the 0x028 (result info bit 0, Defeated) and, in the same zone tick, the mob's 0x00E status 3; the 0x029
  "defeats" line later (after m_DropItemTime). `dead` (orc 1300): op 05 `ded?` (u16 @6 111), `vded` at 60, op 0x78, op
  05 `cor0` at 111.

## Skillchains: the burst file, the proc message, load holds by count (2026-10-24)

More at the end of this entry.
- FUN_1006b2b0 writes 0x80 over the first op of DAT 0's global `proc` (op 01 on disk) at start-up; 2147 skill files
  call `proc` next to `mdam`. Ours patches the parsed ops (fx/tasks.rs sched_ops).
- Op 0x80 (FUN_10057fb0, FUN_100a8e30): record 0's proc kind -> DAT_1035bc3c[kind] (18 x u16: 0, 479, 480, 475, 476,
  477, 478, 467, 469, 474, 471, 472, 473, 470, 468, 1013, 1014, 0), file 0xaf0 + it, "main" on (actor1, record 0's
  target) with a copy of the action whose records are all printed (FUN_1005e380); caster and targets load-held until
  main starts.
- Op 0x71 n (FUN_1018c870, DAT 0 `mprc` / `wapr` / `sb0?`): message n (1 proc, 2 react) of the record op 0x2b printed
  last (action +10). Op 0x2b and the action's end print only main messages; a proc / react message no op 0x71 prints
  is dropped.
- Load holds are busy counts (FUN_100a4140 / FUN_100a9610) apart from the op 0x20 / 0x59 timed holds: a release no
  longer cuts a running op 0x20 hold (World.loads, combat::held).
- Live (Lnxtest WAR 15, H2H 40, Snipper in Valkurm Dunes): Shoulder Tackle twice -> proc kind 14 -> DAT 3268 on the
  target, "Skillchain: Impaction." / "The Snipper takes 10 points of damage." about 1 s after the WS line.
- Grammar kind 0x14 (FUN_1021d650 -> FUN_1021d8e0): field 1 of the status name entry (English adjective: "stunned",
  "KO'd"); kind 0x13 is field 0 (the noun). Message 204 "is no longer <adj>." printed an empty name before.

From the research notes:
- FUN_1006b2b0 (engine init): FUN_10072290(&r, 7, 'proc') finds DAT 0's global type-7 scheduler and writes 0x80 over the
  first byte of its op stream (resource +0x74, relocated in FUN_10056a50). On disk `proc` is op 01 (len 2, wait 0), so
  no file holds an op 0x80. Its 2147 callers: every WS main (e.g. Shoulder Tackle 33244: `mdam` and `proc` at t80), the
  elemental nukes 2944..2973, blue magic and abilities 3018..4542, pet skills 49392.., mob TP moves 50196..61745 and
  86825..97283; WS, magic skillchains (Chain Affinity, Immanence) and mob / pet / trust skillchains all share it.
- Op 0x80 (FUN_10057fb0 case 0x80, asm 0x1005ba9a..0x1005baf0): with the task's action (+0x90) and record 0's proc kind
  (FUN_1005e330(0) + 0x18 = record +0x20) != 0: clone = FUN_1018cef0(action) (the same header and 0x34-byte records),
  FUN_1005e380(clone) marks every record printed, then FUN_100a8e30(clone) with ECX = FUN_10062770 (the task's actor1,
  doll-resolved).
- FUN_100a8e30: FUN_100a96b0 (a target exists, and not (caster vt+0x304 false and entity +0xb2 & 0x20)); the target is
  record 0 (FUN_1018ca20; the clone's +3 is 0); k < 0x12 and DAT_1035bc3c[k] != 0, else the clone is freed
  (FUN_1018c620); a 0x34-byte context as FUN_100a9230's (name `main`, +0x26 = 0: no spell recast); busy +1 on the caster
  and every record target (FUN_1018c890 / FUN_1018c8c0 + FUN_100a4140) until main starts; file 0xaf0 + DAT_1035bc3c[k]
  (FUN_100730e0) started by LAB_100a8fb0, the magic loader. Speed: that loader's rule (0.7 with several records outside
  14 / 15) *(inf)*.
- Record layout (parser FUN_1018ca40; 0x34 bytes): +0 actor, +4 id, +8 result: +8 miss, +0xc kind, +0xe animation, +0x10
  info, +0x12 scale, +0x14 value, +0x18 message, +0x1c bit, +0x20 proc kind (u16), +0x22 proc info, +0x24 proc value,
  +0x28 proc message, +0x2a react kind, +0x2c info, +0x2e value, +0x30 message.
- Kinds (= LSB ActionProcSkillChain) and files: 1 Light 3279, 2 Darkness 3280, 3 Gravitation 3275, 4 Fragmentation 3276,
  5 Distortion 3277, 6 Fusion 3278, 7 Compression 3267, 8 Liquefaction 3269, 9 Induration 3274, 10 Reverberation 3271,
  11 Transfixion 3272, 12 Scission 3273, 13 Detonation 3270, 14 Impaction 3268, 15 Radiance 3813, 16 Umbra 3814; 0 and
  17 none. 67507 is a copy of 3279's main that the table does not use (purpose unknown).
- Burst mains: 3279 Light (len 175) t0 op 20 dur 117, generators `pk00`.., sound 9005, t118 op 25 (amount 1, rate 1,
  count 2, blend 8, fade 42), t144 op 03 `mprc`; 3268 Impaction (len 72) t0 op 20 dur 64, t7 op 0b sound 9008, t39 op 25
  (blend 2, fade 10), t65 op 03 `mprc`. So the line prints about 1.1 s (Impaction) or 2.4 s (Light) after the WS damage
  line.
- DAT 0 `mprc` = op 71 1: FUN_1009e090(action, action+10, 1), work [cmd_arg, value, proc value, react value, bit]; the
  clone's +10 is 0 (FUN_1018c690), so record 0's proc message. Op 0x71 sites: `mprc` / `wapr` (1), `sb00..sb09` / `dcnt`
  (2), and a few WS mains with a direct op 71 1 (33431..33440 and their race copies).
- LSB (action.cpp recordSkillchain): proc value = the skillchain damage, proc message 287 + kind (288..301) or 384 +
  kind (385..398 when the target absorbs; value -dmg). A closer counts only more than 3 s after the opener and within
  the 10 s status; who opened it is not checked. Text (file 7027): 0x120.. "Skillchain: Light." and a damage line, by
  kind; 0x181..0x18e "... recovers N hit points!"; Radiance / Umbra 0x2ff / 0x300 (absorbed 0x301 / 0x302), which LSB
  never produces (Light II / Darkness II map to Light / Darkness).
- Magic bursts: LSB sends them as the spell's main message (252 "Magic Burst! ...", 274 drain, 268 / 271 enfeebles; file
  7027 0x109 / 0x10d / 0x110, 0x2ed..0x2f1) with the proc empty, so they print at `mdam` like any main line; no client
  effect keyed on them was found *(inf: from absence)*. Where the client adds its prefix for the 0x028 info modifier
  0x04 (LSB MagicBurst: Swipe / Lunge) was not traced.

## On-screen damage numbers (config 0x13) (2026-10-24)

- FUN_100ad8f0: kind table 0x1035cae0 (1024 bytes; 0 none, 1 damage, 2 recovery, 3 miss), config 0x13 (0 Log, 1 Both,
  2 Screen). A kinded message is off the screen in Log mode and off the log in Screen mode; a kindless one is never on
  screen. Chat Filters (0x32 / 0x33) drop both. 0x029 / 0x02D only ever ask for the log channel (no numbers; their
  kinded lines vanish in Screen mode). Found by its first 0x40 bytes (same in the 2019 base and 30261006_0).
- FUN_1009e090 (0x028 record print, which 0 main / 1 proc / 2 react): needs caster and target to exist (no line
  otherwise); starts DAT 27 (resident with DAT 0, FUN_10072ed0) `damv` / `curv` / `misv` on (caster, target), on
  (target, caster) for reactions, task +0xa8 = the record's value of that message, +0xa4 = the line's colour for the
  relation (FUN_1009e700 -> FUN_10129c70).
- Kind 0x5c DamValueProg (FUN_10041f40 / FUN_10041af0 / FUN_10041c20): "%d" of the task number (":" = the "Miss!" art
  under `misv`), glyphs = "menu    dmgnum" sprites (char - 0x30) of file 39542, screen quads centred at the element's
  view origin + 1 toward the camera, (W, H) x plate scale x 0.00234375 per unit; diffuse = the element colour, or the
  message colour where that is 0x808080. Ours: fx Draw::DamValue / dk::DAMV (GLARE = rgb | count << 24, MORPH_W..+1 =
  glyphs), render/effects.wgsl vs_damv, variant 10 (the generic two-stage combine).
- Live (Lnxtest vs a Forest Hare): "5" / "4" in the dmgnum art under the target's name plate, the hare's hits over
  Lnxtest, `misv` on a miss.
- A zone change drops queued swings, messages and holds (combat Pending / rounds / holds / loads): a melee line
  printed after zoning with its target gone ("Lnxtest misses the .").

From the research notes:
- DAT 27 (ROM/0/27.DAT; FUN_10072ed0(0) loads it at engine start with DAT 0 and 52743): schedulers `damv` / `curv` /
  `misv`, 60 ticks each, op 0x02: damv t0 dam0, t2 dam1; curv t0 cur0, t2 cur1; misv t0 mis0 and mis1. The generators:
  attach word 0x00010003 (mode 0x13), life 0, interval 100 (one element per task *(inf: the task end stops them)*),
  update op 0x11 0x3fd (follow); emission op 0x01 kind 0x5c, name 'damv' (no resource), flags 0x1 (billboard).
- Per generator (life, pos y with y down, op 0x72 bias, op 0x16 colour, op 0x1e blend, keys): dam0 48, 0.33, -1.5, 80
  80 80 (neutral: becomes the message colour), 0x44, pos c0py, alpha c0ca, scale d0sx / d0sy; dam1 48, 0.33, -1.2, 96
  26 26 (red), 0x48 additive, c0py, c1ca, scale 1.4 / 1.6 x k001 / k002; cur0 48, 0.44, -1.5, neutral, 0x44, c0py,
  c0ca, c0sx / c0sy; cur1 48, 0.44, -1.2, 26 3c aa (blue), 0x48, c0py, c1ca, c1sx / c1sy; mis0 46, 0.40, -1.5, 7a 8c
  7a (fixed, not the message colour), 0x44, m0py, c0ca, rot z m1rz, op 0x3c mis1; mis1 48, 0.398, -1.2, 46 0f 64
  (purple), 0x48, m0py, c1ca, op 0x45. dam2 / cur2 / mis2 are the same with D3m 'hit8' meshes; nothing starts them
  *(inf: leftovers)*.
- Element update stream: 0x0e (t = 1 - life / max), 0x10 pos.y = base + key(t), [0x14 rot.z], 0x15 / 0x16 scale x / y
  = key(t), 0x1b alpha = key(t) x 255. Keys (t, v), linear: c0py (0, 0) (.1357, -.094) (.3630, .026) (.4865, 0) (1, 0)
  (up 0.094 by tick 6.5, at rest from 23.3); m0py the same with .06 / -.02 (the Miss drops first); c0ca (0, 0) (.0671,
  .5) (.6090, .5) (1, 0) (in by tick 3.2, held to 29.2, out by 48); c1ca (0, 0) (.1254, .62) (.2052, .36) (.3305, .18)
  (.5340, .18) (1, 0). The scale keys peak at 1.3..2.8 early and settle at 1 (k001 / m1sx end at 2.24, k002 / c1sy /
  m1sy at 0); m1rz turns -0.04..0.01.
- Anchor: attach mode 0x13 (FUN_1003be10 case 0x13) = the target's (a2's) attach point 2 with y + 0.18 (DAT_1032ab24):
  a number starts 0.51 below the plate point (y down) and bobs by c0py. Op 0x72: elem+0x128 = the value x the target's
  model size for skeleton actors.
- FUN_10041af0's visibility is the name-plate test FUN_100830c0: hidden when view z >= 0 or w < 1, when zi =
  trunc(z_ndc x 4096) > 4100, on the local player in first person (DAT_10487f80), with actor +0xb2 != 0, or with
  DAT_104568fc+8 == 0 *(inf: the 2D / world-UI switch)*; scale 1 below zi 4020, else (4100 - zi) / 80.
- FUN_10041c20 transforms only the element's view-space origin, so its scale and rotation keys never reach the glyphs.
  Open: check retail footage for whether the glow copies really draw at the digits' size (most of dam1 then hides
  under dam0) and where the child mis1 sits. Then view z + 1.0 (DAT_1032961c, toward the camera), drawn only for 0 <=
  z_ndc < 1; screen x = (x + 1)(W >> 1), y = (1 - y)(H >> 1), both - 0.5; at most 16 characters, those below ' ' zero
  size; glyph size = corners (x1 - x0 - 1, y2 - y0 - 1); x starts at -(total / 2) (integer); quads [x, x + w] x [-h/2,
  h/2]; FVF 0x144, rhw 1, z = z_ndc; the 0.1 argument is unused *(inf)*.
- Stages (state block DAT_10352d30): stage 0 colour and alpha MODULATE2X(diffuse, texture), stage 1 colour
  MODULATE2X(current, TFACTOR), alpha MODULATE4X(current, TFACTOR): rgb = sat(sat(2 c.rgb tex.rgb) x 2 tf.rgb), a =
  sat(sat(2 c.a tex.a) x 4 tf.a); during a fade the alpha goes as 8 A² tex.a.
- Glyphs ("menu    dmgnum" on "font    font"): digits 7..12 x 18 corners (drawn 6..11 x 16 units), ':' = sprite 10,
  the "Miss!" art, 34 x 15; sprites 11..21 are not reached. At 1920 x 1080 and scale 1 a unit is 4.5 x 2.53 px.
- Render state (the common element draw): 0x44 SRCALPHA / INVSRCALPHA, 0x48 SRCALPHA / ONE with FOGCOLOR 0; alpha test
  off; Z test LESSEQUAL without write; fog on *(inf: far numbers fade toward the fog colour, black for the glow)*. One
  z for the whole string: walls in front hide it, the target's body does not. Sorted in CMoOT by +0x128 - z_view,
  so the glow (-1.2) draws before the digits (-1.5); in the scene pass, under the 2D windows and the op 0x0f fade
  *(inf: the exact slot)*.
- No spread or stacking: every printed record starts its task, so numbers on one target overlap and only their
  print times separate them; no distance limit; no count limit beyond the pools *(inf)*. The Effects filter (0x92) is
  not applied *(inf: FUN_10056c70 gets 0 for task+0x90)*.
- When: melee / ranged at op 0x2b in `dada` (hit + 4 ticks); weapon skills, magic, items, abilities at op 0x2b
  (`mdam`) for the first unprinted record, the rest at the action's end (FUN_1018c620 runs FUN_1018c810 64 times) or
  when the file fails; procs and reactions at op 0x71 n (FUN_1018c870).
- FUN_1009e090 also needs game state 0x60 (DAT_10456a28) and FUN_1009e370 false *(inf: it hides actions between actors
  whose team byte +0x200 differs from ours with +0x201 clear: PvP / Ballista; LSB never sets it)*; the number also
  needs both actor objects.
- The kind table: MD5 91b8dd33c0418e992ec6e45bb31e364b, starts 00 01 01 00 00 00 00 02 00 00 00 00 00 00 03 03, unique
  in the DLL; the 2019 copy (0x103516f8, read by FUN_100abec0) differs only at ids 800 / 802 / 803. Examples: 1 damage
  1, 2, 67, 185, 252, 288..302 (skillchains), 352; 2 recovery 7, 24..26, 102, 103, 306, 318; 3 miss 15, 31, 32, 63,
  85, 188, 282..284, 354 (resists and fails show "Miss!"); 0 status effects, defeats, experience.

## Emission op 0x3c and op 0x45; the double "Miss!" (2026-10-24)

- Emission op 0x3c (2019 0x1004de52, current 0x1004ee0e) and the element-death op 1 (FUN_1004d770) run the named
  generator **resource** (link step FUN_10047270: by 4cc in the folder scope): countdown +0xcc = 0, then its update
  (FUN_10048740 / current FUN_100496f0) once with the new element as parent. No clone, and the running clones of that
  generator are untouched. The resource's task link +0x64 is 0 (FUN_1003a800), so a kind 0x5c element it emits has an
  empty string and draws nothing (FUN_10041f40 writes ":" / "%d" only under a scheduler task). Clones (ops 0x44 / 0x53 /
  0x6a) copy +0x64 from a clone parent.
- Emission op 0x45 (2019 0x1004e929, current 0x1004f8e5), parent element only: copies the parent generator's attach
  bits and actors; flag 0x800000 clear and no frame: borrows the parent generator's frame (elem +0x100);
  set: copies its matrix and scale vectors; then pos += the parent's local pos. *(Ours: only the pos add.)*
- `misv`: mis0 (red ":" at 0.40), mis1 clone from the scheduler (purple glow at 0.398, on the red text, no parent),
  and mis0's op 0x3c mis1 from the resource at 0.798, never drawn. Ours copied the number into that burst and drew a
  second purple "Miss!" below; `burst` no longer passes it.

From the research notes:
- Current build (2019 in brackets): the emission stream FUN_1004e8d0 [FUN_1004d920] (gen = ECX, the parent element an
  argument), the generator update FUN_100496f0 [FUN_10048740] (the per-frame generator task passes parent 0,
  0x1005425e [0x100532ae]), the DamValueProg ctor FUN_10041f40 [FUN_10041100] (called at 0x1005109f), the attach copy
  FUN_1003c740 [FUN_1003b900], get source / target actor FUN_1003b6d0 / FUN_1003b700, set FUN_1003b7b0 / FUN_1003b830,
  the element frame FUN_100473f0 [FUN_10046440], the frame borrow FUN_10044c20 [FUN_10043de0], scale vectors A / B
  FUN_10047450 / FUN_10047490. The 0x3c / 0x45 code is the same instruction for instruction in both builds.
- Op 0x3c record {0x0303c, handle @4, 4cc @8}: the link step (FUN_10047270 case 0x3c) resolves the 4cc to the
  generator resource handle (type 5, folder scope), never a running instance or a clone. The update's emission gate is
  (flags at entry & 0x800) == 0 || (flags & 0x800), so a never-started resource emits: (d8 & 0x1ff) + 1 elements, then
  countdown += rand % [d4] + 1 + [d6] (101 for mis1).
- End-stream op 1 [FUN_1004d770]: saves +0xd6, restarts (FUN_100523c0), countdown 0, the update with the dying element
  as parent, the soft stop (FUN_100528e0(0)), +0xd6 restored.
- gen+0x64 (attach+0x34, zeroed by the attach ctor FUN_1003a800) is set only for clones a scheduler starts (op 2:
  clone+0x64 = task), clones of clones (FUN_10052710) and weather generators (FUN_10183780 / FUN_10183a30). An
  attached, non-persistent generator (mis1: mode 0x13) is always cloned by op 2, so its resource's +0x64 stays 0.
  FUN_1003b900 copies attach+4 bits only (0xf, 0x3f0, 0xfc00, bit 16, 0x40000, 0x80000, 0xf00000), never +0x34, and
  runs after op 1 built the string.
- Op 0x45 with parent 0 does nothing (0x1004e930). Under 0x800000 the parent's 4x4 frame is copied only when both have
  one, then the parent generator's scale A / B (+0x78 / +0x84). The borrow sets E+0x100 = the parent generator and
  links E into its +0xac list (E+0x154 / +0x158, AddRef). Always E.pos (+0x54..+0x5c) += P.pos (the parent's local
  position), pos0 = E.pos.
- Op 0x86 (0x1004fac3 [0x1004eb07]): the attach copy without the actors; under 0x800000 the element's frame becomes
  identity with the parent frame's translation (+0x30..+0x38) and the scale vectors copied per component, else the
  same borrow; then pos += P.pos. Op 0x9b differs: v = P.pos through P's frame, then E's inverse frame, v.x /= G+0x78,
  pos += v. Ours: both only add P.pos.
- The stream's epilogue with a parent also sets E+0x188 (world pos), E+0x138 and E+0x12c from P: first-frame values
  until E's update.
- The resource keeps stale state between runs (nothing visible in misv): the last 0x45's actors, its count +0x9c, the
  countdown 101 after each burst. *(inf: nothing allocates a never-started resource's +0xa4, so the 0x3c element
  borrows the mis0 clone's frame through E+0x100.)*

## Per-record reactions from the files: guard, parry, block, counters, added-effect / spike lines (2026-10-24)

- dam0 (T+5) runs by miss value 1 `sway` (voice only: no evade motion in retail), 2 `gurd`, 3 `pary`, 4 `gur1`, react kind
  63 `cnt0`, 1..10 `sb0?`; ranged `daml` has no block and no spikes / counter. Op 09 runs them on the target with actor1
  = target.
- Ops 0x5a (actor1) / 0x5b (actor2), FUN_100cde70 / FUN_100cdf00: guard `gdi?` / `gdm?` or (@0xe != 0) parry `pyi?` /
  `pym?` by moving, amount 1.0, rate @8, count @0xc, blend-in @0x10, fade @0x14; gate: no-reaction counter, riding; no
  dead check, no level, no direction, no fallback between the standing and moving names. Monsters' gurd / pary play a
  one-shot `gud?` (op 05). PC block (gur1) = the attacker's chit + pain voice + the guard overlay.
- Op 0x5c: the counter swing `cni0` standing, `cnf0` / `cnr0` / `cnb0` / `cnl0` moving, and the parent does not wait;
  its `dcnt` prints the react line (op 0x71 2) and runs `damg` on the original attacker.
- Ours now: ops 0x21 / 0x25 / 0x71 run in every task; melee / ranged tasks whose actor1 is not the attacker play their
  motions and holds (fx/sched.rs Task::new), so monster guard / parry and counter swings show; combat.rs no longer
  plays melee / ranged reactions itself and prints only main lines at T+4 (proc / react lines from op 0x71: wapr
  T+21, sb0? +55, dcnt at the counter's hit). Melee / ranged ActionCtx records start printed (combat prints the mains).
- Live: hits on both sides react from damg's op 0x21 one tick after the line.

From the research notes:
- LSB's resolutions (enums/action/resolution.h): 0 hit, 1 miss (evasion, Perfect Dodge, a shadow taking the hit with
  message 31, Anticipate, and a counter with react kind 63), 2 guard (MNK / PUP, damage taken, hit distortion set), 3
  parry (no damage), 4 block (shield, damage taken); react kinds 1..10 spikes, 63 counter.
- What each plays: PC (7072) `sway` = op 57 `vswy` only (no motion); `gurd` = op 0x5a @0xe 0; `pary` = op 0x5a @0xe 1;
  `gur1` = op 09 `chit` (the attacker's spark and hit sound), op 57 `sdam`, op 0x5a @0xe 0, t2 `vdam`; `cnt0` (battle
  files 9672..) = op 03 `hwat`, op 0x5c, op 57 `vswy`. Monsters (orc 1300, bat 1556): `sway` op 03 `vswy`; `gurd` op
  05 `gud?` (count 1, blend 0, p7 20) and `vswy` (1556: `vatk` and `gud?`); `pary` the same `gud?`; no `gur1`
  (nothing); `cnt0` op 0x5c and `vswy`.
- Op 0x5a in every PC file: `5a07 0000 | wait | 0000 | rate 1.0 @8 | count 4 @0xc | gd/py @0xe | blend 1.0 @0x10 |
  fade 16.0 @0x14` (gur1's wait 2): 340 ops, all in gurd / pary / gur1 of PC-family skeletons (7072, 1831..1852, 2062,
  2743..2745, the other races). gdi6 / pyi6 (region 6, an overlay) sit in the skirt-family files (9800, 9930, 7075 /
  7076), gdm1 / pym1 in the battle files (9672..) and 7073 / 7074; a 2-frame pose x 4 = 16 ticks, out over 16. Op 0x5b
  is used twice (87015 / 87016 `tgt0`, mob TP anim >= 0x800: count 2, fade 26 / 24, a guard).
- Op 0x5c's name: actor1 standing (FUN_1005e5d0 false) `cni0`; moving, when vt+0x330 is false and the model kind
  (FUN_10084400) is not 2 / 7, by +0x598 (the move direction) 2 `cnr0`, 3 `cnb0`, 4 `cnl0`, else `cnf0`. Found with
  FUN_100ce480(type 7) on actor1 (missing: a debug print, nothing), started by FUN_10056bb0; the op returns 0 (no
  10-tick early resume as 0x24 / 0x5d). Swings: 9672 cni0 = op 05 `at1?` 98 ticks, op 20 on actor2 44, op 2f / 59 70,
  t34 `skaz`, t44 `dcnt`; 1300 cni0 `at0?`, t36 `dcnt`. `dcnt`'s op 09 `damg` runs on the original attacker, whose op
  0x21 uses the original record's scale & 3 *(inferred: LSB sets no hit distortion on a countered swing, so usually
  none)*.
- Spikes `sb00`..`sb09` (actor1 the target): op 20 80 (a spike kill falls 80 ticks later), dolls, generators, sound,
  op 71 at +55. `wapr` (proc kind > 0): op 20 20, op 71 1 at T+21. Op 0x71 n (FUN_1018c870) prints message n of the
  record op 0x2b printed last.

## Knockback: scheduler ops 0x5e / 0xbf (2026-10-24)

- Level = the record's `scale >> 2` (FUN_1005e360; bits 0..1 are the hit distortion). Op 0x5e: mode u16 @8 (0 = the
  level from DAT_1035bc60: speed per tick, decay, constant ticks; level 0 = nothing; no action = 1), pull u16 @0xa,
  explicit speed f32 @0xc a second, decay @0x10, ticks @0x14 (also the bf0? count; 0 loops). Op 0xbf: the same after
  delay u16 @6 x task speed. Table found by its row 1 (dat/tables.rs KNOCKBACK).
- FUN_100aa940 on actor2: refused for applied status 2, 3, 6, 0x26..0x2b, 0x32..0x35, 0x38..0x3e and riding; velocity
  = normalize(reactor - pusher) x speed (any facing); motion `bf0?` with the pusher in front, `bb0?` behind (swapped
  for a pull); no-reaction and busy counters while it runs (ops 0x21 / 0x25 / 0x5a skip it; a knockback kill falls at
  the end).
- FUN_100aab70 per whole tick: move by the velocity (a pull stops 0.9 from the puller), decay once the constant phase is
  over, end at |v|^2 < 9e-6; FUN_100ca8c0: `bf1?` / `bb1?` once when the constant phase ends. Drawn position moved
  directly (no easing, no walk motion), the own player through the walking collision (0x015 tells the server);
  entities ease back to the server's position afterwards (LSB never moves them, inf).
- Monsters have no bf0? / bb0? motions: they slide without one.
- Live: the Forest Hare's Ram Charge (skill 266, knockback 2, file 3910) on Lnxcsfix: level 2 push, bf0 then bf1 at
  tick 5, then idle.

From the research notes:
- Actor fields: +0x80 the no-reaction counter (vt+0x160 / vt+0x164), +0x11c the busy counter (FUN_10083300 /
  FUN_10083310), +0xf8 moved this frame, +0x102 knockback running, +0x114 its motion 4cc, +0x130 the velocity (units a
  tick), +0x140 decay, +0x144 / +0x148 constant-phase ticks left (now / last frame), +0x14c the signed speed, +0x150
  the pusher's position (a snapshot), +0xc4 / +0x5c4 the control position.
- The level: result +0xa is FUN_10185a20's 5-bit scale, bits 0..1 the hit distortion (FUN_1005e350), bits 2..4 the
  level (FUN_1005e360). LSB: the skill's or spell's knockback minus the target's KNOCKBACK_REDUCTION, clamped 0..7,
  none on shadows or evasion; only mob skills, blue magic and pet skills carry one.
- Op 0x5e (asm 0x1005ab63..0x1005ac96): actor1 the pusher (FUN_10062770), actor2 the reactor (FUN_100627d0);
  FUN_100ce180(reactor, actor1) gives the side (0 = in front). Mode 0: FUN_100aa8e0 (level < 8 -> DAT_1035bc60, 12
  bytes a level: speed a tick, decay, ticks); else FUN_100aa940(@0xc / 60, @0x10, @0x14) (0x1032b160 = 1/60). Then,
  for applied status 0, 1, 4, 7, 0x21, 0x2f, 0x30, 0x3f..0x53, FUN_100cd920(4cc, amount 1.0, rate 1.0, count
  (int)@0x14, blend-in 12, fade 12, region 0): mode-0 ops have @0x14 = 0, so bf0? loops until bf1? replaces it.
- DAT_1035bc60 (speed a tick, decay, ticks; then the simulated total ticks and distance on flat ground; bf1? comes
  when the ticks run out): 1: 0.0833, 0.075, 5; 47, 1.41. 2: 0.1667, 0.15, 5; 29, 1.76. 3: 0.1667, 0.15, 10; 34, 2.59.
  4: 0.1667, 0.15, 18; 42, 3.93. 5: 0.1667, 0.125, 30; 60, 6.15. 6: 0.1667, 0.10, 35; 73, 7.31. 7: 0.1667, 0.05, 45;
  123, 10.61.
- FUN_100aa940: ticks 0 -> 1.0; +0x80 and busy go up only when +0x102 was 0, so a second knockback replaces vector,
  timer and motion without stacking the counters. FUN_100aab70 runs from FUN_100a57f0 (the CXiControlActor update);
  the end test |v|^2 < 9e-6 is DAT_1032e83c. While +0x102 is set FUN_100a4ed0 takes the wall sweep (FUN_10181a10, then
  the floor FUN_101814d0), so a push stops at walls and follows the floor, and FUN_100c63d0 skips the 0.125-a-tick
  easing of the drawn position and the walk / turn motion choice (FUN_100c83c0..FUN_100ca730) for FUN_100ca8c0.
- FUN_100ca8c0 (statuses 0, 1, 7, 0x21, 0x2f, 0x30, 0x3f..0x53): the recovery motion (the 4cc's third letter '1') with
  count 1, blend-in 12, fade 24; it holds its last frame, then vt+0x1fc(1) gives the status motion back.
- Motions: race skeleton 7072 bf00 bf01 bb00 bb01 bf10 bf11 bb10 bb11 (region 0 legs, 1 upper body), the skirt files
  7075 / 7076 bf02 bb02 bf12 bb12, the battle files 9672.. bf01 bb01 bf11 bb11 (1831..1852 and 2743..2745 alike); the
  region digit makes them full-body replacements. None in the monster files 1000..3500.
- Op 0xbf: a 0x90-byte task (FUN_10060da0, update FUN_10060e30, dtor FUN_10060c60) counts delay x task speed
  (FUN_1005e590); the motion and level are taken at the op; the destructor pushes (also when the task is killed early
  *(inferred)*).
- Use (DATs 0..120000: 407 op 0x5e, 49 op 0xbf): mob TP files 0xf3c + anim (3906..4401), 50160..51150, 60730..61238,
  86798..87334; 3444..3805 (non-PC weapon skills or blue magic: base not resolved); PC weapon skill files 33474..38083
  and 61453..61744; pet skills 49532 / 49573. 396 are mode-0 pushes and 5 mode-0 pulls (61742, 87321, 87322, 87328,
  87330); explicit: 50383 / 51080 (push 12/s, decay 0.125, 1 tick), 61224 / 86827 / 86828 (pull, the same), 4186 trg0
  (pull 8/s, 25 ticks). Never in DAT 0, the race skeletons or the melee chain.
- Ops 0x21 / 0x25 skip a reactor with +0x102 set (FUN_1005e5f0). FUN_10083230 has nothing to do with the knockback
  motion (it forwards to the entity, FUN_10088250); op 0x5e plays bf0? / bb0? itself.
- Not traced: vt+0x304 / +0x103 / +0x104 in FUN_100a57f0 (other movement modes FUN_100a9fc0 / FUN_100aa1f0; +0x101 is
  a second push kind, FUN_100aad40 / FUN_100aadf0); whether 3444..3805 are blue magic (0xaf0 + anim) or 0xd48 weapon
  skills.

## Engaged menu: Check through the prompt, Conflict rows, Call for help block (2026-10-24)

- FUN_1012b880 Check: engaged, the sub-target prompt over monsters first (FUN_10159440 flags 0x20, LAB_1012bec0);
  otherwise at once. FUN_101347b0 (also /check, /checkname): the id or the target; not the same id again within 2 s
  (DAT_105781c4); c2s 0x0DD only for a player or a monster (+0x120 bit 13), any other NPC nothing. Check is hidden on
  a pet, trust or charmed monster (FUN_1008e150: not a PC, team byte 1).
- Sprint (cmd 0x18), Scout (0x17), Quarry (0x16): Conflict only (FUN_101cc350: our team byte +0x1ff = s2c 0x037 u32
  @0x34 >> 21, 2..99 but 8 / 9 / 0x28..0x2b); Treasure is hidden in Conflict. The rows run /quarry /scout /sprint
  (ids 0x8c..0x8e): c2s 0x01A on us with 0x15 / 0x17 / 0x16, else group 7 0xa7. LSB sends team 1: never shown.
- /blockhelp (0x96, FUN_1012ad00): on / off / toggle, group 9 0xf7 / 0xf8; while set, Right on Disengage prints 0xf7
  with SE 0004. The Call for help toggle itself plays nothing; Switch Target with no candidate plays nothing.
- /say carries flags 0xc3 (not allowed while KO'd, group 7 0x4f); /tell and /party 0xe3 are.
- Live: engaged on a Snipper, Check -> prompt -> one "The Snipper seems incredibly tough." line; a second Check within
  2 s sent nothing.
- Not done: Treasure's `menu    loot` window, the mouse hold (60 ticks on a row with a Right function), the party-list
  cursor cancel on engaging, the inspect window (s2c 0x0C9).

From the research notes:
- Command table 0x1036f240: 12-byte rows {u16 sprite, u8 library, u16 help @4, Right handler @8}. Rows 0x16 Quarry /
  0x17 Scout / 0x18 Sprint: keytops3 0x164 / 0x165 / 0x166, help (group 0xe) 0x254 "Search the area at your feet for a
  Petra." / 0x255 "Obtain information on the location of the nearest Rook." / 0x256 "Temporarily increases movement
  speed."; FUN_1012b880 cases 0x15..0x17 run /quarry / /scout / /sprint (ids 0x8c..0x8e, handlers FUN_1007ee90 /
  FUN_1007eef0 / FUN_1007ef50). None has a Right handler; picking one keeps the menu up with only the generic SE 0002.
- Layout table 0x1036f390: the engaged layout 6 is 12 08 07 19 09 03 0c 18 0b; 0x18 is in layouts 0, 2, 4 and 6, 0x16
  in 0 and 2 only.
- FUN_101cc350(a, b), on our entity (FUN_101cc4f0): +0x1d0 bit 0x400 (FUN_1008e290: +0x1ff in 2..99) and not (a and
  +0x1ff in 8..9) and not (b and +0x1ff in 0x28..0x2b). *(inf: 2..4 Ballista teams, 5 / 6 Brenner, 8 / 9 Monstrosity
  Belligerency, 0x28..0x2b another PvP mode, 0x63 used by FUN_101cc220.)* Other players' team byte comes from 0x00D /
  0x00E u8 @0x29.
- Sprint becomes Scout (0x17) when our +0x1ff is not 5..6 and +0x27c != 0 *(inf: Petra carried)*: +0x27c is printed by
  the `<petra>` tag and written only at asm 0x100a22e4 from u32 @8 of a packet whose u16 @4 holds kind 1 / sub 2 (code
  at 0x100a21c0, not decompiled; *(inf: s2c 0x0E6, Ballista)*). Ours does not parse it (Sprint always).
- Outside Conflict the three commands print group 7 0xa7; in game (mode 0x60) they send c2s 0x01A {own id, own index,
  ActionID, 0}; with no own record the command fails (the ">> /sprint" error echo). Nothing happens on the client
  *(inf: the speed-up is a server status)*; LSB accepts and ignores them.
- Check is also hidden when the target has +0x1d0 bit 0x100 *(inf: an "ally" NPC, +0x12c bit 13)*. Treasure's help is
  0xe 0x1b "Distribute ..." when FUN_10201690() == 3, else 0x1c "Acquire ...".
- FUN_101347b0 in full: the inspect object DAT_105781b8 +0x14e = 1 when called from a text command with the action
  menu closed (DAT_10578170 +8 == 0; its close FUN_101336d0 reopens playermo / mp_pmode when 0); nothing while +0x74
  != 0 (a result window up); DAT_105781c4 is in whole seconds (FUN_100dc130) and reset when the result window closes.
  Entity search: slots 0..0x3ff, then 0x400..0x8ff; +0x13c bit 0x40 and not FUN_10133a40 (a Belligerency team test) ->
  FUN_1007bf30(target, 2, ...) instead *(inf: help 0x327)*; not in the entity table: a second table
  (DAT_10481af0..0x10482eef) the same way. c2s 0x0DD (FUN_100e5660, size 0x10): u32 UniqueNo @4, u32 ActIndex @8, u8
  Kind @0xc; the id is remembered at +0x19d20.
- The engaged pick: first FUN_101591d0 (the battle target, else the nearest monster in front), confirm SE 0009
  (FUN_10158db0), then the saved target and the lock come back (FUN_10159040); a cancel sends nothing and the menu
  reappears. LSB answers a monster check with s2c 0x029 msg 170..178 (174 +-1 defence, +-3 evasion), data (level, 64 +
  difficulty), or 249; nothing past 50 units.

## Action menu: the mouse hold, release confirm, party cursor on engaging (2026-10-24)

- FUN_1012b4b0's tail: with playermo focused and the pointer on a row, the left press sets the hold to 60, holding
  counts it down, and at 0 (not on the release frame) the row's Right function runs (table 0x1036f240 @8: Disengage /
  Call for help FUN_1012acc0, Magic FUN_1012ab00 -> magselec, Chat / Tell FUN_1012aae0 -> chatctrl, not done) and the
  hold starts again; a row change by the mouse restarts it. No sound. Ours times it in real time (1 s).
- FUN_1015de50: the left release over the focused window's cursor row confirms it (ours used egui's click, which
  drops presses longer than 0.8 s); on the window but no row SE 0004. A right release is msg 6, Escape (ours: a right
  click over the menu, so a right drag still turns the camera).
- FUN_1015f3e0(0x20) also runs FUN_10202f00: the party-list cursor (<stpt> / <stal>) is cancelled when we engage, its
  macro stopped. Confirming the target with the menu up runs its open again (FUN_1012ada0): the rows reload, Call for
  help resets, the cursor stays *(inf)*.
- Script steps `ldown:X,Y` / `lup` press and release the left button separately.
- Live (Lnxcsfix): held 1.3 s on Magic -> magselec; a click on Abilities -> the ability types; a right click on the
  menu closed it.

From the research notes:
- In the world the action menu opens only on a left release (FUN_101585f0, result 0x16); a press held 25 ticks (or
  moved 65 UI px²) is a drag whose release only picks. The hold exists only inside the menu.
- Key function 0x8b modes: 1 press edge, 4 held, 5 release. The hold runs while a window has the focus (FUN_1015edb0:
  WM+0x54 set, not type 0xe, not hidden), it is playermo (FUN_1015ed80), and the pointer is inside it (FUN_10118c10)
  over a row (FUN_10118cb0); the open (FUN_1012ada0) and msg 9 (FUN_1012bd10 case 8, the cursor moved by the mouse)
  reset it to 60. After a Right function runs, +0x52 = 1 (help / title refresh). Rows with a handler: 2 / 3 Call for
  help / Disengage, 4 / 5 Chat / Tell, 8 Magic; the same code in and out of combat.
- A toggle row flips once a second while held *(inf; magselec takes the focus, which stops the count on Magic)*. After
  Disengage's hold the release confirms the row now shown, so Call for help runs /help *(inf: no guard)*; after
  Magic's the release is judged against magselec *(inf: SE 0004 with the pointer still over playermo)*. Held on the
  cursor row more than 30 ticks the WM also sends msg 0x1d, which playermo ignores.
- Right release (FUN_1015def0, msg 6) = Escape: engaged, autorun off / the log line off; out of combat SE 0003 and
  close. Middle (0x96) release -> msg 7 when FUN_10123e50(4) (playermo: FUN_1015ee40, the main menu) *(inf: the
  button)*. During a sub-target prompt playermo is hidden (FUN_1015e6e0) and not focused: no hold, no row clicks.
- The party cursor on engaging: cancelled through its callback with 0, its window restored, then FUN_10202d10 /
  FUN_10157780(0, 0) / FUN_10157860(0, 0) and target-system +0x58 = 0; no sound *(inf)*.

## Battle message relations: party and alliance (2026-10-24)

- FUN_1009e700 (30261006_0; the old build's FUN_1009cda0) picks the mode table: caster or target missing -> others
  (0x10359b30); target us (0x10358730); caster us (0x10358330); caster in our party (mode 0 walk, FUN_100e8b80 /
  FUN_100e8c70, not us: 0x10358b30); target in our party (0x10358f30); caster in the alliance (mode 5, everyone
  listed: 0x10359330); target in the alliance (0x10359730); else others. Members match by id (+0x14 vs entity
  +0x78).
- The chat filter (FUN_100abf20): [1] target us or our pet, [0] caster us or our pet, [2] / [3] party caster /
  target (a member's pet too, entity +0x1f6 with +0x12c bit 22 clear: not modelled, we keep no pet index for
  others), [4] / [5] the alliance likewise, [6] / [7] a mob claimed by us or a party member (+0x120 bit 13, claimer
  +0x184; the first test on our entity's +0x188 / +0x130 bit 25 is not modelled), [8] / [9] a PC (id class 0), [10]
  otherwise or a missing actor.

## Blue magic sets (2026-10-25)

Ours: dat/blumagic.rs, client/bluset.rs, magic.rs.

- s2c 0x044 (FUN_100fcb70): 0x9c bytes from @4 kept per side (@5 IsSubJob) only when @4 is the job s2c 0x01B gave that
  side (0x01B @8 main, @0xb sub, not 0x061). BLU block: @8..@0x1b 20 slots (spell - 0x200, 0 empty), u32 stamp @0x1c;
  a new non-zero stamp starts the 60 s lockout (recast slot 0x400, FUN_1022b290); LSB sends 0.
- File 90 (ROM/165/113.DAT): 256 x {idx, set points, description + 1, family 1..19, level, 0 magical / 1 physical}
  for spells 0x200 + idx (points 0: Unbridled, 0xff: placeholders, named "."); descriptions are the d_msg of language
  slot 0x1a (en 55685), entry idx - 1. Points / slots by band ceil(level / 10) (tables 0x10364470 / 0x1036447c), the
  points plus s2c 0x063 type 2 u16 @0xa bits 7..12.
- Magic lists: cast mode lists 0x200..0x2df only when set on the side (main BLU, else sub BLU); FUN_1022cf30 adds
  group 7 0xb7 (the lockout), 0xb5 (not set), and 0x57 for 0x2e0..0x2ff without status 485 / 505.
- Set Spells (blusortw row 3, FUN_101df020; 0x57 without 0x119 or BLU): persona, bluepoin ("%d/%d" right-aligned at
  (x1 - 8, 0x1f), 0x802060a0 once full), bluequip (slots: keytops3 400 + i in the band colour of DAT_1037f1e8, the
  standard icon at +18, the name at +36; the picked slot 0x80804020), bluinven (framesus 130 "Type", group 9 0xe3
  "(Remove All)" in 0x80909040, the known blue spells in mix.dat order with points and the family filter: picked
  0x80804020, set 0x80509050, too dear or too high 0x80404040), bluehelp (name, "(%s - %s) " group 10 0x54 right at
  x1 - 4, the description from (16, 20), group 10 0x55 "Lv.%d  MP cost %d  Blue Magic Points %d"; both sprintf
  formats; the window stays open and empty (FUN_101ec3c0 only clears) off a spell), bluesibo (18 families; rows
  15..18 are families 16..19). The window walk suspends the magic list, blusortw and mgcmenu while it is open.
- Flows: a spell then a slot, or a slot then a spell (bluinven's cursor jumps to the slot's spell; bluequip's to the
  slot holding a picked spell); the same spell in its slot removes it; grey rows refuse (SE 0004), green ones are
  taken; Escape drops a pick (back to the other list) or closes; Num+ swaps the lists with nothing picked.
- c2s 0x102 (0xa4 bytes): @4 the spell (0 to remove), @8 the block's first dword, @0xc + slot the spell (or the
  slots to empty); Remove All lists every set slot. One per second (FUN_100fc3c0), extras dropped; not sent when
  nothing changes.
- Live with injected 0x01B / 0x061 / 0x0AA / 0x044 (Lnxcsfix stays WAR on the server): the screen, help, filter,
  both flows and Remove All send the expected 0x102 (LSB refuses them: not BLU). A real BLU test needs `!changejob BLU`,
  which writes BLU's level.

From the research notes:
- Stamp: FUN_1022b290 keeps the last one in DAT_10667a88; a non-zero value that differs calls FUN_1022b3b0(0x3c), recast
  slot 0x400 (DAT_106679e0, entry 0x400 of the spell recast array DAT_106671e0) = 60 * 60 ticks; 0 resets DAT_10667a88.
  What the value means is inferred (a change counter or the time of the last change).
- The same blocks serve PUP (job 0x12: FUN_100fcbc0(side, 0x1200, i) slot bytes i < 16; FUN_100fcc50(side, 0x1201 /
  0x1202, n) bit n at block +0x14 / +0x34) and COR (0x1100: bits at +4). FUN_100fcd70: the stamp of the first BLU block.
- LSB sends 0x044 (main, then sub, only BLU / PUP sides) at zone-in after 0x01B, on a job change, after every c2s 0x102,
  on merit changes and on Remove All at a level loss.
- File 90 is read raw through the record cache DAT_106631e8 (vtable 0x103390ac): 0x60-byte records, 16 cached, offset
  (idx >> 4) * 0x60. Venom Shell (513) = 01 03 01 01 2a 00; family 15 is unused; 22 ids have points 0xff.
- Families: group 0xc 0x3e + family (1 Aquans .. 14 Beastmen, 15 Elementals unused, 16 Empty, 17 Vorageans, 18 Archaics,
  19 Elementals); type: group 0xc 0x52 + byte 5. Points by band [0,10,15,20,25,30,35,40,45,50,55], slots
  [0,6,8,10,12,14,16,18,20,20,20]. The 0x063 bonus counts whenever type 2 was seen (DAT_10485824 & 2). Level: 0x061 main
  level DAT_10485641 for main BLU, else the sub level DAT_10485643; taken once at the screen's open.
- FUN_1022cf30's order: status (fishing, mounted, healing, sitting, zone flag 0x100), recast, 0x119 / job / level
  (0x57), MP, then for 0x200..0x2df the lockout (0xb7) before the set test (0xb5); 0x2e0..0x2ff need status 0x1e5 or
  0x1f9 (0x57). A typed /ma does not check the set (LSB refuses unset spells). blusortw row 3 is disabled by
  FUN_1022c260 (FUN_10118b60(5, 3)); its Enter (FUN_1022c290) is the only way in: no Mog House or zone rule.
- Open order (FUN_101df020): persona (at 16, 48 as in Equipment), bluehelp, bluinven, bluepoin, bluequip last (it takes
  the focus; inferred). Layouts (file 39542; group / layer / flags): persona 16,48 112x190 windowps 8 (0x10 / 2 / 0x1);
  bluepoin 16,240 112x56 framesus 128 (0x0c / 2 / 0x1); bluequip 130,48 182x190, rows at (3, 6 + 18k) 132x16, framesus
  131 (0 / 2 / 0x20002); bluinven 314,48 182x190 (0x81 / 2 / 0x2); bluehelp 130,240 366x56, grows down to max(56, body +
  40), framesus 132 (0 / 3 / 0x3); bluesibo 384,48 112x298, rows at (16, 6 + 16k) 88x16, framesus 193 (0 / 3 /
  0x200000). Help 0xe 0x27d (bluinven), 0x28b (bluequip rows), 0x28a / 0x69 (bluesibo).
- bluequip columns (DAT_1037f1c4): x 0, 0x12, 0x24, end 0xa0 (FR / DE, no icons: 0, 0, 0x12). Band colour walk: levels
  DAT_1037f1dc [20..90, 99], pts[k] / slots[k] at those levels (bonus included); per set slot used += cost, while pts[k]
  < used k++, count++, then once if slots[k] < count k++. Every slot, empty ones too, takes DAT_1037f1e8[k]: 0x80808080,
  0x80909050, 0x80508080, 0x80806090, 0x80509050, 0x80906050, 0x80506090, 0x80606050, 0x80604010.
- bluesibo rows: keytops3 386..399, 472, 473, 527, 504; Enter on bluinven row 0 resets the filter to 0 first. Only
  message 5 is handled: Escape closes it through the generic handler, the filter left at 0 (inferred).
- Num+ with a pick: bluequip SE 0004, bluinven nothing. Mouse (inferred): a focused list whose pointer is over the other
  list sends itself message 8 (FUN_101262e0, FUN_10118c10 on DAT_104e1d4c +4 / +8), so hovering moves the focus.
- c2s 0x102: the throttle's intervals sit at player +0x43e34 (all 1000 ms); @5 is 0, @6..7 not written (inferred 0).
  LSB: a spell set in another slot empties the target slot and stays where it was; retail moves it (inferred). No
  message on any LSB refusal.
- The registry rows quoted in "Magic / ability sort windows" are one row off: a name's flags, layer and group are in the
  next 0x2c row's fields. Read so: mgcmenu 0x20200000, magselec 0x20001a00, sortyn 0x00200002, inventor 0x00030002,
  magic / ability 0x20001002. The Num+ log-focus skip (flags 0x20000 / 0x20000000) is to be rechecked with these.

## Blue magic sets: live on LSB (2026-10-25)

- Lnxcsfix `!changejob BLU 75` (it knew every blue spell): Set Spells set Maelstrom and Venom Shell (spell first),
  then Metallic Body; each c2s 0x102 got its s2c 0x044 within 0.3 s; 8/45 points; persona's MND +4 from the set traits.
  Enter on an unset spell in the list prints group 7 0xb5. Casting Metallic Body right after a change: LSB answers
  "Unable to cast spells at this time." (its 60 s server recast after any 0x102; no packet, the client stamp stays 0).
  Remove All emptied the three slots (0/45). Back to `!changejob WAR 21`.

## Blue learning (2026-10-25)

- LSB (blueutils TryLearningSpells, at the mob's death with our claim, no call for help): BLU main, within 100, the
  spell's skill cap - 31 <= our Blue Magic skill, then 33 %; one try a kill. The mob's used-move list is cleared
  whenever it is at full HP out of a fight (mob_controller), so a move forced before engaging never counts.
- The user learned Pollen on Testerthree and later found the "learns" line (battle message 419: filter kind 7, every
  table word 0, no screen kind, mode 0x81); it had been missed. The log now records battle messages to and from us
  (debug) and new 0x0AA spell bits (info).

## Weapon skills from NPCs and trusts: the per-race files (2026-10-25)

- FUN_100a9230 (vtable +0x2c0 of all seven actor classes) sends a category 3 / 14 / 15 action through FUN_100d25e0
  whenever the caster is a CXiSkeletonActor (FUN_1002c8f0 walks the class chain from vtable[0]); only other casters
  use the generic file (0xd48 + animation). Every actor class with a model is one: their descriptors (vtable[0] returns
  it, +8 the parent) are XiChocoboActor2, CXiGeomActor, CXiSklFurnitureActor, CXiMannequinActor, CXiDancerActor and
  XiSkeletonActor2 over CXiSkeletonActor, and CXiSkeletonActor itself.
- FUN_100d25e0 takes the race code from FUN_10084420: vtable +0x3b4 true (XiSkeletonActor2 and XiChocoboActor2,
  FUN_100d7410) gives the actor's +0xa0c (set by FUN_100a4b50), else the entity's race byte +0xef. A model-id
  look never writes +0xef (FUN_1009afe0 stores the model at +0xfc and +0xee = 2), so it stays 0 from FUN_1008a350:
  table entry 0, Hume male's files (33227 + animation). Race codes 9 and up load nothing.
- So a trust's weapon skill (LSB: category 3, mob skill 238 Uriel Blade animation 243 for Valaineral, model 3014 on
  an elv_ skeleton) plays 33470, the leap with golden rays and the burst, not 3643 (rings and an orb, the generic
  file). Ours took the per-race files for PC looks only. Now every actor with a model does, race 0 for model looks.
  Its body info byte 9 (the skirt file) is taken as unset *(inf)*.
- The fx-sweep could not see it: it ran each animation's generic file and checked op coverage only.
- Live (Lnxcsfix, West Ronfaure, trust Valaineral on a Wild Rabbit): "skill files [33470]", main / cst1 / mot1 and the
  tbb2 / grw2 / fls2 generators.

## Scheduler op 0xb7: a model NPC's race, and a trust's per-race weapon skill (2026-10-25)

- The per-race skill files (FUN_100d25e0: categories 3 / 14 / 15) index their tables by FUN_10084420: actor vtable
  +0x3b4 (1 only for the PC-look actor, vtable 0x1032d710 / 0x103313e8) ? actor +0xa0c (the look's race) : entity
  +0xef. Race 0 is in every table as Hume male's (DAT_1035f4bc[0] = [1] = 33227).
- Entity +0xef for a model NPC: 0x00E SubKind 0 (asm 0x1009c9d9) sets 3 for models 0x213..0x228, else 0, unless
  +0x12c bit 6 is set. Scheduler op 0xb7 (FUN_10057fb0 case 0xb7 -> actor vtable +0xd4 = FUN_10084740) sets +0xef =
  u32 @8 and that bit (cleared again for 0), so the race sticks over later 0x00E's.
- Valaineral (LSB look 0x0000C60B: model 3014, file 99921, skeleton elv_, 99 bones) has `init` = `01; b7 3`: race 3,
  Elvaan male. We ignored the op, so his Uriel Blade (category 3, animation 243) took Hume male's 33470 instead of
  Elvaan male's 35006, and Hume tracks on the Elvaan skeleton twisted the body apart (npc-shot --model 3014 --motions
  33470 --anim ws1). Now op 0xb7 sets the entity's race (Entity::race) and FxActors::pc reads it, then the model
  range, then 0.
- npc-shot takes --motions (as char-shot) to pose a model with an effect file's motions.

## Casting right after stopping: the position goes first (ours, not retail) (2026-10-31)

- User report: stopping and at once casting (Utsusemi), shooting or using an item is interrupted over and over,
  as though the server saw movement after the action started. Retail has the same behaviour (the user: "a bug we
  copied from retail").
- The client sends one datagram every 400 ms (retail's cadence), the queued commands first and the tick's 0x015
  last. LSB (magic_state.cpp, range_state.cpp, item_state.cpp) starts an action at the position it last heard
  (m_startPos = loc.p) and interrupts on any later 0x015 more than 0.3 away (items: changed at 0.1 rounding), and a
  cast at once when the last two 0x015 were more than 0.3 apart (m_startedMoving from m_lastMoveDistance, computed
  on every 0x015, moved or not). LSB's parse (map_networking.cpp) runs every sub-packet of a datagram whose sync is
  that datagram's, in order, and only then moves client_packet_id. So [cast, 0x015] started the cast up to 400 ms
  back on the run, then moved us: interrupted.
- Ours: when the datagram holds a 0x01A magic (category 3) or ranged attack (0x10), or a 0x037 item use, and we are
  not moving, the tick's 0x015 goes first and twice (client/net.rs add_position): the first moves the server to
  where we stopped, the second leaves m_lastMoveDistance 0, then the action starts there. Moving, the 0x015 goes
  last as before, so casting on the run is still interrupted.
- Live (Lnxcsfix as WHM 30, run 1.2 s, stop, cast at once; `act:autorun`, a test-only script step): old order 6 of 6
  Cures interrupted, new 6 of 6 cast; Potions 4 of 4 "fails to activate" against 4 of 4 used; casting while still
  running interrupted 2 of 2. Ranged attacks not tried live (same path). Test client::net::tests::position_before_
  interruptible_actions.

## Enter on a trust, the action menu's layouts, ninja tools and bursts in the suggestions, the modern Update window (2026-11-03)

- Enter on a target (FUN_101524e0) talks only when the UniqueNo's high byte is 0x01 (not 0x01000000 itself) and none
  of these hold: the target is our pet (player +0x1f6), or our fellow (player +0x29c) while player +0x130 bit 19
  (not modelled), or has +0x12c bit 22; it has +0x1cc 0x100 without +0x12c bit 30; FUN_1008ca40 (not a PC, no 0x100, +0x1fb allegiance 1).
  Otherwise the action menu opens. The 0x00E handler (asm 0x10098ff2 / 0x1009acb2) copies byte 0x28 bit 0 (LSB's
  TrustFlag) into +0x12c bit 22 and byte 0x28 bit 6 into +0x12c bit 30 (asm 0x10098f8c). LSB sends 0x28 |= 0x45 for
  every trust ("this also allows trusts to be despawned") and allegiance 1 (Player); a talk (0x01A action 0) from the
  trust's master releases it. Ours talked to every non-monster NPC and so released trusts; now it follows the rule
  (target::talks_to). FUN_100edd70's direct-talk branch is not modelled.
- FUN_1007aac0's check "an index above 0x6ff needs +0x12c bit 30" is now in event::talk.
- /check's talk (FUN_10130280) tests actor +0x13c bit 10, not traced; ours uses the Enter rule there too *(inferred)*,
  so a trust is checked, not released.
- Action menu layout (FUN_10127790), correcting "Action menu libraries" and "NPC trade": no target 0; an attackable
  target 2; a PC (+0x1cc & 2 clear) or FUN_1008ca40 1; any other NPC 0; doubled, then 6 engaged or + 1 riding. An NPC
  with +0x1cc 0x100 takes layout 7 directly. FUN_10127230 cases 6 / 0x11 / 0x14 (Talk, NPC Trade) show only when the
  target is our fellow (FUN_101c29d0: player +0x29c) and the fellow's +0x16c is not 1. So the Talk row is the fellow's
  "Talk to fellow.", and NPC trade comes from the main menu's Trade (child 7). A trust now gets layout 2: Magic,
  Abilities, Trust, Items (Chat and Trade drop out on an NPC id). Seen live with Kupipi in West Ronfaure: Enter opens
  that menu and she stays; Enter on Laillera (the gate guard) still talks.
- Spell record +0x46 / +0x47 (POLUtils: unknown): +0x47 is nonzero exactly where LSB's spell_list AOE is 1, 2 or 5
  (radial, conal, songs), across all ~890 records, and zero for 0 / 3 / 4 / 6; +0x46 looks like the radius (3, 4, 8,
  11, 15) *(inferred)*. Holy 0, Banishga / Banishga II 1. dat/actions.rs Spell.area.
- Suggestions (ours): a burst takes a one-target spell over an area one, then the highest MP (Holy before Banishga
  II). Ninjutsu are offered only with the tool in the inventory, or with NIN main the universal one (the server's
  rule, LSB HasNinjaTool; the client has no tool table and FFXiMain's spell check FUN_1022cf30 tests none; the spell
  record's MP field is 0 for ninjutsu, while LSB keeps the tool id in its mpCost). Inoshishinofuda 2971 elemental
  (Katon .. Suiton), Shikanofuda 2972 support (Utsusemi, Tonko, Monomi, Migawari, Myoshu, Gekka, Yain, Kakka),
  Chonofuda 2973 enfeebling (Hojo, Jubaku, Kurayami, Dokumori, Aisha, Yurin).
- The Update window had only the classic drawing. It now builds a view (updater::View: frame, line height, texts,
  rows, On / Off boxes, gauge, buttons) that both UIs draw and the mouse reads. The modern one is the kit frame zoomed
  1.35 about the screen's centre for its text, with the lobby buttons and a rounded progress bar. The OK pages no
  longer draw a blank second button. Seen live through a local mock release (VANA_RELEASE_API, FFXI_UPDATE_CHECK=1):
  the pick page and the failed-download page.
- Correction (same day): the talk test above made the Mog House door (the client's actor, 0x1000000) open the
  action menu, since FUN_10158db0 (30261006_0; FUN_101524e0 in 2019) skips 0x1000000 before FUN_1007bf30. The door
  object FUN_101d2cc0 makes (DAT_106631d4) answers by another route, not traced (FUN_101d6000 has no direct caller:
  a method). Ours: target::talks_to lets the door through in the Mog House to event::talk, which opens mogdoor or
  the exit prompt, as before *(route inferred)*. Seen live: Lnxtest, Tab twice, Enter: "Heading outside, kupo?".

## Action menu: which commands show on a target (2026-11-06)

From FFXiMain.dll (Steven's unpacked copy, full_text.asm / all_decomp.c).

- FUN_1012b4b0 picks the layout (table 0x1036f390, 13 bytes each): a target FUN_101cc220 calls hostile takes 2
  (layouts 4 / 5); an NPC (+0x1d0 bit 1) that FUN_1008e150 does not call an ally takes layout 7 when +0x1d0 bit 8 is
  set (FUN_1008e290: +0x12c bit 13, 0x00E @0x27 bit 3, a player owns it), else 0; anything else (players, us, allies)
  1. Layout 7 jumps past the rest (LAB_1012b5fd), so it shows engaged too; otherwise engaged takes 6, and riding
  (status 5 / 0x55) doubles plus one and passes flag 1.
- FUN_1012af30 (jump index 0x1012b2a8, table 0x1012b26c, command - 3) per command: 3 Disengage (Call for help while
  DAT_10578174); 4 Chat, none on an NPC (UniqueNo high byte 1), Tell on any other target; 6 Talk / 0x11 Disband /
  0x14 NPC Trade only on FUN_101cc550 (our +0x2a0: the adventuring fellow, 0x037 @0x48) while its +0x170 is not 1;
  0xa (player layouts' Check) none on us while riding, Fish (0xd) on us when FUN_10177730 and zone != 0xd3, else
  hidden by FUN_1008e150; 0xb Check needs a target, not +0x1d0 bit 8, not FUN_1008e150; 0xc Treasure hidden by
  FUN_101cc350(1, 0), else FUN_1013eff0; 0xd Fish hidden by FUN_101cc350(0, 0), else FUN_10177730 and zone != 0xd3;
  0xe Dig (mount, [S] zones FUN_100fd3a0, +0x123 & 7 tests); 0x10 Invite hidden by FUN_10201f00, else a target other
  than us with +0x124 bit 20 or 21 (0x00D flags1 bit 11 seeking party, flags2 bit 31 auto-party); 0x13 Trade hidden
  by FUN_101cc350(0, 0), else a non-NPC target; 0x16 / 0x17 Quarry / Scout need FUN_101cc350(1, 1); 0x18 Sprint the
  same, Scout with +0x27c; 0x1a Release: FUN_1012aed0, the target's +0x12c bit 22 (trust) and its +0x2a4 master (s2c
  0x067 kind 3 @0x0C) our entity; 0x1b Request a target with +0x140 bit 3 (0x00D flags3 bit 1, recruiting).
  Every other command shows.
- FUN_101cc350(a, b): our +0x1d0 bit 10 (team 2..99), not 8 / 9 when a, not 0x28..0x2b when b.
- FUN_1012b880 (command - 1, table 0x1012bc2c): 0xd "/fish"; 0x10 FUN_100e8fd0 (c2s 0x06E, kind 0); 0x11 group 0xb
  0xb8 yes / no, Yes (LAB_1012bcc0) FUN_1007bf30(target, 1) and closes playermo; 0x1a FUN_1007bf30(target, 1) with
  the menu left up; 0x1b "/partyrequestcmd add <name>" (+0x214 when +0x210, else +0x7c). Talk (6) is
  FUN_1007bf30(target, 0) and closes playermo.
- FUN_1007bf30's second argument reaches FUN_100780a0 / FUN_100780d0 as the action packet's u32 @0x0C (c2s 0x01A
  action 0): 1 releases a trust (LSB checks the trust's master).
- Ours (client/combat.rs): all of the above except Dig's zone and ground tests and Sprint's Scout swap.

## Action menu Items lists usable gear equipped from the Mog Wardrobes (2026-11-05)

- Retail's direct-use list (action menu > Items) rebuilds in FUN_101f1230: the temporary items, the inventory, then
  each Mog Wardrobe in turn (FUN_101effd0 = 8 bags, DAT_103820b0 = containers 8, 10..16), every wardrobe row passed
  through the source's +0x48 (FUN_101f0e30) and +0x50 (FUN_101f0d20) filter: crystals, Maze Tabulae, non-gear with
  record flag 0x400, and gear that is equipped (FUN_10131f10) with charges. The main Items list's source has
  +0x40 = FUN_1012e4e0 (returns 0), so it stays inventory only.
- `items::listed_at` appends the wardrobe rows for the direct list, so enchanted gear kept in a wardrobe (Chariot
  Band, warp rings, experience rings) can be used from the menu; the ready /
  not-ready colour reads the row's bag's extdata, and Enter sends c2s 0x037 with that bag (LSB accepts
  wardrobes 1..8). The Modern UI list and its right-click Use take the same rows.

## Our engage is never held (2026-11-14)

- Retail copies the server status (+0x16c) into the applied one (+0x170) only when the entity's busy counter (+0x11c)
  is 0 (FUN_1008e9a0 -> FUN_1008b460, asm 0x1008b4a6: ECX = entity +0xa0, the actor; FUN_10083320 reads its
  entity's +0x11c), unless actor +0x100 (Conflict teams only, FUN_1008e290: +0x1ff in 2..99). Every hold a monster
  puts on its target raises that counter: op 0x56 / 0x20 through FUN_100601f0 -> FUN_10083300 -> FUN_100a4140. An
  Orcish Farkiller's shot (category 11, effect 3916) holds its target 160 ticks (op 0x56), its swings 48 (op 0x20),
  so being shot at kept our engage parked for seconds, and our first rounds landed before the draw (user, Davoi: "the
  weapons haven't been drawn yet").
- Ours: the 0x037 handler applies our own idle -> engaged change at once whatever holds us; every other change (the
  disengage, death) still waits for the holds *(ours, on the user's word against the decompile's parking)*. The log
  prints "status N parked (was M): <holds>" when ours is held (combat::held_why, Effects::held_by). Live (Lnxcsfix,
  Davoi, an Orcish Farkiller's shot holding her until about 43.05 s): /attack at 42.08, engaged and drawing at 42.42,
  the first round at 45.19 with its swing.

## Check while engaged: Ctrl+C and the battle menu's Check at once (2026-11-10)

Issue lenonk/vana-client#176.

- Ctrl+C (FUN_10130280) checks the target at once, engaged too: that function has no prompt. It takes the target
  (FUN_10152f20), does nothing while the inspect window is up (+0x74) or for the same id again within 2 s, talks to
  an NPC with +0x13c bit 0x400, and checks a player or a monster (+0x120 bit 13) with c2s 0x0DD. Ours went through
  the battle menu's Check and so opened the sub-target prompt while engaged.
- The battle menu's Check (30261006_0 FUN_1012b880 cases 9 / 10) opens the sub-target prompt over monsters
  (FUN_10159440 with LAB_1012bec0, flags 0x20) when the player actor's +0x170 is 1, else checks at once. Ours checks
  at once there too (user, 2026-11-10), and Monstrosity's Check likewise; `SubThen::Check` is gone.
- Seen live (Lnxcsfix, classic, West Ronfaure): engaged on a River Crab, Ctrl+C and the menu's Check each gave "The
  River Crab seems too weak to be worthwhile." with no prompt; the help bar kept the Check row's help.

## Disengaging: `bntg`, `klbt`, `hwat`, and dying with the weapon out (2026-11-10)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 134 ("Motion schedulers bntg / klbt / hwat / res0; the move direction for atr / atb / atl", MODLOG
"PC battle motions", Open). Addresses are FFXiMain.dll 30261102_0, read in the decompile and the disassembly; every
function named here is unchanged from 30261006_0.

- Already built since the row was written: `res0` / `res2` ("/heal: sitting down and standing up", 2026-11-05), the
  moving swing's direction ("Swings while strafing: by the move's quarter", 2026-11-07), and the lock-on release when
  the status leaves 1 (FUN_10158c30(0) on the target object DAT_10579924, called from state 3; ours target::update).
- The entity's machine FUN_1008b460 (state byte +0x1bc) runs twice a frame from FUN_1008e9a0: before the applied
  status +0x170 takes the server's +0x16c, and again after (0x1008eb40 / 0x1008ec68). The engaged part:
  - State 3 (engaged, files in, weapon drawn) stays while the applied status is 1 or 3 (0x1008b7c4 / 0x1008b7cd). So a character
    who dies engaged keeps the battle files and the weapon in the hand, and sheathes when the status leaves 3 (a
    raise). On leaving: our lock-on is released, `bntg` starts through vtable +0x298(name, 0, 0) (FUN_100cee40:
    the actor's files, then DAT 0; FUN_10056c70 with no second actor), FUN_100d14c0 loads the normal skirt file
    (FUN_100d2d70, tag 5, when it is not on the list) and the normal upper-body file (FUN_100d2e30: skeleton + 1 +
    info[5], tag 0) on top of the list, plus the riding files when the new status rides (FUN_100d2800). Then state
    0x11, or 6 when the new status is healing (0x21 / 7).
  - States 0x11 and 6, from the next frame once the model is ready (FUN_100d12d0), without testing the status again:
    `klbt` (no second actor), "out N" (FUN_100d2ef0), `hwat` with the actor as second actor, +0x7d8 = four spaces,
    vtable +0x31c(0, 0) (sheathed), FUN_100cf160 (every glow off). 0x11 goes to state 5, 6 to state 7.
  - State 5 (the second call of that same frame at the earliest): once the model is ready and no `waot` runs on the
    actor (vtable +0x2a0), state 0 and FUN_100d44b0(1), which takes every tag-1 file (the battle files) off the list
    +0x7e4. State 7 does the same and starts `res0`.
- The schedulers are all in DAT 0 (`syst/acti`), and nothing else in the game files holds them except an unrelated
  `klbt` in effect file 70783 (a byte search of every DAT
  for the four names):
  - `bntg`, 300 ticks: op 0x07 for 300, no reactions (+0x80) on actor1. With +0x80 up FUN_100c83c0 picks no new
    status motion either, so the battle stance holds until the sheathe starts.
  - `klbt`, 10 ticks: waits 10, then op 0x5f `bntg` (0x10059b95): FUN_10056eb0 deletes every scheduler task of that
    resource, whoever it runs on, so one character's `klbt` also ends everyone else's `bntg`.
  - `hwat`: three op 0x75 with no length and no engaged gate: wep0 shown, wep1 shown, wep2 hidden. It is also the
    op 0x03 child of 2,049 swing schedulers (`atk0`, `cnt0`, ...). At the sheathe it undoes what a cast's `hwmg` or a
    shot left hidden, since the sheathe's op 0x07 keeps FUN_100c83c0 (which would show them) from running for
    its 72 ticks.
  - `waot`, 50 ticks of nothing. Only the dual wield sheathes start it (op 0x03 at tick 0 of the 34 "out N" in the
    24 dual wield battle files, ROM/108, 110..112, 114..116): their second hand's scheduler is looked up at tick 36
    (op 0x84), so the files have to stay on the list that long. A single weapon's "out N" plays its one
    motion at tick 0 and its files go off the list in the same frame.
- A hold is a child task of the scheduler that made it: ops 0x07 / 0x08 build FUN_100607e0 and ops 0x1f / 0x20 / 0x59
  FUN_100601f0 / FUN_10062650 with the scheduler task as parent (FUN_10074790 -> FUN_100747d0), the constructor
  takes the actor (vtable +0x160) and the destructor FUN_100608b0 lets it go (+0x164). Deleting a task deletes its
  children first (FUN_10074ad0 -> FUN_10074890). So a scheduler killed by op 0x5f or a stop gives its holds back
  at once; one that runs out has holds no longer than itself (its length is the longest op end, FUN_10056ae0).
- Ours now:
  - `actmotion::update` follows the states: the frame the status leaves 1 / 3 starts `bntg`
    (`Effects::on_scheduler_alone`); the next frame runs `klbt`, "out N", `hwat` and the sheathe; a status of 3
    keeps an engaged actor's files and drawn weapon (`Battle::held`), so the sheathe plays after a raise instead of
    at the moment of death.
  - A killed scheduler's holds already end with it (`task_holds` carry their task's uid), so `klbt` ends `bntg`'s
    hold.
  - Battle files retail has taken off the list become `Kind::Sheathed` (two frames after the sheathe starts, for our
    effect queue, and not while a `waot` runs on the actor): the sheathe's motions still resolve from them, standing
    in for the motion player's reference, but scheduler lookups (`actmotion::scheduler`, `scheduler_names`,
    the effect system's file list) no longer see them, so a swing that arrives late finds no `ati?`. They are dropped
    when the sheathe's play ends.
  - `rest::update` starts `res0` only after the sheathe (state 6 before state 7) and its `waot`.
- Not done: FUN_100d14c0's reload order (ours never takes the normal files off, and no name both lists hold is
  looked up while the sheathe's holds run); an actor whose status leaves 1 while its battle files are still loading
  (retail plays "in N" and then sheathes; ours draws nothing).
- Tests: fx::tasks::skillchain_tests::klbt_ends_bntg (DAT 0: the 300-tick hold, the kill at tick 10 from another
  actor's `klbt`, `hwat`'s three weapon ops),
  client::actmotion::tests::sheathed_files_keep_motions_only and battle_held.
- Not checked live: disengaging in the middle of a cast (the weapons should show through the sheathe), dying while
  engaged (weapon stays in the hand) and the sheathe after a raise.

## Status effects: what the client does by effect id (2026-11-12)

Every reader of our own effect list in FFXiMain 30261102_0, and what ours does. The list is `DAT_10486be0` (32 x u16,
0xffff empty; written by s2c 0x037 in FUN_1009d0f0 as `id & 0x3ff`, reset by FUN_10093720). Its readers: FUN_1021fc80
(has effect, 9 callers, all below), FUN_10101e50 (MP cost), FUN_101021a0 (job rule), FUN_10102430 (valid targets),
the buff window FUN_10229200 and the cancel FUN_100a0590. The ids are `dat::effect`.

### Bind: speed 0
- The client never reads Bind (11). The server roots a player with Speed 0 (LSB's bind sets the base speed 0, so
  0x037 carries 0 into actor +0x15c). FUN_100a6240 takes vt+0x1a0 as it is (x2 riding, at most 30); the move vector
  is the input times it, so at 0 it is the no-input path: +0x598 = 0, no step, and FUN_100a8000's locked / strafe
  speeds scale the same zero vector. Autorun's vector is first cut to the tick's move (zero) and the
  `|vector| <= 0.001` test ends it. The tail after LAB_100a6e57 still turns a free, unlocked third-person heading to
  the input by the camera.
- Ours took Speed 0 as "not set" (5.0). Now 0 is 0 (`run_speed`), autorun and /follow end (`autorun_ends`), no step
  in any mode and the keys turn us in place (`rooted_step`). Live: bound, autorun stayed put for 3 s; the build
  before moved 5.3 units.

### The other readers
- Log-out / shut-down prompts (FUN_10161fc0 / FUN_10161f30, main menu rows 0xb / 0xc, callers FUN_10160960 /
  FUN_101609f0) open only when FUN_10096270 passes: K.O. 0, sleep 2, petrification 7, stun 10, terror 28
  (`prompt_held`; they opened under any effect).
- Recast at our cast's end (FUN_1022b330 / FUN_1022c940): none under Chainspell 48 or Spontaneity 230.
- The magic check FUN_1022e540, job rule FUN_101021a0 (`Actions::can_cast_now`): +0x44 bit 5 GEO main only; bit 3 on
  SCH needs Tabula Rasa 377; bit 4 needs Elemental Seal 79 unless the main job is RUN (23); bit 2 on SCH needs the
  addendum of the spell's school (White 401, Black 402) or Enlightenment 416. A job failing its rule leaves the spell
  to the other job (bits 4 and 5 are main-job tests only), then to the job points.
- MP cost FUN_10101e50 / FUN_10102050, rounded up each step by FUN_10102180 (`dat::actions::mp_cost`; magic check,
  magic list, ability check and list for cost kind 6): Manafont 47 or Manawell 229: 0. White under Light Arts 358 or
  Addendum: White 401: 90 %, Penury 360 50 %, Accession 366 x2 on +0x44 bit 0; without the arts Tabula Rasa 377 90 %,
  else Dark Arts 359 / Addendum: Black 402 120 %. Black mirrored (Parsimony 361, Manifestation 367 on bit 1).
  Abilities (type 99): Apogee 583 150 %.
- Valid targets at the magic list's pick FUN_10102430 (`dat::actions::spell_targets`): Pianissimo 409 widens a
  self-only song to the party, Entrust 584 a self-only geomancy spell without +0x44 bit 5.
- Ability check FUN_10224b70: Saber Dance 410 refuses the row opening list 0xc, Fan Dance 411 list 0xb (code 0xc ->
  table 0x10386124[0xc] = 0x1e -> 0x103763b0[0x1e] = message 7 0xbd). The caller refuses before the row's +0xe
  sub-list test, so the Waltz / Samba list does not open. Trance 376 skips the TP cost (kind 3, 0x178), Manafont 47
  the MP cost (kind 6).

### Not built
- The area display (config 0xc0; FUN_1022cef0 for spells, FUN_10224ac0 for abilities) and its effect rules
  (Pianissimo, Convergence, Divine Seal, Diffusion, Accession, Manifestation, Theurgic Focus, Elemental Seal, Majesty,
  Widened Compass, Entrust, Contradance): ours has no area display.
- `can_cast` is called with 0 job points everywhere, so the job-point branch never passes. Retail also takes our
  Speed from a 0x00D with our own index (FUN_10099ae0); ours from 0x00A and 0x037 only.

## Battle messages name merit, job point and alter ego point entries; modern Status says alter ego points (2026-11-18)

<!-- dll-build: 30261102_0 -->

**Retail.** Battle message 828 (file 7027, language slot 0x63) is `7f b7 00 attribute increased to 12 01.`: retail
answers each alter ego point upgrade with s2c 0x029, Data the attribute id (8 Max HP .. 18 Magic Skills), Data2 the
new level (checked against retail captures), and FUN_100c1650 prints `7f b7 n` as the name of work[n] from the alter
ego point names (language slot 0x20, entry 2 * id), `7f b0` / `b1` the same way from the merit and job point names.
So retail logs "Max HP attribute increased to 2." Our battle expander skipped those codes and logged
" attribute increased to 2."

**Ours.** `battle::Ctx::texts` carries the point names (`event::point_texts`, the tables dialogue lines already use)
and `7f b0` / `b1` / `b7` read them as `dialog::expand` does; `7f b5` reads the Monstrosity names the same way.
Every battle line in the client, and the mods' battle message expand, takes its context from `combat::ctx`, which
fills the name tables and our name. World keeps one copy of the tables while the game data stays the same, so each
point, Monstrosity or grammar table is read from disk once.

**Modern Status page.** Row 13's English help since build 30261102 (menu message file 55651) is "View Faith Points
and change Celestite for each alter ego type.", keeping the Japanese name; every other English line says alter ego
points. The modern page shows "alter ego points" there; the classic window keeps retail's text.

Tests `point_names`, `alter_ego_upgrade_line` (game data), `alter_ego_help`.

## Trusts' jobs: none from the server or FFXiMain; ours by model (2026-11-28)

FFXiMain 30261006_0.

- Three handlers write a party record's jobs (+0x69 main job, +0x6a level, +0x6b sub job, +0x6c level, +0x6d master
  level): 0x0DD (LAB_100ea380, packet @0x22..0x27), 0x0E2 (LAB_100ea560 at 0x100ea663, the same bytes) and 0x0DF
  (LAB_100e9cb0 at 0x100e9de2, @0x20..0x25). None has a trust branch. A server may leave them 0 for a trust; LSB fills
  them (s2c 0x0dd_group_list.cpp, 0x0df_group_attr.cpp). No other packet about a trust carries a job: 0x00E gives its
  model and name, 0x0C8 its id, index and flags, 0x067 its owner, 0x02D its call line (message 711).
- The only reader: FUN_102028a0, the party window's row helper while Rearrange holds the cursor (DAT_106643e8, set by
  FUN_10202d60). It packs slot +0x6d / +0x6f (jobs) and +0x6e / +0x70 (levels) into a kind 0x40 record for
  FUN_101ca6c0, which draws a job only for 1..0x16. Member List and Level Sync take jobs from search results.
- The trust test FUN_10201eb0 (slot used, ActIndex > 0x6ff) gates the TP number, Focus and the trusts-only counts,
  never a job. No table in .rdata / .data maps a trust (spell, number or model) to a job.
- Trust spell records: nothing reads +0x52 (a u16 stepping by 4 from 11000) or +0x54 (the trust's number). +0x3e is
  the auto-sort key, +0x40 the list icon (22 for all), +0x42 the HD icon *(inf: a role mark, not a job: shields for
  tanks, swords, bows, staves, clubs, banners; the sort key follows the same grouping)*.
- Ours: data/trusts.txt (spell, model, main, sub), from BG-Wiki's Trusts list, keyed by model (unique per trust,
  Shantotto II apart from Shantotto). client/trusts.rs `shown` gives a member's jobs, the table's for a trust whose
  main job came as 0 (levels 0). The modern party and alliance rows and `game.party()` use it; the roster keeps the
  server's bytes, so the classic Rearrange row draws what FFXiMain would.
