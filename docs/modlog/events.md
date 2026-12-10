# Events and cutscenes

Event DATs and the event VM, its ops, dialogue and event text, cutscene cameras, event areas.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## NPC talk, event packets, zone dialogue text and the dialogue window

FFXiMain addresses. Incoming handler offsets count from the packet start, including the 4-byte header.
Inferred items are marked *(inf)*.

### Packets

Handlers are registered by `FUN_100f9460(id, fn)` → `DAT_104cd384 + 0x3e4f4 + id*4` (id < 0x11f), at 0x10092cb7..0x10092db0.
Outgoing packets: `FUN_100f9480(id, prio, 0)` allocates, `FUN_100f9590(pkt, size, 0)` sends.

**c2s 0x01A action.** Builder `FUN_10077120` (alloc at 0x10077129), size 0x1c. Fields:

| Offset | Field |
|---|---|
| +4 | u32 target UniqueNo |
| +8 | u16 target ActIndex |
| +0xa | u16 ActionID (Talk = 0) |
| +0xc..+0x18 | u32 ActionBuf[4] |

The 5-argument wrapper `FUN_100770f0(actindex, uniqueno, action, buf0, prio)` zeroes buf[1..3]. It has 27 call sites; the one for the Talk menu entry was not singled out.

**s2c event start: 0x032 (`1009e8a0`), 0x034 (`1009e970`), 0x033 (`1009ea60`).**

- Requires the game state `*DAT_10444110 == 0x60`. If `DAT_10475440` is already set, the handler prints group 9 message 0x81 instead.
- Sets `DAT_10475440 = 1`, `DAT_1046d210 = Mode | 0x2000`, `DAT_1046dacc = EventPara2`.
- **Hook:** `FUN_100ad2c0(EventNum, EventPara, EventNum2, current zone @ DAT_104cd388+0x365a6)`. Field offsets are +0xa / +0xc / +0x10 for 0x032 and +0x2a / +0x2c / +0x30 for 0x034.
- It then stores: `DAT_10473574` EventNum, `DAT_1046d20a` event id, `DAT_1046e0ac` UniqueNo, `DAT_10470522` ActIndex.
- 0x034: num[8] → `DAT_10475df8`.
- 0x033: String[4][16] → `DAT_10476300 + n*0x100`, mirrored to `DAT_104758b0`. With Mode & 8, Data[8] @+0x50 → `DAT_10475df8`.

**`FUN_100ad2c0`** resets the VM state and picks the file zone:

- Current zone outside 1000..0x513: EventNum when EventNum2 == EventNum, else EventNum2 + 1000.
- Inside that range: current zone + 1000.

It then loads two files:

- **Event file**, `FUN_100ad140`: z<256 → 5820+z; <1000 → z+0x14aff; <2000 → z+0xde31; else z+0x1004b.
- **Dialogue file**, `FUN_100ac7b0`: English 6420+z / 85591+(z-256) / 57945+(z-1000) / 68511+(z-2000). Japanese bases: 6120 / 85291 / 57913 / 68211.

**s2c 0x036 talk (`1009f590`).**

- Text = `FUN_10094d20(8, MesNum & 0x7fff)`. Kind 8 resolves to `FUN_10094c90` → `FUN_10094aa0(DAT_1047547c, id)`, the zone-resident dialogue.
- Type → colour/mode via `DAT_1035056c`.
- With the name: `FUN_100abbb0` ("%s : " + text). With MesNum bit 15 set: `FUN_100abc30`, no name.
- Both build a 0x1304-byte message object (`FUN_100c0e70`):

  | Offset | Content |
  |---|---|
  | +0x621 | text |
  | +0xbfe | speaker ActIndex |
  | +0xc00 | target |
  | +0xc50 | work[5] (`DAT_10474618`) |
  | +0xc64 | num[8] |
  | +0xc84 | num[8..40]: the VM's G registers 0x1700..0x171f (`DAT_10488980`), copied by `FUN_100c2e20` for every message |
  | +0xd04 | strings |

- The queue is processed by `FUN_100c1420`, which runs the expander `FUN_100bf790`. `FUN_100c14d0` sends the result to the log (`FUN_10124050`) and plays the speaker's talk motion for modes 9/0xb/0x32/0x2cf/0x2d.

**s2c 0x027 (`100a0460`).** Same path, with Num1[4] / String1 / String2 / Num2[8].

**s2c 0x052 release (`100a06f0`).** Behaviour by mode:

| Mode | Effect |
|---|---|
| 0 | `DAT_10473068 = 1`, `FUN_10085ee0` (release) |
| 1 | `DAT_10472bb0 = 0` (update acknowledged) |
| 2 | Cancel if the id == `DAT_1046d20a` |
| 3 | `DAT_1046d180 = 0` |
| 4 | `DAT_10475441 = 0` (fishing) |

**s2c 0x05C (`1009e790`).** num[8] → `DAT_10475df8`.

**s2c 0x065 (`1009d970`).** Calls `FUN_1009d500(..., mode @+0x1c)`, the same body as 0x05B WPOS (`1009d4e0`).

**c2s 0x05B event end / update**, size 0x14. Builders: update at `1009ebb0` (Mode 1), end at `1009ed00` (Mode 0). Fields:

| Offset | Field |
|---|---|
| +4 | UniqueNo `DAT_1046e0ac` |
| +8 | EndPara: `DAT_10475df4` (the option), or 0x40000000 when `DAT_1047462c` is set |
| +0xc | ActIndex `DAT_10470522` |
| +0xe | Mode |
| +0x10 | EventNum `DAT_10473574` |
| +0x12 | EventPara `DAT_1046d20a` |

The end builder then sets `DAT_1046d20a = 0xffff`.

**c2s 0x05C** (`1009ec80`), size 0x20:

| Offset | Field |
|---|---|
| +4 / +8 / +0xc | x / y / z |
| +0x10 | UniqueNo |
| +0x14 | EndPara |
| +0x18 | EventNum |
| +0x1a | EventPara |
| +0x1c | ActIndex |
| +0x1e | Mode = 1 |
| +0x1f | dir |

**Flow (Southern San d'Oria, Ailevia → `startEvent(615)`):**

1. c2s 0x01A action 0.
2. s2c 0x032 (event 615, zone 230).
3. The VM runs. A choice opcode (`FUN_100b0960`) sets `DAT_10475df4`.
4. c2s 0x05B Mode 0 with EndPara = option.
5. LSB runs `onEventFinish` and sends s2c 0x052 mode 0 to release.
6. An `onEventUpdate` round trip is c2s 0x05B Mode 1, answered by 0x05C params, then 0x052 mode 1.

### Zone dialogue DAT

Zone 230 is file 6650, with 16553 entries.

- u32 at +0 = size | 0x10000000.
- From byte 4, every byte is XOR 0x80 when byte 3 == 0x10.
- Then a table of u32 offsets relative to +4; count = off[0] / 4.
- Loaded by `FUN_100890c0`, decoded by `FUN_10089180`, read by `FUN_10094aa0` / `FUN_10094ad0`.

**Install / LSB mismatch.** The installed DATs are older than LSB's IDs.lua. The shift is piecewise: +7 around 6431..6503, +29 at 6702, +43 from about 6832. For example, TAUMILA_DIALOG 8002 is DAT 7959, and ROSEL_GREETINGS 7810 is DAT 7767. The install has to match LSB's client version (30261006_0), or text and event ids are wrong.

### Control codes (`FUN_100bf790`; lengths from the same function, display meaning from `FUN_10123060`)

**Plain bytes:**

- Bytes ≥ 0x80 are 2-byte Shift-JIS.
- 00: end.
- 07: newline.
- 0b: choice marker, copied through. `FUN_100b0960` takes the text before it as the question and each 07-separated line after it as an option.
- Other bytes < 0x20 without an entry below: 1 byte, copied through.

**Codes with arguments** (num = msg+0xc64, work = msg+0xc50):

| Code | Length | Meaning |
|---|---|---|
| 01 len kind args… | 2 + len | English grammar block (`FUN_100bc8a0`). See below. |
| 02 / 03 lo hi | 3 | Set `DAT_10476f98` / `DAT_10476f9a`; 03 also calls `FUN_10132030` |
| 05 n | 2 | Kind-2 text (combat skills, slot 0x60) of work[n] (FUN_100964a0(2, ..)) |
| 08 | 1 | Player name (entity +0x7c / +0x210) |
| 09 | 1 | Speaker name |
| 0a n | 2 | num[n] as "%d" |
| 0c n | 2 + `[a/b]` | num[n] picks an alternative (`FUN_100bbc10`) |
| 0d / 0e n | 2 | Plays SeSep se id work[n] / num[n] (FUN_100382c0, pan 0x40, volume 0x7f) as the line is built |
| 10 / 11 n | 2 | Name of work / num (`FUN_100bbaf0`) |
| 12 n | 2 | work[n] "%d"; with separators (FUN_101c9440) only for languages 2 / 3 |
| 13 0/1 | 2 | |
| 14 n | 2 | "%d:%02u:%02u" |
| 16 / 1a n | 2 | Name: id < 0x100 → `FUN_100bba90`, else group 7 (id − 0x100) |
| 17 n | 2 | Player emote motion ("exp0exp1gak0…") |
| 18 / 19 n | 2 | Roster name (G+0x57d8 +2): 18 the record whose MemberNumber (+1) is n, n = 0 ours (FUN_100e8df0); 19 record n (FUN_100e8db0); none -> nothing |
| 1c n | 2 | Event string n (msg+0xd04+n*0x100) |
| 1d | 1 | Compass direction of the speaker (group 0xf) |
| 1e xx | 2 | Colour, copied into the line (MODLOG "Log lines: in-line colours and indents") |
| 1f xx | 2 | Message mode, sets msg+4 |

**Grammar block arguments** (`FUN_100bbd20`): a byte with 0x40 set is slot b & 0x3f. A low-6-bit value of 2 is an index packed 7 bits per byte over the next 3 bytes.

**Grammar kinds:**

- **0x20..0x28: items.** Records are 0xc00 bytes (`FUN_101550f0`). Form by (kind − 0x20) % 3: name / with article / plural. Source: index / num / work.
- **0x30..0x35 and 0x42..0x44: names through `FUN_1014e180`** *(inf: key items)*.
- **0x03 / 0x04:** count.
- **0x37 / 0x38:** group 0x14 text.

**7f sub-codes:**

| Code | Length | Meaning |
|---|---|---|
| 7f 31 | 2 | **Prompt**: the log line waits for a key (type 0x8001) |
| 7f 32 / 7f 33 | 2 | Types 0x4002 / 0x4001; 33 also eats a following 07 |
| 7f 34 n | 3 | **Wait** n×60 ticks (0x8002) |
| 7f 35 n / 7f 36 n | 3 | Timed waits, types 0x8003 / 2 |
| 7f 37 | 2 | Type 1 |
| 7f 38 lo hi | 4 | Wait, u16 (0x8002) |
| 7f 80 x | 3 | Article / count mode |
| 7f 81 n | 3 | Linkshell Concierge slot num[n]'s shell name (DAT_10488b08 x 16, s2c 0x048; FUN_100bda90) |
| 7f 84 n | 3 | List of set bits as group 3 names |
| 7f 85 | `[m/f]` | Player gender |
| 7f 86 / 7f 92 n | `[..]` | Plural of work / num |
| 7f 87 / 7f 88 | `[..]` | |
| 7f 8f n | 3 | Job ability work[n] (FUN_100bd960: ability id + 0x200) |
| 7f 90 / 7f 91 | `[..]` | Speaker / target gender |
| 7f 93 | 2 | String at msg+0xc10 |
| 7f 94 / 98 / 99 / 9a | 3 | num[n] "%02d" / "%03d" / "%04d" / "%05d" |
| 7f 95 / 97 | 3 | "$%x" of num[n] / work[n] |
| 7f 96 | 3 | "%" and num[n]'s binary digits from the top set bit |
| 7f 9b | 3 | work[n] (unsigned) x 0.1 "%.1f" |
| 7f a0..ab | 3 | Vana'diel date / time parts |
| 7f b0 / b1 / b7 | 3 | Name of work[n] (u16): b0 merit (FUN_10161070: below 0x20 the category at that list position, else the file-88 record keyed n; string 2 x name id of slot 0x1d), b1 job point (slot 0x1e, 2 x id), b7 alter ego point (slot 0x20, 2 x id) |
| 7f b4 | 3 | work[n] clamped to 0..999999999 with separators, group 10 0x5f "%s gil" |
| 7f b5 | 3 | Row num[n] (i16) of language slot 0x21 (Monstrosity: "Main Job: Warrior", feral skills; FUN_100bd9b0) |
| Other 7f xx | 2 | |

**Decoded examples from zone 230:**

- 2 "Care to learn about Mog Houses?{choice}Sure! / No, thanks.{next}"
- 7959 "I am Taumila, the owner of this establishment. …{next}"
- 7768 "… Prince {select num4}[Trion/Pieuje] …"
- 7811 "If you bring me three {item pl num0}, …"

### Dialogue window

- **Speech goes to the chat log**, not to a separate box. The window is "menu    logwindo" (39542), at (16,298), 366x134, bottom-anchored. Its background is windowps sprite 0.
- **Prompt arrow:** cursor library "anc     kaipage" (child 1, 10x11). There are 6 frames from the "anc     btwait" texture: a brown down-pointing arrow. They advance one per draw (`FUN_101212b0`); `FUN_1015ad10` draws them with `FUN_1011c470(x, y, 0x80808080)`.
- **Choices:** "menu    query", at (16,208), 366x88, windowps sprite 11, cursor anc_s.
  - Rows are at (28, 28/48/68), 132x16, keytops3 50.
  - 3 rows are visible and scroll.
  - Width = max(text, option + 0x4c).
  - The hidden-option mask is `FUN_100ada70(5)`; the default cursor is `FUN_100ada70(3)`.
- **Wrapping:** `FUN_10123060` wraps a message (`FUN_101267f0`, width from `*(short*)(DAT_105dc3e4+0x32)`). After 4 lines it splits the message and continues it.

### Prototype

- **`dat/dialog.rs`:**
  - `file_id(zone)`
  - `Dialog::load(&DatIndex, zone)`, `get(id)` (readable `{tags}`), `raw(id)`, `len()`
  - `readable()`
  - `expand(raw, &Ctx)`: player / speaker / num / strings / `[a/b]` / gender, with prompt and choice split
- **`dialogshot.rs`:** `dialogue-shot --out P [--zone 230 --id 7959 --speaker Taumila --choice ID --frame N]`. It draws:
  - logwindo with "Speaker : text" in the game font, wrapped;
  - the kaipage arrow after the text when the line ends in 7f 31;
  - with `--choice`, the query window with the question, options and the anc_s cursor;
  - a 4x strip of the arrow frames at `P.arrow.png`.
- **Apply script:** `tools/apply_dialog.py TREE`.

## Event scripts: event DATs, the event VM, cutscene cameras (event-dump, event-ops, cs-shot)

Decompiled from FFXiMain (unpacked); every address below is in the Ghidra corpus. Packets, dialogue
text and the window are in the dialogue entry (modlog_dialog.md); this entry is the script side.

### Flow of one NPC talk
1. Client sends 0x01A action 0 (Talk) to the NPC.
2. LSB answers 0x032 / 0x034 (event with 8 params) / 0x033 (string event). The handlers
   (1009e8a0 / 1009e970 / 1009ea60) call `FUN_100ad2c0(EventNum, EventPara, EventNum2, zone)`, which
   loads the zone's event DAT (FUN_100ad140) and dialogue DAT (FUN_100ac7b0) and starts the VM.
3. The VM runs the NPC's script for that event id (the LSB csid).
4. Op 0x43 sub 0 sends 0x05B mode 1 (update) and sub 1 waits for the server's reply; op 0x47 sends 0x05C
   (position). Op 0x21 ends the event: FUN_100b1850 -> FUN_100acf20 -> FUN_1009ed00 sends 0x05B mode 0
   with option = zone work Z1 (DAT_10475df4), or 0x40000000 when the event was cancelled.

### Event DAT
- File id (FUN_100ad140): zone < 256 -> zone + 0x16bc (230 -> 6050); < 1000 -> + 0x14aff; < 2000 -> + 0xde31;
  else + 0x1004b.
- `u32 count` (low 30 bits), `count` x u32 block sizes, then blocks. Block: `u32 actor` (server id
  0x010exxxx, 0x7ffffff0 = player), `u32 n`, `u16 entry[n]`, `u16 event_id[n]` (0xffff = default/idle
  entries, 0xfffe = wildcard), `u32 nconst`, `u32 const[nconst]`, `u32 code_len`, code.
- Parsed for all 289 zones / 20896 blocks with no errors.

### Event VM
- Binding (FUN_100ad460): each block whose id list holds the current event id (DAT_10475cd4,
  FUN_100bb290) is bound to its actor. FUN_100bb300 builds a 0x268-byte VM object: +2 actor index,
  +8 actor id, +0xc n, +0x10 entries, +0x14 ids, +0x1c consts, +0x20 code, +0x256 pc, +0x258 thread,
  +0x25a yield, +0x260 locals, 16 threads at +0x24 + i*0x20 (u16 priority, u16 pc at +2).
- FUN_100baf30 starts thread 0 at entry[0] (priority 0x80), then the event's entry at priority 0x10.
  FUN_100bae70 picks the lowest priority value; FUN_100bae30 runs ops until one yields. The dispatcher
  is FUN_100ba3f0 (217 opcodes, 0x00-0xd8); an unknown opcode ends the thread (FUN_100ae240).
- Operands: value (FUN_100ada80) is a u16. Bit 15 = constant index; < 0x800 local; 0x1000 zone work Z
  (DAT_10475df0, u32[0x50]); 0x1100 memorize M; 0x1700 G; 0x7f00 event actor fields; 0x7f80 player
  fields. Stores go through FUN_100addc0, strings through FUN_100adf30.
- Server parameters arrive in Z: 0x034 num[8] is Z2..Z9 (DAT_10475df8). The option the client returns
  is Z1.
- Key opcodes (full table: `vana-client event-ops`):
  - Flow: 00 end, 01 goto, 02 if_not (cond byte @5), 1a call / 1b ret, 26 halt, 27-29 threads on
    other actors.
  - Dialogue: 1d message (spoken by the event actor), 2b message_by actor, 48/49/89/8d/c8 other
    message forms, 23 wait_message. 24 choice (message, default option, hidden-option mask) and 25
    wait_choice (Z0 = option - 1; cancel aborts the event).
  - Actors: 1e face, 1f/5a walk, 36/37 position, 5b/66 motion file + play (4cc such as 'tlk0'),
    5e idle motion.
  - Camera and screen: 46 camera mode, 45 scheduler from event camera file, 52/55 stop/wait it,
    69 screen mask, 6a fade, 6c actor fade.
  - Other: 5c/5d bgm, 77/78 time/weather, 71 text input (sub 1 sends 0x60), 9d tables / string compares.
- The code holds inline data tables, so a linear sweep is wrong. The disassembler walks control flow
  from every entry and jump target (stops: 00 01 1b 21 26 ca cb). 20880 / 20896 blocks decode fully,
  with no overlaps and 88.3% of code bytes reached.

### Cutscene cameras
- Op 0x45 `sched_file n, actor, target, '4cc'` runs scheduler `4cc` from DAT 0x77f0 + n; n is
  remapped by FUN_100b26c0 (+0x6551 from 300, +0x9adb from 600).
- These files use the title flyover's chunk format: type 0x07 schedulers (s000…), type 0x06 camera
  paths (c040…, keys of eye / focal / target / roll, fov_y = 2 atan(192 / focal)). A scheduler's op
  0x04 plays a camera path over its tick count.
- n = 200 (file 30904) holds the screen fades fdi1 / fdo1 / ovl1. n = 130 (file 30834) holds the San
  d'Oria cameras.
- Southern San d'Oria opening cutscene: player block, event 0x01f7. Narration messages start at 7625,
  and `sched_file #130 's043'` plays camera c043, a 600-tick pan along the city wall to the gate.

### Prototype
- `vana-client event-dump ZONE [--actor ID] [--event CSID]`: the blocks and disassembly of a zone, with
  dialogue text inlined from the zone dialogue DAT.
- `vana-client event-ops`: the opcode table (handler, length, wait/stop, operands).
- `vana-client cs-shot ZONE N SCHED --out-dir DIR [--steps K]`: renders the scheduler's camera paths in
  the zone at K points.
- Files: dat/event.rs (parser, operand kinds, control-flow walk, disassembler), dat/event_ops.rs
  (generated opcode table), eventdump.rs.

### Unknowns
- Op b1 has no length for sub 4. The 16 blocks that do not decode fully all stop there, one of them in
  zone 230.
- Ops marked "inferred" in event-ops have a known handler but an unconfirmed meaning: 46 sub 2, 69/6a
  screen layers, the units of 1f.
- The installed DATs are older than LSB's text ids (see the dialogue entry), so csids match but
  message ids can be shifted.

## Event VM runtime (event_vm.rs), event-run / event-sweep

A headless interpreter for the zone event scripts. It runs them the way FFXiMain does (FUN_100ba3f0 and
its handlers) and hands world work to the client through a `Host` trait. Everything below was
decompiled; the parts that are not confirmed are listed under "Inferred".

### Scheduling (FUN_100baf30, FUN_100bae70, FUN_100bae30)
- There is one VM per bound block. A block is bound when its id list holds the event id or the 0xfffe
  wildcard (FUN_100bb290).
- VMs run in actor-slot order, NPCs (id & 0x3ff) first and the player last.
- Each VM has:
  - 16 thread slots of 0x20 bytes, laid out below;
  - a 17th slot at +0x224, the pending end handler;
  - one 8-deep call stack shared by its threads (+0x244);
  - a locals block (+0x260) with 0x50 words, then the actor transform: +0x140 x, +0x144 height,
    +0x148 z, +0x154 dir, +0x168 speed (5.0 at bind).

  | Slot offset | Contents |
  |---|---|
  | +0 | priority (0xff = free) |
  | +2 | pc |
  | +4 | walk target |
  | +0x16 | entry index |
  | +0x17 | 0x28 / 0x29 state |
  | +0x18 | timer (-1 = idle) |
  | +0x1c | caller actor id |

- **Start:** slot 0 runs entry[0] at priority 0x80 at once, until it yields. Slot 0 then takes the
  event's entry (exact id, else 0xfffe) at priority 0x10.
- **Each frame:** each VM runs one thread, the lowest priority value (ties go to the highest slot),
  until an op yields. Actor +0x120 bit 0x80000 (op 0x2f) pauses that VM.
- **Gate:** VMs run while `(!DAT_1046daca && !DAT_1047462c) || DAT_1046def8`.
- **Waiting:** a waiting op re-executes every frame without advancing.

### Ending (FUN_100b1850, FUN_100bb240, FUN_100b1b10, FUN_100acf20)
- Op 0x21 sets daca = 1 and def8 = 1, yields, and does not advance.
- The next frame-end resets every thread of every VM. A registered end handler (op 0x7a sub 4) moves
  into slot 0 and runs while def8 == 2.
- When no handler is left, def8 = 0 and the client sends c2s 0x05B mode 0:

  | Field | Value |
  |---|---|
  | +4 | target UniqueNo |
  | +8 | option = Z1 (DAT_10475df4), or 0x40000000 when cancelled |
  | +0xc | ActIndex |
  | +0x10 | zone |
  | +0x12 | event id |

- These cancel the event: a cancelled message (window state 2), a cancelled choice (Z0 = 0xfe), and
  s2c 0x052 mode 2 with this event's id.

### Work and values (FUN_100ada80 / FUN_100ad8f0 / FUN_100addc0 / FUN_100adf30)
- **Locals:** < 0x50.
- **Z (DAT_10475df0):** 0x60 words.
  - Start clears Z0, Z1 and Z16 and up.
  - 0x034 num[8] lands in Z2..Z9.
  - Messages take their {num n} values from Z2..Z9 (FUN_100c0e70 copies DAT_10475df8).
- **M (0x1100) and G (0x1700):** persist across events (`Memory`).
- **Actor values:** 0x7f00..03 are the event actor's x / height / z ×1000 and dir ×4096/2π;
  0x7f80..83 are the same for the player.
- **Operand order:** positions are always (x, z, height), ×0.001.

### Server round trips
- **Update (0x43):** sub 0 sends 0x05B mode 1 and sets DAT_10472bb0. Sub 1 yields until s2c 0x052
  mode 1 clears it (100a06f0); 0x05C params arrive first.
- **Position (0x47):** sub 0 sends 0x05C and sets bb0 and d17f. Sub 1 also waits for 0x065 / 0x05B
  position modes 1-2 (FUN_1009d500).

### Messages and choices
- **Message ops:**
  - 0x1d: speaker is the event actor;
  - 0x2b: speaker is actor@1;
  - 0x48: system message, no name;
  - 0x49: no name, speaker actor@1;
  - 0xb0 sub 0: speaker actor@2.
- Each sets the window state DAT_10475800 = 1 and advances without yielding.
- DAT_10470548, the actor that {speaker} names, is set by those ops. 0x48 keeps the previous one and
  0x24 clears it.
- **0x23:** advances once the window is closed, yields while it is open, and aborts the event when the
  window is cancelled.
- **0x24:**
  - It prints the question (at least one frame), then builds the menu.
  - The question is the text before 0x0b; options are split at 0x07.
  - Bit i of val@5 hides option i. The cursor starts at option val@3.
  - It advances without yielding.
- **0x25:** Z0 = original option index (1-based pick - 1). Cancel gives Z0 = 0xfe and aborts the
  event. It yields once.
- **Correction:** 0x89 / 0x8d / 0xc8 / 0x8b / 0xb8 are the **map** window and its markers (FUN_100b08e0
  → FUN_101ee9c0, "menu_mapframe"), not messages. 0x8a closes the map. They are renamed in event_ops,
  and event-dump no longer prints dialogue text for them.

### Threads (FUN_100b1a90, FUN_100b1a40, FUN_100b1a00; ECX = the target VM, checked in the asm)
- **0x27 start:**
  - It takes the last free slot.
  - If an active slot already runs that entry, it does nothing.
  - With no free slot it yields and retries.
  - If the target has no bound block, it does nothing.
- **0x28:** waits while another slot of the target holds the entry.
- **0x29:** waits until the entry is seen, then until it is gone.
- **0x2a p:** waits while the target has a thread with priority <= p.
- **0x7a:**
  - sub 0 / 1: kill threads (all of them / those running one entry);
  - sub 2 / 3: act as another actor (locals and actor switched) / switch back;
  - sub 4 / 5: register / clear an end handler.

### Waits
- Timers count 60 Hz ticks, dt = max(frame ticks, 1).
- 0x1c `wait n` and 0x6f (16 ticks) yield every frame, including the frame they finish on.
- **Walk (0x1f / 0x5a):**
  - sub 0 stores the target (x, z, height) in the slot.
  - sub 1 moves speed × dt / 60 per frame toward it: flat for 1f, 3D for 5a.
  - dir = atan2(-dz, dx). 1f also sets the height to the target and ground-snaps.
- **Turning (0x70 / 0x76):** waits on actor +0x12c bit 1, meaning the turn has not finished.
- **Scheduler (0x55 etc.):** waits while FUN_10061f20 reports the scheduler is playing.
- **Scheduler files:** 0x45/52/55 use 0x77f0 + remap(n). The other bases are 0x1394, 0xc7ef, 0xdd6d,
  0x1071b, 0x11323, 0x11423 and 0x19031, with no remap.

### Opcode table fixes
- **b1:** {0:4, 1:4, 2:4}.
  - Sub 3 and 4 have no handler in this DLL. In the client the pc would not advance and nothing would
    yield, so it would hang.
  - The data's lengths are {3:4, 4:6}, inferred from the bytes.
  - All 16 blocks that use them are the same bard NPC, behind `get_config sub 2 == 2`, which this DLL
    never stores.
  - The disassembler now decodes all 20896 blocks. The VM reports these forms as `Fault`.
- **46:** {0:2, 1:2, 2:4} (player has a model, +0x120 bit 9).
  - sub 0 = FUN_10082b20 (DAT_10346088 = 1)
  - sub 1 = FUN_10082be0 (0)
  - sub 2 stores that flag

  Cutscenes run with the flag at 0.

### Talk (0x01A action 0)
- **Sender:** FUN_1007aac0, the only caller with action 0. It is reached from:
  - target-cursor confirm, FUN_101524e0;
  - the player menu, FUN_10127b60;
  - text commands, FUN_1007a910 / FUN_1007ad60.
- **Checks, in order:**
  1. No event is active and no talk is pending (DAT_10470520).
  2. Player and target exist with nonzero indexes.
  3. The player is not mounted.
  4. The target UniqueNo has a nonzero high byte.
  5. A target index above 0x6ff needs target +0x12c bit 30.
  6. The player has a model, and so does the target unless forced.
  7. The player does not have +0x128 bit 6.
  8. The 3D distance is ≤ 6.0, unless forced.
  9. The target is not dead (status 2 / 3).
- **After sending:** DAT_10470520 = 1, the talk lock.
- **Lock release:** op 0x20, s2c 0x052 mode 0, event cleanup or zone reset.

### Server text shift (tools/msgshift.py, events/msgshift.json)
- s2c 0x036 and 0x02A index the same zone dialogue file as events (FUN_10094d20(8, id)), so ids from
  LandSandBoat need the installed client's ids.
- **Method:** match each LSB `IDs.lua` text comment against the DAT text, after normalising both. Each
  unique match is an anchor; consecutive anchors with the same delta form a segment.
- **Results:**
  - 287 zones; 99.4% of commented entries matched (8439 / 8493); no conflicting matches.
  - 284 zones are high confidence and 3 are medium (154, 239, 281).
  - Ids between two segments are left unknown.
  - Zone 230: 6818-8244 is -43 (63 anchors), then 8263-10355 is -44.
- Event message ids come from the client's event DAT and need no shift.

### Commands and tests
- `vana-client event-run ZONE EVENT [--target ID] [--choice N|-1 ...] [--param P ...]` prints the
  effects, the final actor transforms and the frame count. `FFXI_EVENT_TRACE=1` prints each executed op.
- `vana-client event-sweep [ZONE...]` runs every event id with scripted inputs.
- Tests (`cargo test event_vm`):
  - **0x0249, actor 0x01b:** the Mog House explanation.
    - Sure → messages 0, 1, 3, 4, 5, then 0x05B option 0.
    - No → 0, 1, 8, then option 1.
    - Cancel → option 0x40000000.
  - **0x024a:** {select num0} reads the 0x034 param ("Bastok"). Cancelling the second message aborts
    the event.
  - **0x01f7, the opening cutscene:** cameras s043, s044, s045 from file 30834, narration 7625 first,
    then the end packet.
- **Sweep of all 295 zones (31854 events):**
  - 29656 finish (93.1%).
  - 874 go idle: every thread ends without 0x21, so the server ends them.
  - 1324 are still running after 5 minutes. These are menus that loop under the sweep's choice
    heuristic, and ambient loops.
  - 4 never yield. They loop on state the headless host does not model.

### Inferred / open
- Item and key item names in text ({item}, {keyitem}): dialog::expand drops them; they need the item
  DATs.
- 0x6a screen fade operands are raw.
- Motion busy comes from the host (actor vtable +0x2a0); the headless host keeps it busy for 30 frames.
- DAT_1046ddf9 (event running) and the actor-loaded wait in FUN_100ad460 are not modelled; all actors
  are taken to exist.

## LSB text id mapping (dat/msgshift.rs), event sound volume ops, real event wait times

### Bundled msg-shift table
- The server's text ids need mapping. s2c 0x036 / 0x02A look their text up in the zone dialogue
  file (FUN_10094d20(8, id)), but LandSandBoat's ids come from a newer client. Event message ids
  come from the event DAT and need no mapping.
- **Table:** `crates/vana-client/data/msgshift.txt`, included at build time.
  - It holds derived numbers only, no LSB text.
  - One `zone Z MD5 CONFIDENCE` line per zone, where MD5 is the first 8 bytes of the md5 of the
    dialogue file the mapping was made from.
  - Then `FROM TO DELTA ANCHORS` lines: LSB ids FROM..=TO map to id + DELTA.
- **Loader:** `MsgShift::bundled().verified(&index)` drops zones whose dialogue file differs from the
  install, so another client version is never mis-mapped. `map(zone, lsb_id)` returns
  `Option<u32>`; ids between segments give None.
- **Regenerate:** `vana-client msgshift-gen --lsb /path/to/landsandboat [--out ...]` (Rust port of
  tools/msgshift.py):
  - It reads each zone's `IDs.lua` text table and `scripts/enum/zone.codegen.lua`.
  - It normalises both sides: control codes, [a/b] alternatives and <placeholders> are removed, and
    only lower-case letters are kept.
  - Matching is exact first, then by prefix for texts of 20 letters or more.
  - Each unique match is an anchor. A lone delta between two neighbours that agree is dropped as an
    outlier, and equal deltas merge into segments.
- **Output from this install:**
  - 287 zones; 8439 of 8493 commented entries matched.
  - The segments are identical to tools/msgshift.py for all 287 zones.
  - 284 zones are high confidence and 3 are medium.
- **Check:** `vana-client msgshift-map 230 8002` gives 7959 "I am Taumila, …".

### Event ops 0x69 / 0x6a are sound volume, not screen layers
- **0x69 (FUN_100b5c30):** mask val@2. Each bit's volume becomes 1.0 if u8@1 is 0, else 0, and any
  running fade on it is cancelled. Bit 0x10 sets DAT_10346578.
- **0x6a (FUN_100b5cc0):** for each bit of mask val@5, a fade task (FUN_10034be0, updated by
  FUN_10034b20) moves the volume from its current level to val@1 × 0.001 over val@3 ticks:
  `level = (target - start) * (1 - left / total) + start`.
- **Mask bits:**

  | Bit | Channel | Setter |
  |---|---|---|
  | 1 | world sound effects, DAT_1034656c (scales 3D sounds, FUN_10035590) | FUN_10035230 |
  | 2 | interface sounds, DAT_10346568 (inferred from FUN_10036d10, its one use) | FUN_10035280 |
  | 4 | music, DAT_10346570 (applied to the current BGM through FUN_10037630) | FUN_10035190 |
  | 8 | all of the above plus the stream at DAT_10450fe8 | FUN_100352d0 |

  Every level is scaled by the config volumes _DAT_10346560 × _DAT_10346564.
- **Example:** the San d'Oria opening starts with `0x69 1, #5`, muting world sound effects and music.
- The visual fades are schedulers, e.g. fdi1 / fdo1 in file 30904.
- event_vm emits `Effect::Volume { mask, level, ticks }`. The ops are renamed sound_volume /
  sound_fade.

### How long an event stays Busy
- **Schedulers** (0x45 starts one, 0x55 waits on it). The waiting op FUN_10061f20 is busy while the
  file is still loading, or while a CMoSchedularTask with that tag exists for the actor / target pair
  (FUN_10056060).
  - **The task (FUN_10056e60):** each frame its timer drops by the frame ticks. At 0 it runs ops in
    order, and each op adds its wait (u16 at +4) × speed.
  - **Speed (FUN_10056430):** the start op's last operand (val@0xf) sets it.
    - 0: speed 1.0.
    - 1: loops until 0x52 stops it.
    - n > 1: speed = n / total length, so the scheduler lasts n ticks.
  - **End:** after op 0 the task flags itself done and is deleted the next frame. Ops 0x67 / 0x6a
    end it at once.
  - So length = Σ op waits (ticks) + one frame. Examples: s043 600 ticks (its camera path), v017
    180 + 100, fdi1 60.
  - `event_vm::scheduler_ticks(file, tag, param)` computes it, and `sched_timer(index)` feeds it to
    the headless host.
- **Motions:**
  - 0x5b / 0x66 (FUN_100b3570) request the motion file once (flag +0x160 + bank) and yield only
    while it loads (FUN_100cf260). They then start the 4cc on the model (vtable +0x298), advance and
    yield once. They do not wait for the motion to finish.
  - 0x2c starts one the actor already has.
  - 0x53 (FUN_100b3170) is the wait: it yields while model vtable +0x2a0(4cc, target) reports the
    motion or scheduler is still playing.
  - `Busy::MotionLoad { actor, file }` and `Busy::Playing { actor, name }` model these.
- **Effect on the opening cutscene:** with real scheduler lengths, 0x01f7 runs 12097 frames
  (3:22 at 60 Hz) with messages closed after 2 frames, instead of 8019.

### Open
- FUN_10056c70 restarts a task whose resource (+0x80 → +0x78) holds an op of type 1. Every event
  scheduler starts with op 1 yet finishes in the client, so that list is not the scheduler's
  ops. It is not traced further.
- How long a motion plays (the time +0x2a0 stays true) comes from the motion itself. The headless
  host keeps it busy for 30 frames.

## Live NPC talk, event playback, server zone text, Items / Equipment (client/event.rs, client/items.rs)

Wired into the client and checked live on the test account (new character Lnxtest, Hume M WAR, San d'Oria).
Decompile: ~/ffxi/lab/creatorwork/ghidra/all.c.

### Talk
- Enter on a target (FUN_101524e0): an NPC (UniqueNo high byte 0x01) is talked to at once through FUN_1007aac0;
  otherwise the action menu opens (FUN_10127790). FUN_101524e0 takes the menu path for NPCs with actor +0x1cc
  bit 0x100 (actor +0x12c bit 13) unless +0x12c bit 30. FUN_1008cb80 builds +0x1cc (bit 2 NPC, 0x10 pet-like,
  0x100 from +0x12c bit 13; correction from the Effects filter decode: 0x04 = in your party, 0x10 = monster). The client sends monsters (0x00E @0x25 bit 0x08) down the menu path (inferred).
- +0x12c is taken to be u32 @0x25 of 0x00E (inferred from LSB): bit 30 = byte 0x28 bit 0x40, LSB "triggerable".
- Action menu libraries (FUN_101270a0): +0x14 = FUN_101bf3a0(2) = keytops3 (library 0), +0x18 =
  FUN_101bf3a0(1) = windowps (library 1). Command 6 = Talk (windowps 0x16b, FUN_10127b60 case 5 ->
  FUN_1007aac0). It is in layout 7, chosen for an NPC with +0x1cc bits 2 and 0x100. Command 9 Items (case 8)
  opens FUN_101e9f10(DAT_1061e270); the main menu's Items uses DAT_1061e26c.
- FUN_1007aac0 checks, in order:
  1. no event (DAT_10475440) and no talk lock (DAT_10470520);
  2. not mounted (else group message 0x4b);
  3. both actors exist; an index above 0x6ff needs +0x12c bit 30;
  4. the player has a model (+0x120 bit 9), the target too unless forced;
  5. player +0x128 bit 6 sends a local 0xac message instead;
  6. 3D distance <= 6.0, else a local battle message 9 about ourselves (FUN_100a0150);
  7. the target is not dead.

  Then it sends 0x01A action 0, sets the talk lock unless target +0x128 bit 5, and clears DAT_10473068.
- LSB answers a talk without an event with 0x052 mode 0 (verified live, Ceraule).
- Main menu (FUN_1013b3f0 case 5): child 1 Status (persona), 2 Equipment (FUN_1012ec60), 3 Magic, 4 Items
  (FUN_101e9f10(DAT_1061e26c)), 5 Abilities, 8 Search, 11 Region, 12 Map / Mog House.

### Event start and the login event
- 0x00A: EventNo @0x40 (text table), EventNum @0x62, EventPara @0x64, EventMode @0x66.
- The client starts the login event itself, in its per-frame function FUN_10094ea0: FUN_10120260(1), talk lock 1,
  DAT_10475440 = 1, Mode, FUN_100ad2c0(EventNum, EventPara, EventNo, zone). The target is the player (own
  UniqueNo and ActIndex).
- The old auto-skip in net.rs is gone. The client plays the event once the zone is up and its actors exist (the
  FUN_100ad460 wait, see the cutscene fixes entry; the earlier 1.5 s guess is gone).
- LSB writers (offsets include the header):

  | Packet | Fields |
  |---|---|
  | 0x032 | UniqueNo @4, ActIndex @8, EventNum @0xa, EventPara @0xc, Mode @0xe, EventNum2 @0x10, EventPara2 @0x12 |
  | 0x034 | UniqueNo @4, num[8] @8, ActIndex @0x28, EventNum @0x2a, EventPara @0x2c, Mode @0x2e (8 without flags), EventNum2 @0x30, EventPara2 @0x32 |
  | 0x033 | UniqueNo @4, ActIndex @8, EventNum @0xa, EventPara @0xc, Mode @0xe, String[4][16] @0x10, Data[8] @0x50 |
  | 0x05C | num[8] @4 |
  | 0x052 | u32 Mode @4; mode 2 is or'ed with eventId << 8 |
  | 0x05B / 0x065 (WPOS) | x, y, z @4, UniqueNo @0x10, ActIndex @0x14, Mode @0x16, dir @0x17 |

- FUN_100ad2c0's file zone: a current zone in 1000..0x513 gives current + 1000. Otherwise EventNum when
  EventNum2 == EventNum, else EventNum2 + 1000.
- c2s 0x05B (16-byte body) and 0x05C (28 bytes, Mode 1 at +0x1e) are as in the dialogue entry. LSB answers
  every 0x05B with 0x052 mode 1 (verified: two after the intro end).
- Verified live:
  - The San d'Oria intro (0x1f7, mode 0x83) played start to finish: cameras s043.. from 30834, fdi1 / fdo1 fades,
    narration, the guard scene and the final positions. The server took the end, and the intro did not replay
    on the next login.
  - Endracion (0x3e8): cutscene camera close-up, choice "Your business?", mission accepted.
  - Aravoge, T.K. (0x7ffa with 0x034 params): a choice of three; Escape on a prompt cancels (0x05B option
    0x40000000), and the server released it.

### In-event state (FUN_10094ea0, FUN_10158670 -> FUN_10158a60)
- Player movement (FUN_100954f0) runs only without an event.
- The target/input controller FUN_10151d20 does nothing while DAT_10565d34 +0x74 bit 2 is set (set every frame
  from DAT_10475440).
- **HUD.** On entering an event FUN_10158670 broadcasts 0x800 to the menu registry (0x10366460, 0x2c-byte
  entries, +0x24 flags, +0x28 byte flags).
  - A menu closes unless its +0x28 bit 4 is set and flags 0x400000 is clear.
  - With flags 0x2000000 it closes only when FUN_10085a00(0, 1) is false (EventPara2 bit 1).
  - Dumped from the DLL: menuwind, socialme, playermo (action menu), mp_pmode, inventor, equip, persona, money
    and iteminfo close. targetwi closes unless EventPara2 & 1. logwindo, partywin, query, helpwind and buff
    stay.
  - 0x1000 (event end) reopens the menus with flags 0x1000000 (casttime, iteminfo).
- An event that has been released, with the message window closed, is cancelled by key (0x3e, 0xf):
  FUN_10036dd0, daca = def8 = 1, DAT_1047462c = 1 (option 0x40000000). The client cancels an idle event (all
  threads ended without 0x21) once 0x052 mode 0 has come, without waiting for a key (inferred).
- Ops 0x22 / 0x4e (+0x120 bit 0x20000): FUN_1008cdc0 hides a bound actor while the event runs when the bit is
  set (FUN_10084360) and shows it when clear (FUN_10084320). In the intro the player is hidden during the
  panoramas.
- Narration lines end in `7f 34 9` then `7f 31`. They close after 540 ticks without a key; the s043 camera
  is 600 ticks, with a 60-tick fade. The client closes timed lines by itself and waits for a key only on a
  plain 7f 31 (inferred).
- Fade schedulers fdi1 / fdo1 (30904) have one op 0x0f each: RGBA (128,128,128,0) / (0,0,0,128) over 60 ticks.
  They are drawn as an overlay colour with alpha a / 128 (inferred).

### NPC names (FUN_10093bd0)
- File 0x1a40 + zone below 0x100, 0x150db + zone from 0x100, 0x1055f + zone for 1000..0x513. Zone 230 = 6950.
- 0x20-byte records, count = size >> 5. The name is 24 bytes (the client zeroes +0x18); the u32 server id is
  at +0x1c.
- LSB sends no name for NPCs with an equipped look (the look overwrites @0x34) and a door id for doors, so
  those names come from this list. Event speakers with no entity (Rahal, Curilla in the intro) are named from
  it as well.
- The list covers mobs too (zone 101: "Tunnel Worm" at 0x1065010). LSB sends database names with underscores,
  so the list takes priority over the packet name; the packet name is only used for ids not in the list.

### Server zone text (0x036 / 0x02A)
- 0x036: UniqueNo @4, ActIndex @8, MesNum @0xa, Type @0xc.
- 0x02A: UniqueNo @4, num[4] @8, ActIndex @0x18, MesNum @0x1a, Type @0x1c, Flag @0x1d, String[32] @0x1e.
- Ids are mapped with MsgShift (only zones whose dialogue file matches). num[0..3] fill {num}; names come from
  dat/names.rs.
- 0x02A's String (LAB_100a12a0, current build): with Flag @0x1d 0 and String set it is copied (0x20 bytes) to
  0x10488d08, the line's string 0 (the 0x1c code; 0x043 fills the same buffer from sName), the buffer saved before
  and put back after. With Flag set it names the speaker: always with MesNum bit 15 set, and with it clear only
  when UniqueNo is 0; else the speaker is the entity at ActIndex. Ours took String as the speaker always, so retail's
  Dynamis "{string0}'s attack staggers the fiend!" (Dynamis - Bastok 7355) lost the name. LSB sends Flag 0 with the
  entity's own name in String (ShowName), so its lines read the same either way.
- **Gaps in the bundled map.** Zone 230 LSB 6439 "Obtained: <item>." is DAT 6432, which is -7, the next
  segment's delta. 6433 and 6434 are both "Obtained {num0} gil", so the generator had no unique anchor. The
  client takes the next segment's delta within 8 ids (inferred rule; unit test text_gap).

### Items and Equipment
- LSB:

  | Packet | Fields |
  |---|---|
  | 0x01C | ItemNum[18] u8 @4 (1 + size) |
  | 0x01E | count u32 @4, container @8, index @9 |
  | 0x01F | count @4, id @8, container @0xa, index @0xb |
  | 0x020 | count @4, price @8, id @0xc, container @0xe, index @0xf |
  | 0x050 | index @4, slot @5, container @6 |

  Gil is inventory slot 0.
- c2s 0x050 (FUN_100e25d0): +4 item index, +5 equip slot, +6 container. Index 0 removes (FUN_1012e430 with no
  item; LSB EquipItem slot 0 = unequip). Verified live: the Onion Sword equipped in Main and removed.
- **c2s 0x061** (FUN_100967e0, u8 @4) asks for the stats (LSB SendLocalPlayerPackets -> 0x061 CLISTATUS). The
  Equipment command FUN_1012ec60 sends it with 1; FUN_10092600 sends it with 0.
- **CLISTATUS:** hpmax @4, mpmax @8, jobs @0xc..@0xf, bp_base[7] @0x14, bp_adj[7] @0x22, atk @0x30, def @0x32,
  def_elem[8] @0x34, su_lv @0x52, ilvl @0x55. Verified: the status panel shows Lv 1 WAR, HP 31/31, STR 8 ..
  CHR 6, Attack 16, Defence 24.
- Equipment grid children run 1 + col * 4 + row.
- While equipping, the item list is drawn at x 314 (inferred from the three positions of the list's vfunc +4).
  Backspace / Delete removes the slot's piece (inferred key).

### Not done / open
- Event motions (tlk0, thk1, sl00 ..) are not in the NPC model files. They come from the 0x5b / 0x66 motion file
  (val@1 + a base by race), which the client does not load yet, so event actors do not gesture.
- Actor alpha fades (0x6c) hide the actor below half alpha instead of fading it.
- Scheduler ops other than 0x04 / 0x0f (actor motions, sounds) are not run. (Flag bit 20 is the follow-camera end
  point, handled since; see the cutscene fixes entry.)
- Item use (c2s 0x037), the iteminfo window, sorting and the other containers.
- Chat text with SJIS quotes (0x8167 / 0x8168) prints '?' (the log line is decoded, then re-encoded).
- Event volume ops reach the mixer (Audio::event_volume), but the live runs had audio off.

## Cutscene fixes after the 0x1f7 validation, lobby fades, HUD party / target, no egui fallback (2026-10-21)

From a validation of event 0x1f7 against the decompile (all.c / all.asm; more of it at the end). Inferred items
are marked *(inf)*. Live checks on lnxtest01: the new character Lnxcsfix (Hume M WAR, San d'Oria) played 0x1f7 once
(scratchpad csfix/run2/*.png); NPC talks on Lnxtest (csfix/talk3_*.png); lobby shots csfix/lobby1, lobby2.

### Event actors (FUN_100ad000 / FUN_100ad460 / FUN_100ad230 / FUN_100ad280, the 0x00E handler)
- c2s 0x016 CHARREQ: body u16 ActIndex, u16 0 (FUN_100ad230). LSB answers with a full 0x00E (0x0F, 0x57 for equipped
  looks), and for our index a full 0x00D (mask 0x1F) plus 0x037.
- The event waits before its VMs exist: in block order, the first bound actor (event id or 0xfffe; FUN_100ad740: 0x7ffffff0
  / 0x7fffffc0 = us, party slots not modelled, else index = id & 0x3ff) that has no actor, a despawned one (+0x124 bit 12)
  or no full update (+0x141) is asked for once (bitmap DAT_104755d8) and the walk stops there; then it waits for the
  model (+0x120 bit 9). FUN_100ad280 clears the bitmap every 120 ticks (real ticks; at 300 fps a per-frame clamp to 1
  would re-ask five times too often). No give-up. Requests therefore go one at a time: live 0x1f7 asked for 29 actors
  and started after 14.8 s. Ours, not retail: every missing bound actor is asked for at once (LSB answers only the
  client's 400 ms datagrams, so one at a time froze the player ~12 s before the San d'Oria opening 0x1f4); ready
  after 3.6 s live (2026-10-22).
- Event bodies' walk / run ratio (sync) counts VM ticks: it updates only on frames where the VM ticked, with that
  many ticks. Per frame at 300 fps it flipped between 0 (no VM step) and a capped run (a whole tick's step over a
  1/300 s frame), and the legs blurred. FUN_1008cce0 sets the actor's speed / speed base to body +0x16c / +0x168 x
  0.8 (_DAT_1031e8a4); the reference unit (units/s vs tenths) is not confirmed *(inf: 4.0 units/s)*. A model that fails to load, or an entity with no look, counts as loaded *(inf)*. The
  Mode & 0x100 checks (state 7, busy model) are not modelled.
- +0x141: a first 0x00E counts only with mask & 7 == 7 (& 0x17 for kinds 1 / 7, 0x1009a097); 0x00D needs 0x1F
  (0x100982f6). A partial first update is dropped and the actor asked for again (+0x12c bit 15, FUN_1008d280).
- Status u8 @0x20 bits 0 / 1 / 2 -> actor +0x120 bits 13 / 14 / 18 (0x1009a397, also 0x1009a45a / 0x1009a4f9: updated
  with mask bits 1 / 2 / 4). LSB cutscene_only = 6 sets 14 and 18.
- Drawing (FUN_1008cdc0): a bound actor while the event runs is hidden only by +0x120 bit 0x20000 (ops 0x22 / 0x4e);
  otherwise by bits 14 / 15, and, unless it takes part (+0x120 bit 8, set during the wait and kept while bound),
  by (DAT_1046df04 | Mode) & 0x02 for player characters and & 0x10 for NPCs and monsters (bit 0x800000). Bits 14 or
  18 make it untargetable (targeting, Tab, talk).
- Bind (FUN_100bb300): +0x120 bit 0x20000 = bit 14 | bit 15 (so cutscene-only NPCs start hidden), bits 0x200000 /
  0x80000 cleared, body +0x168 = +0x16c = 5.0; the model colour goes back to 0x80808080 unless Mode & 0x200
  (FUN_10095c00).
- Despawn of a participant (+0x120 bit 8) waits for the end (0x1009a04d); the event's end removes it.
- End (FUN_100ac9c0, FUN_1008d710): bound actors are drawn from their +4 again (nothing in the event writes it;
  ours: the VM bodies are a draw override, the server position is never touched); with (DAT_1046df04 | Mode) & 1 the
  player is put back at +0x24 (its position at bind) and the camera behind it (FUN_1001d950); & 0x8000 snaps actors to
  the ground (not used here). Bound player characters get +0x1f8 = 300 / +0x1fa = 1: 300 ticks later FUN_1008d280 sends
  0x016 for them, then every 600, until a full 0x00D clears it. The reading that FUN_10094ea0 then holds the player's
  movement (FUN_100954f0) is WRONG: retail players are never frozen after an NPC talk (confirmed by the user).
  The client keeps the request but does not hold movement; what +0x1fa really gates is unresolved.
- Event time and volume: op 0x77 sets the weather even with hour 0xff (the clock then runs); op 0x78 drops both. The
  end fades masks 1 and 4 back to 1.0 over 30 ticks (taken with DAT_1046dacb == 0).

### The VM runs at 60 Hz
- Retail runs the VMs once a frame with dt = frame ticks clamped >= 1 (FUN_10014000), i.e. one tick a frame at 60 fps.
  Ours called it every frame with dt.max(1), so at the 300 fps default limit scripts ran five times too fast while
  scheduler cameras and message timers ran in real time. In the live 0x1f7 the gate knights walked their 50 units in
  under 8 s and had gone past the s006 camera (and hidden themselves) before the shots. Now the client steps the VM in
  whole 60 Hz ticks (up to 4 a frame). Every live check before this fix had the same speed-up.

### Event bodies as drawn (FUN_1008cce0, FUN_100c4390, FUN_1008b680, FUN_10089850)
- Bound actors draw from the VM body position; the drawn rotation eases 12.5% a tick toward the body direction (toward
  the travel direction while moving); 0x36 / 0x37 snap it (FUN_100917e0). +0x12c bit 1 (0x70 / 0x76 wait on it) while
  the gap is over 16/4096 of a turn.
- Motion ratio: the model's speed reference is 0.8 (_DAT_1031e8a4) x body +0x16c (5.0 at bind; op 0x91 sets it =
  val x 10), the body speed +0x168 x 0.8 goes to the other model speed. A set_speed 13 walk settles at 0.325: the walk
  motion at 0.975 (motion::move_ratio_ref). Bound actors use status 0 for their motion *(inf: +0x170)*.
- A new scripted direction more than 1/8 turn from the last (+0xe4), not while walking, plays the step scheduler
  '@tl0' (old - new in (0x200, 0x800) of 4096) or '@tr0' (FUN_10089850, from FUN_1008b680); FUN_10089810 stops both when
  0x70 / 0x76 finish. Played only where the model has them.
- Our player draws from its body too (facing, walk); the 0x015 position stays the server's.
- 0x1e / 0x4a on an unresolved target do nothing; on an unbound actor 0x4a / 0x4b turn the actor itself (+0x18).
- 0x33 (+0x120 bit 0x200000) gates the ground snap of 1f walks and 0x36 / 0x37.

### Messages
- 0x2b / 0x49 / 0xb0 show nothing when the speaker does not resolve (FUN_100ae0c0); 0x48 clears DAT_10470548 and
  DAT_10472bb2 (FUN_100b0570; the earlier note "0x48 keeps the previous one" was wrong).
- The event message window (FUN_10131e30 / FUN_10131d20): only the open message, wrapped, at most 4 lines a page (a 5th
  makes a keyed page); framed at the log's place with height lines x 16 + 4, or, while FUN_10132030's +0x48 is on, at
  (x, y) without the frame. 0x67 = (1, val@1, val@3), 0x68 = (0, 0, 0); text codes `02 lo hi` / `03 lo hi` set
  DAT_10476f98 / 9a and place it (FUN_100bf790). Negative x / y are -176 - W * v / 100 and -32 - H * v / 100. The place
  goes through FUN_10159920 mode 0, taken as plain pixels (as the creator's origin) *(inf)*: the narration sits at
  (80, 340).
- Correction (2026-10-22, traced by a sub-agent): event text is written to logwindo and the log is drawn during events.
  The message object (FUN_10122b50 / FUN_10122fc0, rem4line at +0x83c) cuts it into 4-line chunks (FUN_10123060);
  FUN_10131e30 wraps each at the log width (DAT_105dc3e4 +0x32), counts its lines (rem4line +0x4e, list +0x14, count
  +0x24) and writes it to the log ring (FUN_10124050) with entry +0x12 = 1 ("the open message's" *(inf)*), first serial at
  +0x50. rem4line ("menu    rem4line", DAT_105657b8) is only an overflow window: its show path FUN_10131d20 is called
  only from the log's add-line FUN_1015b8e0, when the log is at its max lines and its oldest visible row is the
  message's; it then sits at the log's top-left (height +0x4e x 16 + 4, asm 10131dc2..10131deb) and the log's text rect
  loses min(lines, 4) rows (FUN_1015ba60, asm 1015be84..1015bed3). FUN_1015ba60 keeps the log open while a window with
  flag 0x1000 is up, while rem4line is open (+0x69), or while the oldest visible row is the message's and the message
  rows showing are <= its line count; otherwise it decays to the min as usual. Ours: pages go to the log as they open,
  the log holds while a message waits with no more rows than its page; placed narration keeps its frameless
  window; the overflow case is not modelled.
- Mouth: a spoken line (0x2b / 0x1d / 0xb0) starts the speaker's face motion ('mou4', else 'mou6'; FUN_10086710 /
  FUN_100867a0) at once and every 142 ticks, (chars + 20) / 20 times, over the body motion; it stops when the window
  closes (0x23, FUN_100b1140; the 8-tick blend out is not done). Curilla (model 69) and Rahal both have mou4.

### Head look (FUN_100b6980, FUN_100b6a50, FUN_100b6b70, FUN_10086820, FUN_100d38c0, FUN_10029e40)
- 0x1e / 0x4a (and 0x79 sub 0) put the actor in look mode 1 at the target's attach point 6, 0x79 sub 1 at point val@10,
  sub 2 mode 2 along its facing (pitch val@6, yaw val@8 in 4096ths); 0x7b stops (+0x12c bits 0x300, +0x144 = 0xffff).
  event_ops renamed: 0x79 actor_look, 0x7b actor_stop_look (was "actor_clear_move").
- The skeleton keeps the look point in actor space (+0xb0, eased 1/32 a tick) and a weight (+0xbc) ramped 0.04 a tick;
  it ramps down when the point is behind (x < -0.5), off to the side (cos < -0.1) or nearer than 0.3 (constants
  0x1031f240, 0x103261d8, 0x1031ffcc), then the point resets to (20, 0, 0). FUN_10029e40 turns the bones of attach
  points 3 and 7 (one bone for some statuses). Ours: in the GPU pose pass, each of the two bones turns its share (half)
  of the arc from the body's forward to the point *(inf: retail's per-bone aim is not decoded)*. The target point is
  the rest-pose attach point *(inf: retail reads the animated one)*.

### Emotes (op 0x6e / 0x99)
- 0x6e (FUN_100b5db0) waits while actor +0x1b8 is busy, then FUN_1009f200: emote -> motion index by table 0x103504a8
  (13 -> 15; codes 0x7a.. are computed forms, not handled); state 0xc loads group index >> 3 (FUN_100cfbc0), PC looks
  file 0x103523dc[race] + group and skirt 0x103523ee[race x 2 + skirt] + group (FUN_100cfc10); state 0xd plays
  "em0" + (index & 7) (FUN_100d0ea0); state 0xb waits for it, then FUN_100d2340(3). 0x99 waits while it plays. Rahal:
  files 16409 / 16537, em07 (live log). The standard-model table (0x10352414 by FUN_10082d70) is not traced.

### Cameras (FUN_1003be40, FUN_100547d0, FUN_1003c3e0, FUN_10020450)
- Path flag bit 19 puts the current camera (the one drawn last frame) first; bit 20 appends the player's follow camera
  (eye = attach point 2 x (-3, 0, 0), target = position lifted by 0.6 x its height or 1.2, focal 350) *(inf: inputs)*.
  Then lerp for 2 points, the chord-length splines from 3. Bit 20 is not "player-relative" (the earlier MODLOG note
  was wrong). Roll is still not applied (every roll in 0x1f7 is 0).
- 0x46 sub 0 also kills the camera task and puts the camera behind the player.

### Screen fades (0x10057ee6 / FUN_1005f630, 0x10057d12 / FUN_1005f020; render/screenfx.rs)
- Scheduler op 0x0f is a colour multiply of the scene, 2 x RGB / 255 (MODULATE2X; A unused), over dur x speed - 1
  ticks. GPU pass: a full-screen triangle with blend src = DST, dst = SRC and colour m / 2 (unit test multiply_pass:
  the fdo1 / fdi1 midpoint halves the scene). Op 0x10 captures the frame before the cut and fades it out over 60 ticks
  (SRCALPHA); ours renders that frame once offscreen from the last camera with last frame's poses, in its submit
  *(inf: the capture source)*.
- Schedulers, camera shots and fades live in World (event::Screen), so the fdi2 started with 0x21 finishes after the
  event (live run2 q0..q2). The zoning fade is the same multiply now (and the 2D layer's level), on the GPU.

### Lobby fades (FUN_10233d50 / FUN_10233cf0 / FUN_10233db0, file 33193; FUN_10245fb0)
- 33193 holds 'sfot' / 'sfin' (op 0x51, the 2D layer to 0 / 0x80808080 over 60 ticks) and 'ffot' / 'ffin' (op 0x0f,
  the scene). A screen change fades both out, waits 8 frames (FUN_10233d90), switches and fades both in. The creator
  fades in only its 2D layer at its start (FUN_10233db0); its scene comes in once the dancer shows (FUN_10245fb0 'ffin').
  The select screen fades in once its scene has loaded (FUN_10230a10 loads first). Leaving for the world fades out
  first. UI fade: the UI shader multiplies by the level (colour and alpha) *(inf: op 0x51 as a modulate)*.
- The window is created hidden (no frame presented, so unmapped on Wayland) until the title can draw (UI data and
  flyover, or a failure).

### No egui fallback
- The egui login, title, select / delete / confirm, creator and Config windows, the egui world HUD (target, vitals, KO,
  chat) and name plates, and the character preview model are gone. Without game data one plain error shows. egui stays
  for input events and the F12 overlay. Config has no game screen yet: it buzzes.

### HUD: party row and target window (FUN_101f9560, FUN_10159080 -> FUN_10158e10, registry 0x10366460)
- Row: HP gauge (+0x1a, +7), MP gauge (+0x31, +0x11), name, HP number (+0x58, +1) coloured by HP % (FUN_101f93e0), MP
  number (+0x62, +10, 0x80808080). The MP gauge and number always show (a WAR shows an empty gauge and "0"). TP
  (FUN_101f9940 at +0x30, +10) only with config 0xae bit 0 (FUN_1018e330(0xae, 0, 4, 0, 0, 1, 0, 0): default 0), so the
  retail default has no TP; we drew it. Alliance rows (FUN_101f9750) have no MP gauge, MP number at (+0x68, +8).
- Region stacking: windows whose registry flags have 0x2000 (targetwi: 0x02002401) sit on region 1's window, the party
  window: frame top = party frame top - frame height - 2 (at least 16), so the target window rises as the party grows
  (scratchpad csfix/hud_solo_x3.png, hud_p3_x3.png vs images/26.png). Region masks 0x1036a240: 0x1000, 0x2000,
  0x4000, 0x10000000.

### Corrections to earlier notes
- "The client plays the event once the zone is up, after 1.5 s" (Live NPC talk entry): replaced by the actor wait.
- "Fade schedulers ... drawn as an overlay colour with alpha a / 128": a multiply (above).
- "camera paths with flag bit 20 (player-relative)": bit 20 is the follow-camera end point.

### Open
- Name plates in cutscenes: ours show over visible NPCs; whether retail hides them during events is not traced
  (FUN_100ce4d0's vtable checks).
- The map window (op 0xc8 opens menu_mapframe through FUN_101ee9c0, 0x8b sets marker slot 0 "Ailevia", 0x8a closes):
  only the state and markers are kept; there is no map window yet.
- Not done: camera roll, the mouth's 8-tick blend out, the 0x5c volume subs, 0x5b / 0x66 finishing in one call when
  cached, motion-file model kinds, the alliance windows, the HUD window FUN_10217e90 of 0x46 sub 1.
- After the VM-speed fix 0x1f7 has not been played live again (the one test character has seen it); its timing is
  the headless VM's (unit tests opening_actors, sandoria_opening).

From the research notes:
- FUN_100ad000 runs each frame from the main per-frame function 0x10094ea0 (DAT_1046ddf9 = its result; the VMs run while
  it is set). Its wait FUN_100ad460: FUN_100ad740 resolves block ids (0x7ffffff0 us, 0x7fffffc1.. party / alliance),
  FUN_100bb290 tests the binding; a request (FUN_100ad230) marks the bitmap (FUN_100ad880) and resets the 0x78-tick
  timeout DAT_10475ce8. With Mode & 0x100 clear it also waits while a visible actor's model (+0x70 -> +0x11c,
  FUN_10081c30) is busy or the actor's state machine is in state 7. Then FUN_1008d6a0 builds the VMs (FUN_100bb300);
  each bound actor's +4 is copied to +0x24 and FUN_100baf30 starts its body from it.
- Bind also clears +0x12c bit 16 and sets +0x170 from +0x16c, or 0; FUN_100ad2c0 clears +0x1f8 / +0x1fa at the event's
  start. Unbind is FUN_100bb750.
- Bit 18 makes an actor untargetable (0x800000) only while +0x13b bit 0 is clear. Server 0x00E positions keep updating
  +4 / +0x24 during the event (0x1009a14b..0x1009a222) unless op 0xac holds the actor (+0x13b bit 0).
- Op 0x38 (FUN_100b44e0): DAT_1046df04 = val@1 | 0x2000, ORed with the event Mode DAT_1046d210; the hidden actors'
  models are dropped (FUN_10094150 -> FUN_10091150). 0x1f7 runs `38 #19` at its start (every unbound NPC and other
  player hidden) and `38 #3` at 0x3c74 (ambient NPCs back, players still hidden). Bit 0x01's put-back is FUN_10091c10.
- Mouth: FUN_100c14d0 calls FUN_10086710 once a 0x2b line shows; FUN_100867a0 plays only on actors with +0x128 bit
  0x20000 (default 0x20001), the face motion named by model +0x164 (default 'mou4', else 'mou6') through FUN_100cc0a0.
  0x23 and unbind (FUN_10086760) stop it with the 8-tick blend. Retail neither turns the speaker nor plays a body talk
  motion for 0x2b; the scripts' 0x66 'tlk0' does that.
- 0x46: every sub advances 2 and does nothing while the player has no model; sub 1 calls FUN_10217e90 *(inf: hides a HUD
  window)*.
- 0x5b / 0x66 play and advance in the same call when the file is cached (ours take at least 2 frames).
- Motion scheduler op 0x28 (32732 'tlk1'): FUN_100c6b70 + FUN_100cb8e0, a 10-tick blend into a chosen motion *(inf: back
  to the stance)*.
- The schedulers of 0x1f7 (#130 -> 30834 s0xx, #200 -> 30904 fades, #208 -> 30912 v0xx / s004) use only ops 0x01 (a
  no-op: the default case at 0x10057019), 0x04 camera, 0x0f fade, 0x10 crossfade and 0x00 end; every 0x45 passes speed
  #0 (1.0). Loading is synchronous (FUN_10072200); stop (FUN_10055f40) only kills the task; wait (FUN_10061f20) holds
  while the file loads or the task exists.
- Camera path placement (mode word @0x00, FUN_1003b900 / FUN_1003afd0): world space (mode 0) for all 104 paths of 30834
  and 132 of 30912; the only relative ones are 30904's c00i..c0bc.
- Read as matching ours: 0x1c's timer armed and decremented in the same call (dt >= 1); 0x6f 16 ticks (17 frames); 0x21
  sets daca = def8 = 1, yields, then 1 -> FUN_100bb240 -> 2 -> 0 and FUN_100acf20 in the same frame; 0x24 advances 7
  without yielding; retail's 0x25 cleanup also closes the map; FUN_100ac970 sets window state 2 after 0x24 / 0x25, so a
  0x23 right after a choice would cancel; 0x2f's bit 0x80000 skips FUN_100bae70 in FUN_1008d280; 0x5e / 0x6b also stop
  the event motion (FUN_10086660) and set +0x1a0 / +0x7c8 / +0x7d8; `7f 34 n` is a timed page of n x 60 ticks (7f 38 raw
  ticks) counted by FUN_10122ca0, keys ignored (FUN_10122c80), closed without a key by FUN_10122e90.

## Event ops 0x34 / 0x35: another area during an event (2026-10-22)

- 0x34 (FUN_100b3df0) and 0x35 (FUN_100b3ed0) take three frames (counter 0, 300, then work) and call FUN_10184380
  with the value: the zone loader, so the event's world becomes that area (file zone::file_id(area)) with its
  scene, collision, effects and environment. 0x34 has a branch to FUN_10184600 (environment reset) on
  DAT_10476f10, which nothing seen sets; 0x35 lacks it.
- Zone 230 event 0x7553 (RoV 1-1, "The crystal resonates..."): 0x34 #541 (DAT 641, a 6 MB stone chamber), the
  scene, then 0x35 #230 brings Southern San d'Oria back; op 0x77 / 0x78 set and restore the time and weather.
- Ours: the op sets World::area.want; the App loads the area like a zone (or, for the zone's id, swaps back the
  kept renderer, collision, weather keys and effect library: Effects::switch_zone) and the op's wait ends then.
  A zone load drops the switch. The level-5 scene checked live by the user.

## Event ops 0x73 / 0xad / 0xc4 / 0x7d: actors run action files (2026-10-22)

- FUN_100b4590(off, kind) (0x73: off 0, kind 1; 0xc4 via FUN_100b4550: off 1, kind 0x10 + sub) and FUN_100bb340
  (0xad: u8@1 high nibble must be 0, low nibble = kind): val id, actors A and B (both with models, +0x120 bit 9),
  then A model vtable slot (B model, id, "main"). Lengths 0xb (0x73), 0xc (0xad, 0xc4).
- Slots (character vtables 0x1032db40 / 0x1032e890; base 0x1032cfe0 has stubs): each adds a base to the id and
  calls FUN_100a98d0 (loads that file and runs "main" on A -> B): kind 0 +0x2d0 item (id < 100: 0x1330, else 0xdca5),
  1 +0x2c4 magic 0xaf0 (FUN_100a9700 also prints text through FUN_10127c00; events pass none), 2 +0x2cc 0x113c,
  3 +0x2d4 0x1394, 4 +0x2d8 0xc7ef, 5 +0x2dc 0xdd6d, 6 +0x2e0 0x1071b, 7 +0x2e4 0x11323, 8 +0x2e8 0x11423,
  9 +0x2ec 0x19031. The same bases as the 0x028 action categories (fx effect_base).
- 0x10 +0x2f0 / 0x12 +0x2f4 (FUN_100a9a30 / FUN_100a9a90): vtable +0x3e4 (FUN_10085b50) builds an action of one
  target with a zeroed record (DAT_1032cfac, 11 zero dwords), category 3 (weapon skill) / 0xb (mob skill),
  animation = id, played through +0x2c0. 0x11 +0x2f8 is FUN_100d67b0 only in vtable 0x1032e890 (others stub):
  unless +0x2a4, a category 1 action and a melee swing (FUN_100d6850).
- 0x7d (FUN_100b8b20): the player runs file 0x13f8 + val "main" on itself (FUN_10062e20). Length 3.

## Event ops that store values: 0x9c, 0x64, 0x65, 0xaa, 0x72, 0xb7 (2026-10-22)

Handlers from the current build's dispatcher switch FUN_100bc280 (case -> FUN_ map in the session scratchpad,
dispatch.c): 0x9c FUN_100ba100, 0x64 FUN_100b75c0, 0x65 FUN_100b7860, 0xaa FUN_100babe0, 0x72 FUN_100b84b0, 0xb7
FUN_100afee0 (also 0x31 FUN_100b5630, 0x4c FUN_100b6950, 0x4d FUN_100b6a00, 0x4f FUN_100b69b0, 0x8e FUN_100b6980, 0x8f
FUN_100b6a30, 0xb4 FUN_100b0a00, 0x82 FUN_100b9040, 0x69 FUN_100b7a60, 0x6a FUN_100b7af0, 0x20 FUN_100b34c0, 0x30
FUN_100b5620, 0x75 FUN_100b8660).
- 0x9c: set@1 = 2 for language 1..3 (2 / 3 count as English since the European versions went), else 1. Len 3.
- 0x64: set@1 = ftol(sqrt((v7 - v3)^2 + (v9 - v5)^2)) with 32-bit integer squares (asm 100b75c0). Len 0xb.
- 0x65: set@1 = ftol(3D distance actor@3 -> actor@7 x 1000.0 (double 0x1032a110)); positions +4 / +8 / +0xc, or the
  event body's +0x140.. (actor+0xd4 -> +0x260) when +0x120 bit 7; 0 when either actor is missing. Len 0xb.
- 0xaa: val@1 = Vana'diel time in earth seconds (hour 0x90, day 0xd80, week 0x6c00, month 0x19500, year 0x12fc00):
  @3 year + 0x376 (886), @5 month + 1, @7 day + 1, @9 weekday, @b hour, @d minute (t % 0x90 * 60 / 0x90), @f moon step
  (t / 0x5e80 % 12). Len 0x11.
- 0x72: sub 0 starts loading file 0x1b79 (val@2 < 100) or 0x1b7d; a failed load jumps 10 (over the sub 1); len 4. Sub 1
  (yields until loaded, DAT_104886f5): row = file 0x1b78[zone] (or 0x1b7c[zone - 100], both 256 bytes, loaded at
  start, FUN_100954a5); bytes at row * 0x1950 + (val@4 % 0x870) * 3 -> DAT_10488800..: zone work 0x1002..0x1004 (zone
  work base DAT_104887f8, FUN_100af4c0). Both set +0x25a. Files: 0x1b79 38 rows, 0x1b7d 52 rows. Values are weather
  ids (230 day 0: 1, 2, 255): the forecast NPCs (event 0x278 in 230).
- 0xb7: sub 0 writes val@8 into actor@2's VM (+0xd4, needs the actor) at the operand @6 *of that VM's current op*
  (FUN_100af310 with ECX = the target VM, asm 100aff55); 1 str@2 = actor@4's name (+0x7c, or +0x214 when +0x210 != 0;
  "" when missing); 2 set@2 = server id (0); 3 set@2 = ActIndex (FUN_100afb00's second result; 0xffff); 4
  DAT_10480a94[val@2] (0..8) = ActIndex, a table nothing in the build reads (cleared to 0xffff at 144153). XiEvents
  words subs 3 / 4 differently; the decompile above is what we follow.
- Ours: Host::language / index / weather_day (client/event.rs weather_day reads the files); test weather_table.

## Event op 0x31: walk to a point in 3D (2026-10-22)

- FUN_100b5630. Sub 0 (len 10): FUN_1008af20 on the actor (stops its '@tl0' / '@tr0' steps, model vtable +0x29c),
  then the thread slot (+0x20 + thread * 0x20) gets x val@2, height val@6, z val@4 (x 0.001: +0x28 / +0x2c / +0x30)
  and a frame limit val@8 (short +0x38). Sub 1 (len 2): d = target - body (+0x140..), body dir (+0x154) =
  atan2(-dz, dx); limit < 1 -> done where it is; |d| <= speed (+0x168) x frame ticks x _DAT_1032b160 -> snap, done;
  else step along d. Then limit -= frame ticks (ftol), +0x25a = 1 (ends the frame) and actor+0x124 |= 0x20000. Both
  subs end with the ground snap (FUN_10181290 with range 50 for the player, else FUN_10181300) unless actor +0x128
  bit 14 or +0x120 bits 20 / 21 (ours: Body.no_ground). The limit bounds the time, not the speed.
- Ours: Thread.frames, move_3d, Effect::StopTurn. Zone 231 event 0x26 walks for 61 / 301 / 481 frames.

## Event op 0x82: region test on the event actor (2026-10-22)

- FUN_100b9040: u32@1 (raw, FUN_100afac0) is a RID region 4cc found by FUN_1017ad70; the VM's actor's model
  position (+0xa0 -> +0x34..+0x40) is tested with FUN_1017ad80 (point twice). Inside: len 7; outside, or no region /
  actor / model: jump to u16@5. Ours always fell through; the headless host keeps that (Host::in_region Some(true)),
  the live host tests Region::contains of the zone RID record whose tag matches. Lower Jeuno (245) uses e6t0 / e6t1.

## Event special values: race, job, server id (2026-10-23)

- FUN_100af4c0 (all.c ~130780): 0x7f07 / 0x7f87 = the bound actor's / player's race byte (+0xef; 9,374 player.7 and
  2,118 self.7 reads, e.g. Port Windurst 0x131 picks camera s100 over s008 for a Galka); 0x7f06 / 0x7f86 main job,
  0x7f08 / 0x7f88 its level (DAT_10485640 / 41 = s2c 0x061 @0x0C / @0x0D; 0x7f08 is 1 for a VM not the player's);
  0x7f0a / 0x7f8a the server id (+0x78). Ours: Host::race / server_id cached per tick, player_word from 0x061.
  0x7f0b / 0x7f8b (+0x124 bit 25, 475 sites) not decoded. `event-run --race N` sets the player's race offline.
- Event VM audit 2026-10-23: a re-ranking of the 2026-10-22 comparison's items (11 done, 1 approximate, 6
  partial, 4 missing) and the special values above.
- Op 0x90 (FUN_100b3540): the event actor hidden as op 0x22 1 (+0x120 bit 17). Op 0xb5 sub 0 (FUN_100b10f0): the
  event actor's name = str@2 (24 bytes into +0x7c) unless it has an alternate name (+0x210); ours sets the entity name.
- Op 0x92 (FUN_100b7d10, actor@2 +0x12c bit 16 = u8@1) is NOT "hide in the event": scripts set it to 1 on the
  actors that then speak (Southern San d'Oria event 0x17: npc05f, npc0ed, each with op 0x94 beside it). Its reader
  FUN_100977f0 gates something in FUN_10097840 for PCs (not traced); left alone.
- Op 0xb4 (FUN_100b0a00; 5,146 sites): every sub ends the frame. 0 / 0x13 write the 16 literal bytes at pc + 4 into
  str@2 (byte 15 zeroed; 0x13 '@' -> ' '); 1 reads event string slot val@4 (0..3) into str@2, 4 writes it (DAT_104882b8
  / DAT_10488d08; ours: Start::strings, which the message string codes read); 9 / 0xc read the cast bar's / event
  timer's progress (ours 0: those windows aren't modelled); 0x15 waits while the map window is open. 2 / 3 target
  window, 7 / 8 casttime, 0xa / 0xb eventtim, 0xf..0x12 chocobo race windows (done since: "Chocobo racing"), 0x14 map view: host effects only so far.
  Sweep of zones 230 / 240 after: 1,450 of 1,489 events finish headless, 0 faults.
- Smaller VM fixes (audit R10 / R14 / R15 / R20 / R21): 0xb0's talking mouth is actor@6 (the prefix stays actor@2);
  0xbe stores the caller's real server id; a 0x5b / 0x66 / 0x5f motion named 0 or 'xxxx' only loads its file; 0xb6
  0xf / 0x17 set the event actor's / player's scale (+0x204 = val@2 * 0.01, Actor::event_scale); frame ends after b5,
  c1, 7e, 71, a7, b3 and the 0x87 / 0x88 / 0x8c / 0xa6 sends. Sweep 230 / 240 unchanged (1,450 / 1,489, 0 faults).
- Op 0xac sub 1 (FUN_100bb180): the event actor's event status +0x174 = val@2; a bound actor poses with it (+0x170)
  while the event runs. City zones 231..246 use 0 (13), 1 (battle stance, 11), 34 (2), 2 (corpse, 1). Ours:
  State::event_status, read by actor_place; riding 5 / 0x55 skipped until the chocobo / mount model is spawned
  (0x7e waits for that too). Subs 0 (server status), 2 / 3 (update freeze, c2s 0x016), 4 not done.
- Op 0xa7 (FUN_100baa60, 108 sites, battlefield registration NPCs): sub 0 sets body +0x180 bit 0 and yields; the next
  call sends the update (c2s 0x05B mode 1, FUN_100a0510), zeroes +0x184, advances 2, yields. Sub 1 yields until bit 0
  clears, then set@2 = +0x184 and advances 4. s2c 0x0BF (FUN_100a2160 -> FUN_100bab20; LSB
  GP_SERV_COMMAND_REGISTRATION: Result u16 @6, ActIndex u32 @0xC) finds the actor by ActIndex and, if it runs an event,
  stores Result in +0x184 and clears bit 0. Ours: Runtime::registration on the running event (the index is logged).
- Packet ops (audit R17), each call ends the frame; a failed packet alloc retries without advancing:
  - 0x8c (FUN_100b98e0, 196 sites, guild image-support / recipe NPCs): c2s 0x058 RECIPE (0x14 bytes) with mode +0xa
    = sub (1 for sub 0). Sub 0 {+4 val@2, +6 val@4, +8 val@6} len 8; 2 {+4, +6, +8 = 0, +0x12 val@6, +0xc val@8, +0xe
    val@10} len 12; 3 / 4 {+4, +6, +0x12 val@6, +0x10 val@8} len 10; 5 {+0xc val@2, +4, +6, +0x12, +0x10, +8 val@12}
    len 14, arms no wait. Sub 1 waits while DAT_10480a90 is set, then len 2. s2c 0x031 (FUN_1009f7c0) clears it; type
    @0x30 1 / 3: Z40..Z44 = u16 @4..@0xc, Z55 = u16 @0xe, Z45.. / Z4D.. = items @0x10 / counts @0x20; type 4 the same
    but one slot per unit (FUN_1009f8e0, count 1 each); type 2 a list: Z2..Z9 = u16 @0x10.., 0x1700..0x1707 = @0x20..,
    0x1708 = @0x32. Southern San d'Oria 0x28a (Orechiniel) sends skill 5, mode 1 headless.
  - 0x87 / 0x88 (FUN_100b9140 / FUN_100b9220, world pass NPCs): c2s 0x01B FRIENDPASS (0x1c bytes) Para +4 = 0 / 2
    for 0x87, 1 / 3 for 0x88 (sub 0 / 2); sub 1 waits on DAT_1048557a (zeroed at every event start). s2c 0x059
    (FUN_1009fa00): Z2 = i8 @0x20, Z3..Z5 = u32 @4 / @8 / @0xc, Z6 = i8 @0x21, string slot 0 (DAT_10488d08) = the 16
    bytes @0x10, then the flag clears.
  - 0xa6 (FUN_100ba9c0): sub 0 c2s 0x0EB (header only), sub 1 waits on DAT_104804c0, sub 2 set@2 = DAT_10485a28. s2c
    0x10E (100a2100), only while waiting: DAT_10485a28 = u32 @4 (LSB MapNum).
  - Ours: Packet::Raw, Runtime::answer(id, packet); headless runs answer with empty packets. Sweep 230 / 240 unchanged.
- Op 0x6a volume fades (audit R16): each channel gets a fade task (FUN_10035a00, one per channel: 1 DAT_1046392c,
  2 DAT_10463928, 4 DAT_10463930, 8 DAT_10463934) starting at the channel's level; its tick FUN_10035940 takes the
  frame's ticks off the remaining count and sets from + (to - from) * (1 - left / total) (constants 0.0 / 1.0 at
  0x103295d8 / 0x1032961c), ending on the target once below 0. A replaced or cancelled task lands on its target
  first (destructor FUN_10035b00); 0x69's sets cancel the fade the same way (FUN_10036020 / FUN_10036070). The
  channel setters multiply by DAT_103516fc * DAT_103516f8 (config) while the task starts from the multiplied level,
  so retail compounds the config factor during a fade (not copied). Channel 4 (zone ambient loop) re-levels its
  voice DAT_10463910 when it changes; the others are read when a voice starts. Ours: Audio::fades, step_fades.
- Op 0x59 subs 0..3 (FUN_100b6a60, audit R18): 0 / 2 the event actor's +0xdc / +0xe0 = val@2 (len 4), 1 / 3 actor@2's
  = val@6 (len 8; no advance while actor@2 is missing). Both live on the actor (getters FUN_10084b40 / FUN_10084b80,
  vtable slots +0x13c / +0x144 of 0x1032cfe0, 100 when unset) and are read only while FUN_10087060 holds (event
  running, DAT_10487e48 *(inf)*), and only when not 0:
  - +0xdc, the turn speed: FUN_100c63d0 eases the model's drawn rotation (+0x61c..+0x624) toward the actor's (+0xe4)
    once a tick, angles wrapped, by 0.125 or +0xdc x 0.00125 (0x10331364; 100 = the default).
  - +0xe0, the head-look speed: FUN_100d5b10 steps the look weight (K+0xbc) by 0.04 or +0xe0 x 0.01 x 0.04
    (0x10329a18 / 0x1032a85c).
  - Ours: Actor::turn_pct / look_pct, turn_rate() for entities and event poses, Look::step's rate.

From the research notes:
- The audit (2026-10-22/23) compared all 218 XiEvents opcode pages (0x00..0xd9) plus 0xda (current build only) with
  dat/event_ops.rs, event_vm.rs and client/event.rs; disagreements were settled by the decompile (dispatcher
  FUN_100bc280; site counts from event-dump over zones 0..298, 6.6M ops). XiEvents is wrong, by the decompile, on 0x13,
  0x28 / 0x29, 0x38, 0x3a / 0x3b, 0x4a, 0x59 sub 4, 0x99, 0xa1, 0xa2, 0xae sub 8, 0xc4, 0x9d and 0xb7 sub 3. The items
  it ranked (R1..R21) are done since (the event op entries below), except op 0xb3; R19's flags have no visible effect
  for us.
- Constants: _DAT_1032a22c 0.001, _DAT_10329a18 0.01, _DAT_1032a378 0.1, _DAT_10329d2c 6.283, _DAT_10330250 1/4096.
- Op 0xb3 (75 sites in 7 zones; not done): a mini-game, FUN_100a3310 types 1 / 10..13 with the window DAT_10664444;
  every sub yields. Its actors (zones 104, 109, 119, 243, 244, 248, 249) are not spawned by LSB.
- Retail details the audit noted: 0x80 waits only for bound character actors (+0x120 bit 7) and skips model types
  (+0xee) 3 / 4 / 5; the door status ops skip their write while actor +0x120 bit 2 is set (op 0xab sub 3); 0x5c sub 0xb0
  (4 bytes) stores the playing music in var@2 and sub 0xb1 is 2 bytes (no data uses either).
- Flags with no visible effect for us: 0x94 (FUN_100b9cb0, 14,752 sites) actor@2 +0x12c bit 17, read by FUN_100cbde0 to
  animate every frame (no 4-frame skip); 0x81 (FUN_100b8fb0) model +0x8b4 = u8@1 (reader 0x100c759f); 0x7c
  (FUN_100b8a80) +0x128 bit 17, enabling FUN_10087e80 (every 0x8e ticks, +0x14e times, FUN_100ce0e0 on skeleton actors);
  0x86 actor@2 +0x12c bit 3.

## Event input window: op 0x71 and "menu    passinpu" (2026-10-23)

Full spec: scratchpad passinpu/SPEC.md of that session; the facts:
- Op 0x71 (FUN_100b7e10, 5,585 sites), every sub ends the frame, unknown subs stay. Globals: DAT_10489930 input open
  (cleared only by the callback LAB_100b83d0), DAT_1047fab0 waiting for the server (cleared by s2c 0x052 mode 3,
  handler 0x100a2050, and at event start), DAT_104886e0 the 16-byte text (kept across inputs).
- Opens (FUN_10206540(cb, 0, kind, max); an open while one is up does nothing): 0 kind 0 max 16 (len 2); 0x10 kind
  val@2 + 1 max 8 (4); 0x12 kind val@2 + 1 max val@4 (6); 0x30 kind val@2 + 3 max 16 (4); 0x32 kind val@2 + 3 max val@4
  (6). 1: once closed, c2s 0x060 PASSWARDS {+4 target u32, +8 index u16, +0xa 0, +0xc text[16]} (len 2); 2: waits for
  0x052 mode 3 (len 2; LSB answers 0x060 with onEventUpdate, 0x052 mode 1, then mode 3); 3: set@2 = vulgar-name check
  (FUN_10094160, "entryz.dic" / "VulgarName", not in the install: 0); 0x11 / 0x13: once closed, set@2 = atoi(text);
  0x31: once closed, the 16 bytes into str@2. 0x20 / 0x21 maze preview ("menu    prvdungp"), 0x40 / 0x41 linkshell
  picker ("menu    lscswin"), 0x50..0x55 a full-screen picture (zone 291): not done.
- Kinds (title from group 0xb by table 0x103854c4): 0 none, child 1 the "Password:" sprite (windowps 328), text at
  x + 80 (92 fr / de), printable ASCII; 1 0xb9 "Enter quill amount: " digits; 2 0xbe "Enter number:" digits; 3 0xb9
  letters; 4 0xc8 "Enter password: " letters; 5 0xc9 "Enter name: " letters. Max clamped to 16.
- Window: 16, H - 38, 366 x 22 (the msgline rect, DAT width kept), registry flags 0x12 (animated, Escape does not close
  through the generic path). Title at (x + 4, y + 4), the text right after it, 200 px around the caret, steady '|'.
  Opening sets the log's input-line flag (DAT_1062193c +0x4c) and takes the text engine from the chat line.
- Keys (shared text engine FUN_101b5d10): over max SE 0004, other characters dropped silently; Left / Right / Home /
  End / Backspace / Delete edit. Enter (SE 0002, none when empty), Escape (SE 0003) and Up / Down (silent) all close it
  returning the text as typed: there is no cancelled result.
- Ours: Effect::Input, Packet::Passwords, Runtime::input_done, release mode 3; client event::Input, input_events,
  draw_event_input; topbar-shot --window passinpu:KIND:TEXT. Headless: Scripted::inputs; Lower Jeuno 0xc7 sends the
  typed name and finishes. Not seen live (this server has no Lower Jeuno / Port Jeuno NPCs to talk to).

## Event ops 0x7e (stance / mount) and 0xab 9 / 0xa (2026-10-23)

- 0x7e (FUN_100b8b80) subs 0 / 5 / 8 clear actor@2's event status (+0x174 = 0, and 8 also clears the mount id
  +0x1db). Ours removes the event status the actor poses with. Subs 1 / 3 / 6 / 7 mount the actor (status 5 or
  0x55, FUN_10097a20 spawns the chocobo / mount): not done, as for op 0xac's 5 / 0x55.
- 0xab 9 / 0xa set / clear DAT_10487ef5. Its only reader, FUN_10002d80, returns the effect-time multiplier: 1.0
  (_DAT_1032961c) while it is set, else _DAT_10456a68, a config value (setter FUN_10002d70, called from the config
  switch at 0x101aa703). Our effects always step at 1.0, so these subs change nothing here.

- 0xb6 0xd / 0xe (FUN_100b1150): the event actor becomes a chocobo: race +0xef = val@4 + 0x20 (our NPC race
  tables 32..36 are the chocobos), body +0x100 = val@6, head +0xfe = val@8, feet +0x106 = val@10, hands +0x102 =
  val@12, legs +0x104 = val@14 (0xe) or 0; face, main, sub and range cleared; +0x120 bit 30 = val@2 in {3, 4, 8}
  (meaning not traced). Sites take their values from Z registers (e.g. Bastok Mines actor 0x010ea097), i.e. the
  server: not seen live.

- Zoning: LSB re-sends every container after c2s 0x00C (charutils::SendInventory from 0x00C gameok, equipment
  as 0x050 too) and empties the temporary items and the recycle bin at zone-in, so ours resets the inventory
  (but the container sizes) at ZoneIn; that retail resets its copy on connect is inferred. The view order resets
  with it.
- The direct-use list colours (FUN_101f0810): usable items 0x80909040, equipped charged gear 0x80407090 when ready
  (FUN_100febe0: extdata kind 1, u16 @2 bit 0x4000) else 0x80404040.

## Field manuals: op 0x43, plurals, windows on the log (2026-10-24)

- Event op 0x43 (server_update) has a sub byte: `43 00` sends c2s 0x05B mode 1 with Z1 as the option, `43 01` waits
  for s2c 0x052 mode 1 (the 0x05C params come first, into Z2..Z9). Our op table had it as a fixed op with no sub, so
  neither form matched: nothing was sent and the wait fell through, leaving every mid-event server answer at 0
  (field manual pages read "Target level range: 0～0", an empty monster line). Now Len::Sub. Live (East Ronfaure
  Field Manual, event 61): page 1 sends option 18 (bits 0..3 = 2, 4..7 = the page), LSB answers updateEvent(6, 0, 0,
  0, 0, 1, 5, 64): "6 members of the pugil family." (7842 + Z9), "Target level range: 1～5.", "Training area: East
  Ronfaure."; registering, Review (option 1 / 6: "0/6 members ..."), Cancel ("Are you certain?", "Training regime
  canceled.") all run.
- Dialogue codes `7f 86 n` / `7f 92 n` pick the `[singular/plural]` alternative by message work[n] (+0xc50) / num[n]
  (+0xc64): English the second unless the value is 1; Japanese and language 3 the second above 1 (the expander's
  -0x7a / -0x6e cases, then FUN_100bdad0). Ours always took the first.
- Region stacking: every window with registry flag 0x1000 sits on the chat log (frame top = log top - height - 2, at
  least 16; FUN_10159080 -> FUN_10158e10), not only comyn / resynus / the shops: query (event choices), gmtell,
  playermo, chatctrl, magselec, abiselec, myroom, rmpost, mogdoor, mogext, mogpost, roomlist, storage / storage2,
  jobchang, jobcsel / jobcselu, arealist, shopmain, guildsho, merityn, maplist, comyn, resyn / resynus / resynde /
  resynfr, magic, ability, emote, mount, rmlo1 / 2 / 4, plnt1..6, mp_pmode, mp_abisc. Flag 0x2000 (targetwi,
  ut_point, conq3pts, imperial, allied, colopoin) sits on the party window. Ours: GameUi::stack_dy, applied by every
  layout window helper while GameUi::log_top is set (world frames). Live: the field manual's query now touches the
  log as in retail.
- Not done: the query window's scroll bar (retail shows it when the options outrun the rows).

## Event op 0xae subs 1..4: the name colour and the face motion (2026-10-25)

- Audit item R11 read sub 3 as a walk speed: entity +0x168 is the face motion a spoken line plays (FUN_100846b0
  returns it, 'mou4' without an entity; the entity init at all.c 107506 sets 0x34756f6d 'mou4'). FUN_100bb620 sub 3:
  actor@2 (id checked) +0x168 = DAT_1035d000[val@6] = {'mou4', 'kut4'}, values above 1 leave it; sub 4: 'mou4'.
- FUN_100ce0e0 plays that motion (FUN_100cd4e0 params 16.0, 1.0, region 4), or 'mou6' (16.0, 8.0, region 6) when the
  model lacks it. Ours: Actor::mouth_name, tried before 'mou6' (the two param sets are not told apart yet).
- Subs 1 / 2 (289 sites): actor@2 (id checked) +0x1d8 = val@6, or 0x17 for 2. FUN_1008db40 checks it first: below
  0x17 the name colour is "menu    ncol" entry +0x1d8 (DAT_104e1b98, the 0x17 ncol colours, FUN_1011c8b0); 0x17
  (the entity init, all.c 107535) means the usual rules. Entity::name_ncol. Seen in zone 50: npc0ca gets 'kut4' (sub
  3 with 1) and 'mou4' back (sub 4).

## Op 0xd4 sub 0: the map preview, and the teleport points on every map (2026-10-25)

- Teleport point table: item records 0xf600..0xf613 (file 55504, every language), 32 points of 20 bytes from record
  + 4: u16 id, u16 kind, u16 zone (0 empty), u8 sub-map key, u8 mask bit, i32 x / z / height (x 0.001). 576 points in
  30261006_0. Kinds (table 0x10382190: icon, locked value, name): Home Point, Telepoint, Survival Guide, Waypoint,
  Beginner, ZoneChange, Atmos, Up, Down, Atmos(S), Eschan Portal, Ethereal Ingress; kinds 12+ read row 0. Icons index
  the map's sprite list 0x1038214c (keytops3 0, 151, 159, 150, 152, 154, 155, 0, 363, 326, 327, 105, 516, 517, 522,
  523, 524, 525, 526, 522). Ours: dat/tpoints.rs, ItemCache::points.
- Masks: c2s 0x114 (header only, FUN_10099680) at every map open in modes 1 / 3 / 6 and 0 / 5 with an owned map
  (FUN_101f93d0; it also clears the "masks in" bit 8 of DAT_10485824); s2c 0x063 type 6 answers with 0x40 bytes from
  @8 (Home Point u32[4] @0, Survival Guide @0x10, Waypoint @0x20, Telepoint @0x30, Atmos(S) @0x34, Eschan @0x38).
  FUN_101cbc70 and siblings test bit b at offset + (b >> 5) x 4. LSB fills the first three.
- Points on a map (FUN_101f9420 each update, once the masks are in; FUN_101f9760 -> FUN_101f97a0 x 2 ->
  FUN_101f99a0): up to 16 markers (+0x6b4), every point on the map's zone and asked sub-key (+0x102) but the
  followed one unnamed, then the followed one named with its kind (so a 17th never shows). Flags 0x81, | 0x1000 when
  the kind has a mask and the bit is clear: FUN_101eef90 fades it in at 6 a tick, then (0x1000) out and in again,
  blinking. Drawn by the base draw (FUN_101eebd0) at fade level 0 before the set markers, label colour 2 at (+16, +1).
- Op 0xd4 sub 0 (FUN_100b2280): FUN_100b2550(6) waits (pc unchanged) while the map's image request is pending or
  before the key item table came (FUN_10087650); the 0x24 menu builder; then FUN_100b2570(6, current zone, -1, 1, 1)
  opens the map unless mode / zone / key match the open event map (DAT_104882b4 / DAT_104896e6 / DAT_104897f6), and
  the query object's callback +0x53c becomes LAB_101f9510. Sub 1 entries {u16 kind, u16 id}.
- Mode 6 (FUN_101f9a50 case 6): .MRK loaded but no sets, map0 or mapv3; owned only for 0x17f or a held key item
  (0x180 leaves +0xa46 clear: never shown); no record still opens (+0xa47, region -1). Zoom fit twice, keys off (+0x14
  & ~3 | 0x800), hidden at once (FUN_101efb10). Margins +0x7c / +0x7e = 30 and +0x80 / +0x82 = 96: FUN_101ee040's
  bounds widen to [base - 126, base + (512 + 126) - screen / zoom], and FUN_101ef990 adds +0x7c / +0x7e to every
  scroll target (so the followed point settles 30 map px up-left of the cursor point, as decompiled). Backdrop
  "menumap m_x36_00" (file 53442: an opaque black 32 x 32 texture; one sprite of 4 cells forming a 128-wide band
  around the image) drawn at (base - 30 - view) x zoom, scale zoom, before the image with its tint. Cursor point x =
  ftol(W / 512 x 200), y = h + (t - h) / 2 (C division), h = helpwind's rect bottom, t = the top of "menu query" if
  open, else of the log. Grid text (FUN_101fa9c0) is off in mode 6. Help / title slot 2 (+0xb4 / +0xb8) cleared at
  open; the base draw clears slot 2 for -1, leaves it for 0, else sets it.
- The callback (LAB_101f9510 -> FUN_101f9530), every VM frame while the 0x25 / 0x7f wait is pending
  (FUN_1014e0a0: entries only for options < 0x20; an option without one reads 0xffff), nothing until all 20
  records are in, and nothing for the last pair (+0x6c0 / +0x6c2): id 0xffff hides, clears slot 2 and keeps
  (kind, 0xffff); a point (raw kind and id) on another zone or sub-map: close callback LAB_101faff0, FUN_101f7d80
  (+0x110 / +0x112, +0x10d) closes the map next update and FUN_101f79e0(6, zone, map) reopens it there without the
  arrow if that record exists; on this map: scroll-to its pixel, markers, keep the pair; then (also when not found,
  pair not kept) owned: shown at once (FUN_101efb00), slot 2 = the map zone's place name; not owned: hidden, and
  FUN_101f8650 prints group 10 #7 "You do not possess a map of %s." once per zone (+0x108), or with no record
  FUN_101f86b0 (group 7 0x62).
- An answer or cancel (FUN_100b2a60 from the 0x25 / 0x7f waits) closes any event map FUN_100b2570 opened, mode 1
  included (FUN_101fa420(1): no reopen; config 0x8a gets the zoom), and resets the three globals.
- Helpwind slot 2 for every open map is the map's zone (+0x100), not the player's: they differ after Change Map's
  reopen and in the preview (ours used pos_zone).
- The menu titles: "Teleport where?（{place num 33}）": num 33 is G25 (0x1719), which the event sets from L19 before
  the menu; message slots 8..39 are the G registers (FUN_100c2e20). Ours read only 8 slots and printed "（）".
- Ours: map.rs Mode::Preview / open_preview / load_points / place_points / follow / Cmd::Preview / CloseEvent;
  event.rs option_points / map_preview / option_point; Host::map_ready. Live on Lnxcsfix (Southern San d'Oria Home
  Point #1 with !addallwarps, char_unlocks restored after): the zone list "Teleport where? (Southern San d'Oria)",
  Home Points #2..#4 ease toward the cursor point with "Home Point" labelled, the other Home Points and the three
  Beginner points as icons, the arrow, helpwind "Southern San d'Oria"; "Nowhere." hides it and empties the bar; a Jeuno
  list reopened the preview on Ru'Lude Gardens (243, not owned): hidden, "You do not possess a map of Ru'Lude
  Gardens." once; Escape ended the event with the map gone.

From the research notes:
- Op 0xd4's handler is FUN_100b2280 (dispatch FUN_100bc280); "Op 0xd4 option entries" in "Item info window" (items.md)
  names it FUN_100b2290. The select window never draws the entries (no grey option, icon or price): they are data for
  the one callback. The constructor FUN_1014dd30 fills +0x13c..+0x53b with 0xff; FUN_1014e020 (from vtable +8, the
  window's reset, inferred) clears all 32 and the callback +0x53c. Over all zone dumps the 148 zones with sub 0 are
  exactly those with sub 1, the 42 with sub 2 exactly those with sub 3.
- The points' i32 height is not read by these functions (inferred). Per type in 30261006_0: 0 121, 1 9, 2 98, 3 51, 4
  20, 5 156, 6 18, 7 29, 8 24, 9 18, 10 23, 11 9; types 5 / 7 / 8 are per-floor points of multi-map zones. Samples: id 0
  type 0 zone 230 (-85.468, -66.454); id 97 type 0 zone 230 (-165, 11); id 152 type 2 zone 231 bit 24; id 631 type 11
  zone 291 map 1. Escha portals (event 0x238c in 288 / 289 / 291) use type 10 (11 in 291), id 608 + slot.
- Type -> mask: Home Point +0x00 (FUN_101cbc70), Telepoint +0x30 (FUN_101cbcb0), Survival Guide +0x10 (FUN_101cbcf0),
  Waypoint +0x20 (FUN_101cbd30), Atmos(S) +0x34 (FUN_101cbd70), Eschan Portal +0x38 (FUN_101cbdb0); the other types have
  none (always open). s2c 0x063 type 6 goes to DAT_104858c4 (handler LAB_10099270, jump table 0x100993dc); @0x3c is
  unknown.
- The image request test in FUN_101f9a20 reads map +0x6c4 as null or *ptr == 0 (inferred: a load handle). Key -1 takes
  the sub-map under the player (FUN_101811d0); on a lift group 7 0x61 "You cannot view maps while riding on elevators."
  and nothing opens.
- Draw order: "menu    mapframe" is layer 0 (flags 0x20042), "menu    query" layer 2 (0x11012), so the menu draws over
  the map (inferred). The backdrop's 4 cells were read from an HD-scaled dump: to be re-checked with the stock file
  53442; that it darkens what the widened bounds expose is inferred.
- A reopen on another zone (close callback LAB_101faff0, game state 0x60) happens only if a region record exists for
  (zone, map), else the preview stays closed; each reopen sends c2s 0x114 and loads the table again. Repeated menus
  (Home Point loops) reopen the map each time.
- Markers: flags 0x89 when unnamed; label colour index 2 is 0x606070 (table 0x10382084), times alpha; the named
  (followed) point is drawn last, so on top (inferred).
- dat/items.rs Kind::Kf600 keeps +0x1580 as a u32; it is a pointer to record + 4 (unused).

## Event choice keys and the list's item preview (2026-10-25)

- Keys (FUN_1014e410, after the base window's FUN_10118260): Down / Up (and the bar caps 0x17 / 0x16) move the cursor
  one option, Right / Left (and the track 0x19 / 0x18) three; FUN_1014e0f0 clamps it to the options, no wrap. A step
  keeps it inside the 3 rows (top = cursor when above, cursor - 2 when past the third); a page keeps its screen row,
  the top at most options - 3. SE 0001 when it moved. Ours wrapped and ignored Left / Right (holding Down cycled the
  spark list; user, 2026-10-25).
- Escape (event 6): 0xff with SE 0003 while DAT_10485a70 allows it, else SE 0004. Op 0x25 then ends the event (Z0
  0xfe, cancelled); only op 0x7f hands 0xff to the script. The spark exchange (Fhelm Jobeizat, event 850) waits on
  both its menus with 0x25, so Escape in the item list ends the talk; the list's way back is its "None." row
  (option 17: dec L8, back to the categories).
- The item info window's group (+0x38) is set by its mode (FUN_1013e590): 1 (130, 240) 0x0a, 2 (16, 48) 0x50, 3 (130,
  260) 0x0a, 4 (16, 16, stacked on the choice) 0x50, 5 (130, 240) 0, else (16, 240) 0x0c; 0 with +0x371. Ours took
  the registry's 0x08 for every mode, so the walk hid the event list's preview (op 0xd4 sub 2) under the newer choice
  window (0x0c). Now set per mode (GameUi::set_group).
- Live (Lnxcsfix, Fhelm, the Items list): the preview shows above the list and follows the cursor; Down held stops
  on "None."; Left / Right page by 3.

## Event actor toggles, first batch: mouth, blinks, targeting, generators (2026-10-25)

- Op 0x7c (FUN_100b8a80, 4,908 sites): actor@2's entity +0x128 bit 17 = u8@1. FUN_10087e80 runs every frame: with the
  bit clear it cancels the mouth (FUN_10087e40: region 4 stopped with an 8-tick blend), so a line spoken meanwhile
  never moves the lips; scripts wrap silent "..." lines in 0x7c 0 / 0x7c 1. Ours: Entity.mouth_off drops Actor.mouth
  every frame *(the blend out is not done)*.
- Op 0x81 (FUN_100b8fb0, 4,905 sites): actor@2's model +0x8b4 = u8@1, the gate of the blink timer FUN_100cdf90 (a
  blink already playing finishes). Set before eyes-closed motions ('thk1'). Ours: Actor.blink_off.
- Both come back on at the event's end for the bound entities (FUN_100ae3f0: +0x128 |= bit 17, model +0x8b4 = 1); a
  new model starts with blinks on.
- Op 0xb6 0x14 / 0x15 (actor@2) and 0x12 / 0x13 (the event actor): TargetOffFlag (+0x128 bit 4) clear / set, our
  Entity.target_off; a later 0x00E with mask 0x04 overwrites it. Zone 280 only.
- Op 0xab 0xd / 0xe: the event actor's +0x130 bit 1 (as scheduler op 0x9a), our Entity.gens_off, read at the next
  model load / un-hide.
- Checked headless (event-run 230 0x17): "op 7c [Int(0), Actor(npc0ed)]" around its silent line.

From the research notes:
- Op 0x7c's reader FUN_10087e80 runs from the entity update FUN_1008e9a0. Bit set: the mouth countdown (+0x14e
  left, +0x150 -= frame ticks; below 0 on a CXiSkeletonActor FUN_100ce0e0 plays 'mou4' / 'mou6', +0x150 = 0x8e). Bit
  clear: FUN_10087e40 -> FUN_100ce160 stops region 4 with an 8.0-tick blend out (FUN_1001b170(8.0)), +0x14e = +0x150
  = 0. Entity init sets +0x128 = 0x20001 (mouth and footsteps on).
- Op 0x81's reader is the actor update FUN_100c63d0 (asm 0x100c759f): with +0x8b4 set and the status in {0, 1, 4, 6,
  0x1c, 0x1f, 0x26..0x2b, 0x2f, 0x30, 0x32..0x35, 0x38..0x53} or FUN_10084350 / FUN_10084370 true, FUN_100cdf90 runs
  the blink timer ('eye3').
- TargetOffFlag readers: FUN_10083430 -> FUN_10084580 (target candidates), FUN_10157d60 (the claimed auto-pick).
  Op 0xb6 0x12 / 0x13 have no sites. +0x130 bit 1 is read by actor vt +0x124 (FUN_10084a10) in FUN_10085060 (the
  0x1000 generator start at load and un-hide) and FUN_100c4290 (XiModelActor).
- Event end (FUN_100ae3f0, entities with +0x120 bit 7): +0x128 |= bit 17 and bit 0; +0x13c bit 19 cleared; +0x20c =
  0; +0x12c bits 3, 11, 26 and +0x124 bits 29..31 cleared; +0xdc / +0xe0 = 100; with a model +0x1a4 = +0x1a8, model
  +0x7c8 = +0x1a8, +0x7d8 = "    ", model +0x8b4 = 1, vt +0x150(0); DAT_10489900 = 0. Not reset: +0x120 bits 1 / 3 /
  6, +0x128 bits 1 / 24, +0x130 bit 1, model +0x798 (until the script clears them or FUN_1008a350 re-initialises the
  entity: +0x120 &= 0x1fb0, +0x128 = 0x20001, +0x13c bit 19 cleared, +0x20c = 0). A new model resets +0x8b4 = 1 and
  +0x798 = 0 (FUN_100c5d60, asm 0x100c6228).
- Op 0xab 0xf / 0x10 (DAT_10489900; 16 sites in 8 zones): read only by the 0x00D handler (asm 0x10099e89). With mask
  0x01 it normally casts down from y over 50.0 (FUN_10181290) and takes the floor y; with the flag set, an event
  running and the PC not bound (+0x120 bits 7 / 8 clear), it keeps the packet's y. Ours never snaps 0x00D positions,
  so the flag changes nothing (the missing snap is a separate gap).
- Unused by the data: 0xab 0x14..0x18 (DAT_1047d6a8[idx] bits) and 0xb6 0x12 / 0x13.

## Event op 0xab 0x11: every model built again after the event (2026-10-25)

- FUN_100bac90 0x11 sets DAT_1035af3c = val@2 (1,079 sites, at the end of cutscenes before the fade-in); zone load
  resets it to -1. FUN_10095900 (the per-frame model loader), once no event runs: every entity's model but ours goes
  (FUN_10092900: its riding animal, attached actors and sub-objects with it) and loads again, the load fade from 0, so
  everyone around fades back in. `init` is not run again.
- Ours: World.rebuild_models (cleared at zone-in); event::rebuild_models drops each entity actor but ours (and its
  ANIMAL actor; ride.rs asks for the animal again) and queues its look; the cached model returns at once with appear
  0. Furniture and auras are not entities and stay *(inf: retail keeps XiModelActors with +0x778 set)*.
- Checked headless: event-run 230 0x3d1 (npc 0x153) emits "op ab.17 [Int(0)]" before its end. Not seen live yet.

From the research notes:
- FUN_10095900 (from FUN_10096640) acts when DAT_1035af3c != -1 and no event runs (FUN_10087060 = DAT_10487e48): every
  entity index 0..0x8ff but ours (DAT_10485f7a), unless its model is an XiModelActor with +0x778 set. FUN_10092900
  also clears +0x120 bit 9 / +0x128 bit 2, turns ride state 1 / 2 into 3 and asks for the sub-animation again
  (FUN_1008f1d0). The loader rebuilds up to 50 a frame (DAT_1035af30), walking the DAT_10486020 bucket lists
  (inferred: by distance). The op's value is unused (anything but -1).

## Event toggles, part 2 (2026-10-25)

Ops 0xab 1 / 2, 5 / 6, 7 / 8, 0x19..0x1c, 0xae 5..8 and 0x61. Not seen live yet (each needs its cutscene).
- 0xab 1 / 2 (event actor, +0x120 bit 1): Entity.status_held; 0x00D / 0x00E statuses are not written while set.
- 0xab 5 / 6 (+0x120 bit 3): Entity.quiet_status; a status change plays no death motion, no status schedulers, and a
  door takes its new state without its open / close scheduler or box change *(inf: FUN_100ad1e0 / 270 own both)*.
- 0xab 8 / 7 (+0x128 bit 1): Entity.steps_always, footsteps while the motion is the idle one. Op 0x61 (FUN_100b74e0:
  the event actor's +0x128 bit 0 = u8@1 & 1): Entity.steps_off, no footsteps; the event end turns them on again.
- 0xab 0x1b / 0x1c (actor@2) and 0x19 / 0x1a (event actor), +0x13c bit 19: Entity.area_frozen keeps the area the
  actor has when it is set; 0xae 7 / 8 (actor@2, +0x20c = the 4cc u32@6, 'evc1'): Entity.area_override. Both feed
  actor_area (the actor's lighting area and FxActors::area_light); the event end clears them (FUN_100ae3f0).
- 0xae 5 / 6 (model +0x798, FUN_100cb400): Actor.motion_link; after the clock advances, a leader frame in (0, ours]
  becomes ours. Ours compares the current motions only (retail: each of the 7 regions) and reads the leader's frame
  from the frame before (one frame behind at most). A new model drops the link, as FUN_100c5d60 does.

From the research notes:
- 0xab 1 / 2 readers that skip the +0x16c write: 0x00D (asm 0x1009a4e2, @0x1f), 0x00E (0x1009c13b, @0x1f), 0x037
  (0x1009d477, @0x30), 0x030 synthesis (FUN_1009f990, @0xd). Sites: zones 36 / 78 (`ab 01; ac 01 #1 ... ac 01 #0; ab
  02`).
- 0xab 5 / 6: FUN_1008c6c0 (on every applied-status +0x170 change from FUN_1008e9a0) returns at once with the bit, so
  it skips doors' FUN_100ad1e0 (8 / 0x1a / 0x1d / 0x2d open) and FUN_100ad270 (9 / 0x1b / 0x1e / 0x2e close), lifts'
  FUN_10097a80, and the 'btid' / 'ntob' / 'bton', 'dead' / '1ead'..'3ead' / 'sdep', 'idle', 'inte' / 'ntoe' / 'eton'
  (0x22) and 'fsh0'.. motions. Data: door scripts in zones 50, 72..77 (`ab 06; 4c; wait; ab 05`).
- 0xab 8 / 7: FUN_100d4bc0 skips step detection when there is no op 0xbc counter (+0x8ab), leg mode != 3 (+0x878),
  the status motion is the idle one (+0x7d8 == +0x7c8), +0x128 bit 1 is clear and there is no landing step (+0x8b6).
  +0x128 bit 0 clear returns at once. Data: event walks (`ab 08; set_speed; walk_to; wait_timer; ab 07`).
- 0xab 0x1b..0x19: the reader is FUN_10083240 in FUN_100a4ed0 (the CXiCollisionActor update): after a floor hit,
  unless bit 19, area = entity +0x20c when non-zero (FUN_10083290), else the floor object's 4cc, -> vt +0x184
  (FUN_100a4700: actor +0x5e4). Users of +0x5e4: the actor's lights (FUN_100a57f0 -> FUN_1018b9a0 -> vt +0x224), the
  rider -> mount copy (FUN_100c8ed0 / FUN_100c9330), effect op 0x8f. 0x19 / 0x1a have no sites; 0x1b / 0x1c are in
  zones 36 and 72; 0xae 7 / 8 in zone 290 ('evc1'). The 2019 build has +0x208 / bit 12 for these.
- 0xae 5 / 6 (FUN_100bb620) reader FUN_100cb400, at the end of FUN_100c63d0: for each of the 7 motion regions, L =
  the leader's region entry (else its region 0 entry), F = ours (FUN_1001b1a0 on motion object +0x674, +0x24 + 0x14
  i); when both exist and 0 < L.frame <= F.frame, F.frame = L.frame (inferred: vt +0x30 returns +0x24). Data: before
  paired motions ('jmp0', 'tuk4' / 'tuk0', 'fut0', 'pro0').

## The control lock: event ops 0x20 / 0x30 (R9, 2026-10-25)

- DAT_10482f18 (current build) is the 2019 DAT_10470520 our talk lock modelled: one "user control locked" flag. Set
  by a talk request (FUN_1007bf30), the event start (FUN_10094190), op 0x20 (FUN_100b34c0: = u8@1). The event end
  (FUN_100ae3f0) clears it only while DAT_10488100 != 0 (set 1 at event init, FUN_100aed00); op 0x30 (FUN_100b5620)
  sets DAT_10488100 = 0, so the lock outlasts the event (chained events). Per frame (FUN_10096640, all.c ~115839):
  freed when the talk target (FUN_100fc300) is gone, or has +0x12c bit 30 and +0x124 bit 12 (not traced). Zone
  init clears it (FUN_10093720 area). While set: no talk, no c2s 0x015, the menu keys but 0x11 ignored.
- Ours: World.control_lock (time, target) replaces talk_lock. It also stops our movement and turning (as an event
  does), so after a talk the player stands until the server answers (LSB: an event start or s2c 0x052 within ~0.35 s
  in the user's log). Freed by: the event end unless carried, s2c 0x052 mode 0, any 0x052 with no event running
  *(inf: the release after a carried end)*, its target gone, a zone change, or 10 s *(inf)*.
- Live (Lnxcsfix, the Southern San d'Oria home point): talk, the event, Escape: walked off at once after.

## Event op 0x46 sub 3: the camera seeded at a point (2026-10-25)

- FUN_100b6440: sub 0 kills the camera tasks and calls FUN_10021680(offset, the player's model) with (0, 0, 0, 1),
  which FUN_10021680 replaces by (-4, -2, 0): the eye at that point in the player's frame (rotations from vtable
  +0x1c0, position +0x1bc), the look at the player's position 0.5 up. Sub 3 does the same with (val@2, val@4,
  val@6) x 0.001 (DAT_1032a22c), read the first time a run gets there (DAT_104897ea bit 0) and reused after; 8 bytes.
- The 4 sites (zones 210, 232, 236, 239) follow "You can move the camera to check your character's appearance.":
  `46 00; 46 03 #4000 #-1200 #0`, the eye 4 in front of the player and 1.2 up, looking back at them.
- Ours: Effect::Camera's offset, camera::face_at (face() is face_at with (-4, -2, 0), or (-3, -1.5, 0) in the Mog
  House); the side axis's sense is inferred (no site uses z). Not seen live.

## Event op 0xb6 subs 0 / 1 on a model NPC (2026-10-25)

- FUN_100b1150 sub 0 writes entity +0xfc and sub 1 +0xef. +0xfc is the face of a race-and-gear look but the model id
  of a model NPC (0x00E SubKind 0 sets it), +0xef its race code. Ours always built a race-and-gear look from them, so
  a model NPC turned into race 0 with a face of the value: nothing drawn.
- The user's case: A Shantotto Ascension's second cutscene (West Sarutabaruta event 0x3e, from Windurst Waters on
  Burgeoning Dread): LSB's Moogle (17248868) is model 52; the script's `b6 00 #2361` makes it the letter-carrying
  moogle (0x939). It was missing (the user) or the small model 52 (our replay). Now sub 0 on a model NPC sets its
  model and sub 1 its race code (Entity::race). Replayed live with Lnxcsfix (!addmission 11 1, !zone 238, !zone 115):
  the moogle at full size with its letter.

## Dialogue: key items with their article (grammar 0x36 / 0x45) and `7f 80` (2026-10-26)

- User report: Isacio's (Selbina, Elder Memories) second line read " would be fine, too...if you can find one." with
  no name. Message 6865 is `7f 80 01 | 01 05 36 82 80 80 80 | " would be fine..."`; the script runs `mov Z2, #2825`
  first, and the message's num[] are Z2..Z9 (event_vm.rs ctx), so num[0] = key item 2825 "Gilgamesh's introductory
  letter" (language slot 0x3f = file 55705, the key item d_msg).
- Grammar kinds 0x36 / 0x45 (current FFXiMain FUN_100be760; absent from the 2019 FUN_100bc8a0, where 0x36 fell to
  the tail): the id from num[] (0x36, +0xc64) or work[] (0x45, +0xc50); 0 prints nothing; else the key item entry
  (FUN_10153ff0 table, FUN_10154a40 -> FUN_101540a0) sets its article: FUN_101552e0 = entry mode 0 / 1 -> "the",
  else indefinite, then the name in the entry's mode (FUN_101540a0 English: type 4 -> mode 2, types 2 / 3 -> mode 3
  with "an" for 3, types 0 / 1 -> mode 0 / 1). The article is part of the phrase (a space after it).
- `7f 80 n` (FUN_100bf790 case 0x80): expander +0xc = n, handed to FUN_100c0c40 with the next name (spell / ability
  codes 0x10 / 0x11 / 0x16 / 0x1a, and the grammar block's phrase) and cleared; n = 1 converts the first character
  (FUN_102518a0 mode 2 *(inf: upper case)*). Ours: n = 1 capitalizes the first byte the next block or name wrote;
  2 / 3 (whole-text conversions) not done. The dump labels it {capital n} (was {article n}).
- Result (test dialog::key_item_by_num): "A Gilgamesh's introductory letter would be fine, too...if you can find
  one." *(as the decompile builds it; the "A" not compared with retail footage)*.

## Talk refused while invisible (2026-10-26)

- FUN_1007bf30 (Talk's checks), after the model checks and before the 6.0 range: own entity +0x128 bit 6 set ->
  system message 0xac (file 7031 through FUN_100a1ab0, as "Target out of range." 9), no talk; the silent caller
  (param 5) skips the line. The 0x037 handler (LAB_1009d0f0, asm 0x1009d578..0x1009d58b) puts flags1 (@0x2c) bit 15
  there: LSB's InvisFlag (an Invisible-flagged effect or a GM hide). Ours: `my_plate.invisible` (event::talk).
- Live (Lnxcsfix, `!addeffect invisible 1 120`, Tab, Enter): "You cannot use that command while invisible."; after
  `!deleffect invisible` the same Enter gives "Target out of range." (the NPC was 8.2 away). The audit's "meaning
  inferred" is settled.

## Event text date codes 7f a0..ac (2026-10-26)

- The expander FUN_100c1650 (2019 FUN_100bf790; asm 0x100c1e36..0x100c202f), on num[n] (msg +0xc64):
  - a0..aa: FUN_101c8d10(num + 0x3c307d70) = the CRT localtime (FUN_10314dd1: tzset, _timezone, the DST bias; past
    0x7fe8177f it folds by 28-year cycles): a0 the year (+1900) "%d"; a1 month (+1), a2 day, a3 hour, a4 minute, a5
    second with "%d" (0x10352ff0); a6..aa the same five with "%02d" (0x1035d62c). Nothing when it fails.
  - ab: FUN_101c8fd0(num + 0x3c307d70, 1), the long Earth date and time (msgfmt::earth_datetime).
  - ac: FUN_101c92b0(num, 1, 1), the Vana'diel date and time (msgfmt::vana_datetime).
  - Ours: dat/dialog.rs expand with Ctx::dates (group 10, config 0x95 / 0x96) from event.rs's zone text.
- Seen in: every zone's 6380-ish "You will be able to use the Assist Channel until {a1}/{a2}/{a0} at {a3}:{a9}
  (JST)." (local time all the same, the "(JST)" is the text's), zone 5 7410 "...won't come out of its cave until {ac}
  ({ab} Earth time)", zone 11 7940. Tests: dialog::earth_date_codes, dialog::date_builder_codes.
- Since done ("Event text: the other codes of FUN_100c1650"): b0 / b1 (work[n] u16 through FUN_100bd9f0 / FUN_100bda10, objects DAT_106218fc / DAT_10578428), b4 (group
  10 0x5f "<grouped> gil" of work[n]; our zone text has no work array), b5 (FUN_101c8450 of num[n], a list string).

## Event text: the other codes of FUN_100c1650 (2026-10-26)

- A census of every zone dialogue file (0..299) found codes ours dropped: 18 (2953 lines: synergy furnaces "in use by
  ..."), 19 (238: Mog Garden owners), 7f 94 (4754), 7f 95 / 96 / 99, 7f 81 (18, the Linkshell Concierge), 7f 93 (24),
  7f b4 (1, Mog Garden), 7f b5 (19, Monstrosity), 0e (37), 05. The code table above now says what each does (jump
  table 0x100c2a90, byte index 0x100c2b38 + sub - 0x31; formats 0x1035d62c / 624 / 0x10350958 / 0x1035d61c / 618 /
  610).
- 7f 93: msg+0xc10, the name FUN_100c2e20 gets (arg 5): for 0x036 / 0x02A the speaker entity's name, else sName; for
  0x027 none (FUN_100ad660 with no name; "s2c 0x027 / 0x043, zone text colours, 0x009 keys").
- A missing point name makes FUN_100c1650 return 0 (the line waits for FUN_101c8450's cache to load); ours loads
  synchronously.
- Ours: dat/dialog.rs expand takes `Texts` (kinds 2 / 3 / 7 from BattleText::kind_name, the point names, slot 0x21)
  from client/event.rs EventTexts; the point tables and slot 0x21 load only for lines that use them. The point-name
  file ids (slots 0x1d..0x21) moved from GameUi to World.point_files. Expanded.sounds go to the UI sound queue.
- Not done: 0x1e inline colours (since done: "Log lines: in-line colours and indents") (the log keeps one colour per line;
  being researched); 0x17 (a player emote motion), 0x1d (the speaker's compass direction), 0x13 (Japanese).
- `vana-client dmsg-dump SLOT [IDS]` prints a language slot's d_msg file (this build's slot numbers).

## Event timers: "menu    eventtim", the event cast bar, the timed choice (2026-10-28)

- Op 0xb4 (FUN_100b0a00) 7 / 0xa: unless "menu    casttime" / "menu    eventtim" is open, FUN_1012c1d0(4, val@2) /
  FUN_1012c500(0, val@2) open it for val@2 ticks (negative 0); 8 / 0xb close it (FUN_1015e910); 9 / 0xc write
  ftol(remaining ticks, +0x18) to set@2, 0 when it is not open. Supersedes "ours 0" in "Op 0xb4" above.
- eventtim (FUN_1012c540 class, vtable 0x10333410; layout 16, 94, 128x24, frames 138 with the gauge child frames 59):
  each frame (FUN_1012c410) at (16, 94) under gaugewin else (16, 47); at 0 remaining it closes, else remaining -= the
  frame's whole ticks (FUN_10014d60). Drawn (FUN_1012c280, mode 0): FUN_101c93c0(ftol(remaining / 60)) ("%d:%02d",
  "%d:%02d:%02d" from an hour; truncated seconds) in the sprite font, centred across the window, y + 9.
- casttime in mode 4 (FUN_1012bf60 -> FUN_1012bfe0): the same time text right-aligned at x + 0x69, y + 9, no gauge
  or percentage (modes 0..3 are the spell's gauge and "%d%%").
- Op 0xb4 6 (byte@2): 0 sets the auto-pick DAT_104886f4 = 1, 1 clears it, 2 sets 2; an open choice gets it at once
  (FUN_1014e210: query +0x54a), a choice opening later at its open. FUN_1014e3e0 (the query each frame): +0x54a set
  sends message 5 with the window's cursor row, so the choice takes its cursor's option, no sound. Closing a choice
  (FUN_100ae3a0) clears the mode unless it is 2; the event end clears it.
- Users: helper threads "60 s (3600 ticks): open the timer, read it until 0, close, then b4 6 0 unless stopped" in
  the player blocks of Port Bastok, Windurst Waters / Woods, Lower / Port Jeuno, and the Windurst Woods minigames
  (event 0x321 "Chocobo Chick Catchery" on actors 0x171.., the venture roll die 0x314). LSB spawns none of those
  actors, so not seen live; event sweeps of 230 / 240 and 236 / 238 / 241 / 245 / 246 unchanged, 0 faults.
- Ours: client/event.rs (State::auto_pick, the host's bar_left), magic.rs draw_event_timer / bar_clock; the modern
  UI shows the timer as a gauge panel and the event cast bar's time in place of its percentage.

## s2c 0x05D: event strings (2026-10-28)

- Handler 0x100a0110 (registered at 0x10094565; 0x05C's is 0x100a00f0: 8 u32 from @4 into DAT_10488800). For i 0..3
  the 16 bytes at @0x28 + 16 i go to DAT_10488d08 + 0x100 i (text code 1c n, "msg+0xd04") and DAT_104882b8 + 0x100 i
  (op 0xb4 1 / 4), each ended by a NUL at +0x10. LSB's num[9] @4..@0x27 is not read.
- LSB's updateEventString: battlefield record holders, chocobo raising / racing names, ASA mission 5's mob names.
- Ours: event::strings -> the running or waiting event's string slots (Start.strings, which both tables read).
  Not seen live (no such event at hand).

## Grammar blocks from 0x80 and event op 0xc3 (2026-10-28)

- FUN_100bf790 sends a 0x01 block whose kind byte is 0x80 or more to FUN_100bdc50 (not the phrase builder). It
  appends the text as is (FUN_100c2d00); the args are FUN_100bdbe0 indices (0x40 | k a slot, 0x?2 a 14-bit packed
  index, computed in 16 bits):
  - 0x82: two words of file 55473 (0xd8b1, loader DAT_10663184) by num[a] and num[b] (as i16), joined by " " (the
    Pankration names, zone 71 "And in the blue corner is...").
  - 0x84: the name of op 0xc3 slot num[n] (n < 8; the slot itself unchecked), the racing chocobos' names in zone 70
    and the cities' chocobo lines.
  - 0x85: slot num[n]'s word, low byte (+0x6ec = 1, +0x6ed): FUN_100bdad0 then takes that alternative of the [a/b]
    group after the block ("...a [male/female]!").
  - 0x86: file 55474 (0xd8b2, expander +0x7f0) by num[n]: the chocobo name words ("Choose a word.").
  - 0x87 / 0x88 / 0x8a: language slots 0x1c (race names) by num[n], 0x22 (trust lines) and 0x1b (augments) by work[n]
    (expander +0x788 / +0x858 / +0x8c0, FUN_100bd820).
  - 0x89: group 12 0x1a2 + num[n] (0 past 0xb; a Unity leader) as "{%s} ", nothing for 0.
  - 0x81 / 0x83: quest / mission names (see "Grammar 0x81 / 0x83 and the choice mask's sign", 2026-11-17).
- Op 0xc3 (FUN_100bc000, len 7): slot val@1 (0..7) of DAT_10488210 (0x14 each) = the 16 bytes of str@3 and the word
  val@5. A slot outside 0..7 never advances in retail; ours waits there a frame at a time. The table outlives events
  (event_vm Memory.names).
- Ours: dialog::grammar_high, Texts::grammar (client/event.rs EventTexts: the two files, BattleText::grammar_line,
  group 12). The race broadcast's "Incredible! {name}'s speed..." and "#5: {name}" lines printed no names before.

## Camera paths framed on actors (2026-10-28)

- A camera path's payload u32 @0 is an attach word (FUN_1003b900 copies it into the CMoCameraTask, whose actor and
  target are the scheduler's: FUN_1003a970 / FUN_1003a9f0). FUN_1003be10 (2019 FUN_1003afd0, the effect generators'
  attach switch) turns it into a frame on those actors.
- FUN_1003be40 (construction) takes the frame into task +0x20. Per frame (FUN_1003d220): with flags byte 1 (u32 @0x10
  bits 8..15) not 0 the frame moves toward a fresh one by byte / 255 (0x10329e94 = 1/255) per element.
- Count = keys + bit 19 + bit 20: 2 lerps in the world (the buffer +0xc4, no frame); 1 key (FUN_1003c970) is placed
  in a fresh frame; 3 or more: the spline's eye and target go through the task's frame (vtable +0x50).
- Zone 70's race cameras: rm00 / rm01 / rm04 attach 0x823 (mode 3: from the actor's point 2 toward the target's),
  byte 1 0xff; rm03 / rmat 0x821 (mode 1: the actor's point 2 in its matrix), rm03 byte 1 0x3c. The scheduler runs on
  npc040 with a chocobo as target (`sched_file #294, npc040, npc02e, 'rm01'`); keys are a few units around it.
  Ours drew them at their raw coordinates, near the world origin: a view of the sky under the map.
- Ours: CameraPath.attach (dat/title.rs), fx Effects::camera_frame (the shared attach switch, factored out of
  attach_matrix), event::camera_frame after the effects tick (the frame is one frame behind the actors *(ours)*), the
  blend scaled to retail's frame as 1/30 s *(inf)*; until the first frame a framed path keeps the last camera.

## Event cameras: one-key paths in world space (2026-10-30; correction to "Camera paths framed on actors")

- User report: Lower Jeuno's Aldo cutscene (event 0x98, the Magicite mission) kept the camera on the player while
  Aldo walked to Verena; Verena and Fickblix were never seen. They were shown (the log: npc008 at 00:39:44, npc01b at
  00:40:11); the camera never moved. Its shots cm40..cm47 (camera file #145, DAT 30849) are one-key paths with attach
  word 0 (world keys), run on the player.
- Since 2026-10-28 a one-key path counts as framed and waits for its frame; Effects::camera_frame sent mode 0 to
  attach_frame, whose switch has no mode 0 (None), so event::camera kept the last camera, the follow camera, for every
  such shot in any cutscene. FUN_1003be10's default case (mode 0 and above 0x1b, jump table 0x1003c650 entry 0 ->
  0x1003c5f0) calls the math object's vtable +0xc4 on the output: the identity *(inf: that slot's meaning)*. Ours:
  camera_frame gives the identity for those modes.
- cs-shot prints each path's attach word.
- Live (Lnxcsfix, `!cs 152 0 1` by Aldo in sub-area 457): cm41 frames Aldo with Verena at the door, cm42 / cm43
  Verena and Aldo, cm44 Fickblix with Verena.

## Events: we stay where the event left us, and the camera follows the model (2026-10-30; correction)
- User report: Castle Oztroja's torch stands (_m70 / _m71, event 11: walk_to twice through the door npc 0x1d6, no op
  0x47 / 0xac, no camera op) walked Nine through the door, and at the end she stood back at the torch; the retail
  client on the same LSB goes through. LSB sets no position (no onEventFinish for 11): it is the client's.
- Correction to "End (FUN_100ac9c0, FUN_1008d710)" (the event chapter): "the server position is never touched" holds
  for other actors only. FUN_10089a60, every frame on our character (+0x120 bit 9; from the frame loop
  0x100951e5 after FUN_100899f0, and at zone-in): +4 / +0x14 (place, facing) = the model's +0x34 / +0x44. It waits
  while we are bound (+0x120 bit 7) and the event runs (DAT_1046ddf9), unless (DAT_1046df04 | Mode) & 4, or while
  +300 bit 13. So once FUN_1008d710 clears bit 7 at the end, our place is where the event left the model, and the next
  0x015 (FUN_10096c00: +4, or while bound with & 4 the body +0x140 / +0x150) tells the server. (DAT_1046df04 | Mode) & 1
  still puts us back at +0x24 (the bind place). FUN_1008d710's copy of the body into +4 for every actor is only for
  +0x138 bit 24 (op 0xac sub 2).
- The free camera reads the player through the model's vt+0x1bc (FUN_1001e030 / FUN_1001ee60), so it follows the
  model through an event that has no camera.
- Ours: event::finish keeps our pose as our place (place, steps, facing) unless & 1; with & 4 it follows the pose every
  tick; drawn_pos (the cameras, plates, borders) is the event pose while one holds us. Live (Lnxcsfix, the _m70 torch,
  godmode / sneak / invisible against the Yagudo): the camera walks through the door with her, `event 0xb: we stay
  where it left us (-100.07, 24.25, -112.69)`, and the user confirmed the door works.

## Event areas: their sub-areas (2026-10-30)
- User report: the Altar Room's Magicite event 44 (with both other stones, param 3: the Shadow Lord scene) hung on a
  white screen with the cutscene's name plates over nothing. After 'who1' it shows Heavens Tower (op 0x34 242, DAT
  342) and then op 0x75 sub 0 asks for sub-area 427 (that area's interior) and sub 1 waits for it. Ours took sub-area
  requests only while the zone's scene showed (update_sub_area returned while an event area was up), so the
  request was never taken and the wait never ended.
- Now an event area brings its SubArea (its RID regions, collision, light and area keys) and the zone's is kept
  in AreaSwitch.home_sub until op 0x35 brings the zone back; an unload an event asks for sends no 0x0F2
  (FUN_10178900 from an event sends none). The trigger under the player runs in an area too (corrected: MODLOG
  "Ro'Maeve's spring in an event area: the sub-area trigger").

## Event positions: the ground snap is bounded (the Ark Angel ciphers' illusion) (2026-10-31)

- User report: the cutscenes for trading the Ark Angel ciphers to Wetata (Windurst Woods, event 0x386, LSB
  xi.trust.onTradeCipher with the cipher id in param 3) "seem off". Replayed (Lnxcsfix, Cipher: Ark HM): after the
  white-out the camera showed only sky, clouds and a lens-flared sun for about 15 s, nobody in it.
- The script's subroutine (0x0f07) puts the player and the five figures (npc1c3..c7, named Iroha, Lion, Selh'teus,
  Zeid and others by op 0xb4) at height -210, 200 above Windurst Woods, where its cameras (s009 / s133, s134, s002)
  and npc1c2's 'main' / 'str0' schedulers (the sky) are. Ours dropped them to the ground 198 below.
- Retail's 0x36 (FUN_100b3fb0) / 0x37 (FUN_100b4130), and 0xba through 0x37: no snap while the actor's
  +0x128 bit 14, +0x120 bit 0x100000 or bit 0x200000 is set; else the player FUN_1017a390(x, y, z, 50.0), others
  FUN_1017a400: a segment from just above y down 50, else from just below y up 15 (0xc1700000 = -15.0); with no hit
  y stays as given.
- Ours called ground::settle, whose floor ray runs down without limit and then falls back to any face at (x, z). The
  event host now uses ground::snap (the bounded FUN_1017a400 search) for every event snap (0x36 / 0x37 / 0xba and
  the walks). Seen live after the fix: the five figures and the player in the sky, then the fade back to Wetata.
- Not done: the +0x128 bit 14 and +0x120 bit 0x100000 skips (only 0x200000, op 0x33, is ours).

## Event text `17 n`: the moogle's motions (2026-11-01)

- FUN_100c1650 (the event text formatter) case 0x17: `17 n` makes the moogle actor (FUN_100a0080, not the speaker)
  play motion n by name through its model's vtable +0x298, from the table at 0x1035d518: exp0 exp1 gak0 gak1 job0
  job1 hap0 hap1 new0 new1 tlk0 tlk1 dan0 dae0 dan1 dae1 dan2 dae2 dan3 dae3 daz0. No moogle actor: nothing. The
  table in MODLOG's control-code list ("Player emote motion") was wrong about whose motion it is.
- The moogle's lines (file 7031, language slot 0x68, FUN_100a1860) carry them: 0x32 "Chaaange...job! Kupopopooo!"
  `{emote 4}` = job0 (the moogle nods, rises and spins, scheduler and motion `job0` in its model file 1382; the
  spin keeps going until another motion or the zone change), 0x31 / 0x33 exp0, 0x2f new0, 0x30 exp1, 0x35 / 0x36
  hap0, 0x37 / 0x38 tlk0, 0x39 dan2. Ours dropped the code: the moogle never moved at Change Jobs, on LSB too.
- FUN_100a0080: the index at S+0x40daa if FUN_100a0010 takes it, else the lowest index 0..0x8ff it takes;
  FUN_100a0010: an actor with its model (+0x120 bit 9), a zone NPC (+0x78 0x01xxxxxx), +0xee 1 / 2 / 7, model +0xfc
  0x52, 0x3d5, 0x58a or 0x939. Ours (moogle::moogle_actor) now by model and lowest index; S+0x40daa and +0xee not done.
- Ours: dialog::Expanded.motions; played by moogle::emote from zone text, coded chat lines, the event VM's
  messages and the moogle's lines (moogle::line). Test moogle_motion_code.
- Live (Lnxcsfix, Southern San d'Oria Mog House 1F, chars.moghouse = its id): Change Jobs, the moogle nods,
  rises and spins; then the job pick's dance (5038 'main') hides it in its sparkles at about 4 s and it fades back at
  about 5.5 s, still spinning.

## Cutscene cameras from an event scheduler's sub-schedulers (2026-11-01)

- FUN_10057000 (the scheduler op switch; table 0x1005cc6c indexed by op - 2) case 4 / 0x81 (0x1005908c): the camera
  path 4cc @8 (resource kind 6, FUN_100712e0) is created through FUN_1003ba60 for dur x speed on actor1 / actor2
  (FUN_10056c30 / c40) and linked to the task (FUN_10073820); the task goes on (return 0, as case 2 does).
- Ours played op 0x04 only in client/event.rs's runner, which walks the event op's scheduler. Tasks that
  scheduler starts (op 0x03 and family) run in fx/tasks.rs, which had no case 4: their shots never played. CoP's
  Bahamut scene (Lower Delkfutt's Tower event 0x25, op 0x9f #69 = DAT 51252 `main`): main sets c000 and starts
  cut1..cut4 (c001 0 s, c002 18.8 s, c003, c004); ours held c000, a fixed shot of open sea at (306, -12, -244), for
  the 57 s. Now a task started by an event op, or by one of its tasks (Task::event, inherited through run_op), hands
  its op 0x04 / 0x81 to the runner (Effects::event_cameras -> Screen::fx_camera), which starts the shot as its
  0x04 does; the event's scheduler (event_root) stays the runner's. Test sub_scheduler_cameras.
- Checked offscreen: `cs-shot` takes a file id from 0x77f0 (op 0x9f's 0xc7ef files), `mmb-dump` a file id from 1000
  (the chunk's name too), and zone-shot FFXI_FX_ONLY / FFXI_FX_HIDE (generators by name) and FFXI_FX_AUDIT (the task
  VM's default-arm ops). Area 542's sea is DAT 51252's `bahm` generators; its `max1..max5` wall (flag 0x200, Rx Ry Rz)
  stands upright with a mirrored copy below the surface (max2's negative z scale), as the data has it.

## Cutscene fades, names and weather against the original (2026-11-01)

- Fades (scheduler op 0x0f, FUN_10057000 case 0xf, all.c 65189): one task, which kills the running one and starts from
  +0x320, the colour drawn last frame (all.c 12601: +0x320 = +0x338 each frame), over ftol(dur x speed) - 1 ticks. Ours
  ran an event's scheduler twice, in client/event.rs's runner and as an fx task, each starting from the last
  target: the second began at the first's end, so every scripted fade (file 30904's fdo / fdi, thousands of starts)
  was a cut. Now the event's scheduler's 0x0f is the runner's only (Task::event_root), and every 0x0f starts from
  Screen::multiply(). Test fade_from_drawn.
- Correction to "Op 0x92 ... is NOT 'hide in the event'": FUN_100b7d10 sets actor@2 +0x12c bit 16 = u8@1, and
  FUN_10096000 (all.c 114896, the name for the plate: FUN_10096050 -> FUN_10081830 vtable +0xcc -> FUN_100ce4d0)
  returns no name for an actor bound to a running event (+0x120 bit 7, DAT_1046ddf9) with that bit or +0x120 bit 17
  set; unbinding (FUN_100bb750) clears it. Scripts set it on the cast (Ceizak event 3: the player and nine NPCs), so
  in retail their plates go during cutscenes. Ours: State::no_name, event::nameless in name_plates.
- Op 0x77 (FUN_100b6880, all.c 135830): an hour other than 0xff freezes the clock (FUN_101854d0) at that hour, minute
  0; a weather other than 0xff calls FUN_10092900 -> FUN_10184af0 -> FUN_101804d0, the 0x057 switch with no blend, so
  the weather's effects change too. Op 0x78 (FUN_100b6920) restarts the clock and switches back to the server's
  weather (FUN_10092940). Ours lit by them only; now the effects switch on 0x77 / 0x78 (and on a swapped area,
  event::weather), the effects' and the music's hour follow 0x77's (event::hour), and an event ending with 0x77 still
  in force goes back as its lighting does *(ours: retail keeps it until a 0x78)*.

## Event op 0x5f subs 5 / 6 / 7: named actor timers, not a speed (2026-11-01)

- FUN_100b5490 subs 5 / 6 call FUN_100b3570(.., 1): after playing the motion as subs 3 / 4 do, vtable +0x2a8 =
  FUN_10083780(val@0x10 ticks, the motion's 4cc, actor) makes an XiActorTimerTask (+0x74 ticks, +0x78 name) that
  FUN_10083850 counts down by frame ticks and deletes below 0; the op is 2 bytes longer. Sub 7 (FUN_100b3170(0, 1))
  waits while actor@2 has a timer named u32@10 (vtable +0x2ac = FUN_100838c0); it never looks at the motion.
- Ours read val@0x10 as a speed and dropped it, and made sub 7 wait for the motion's length ('tlk0' #80: 80
  ticks in retail, ~306 in ours; with no timer retail does not wait at all). Now Runtime::timers by (actor, 4cc),
  counted down each tick, set when sub 5 / 6 issue a motion on a ready actor. Common in talk scenes (Ceizak event 3:
  85 pairs; 669 sub-7 sites in 30 story zones).

## Cutscene camera roll (2026-11-01)

- Every camera task writes its key's roll to camera +0xa4 (FUN_1003c3e0, FUN_1003bb30), FUN_10020ad0 copies it to
  +0x5c, and the view builder FUN_10020de0 (asm 0x10020e1d..0x10020e78) turns the base up (0, -1, 0) (+0xa8,
  FUN_1001d6c0) by Rz(roll) then Ry(yaw), yaw = atan2(-d.x, -d.z) of d = target - eye, row vectors: up = (sin r cos y,
  -cos r, -sin r sin y). Op 0x46 sub 0 (FUN_10082b20) resets the roll. Ours always used (0, -1, 0): 10,354 of the
  80,194 event camera paths carry a roll (about 4,600 of 1 degree or more, some to 180; CoP's Bahamut c004 -5.5 ->
  -17.6 degrees; 17 title flyover paths). Now title::up_of in the cutscene camera and the flyover.

## Cutscene camera: the mode flag, the task's life, stops, sub-task crossfades (2026-11-01)

- Op 0x46's mode is one global, DAT_10346088, written only by FUN_10082b20 (1) / FUN_10082be0 (0) from op 0x46, zone
  entry (FUN_100929e0) and a UI path; an event's start leaves it, so it is normally 1 (free). Ours started each event
  at 0: sub 2 answered 0, and the 101 scripts of the form `46 02 L; if L == 0 -> 46 00` (battlefield entries) put
  the camera behind the player. Now World::cam_free (true at zone-in), the VM's sub 2 reads it, sub 0 / 1 / 3 write
  it.
- The camera task ends with its time (FUN_1003c3e0); with none the camera holds while the mode is 0 (FUN_1001e030 /
  FUN_1001fd70 return) and the free camera runs at 1. A live task shows either way (FUN_10014820 takes its requests,
  *(inf: the frame order)*). Ours showed a shot only at 0 and re-framed ended framed shots on moving actors; now a live
  shot shows, and without one the camera holds (World::last_camera) or runs free.
- The camera task is a child of its scheduler (FUN_10073820) and dies with it (FUN_10073b20 -> FUN_100738e0): event
  op 0x52's stop (FUN_10061ed0 -> FUN_10055f40) ends the shot of that scheduler (Shot::file_id / tag). Scheduler op
  0xb0 (FUN_1003bd70) ends the task playing the named path (525 uses; 36 cut a path early, 46 stop another
  scheduler's). Both freeze the camera where it was.
- Op 0x10 (crossfade) in an event's sub-task (19 uses, e.g. 57106 gst0..) went to the default arm; it now reaches the
  screen as the root's does (Effects::event_crosses -> Screen::fx_cross), as does op 0xb0 (event_path_stops). Test
  shot_lifetime.

## A mode-1 position moves a bound actor's event body (Mhaura's ferry left-behind) (2026-11-01)

- User report: left behind by the Mhaura ferry (no permit), a ship cabin stayed at the dock and they could not get
  back onto the pier. The cabin is sub-area 493 (file 593: room, door, pillars, the lantern, shelves, barrels, and its
  collision with the deck at y -2.074), loaded by RID `m6x0` on the gangway. Left behind, LSB plays event 204:
  fdo0, op 0x47 sub 0 (8.112, -1.362, 5.239: the pier), the 0x05C round trip, fdi0. LSB answers with s2c 0x065 mode 1.
- FUN_1009d500 case 1 (all.c 117396): the entity takes the place and facing (FUN_1009d360), and an actor with its
  model (+0x120 bit 9) bound to the event (bit 7) has them copied into its event body (+0x260 +0x140..+0x15c). Ours set
  our position only; the event's end kept the body's pose (the deck), so the trigger point never reached `m6x5` on the
  pier, sub-area 493 never unloaded and its deck and the gangway's closed door box held us. Now event::server_place
  (Runtime::place_body, snapped). Live (Lnxcsfix, `!pos 8.2 -3.9 -2.8 249`, `!cs 204`): 493 unloads during the
  event and we stand on the pier.
- Open: while docked the cabin and the ferry's `fune` mesh do not quite meet (the user saw cracks round the doors).
  The sub-area is built for a ship at yaw 0; ours ends the arrival `seq0` at yaw about -0.062 (pat1's face step,
  fx/drive.rs), 0.37 units off at the near doors. Retail's drive reads the same *(inf)*: to compare with the retail
  client before changing it.
  - 2026-11-01 (user: "never worked"): a vertex fit (fune vs sub-area 493, positions and normals) puts the hull exactly
    on the cabin at our final position (-0.516, 0.026, -8.410) with yaw 0 (5 exact matches, 1 at our -0.0624), and
    LSB's dock pose is the same with rotation 0. So only the heading is off. `pat1` (flags 3: abs, face; backward;
    curve 4; yaw0 0.0698) ends on the course 0.149 of its last chord (points 1 -> 0), so yaw0 - course is -0.079
    there and our freeze (h < 0.1 a frame) leaves -0.0624; `pat2` (flags 9: abs, fwd, no face) slides it in +z without
    turning. Nothing traced turns it to 0; whether retail shows the same gap is still to be seen on the retail client.
  - Seen on the retail client by the user: the same until the last second of the arrival, then the heading snaps to 0
    and the doors fit. LSB sends the ship's 0x00E at the arrival (state 0x12, staging), 20 s in (the dock position,
    heading 0, mask 07) and again at 41 s (docked: byte for byte the 20 s one). Retail passes over the 20 s one (pat1
    drives the ship then) and takes the 41 s one (seq0 ended at 40 s, no drive). Traced: a drive holds actor +0x88
    bit 0 (ctor vt+0x178 = FUN_10081fb0, dtor FUN_1005f2c0 -> vt+0x17c = FUN_10081fd0), FUN_100a57f0 reads it, and the
    pushes FUN_10092c20 / FUN_10092b20 are kind-gated (not 5); the call that puts the 0x00E pose on an undriven ship
    is not found *(inf)*. Ours: client/ships.rs `posed` -> a ship position update moves the model (position, heading
    target) unless Effects::driving. Live: the 41 s update turned the ferry from -0.063 to 0 at (-0.516, 0.026,
    -8.409); the 20 s one was passed over. The Port Jeuno airship (drive 1.4945, dock 64 = 1.5708) gets the same.

## Event op 0x94: no occlusion test for the actor (2026-11-01)

- FUN_100b7e20 (all.c 136915) sets actor@2 +0x12c bit 17 = u8@1; the model update FUN_100c9da0 (all.c 149246 /
  149559) runs its every-4th-frame occlusion test only with that bit and +0x130 bit 0 clear. Nothing clears it at the
  event's end. Scripts set it on the cast (3,504 sites in 30 story zones; every participant of the Seekers scenes).
  Ours dropped the op, so cutscene actors went through our occlusion queries and could vanish for a frame or two
  after a cut. Now Entity::no_occlusion skips the query and its stale result.

## Cutscenes leave first person (2026-11-01)

- The event's start keeps the first-person flag (FUN_100ad2c0: DAT_10351bb8 = DAT_10475578 when our model is in).
  Op 0x46 sub 1 (FUN_100b47a0) calls FUN_100acf70(0) -> FUN_100a7350: first person off, our model shown; sub 0 calls
  it with the saved flag, as does the event's end (FUN_100acf20). Ours kept first person through cutscenes, our
  model faded out in every one started from it. Now State::first_saved, applied on 0x46 and in finish.

## Camera paths eased by a KeyFrame (2026-11-01)

- FUN_1003c320 (all.c 44049): a path ease value outside 0..4 is a 4cc naming a KeyFrame (kind 0x19) in the path's
  file, sampled linearly (FUN_10053550) or eased with path flag bit 21 (FUN_100537f0); not found, linear. Ours took
  every such path as linear (9 paths: file 57174's y070 / y100 / y110 / y123 / y140 / x800, 70757 c001; 30788 c021 and
  56949 z001 name a missing 'k000'). Now Title::parse resolves CameraPath::ease_key. Test keyframe_eases.

## Op 0x51: the level over the scene and the windows (2026-11-01)

- Scheduler case 0x51 (all.c 66225) is the 0x0f task on another channel: it writes renderer +0x334 from +0x31c, the
  level FUN_1000a820 draws over everything after the 2D windows (MODLOG "Name plates under the screen fade"). File
  30904's fdis / fdos, fai1 / fao1, fai2 / fao2, fdil / fdol use it (about 100 event starts). Ours sent it to the
  default arm, so nothing faded. Now Screen::level (from what is shown, as 0x0f), in Screen::multiply (scene and
  plates) and Screen::ui_level (the 2D layer's level, the mean of its RGB *(inf: as the lobby's modulate)*); an event's
  scheduler's 0x51 is the runner's, as 0x0f. Test level_over_everything.

## Event op 0x5f subs 0 / 1: keep s2c 0x038 schedulers off an actor (2026-11-02)

- Op 0x5f (FUN_100b72c0, from the dispatcher table at 0x100bc960; the old FUN_100b5490 name was off) subs 0 / 1
  set +0x124 bit 29 of the thread's actor to the sub, two bytes. The only reader is the s2c 0x038 handler
  (LAB_1009dee0, 0x1009e007 / 0x1009e01f): a scheduler naming either actor with the bit is dropped. The event
  teardowns (FUN_100ae3f0 at 0x100ae599, 0x100bd4b7) clear it. Ours keeps the set in the event state
  (`no_038`), so it ends with the event, and `combat::on_scheduler` checks both ids of the packet. 33 uses in 5
  zones.
- Op 0x7e sub 4 (FUN_100b8b80) has no case in the handler's second switch: once actor@2 resolves with a model it
  only ends the frame and advances 6, which ours already does.

## Event actor flag ops 0x84 / 0x86 / 0x95 / 0x96 / 0xa4 (2026-11-02)

- Traced in the current build (30261006_0) through the dispatcher's jump table (0x100bc960). The handler names `event_ops.rs`
  gave these ops pointed inside other functions and are corrected. The real handlers: 0x84 FUN_100b9100, 0x86 FUN_100b8f30,
  0x95 FUN_100b9c20, 0x96 FUN_100b9c70, 0xa4 FUN_100ba8d0, 0xab FUN_100bac90. Ours had no handler for any of them.
  Sites in zones 0..299: 0x84 131 (40 zones), 0x86 208 (30), 0x95 267 (54), 0x96 166 (49), 0xa4 446 (81).
- 0x84: the event actor's +0x12c bit 0. The entity pass (FUN_10095900 -> FUN_10095da0) then drops its model
  (FUN_10092900), makes it again (FUN_1008f740) and clears the bit. Ours makes the model again at once (the same
  path as op 0xab 0x11's rebuild).
- 0x95 val@1 / 0x96: the event actor's +0x12c bit 19 set with bits 20..21 = val & 3 (FUN_10087d80) / bit 19 cleared
  (FUN_10087db0), then its model goes (FUN_10092900) and comes back. While bit 19 is set, FUN_10087dc0 returns bits
  20..21 instead of the 0x00E MonStat (+0x124 bits 13..14). Ours: `Entity::ev_mon_stat`, read by the MonStat 2
  idles and motion names. MonStat 1 (another model class at init, FUN_100c5880) and 3 (FUN_1008f250) are not
  modelled for 0x00E either.
- 0xa4 u8@1: the event actor's +0x12c bit 26. FUN_100c63d0 then sets the model's near-camera fade (+0x664, from
  FUN_100cd040) to 1 each frame, so the eye close to it never fades it. Unbinding clears it (FUN_100ae3f0).
- 0x86 u8@1, actor@2: actor@2's +0x12c bit 3 (only with a model, +0x120 bit 9). While the actor is bound and an
  event runs, FUN_1008cd90 then skips the turn steps ('@tl0' / '@tr0', FUN_1008af60). Unbinding clears it. Ours
  keeps the set per event, so an actor flagged while unbound does not carry it into a later event *(retail would)*.
- 0xab 9 / 0xa (FUN_10087120): DAT_10487ef5 = 1 / 0 (cleared on zone load, FUN_10093720). While it is set,
  FUN_10002d80 returns 1.0 instead of the weather effects density (DAT_10456a68), which weather generators (+0xde
  bits 7 / 1) run by. It shows weather effects even with the Weather setting (config 0x3b) off *(inf: the setter
  call at 0x101aa703 was not tied to 0x3b)*. Ours always runs weather at 1.0 (fx/mod.rs), so nothing changes and
  the ops stay unhandled until that setting is wired.
- Test: `actor_flag_ops` (the operands reach the host). The event sweep runs on the scripted host, which these
  handlers do not touch. Not checked live.

## Cutscene actors drawn between VM steps (ours, 2026-11-02)

- NPCs shook during cutscenes. The event VM moves its bodies in 60 Hz ticks, as retail does, but we draw at up to the
  frame limit (300 by default). The bodies stood still for several frames and then jumped, while the scheduler camera
  path is sampled every frame, so a walking actor visibly vibrated (and a camera framed on actors jumped with them).
- Not retail (it draws a whole number of ticks a frame): `event::pose` draws each bound actor on its way to its last
  VM step, from where it was drawn when that step came, over the tick after it (`Pose::since` counts the ticks drawn,
  the step's frame included). It never goes back, rotation and tilt go the short way round, and a placement (s2c
  0x05B / 0x065 snap, or a jump of over 2 a tick) puts the place and tilt down at once. A frame of a tick or more
  (60 fps and below) draws the stepped pose, as before.
- The VM, its host (`drawn_at`), our place (`keep_pose`) and the event's end still use the stepped pose.
- The zone-line touch and the sub-area triggers take ours stepped too (`event::own_step`, 2026-11-04): with the eased
  pose (`own_pose`, which the drawing and the camera keep) they could fire a tick late. A placement is a jump of over 2
  a tick in 3D, so one up or down a floor is put down at once as well (it was measured across the ground only).

## Event ops: the cutscene clock, sub-area wait and wind gusts (2026-11-02)

- Op 0xa9 (FUN_100bab50, from the dispatcher table at 0x100bc960) holds the Vana'diel clock still (FUN_1018c4f0) at
  day val@1 x 7, 00:30 (FUN_1018be70 / bfa0 / bf00; one minute = 3600 units, a day 0x4f1a00) and sets
  DAT_1065cb20, so the weekday (FUN_1018bd90 = day & 7) and moon phase (FUN_1018bde0 = ((t + 12 h) day / 7) % 12)
  come from that clock instead of the server's. Moon phase = val % 12. The zone lighting, the music hour and the
  effect generators' weekday / moon ops (FUN_1004a980) read it while the event runs.
- Op 0xc9 (FUN_100b87e0): if the clock is held (DAT_104886da, set by 0x77 with an hour or by 0xa9), it runs again
  (FUN_1018c4d0) and DAT_1065cb20 clears. Op 0x78 (FUN_100b87b0) does the same and goes back to the server's
  weather (FUN_100940f0). Before this, 0xc9 did nothing, and 0x78 was the only way back.
- Op 0x77 (FUN_100b8710) with an hour holds the clock's current day at that hour, minute 0 (FUN_1018bf50 / bf00);
  it keeps a day and the moon source that 0xa9 set. Event state keeps the held clock and 0x77's weather apart
  (`HeldClock` in client/event.rs); both still end with the event as before (retail only restores through
  0x78 / 0xc9; FUN_100aed00 just clears DAT_104886da).
- Op 0x98 (FUN_100b8630) ends the frame while a sub-area load runs (DAT_10631f24 +0x44), the same check as
  op 0x75 sub 0 (`SubArea.loading` / `asked`).
- Op 0x97 (FUN_100ba0c0) sets the wind gust range of the environment object (DAT_1065cb04 +0x138 base / +0x13c
  spread, stock 4 / 10 from FUN_10187050; saved once by FUN_100ba040). FUN_10188a50 toggles gusts at random
  (rand % 60 frames, x1.2 while blowing) with strength (rand % spread + base) x 0.0025, decaying 0.01 a frame
  when calm, and FUN_10023700 pulls the cloth vertices of character meshes toward +0x124 by it. Our client draws
  cloth vertices skinned and has no cloth simulation, so 0x97 stays unhandled until one exists. [Built: "Cloth: wind
  gusts and the cloth simulation" (2026-11-03).]
- Op names and descriptions for 0x77 / 0x78 / 0x97 / 0x98 / 0xa9 / 0xc9 in dat/event_ops.rs now name the real
  handlers (the old FUN names were off); 0xc9 is `clock_run`.

## Event op 0x83: the game clock (2026-11-02)

- Op 0x83 (FUN_100b90e0, current build 30261006_0): var@1 = FUN_101039e0, the game clock in Earth seconds since the
  Vana'diel epoch (FUN_100dc130's whole seconds plus the server offset DAT_104e0af8), 3 bytes. Ours left the variable
  untouched, so scripts read 0 or an old value (285 sites in 98 zones of 0..299).
- Scripts divide it by 3456 (a Vana'diel day) or 103680 (30 days) for cycles, e.g. Port Bastok (231) counts days
  left in a 25-day cycle before message 7022.
- Ours: Host::game_time, LiveHost from `vana_now` (s2c 0x00A's time plus the time since). Test: `game_clock_83`.
  Event sweep of zones 2 / 4 / 5 / 7 / 24 / 231 / 232 unchanged (1,307 events, 0 faults). Not checked live.

## Event op 0xcc 0x20: the Key Items window on one key item (2026-11-02)

- Op 0xcc sub 0x20 (FUN_100b9d90, case at 0x100b9fb6) reads val@2 and advances 4 bytes. With a key item number it
  calls FUN_1022a640 on the evitem object (DAT_106671d4): event mode on (+0x89 = 1), then FUN_1022a660 stores the
  number (+0x8e), opens "menu    evitem" and goes straight to the description state (FUN_1022a7b0: +0x90 = 3).
  With 0 it calls FUN_1022a6d0: event mode off, the number cleared, the window closed.
- In event mode FUN_1022aaa0's description state ignores Enter and Escape, so only the script closes it. The event's
  end closes it too (FUN_100ae3f0 calls FUN_1022a6d0 at 0x100ae926), whoever opened it.
- Ours ignored the sub. Now it opens our evitem on that key item's name and description, the keys and a click leave
  it up, and 0 or the event's end closes it. 10 zones use it (130, 154, 165, 230, 235, 241, 245, 257, 280, 291), e.g.
  zone 257's `cc 20 #2842`, a message, then `cc 20 #0`.

## Event ops 0xa8 / 0xb9: map marker clear reaches the map (2026-11-02)

- Ops 0xa8 (FUN_100b9780) and 0xb9 (FUN_100b9820) have fixed lengths (6 / 8), but byte 1 picks the form: sub 0
  loads the zone's marker file (FUN_100b2570(4, zone, key); 0xa8 passes key -1), clears slot val@4 / val@6
  (FUN_101f8da0) and its name (FUN_101f8e30 ""), then saves (FUN_100b2a60); sub 1 clears the loaded data only; 2 and up
  do nothing. Retail, current build 30261006_0 (dispatcher jump table 0x100bc960).
- Ours had the map side (`map::Cmd::Unmark`) since "Event marker ops", but the op table gave both ops a fixed length,
  so the VM never read the sub byte: the host got no sub and no operands and the clear never ran (304 sites in 32 zones
  of 0..299). The table now reads the form from byte 1 with the same fixed lengths.
- Event sweep of zones 43 / 50 / 101 / 102 / 103 / 208 / 238 / 257 unchanged (3,090 events, 0 faults). Test:
  `marker_clear_subs`. Not checked live.

## Event op 0xc2: party members in their Mog House (2026-11-02)

- Op 0xc2 (FUN_100bbf80, from the dispatcher table at 0x100bc960) feeds the residential-area NPCs' "visit a
  party member's Mog House" choice (zones 230..241, 245, 256, 257). Sub 1 stores FUN_100e9850's mask: bit i for each
  roster record (G+0x57d8, 20 x 0x70) that is listed, not ours, and has +0x1a set. Sub 2 stores FUN_100e98b0's
  answer for display slot val@2 (1..19, the order table G+0x9534): that member's id under the same test, else 0.
  Other subs only advance 2. Before this, both stored nothing, so the scripts hid every member from the choice.
- Record +0x1a is set by the 0x0DD / 0x0E2 handlers (LAB_100ea390 / 100ea560): MoghouseFlg (+0x1b) set gives
  ZoneNo, or the current zone (G+0x3c350) when ZoneNo is 0; clear gives 0. `ListUpdate.moghouse` and
  `Member.mog_zone` carry it (client/party.rs). LSB sends the flag (PARTY_MOGHOUSE).
- Op 0x9e (FUN_100ba8a0) only sets _DAT_104898fc = (u8@1 == 0). Nothing in the DLL reads that word (writes only: here,
  FUN_10094190 and the event resets in FUN_100ae3f0 / 100aed00), so ours rightly does nothing with it.

## Event op 0xd3: end the actor's motions (2026-11-02)

- Op 0xd3 sub 0 (FUN_100b7140, from the dispatcher table at 0x100bc960; the old FUN_100b5310 name was off) takes
  actor@2. When it resolves to a CXiSkeletonActor with a model (+0x120 bit 9), FUN_100ce070 goes through both
  motion lists of its model (+0x674 -> +0x44, lists +0x60 / +0x9c) and calls FUN_1001b520(8.0) on each layer.
  A steady layer (state 0) then has state 2 with 8 frames left, so it plays on at its weight and is dropped when
  that time runs out (FUN_1001b5d0 returns 0). A layer fading in (state 1) gets state 3 with 8 frames. Layers
  already ending (2 / 3) keep their time unless it is 1 or less. The scheduler task is not touched. While actor@2
  does not resolve, the op does not advance.
- Scripts use it after a looping event motion (motion_file 'fm01' ...), usually followed by set_idle_motion
  'idl0' (zones 25..293, mostly Adoulin and later). Ours: `Play::end_in(8)` on the actor's play, after which
  `current()` is None and the status motion or the event idle shows. Before this, the loop played on until the
  idle change cut it.

## Event ops 0x5f sub 2 / 0xc1: reset the named actor's event motions (2026-11-02)

- Op 0x5f sub 2 and op 0xc1 run the same FUN_100b5510 (0xc1 through FUN_100b5500, from the dispatcher table at
  0x100bc960; the old FUN_100b3870 names were off). It takes the actor operand after the sub byte (0x5f: pc+2;
  0xc1: pc+1). When the event binds that actor (+0x120 bit 7) and it has a model (bit 9), it waits for the model
  (FUN_100d12d0), stops the actor's event scheduler (FUN_10087d40: vtable +0x29c on +0x1ec / +0x1f4) and drops its
  motion files of kind 2 (FUN_100d44b0(2)). 0xc1 ends the frame after it; 0x5f does not.
- Ours applied 0x5f sub 2 to the thread's actor instead of the named one, so the 204 uses (every one names an NPC
  other than the block's) reset the wrong actor and left the named NPC's event motions running. It now takes the operand,
  checks that the actor is bound and has a model, and handles 0xc1 the same way.
- Traced, unchanged: op 0xac sub 4 (FUN_100bb180) ORs val@6 & 3 into actor@2's +0x13c, which the event teardown
  reads (FUN_100ae3f0 at 0x100ae422); its only uses (zone 280, four) pass 0, so it does nothing. Op 0x5c 0xb0 /
  0xb1 (FUN_100b6e30): 0xb0 stores whether the streamed BGM is playing (FUN_10246710(0, -1): 1 / 0, -1 without
  the stream player); 0xb1 restarts the current BGM (FUN_100378b0(DAT_10463940)) when it is not. Used by ambient
  loops in zones 210, 232, 236 and 239; ours stores nothing for 0xb0 and ignores 0xb1. That needs a "music playing"
  query from the audio thread.

## Event op 0x5c 0xb0 / 0xb1: the music stream's state and its restart (2026-11-02)

- FUN_100b6e30 0xb0 (case at 0x100b6f14): set@2 = FUN_10246710(0, -1), which is 1 while the BGM stream has a track
  (+0x94 >= 0) and 0 when it has none, or -1 with no stream player (DAT_1046393c). 4 bytes, no frame end.
- 0xb1 (0x100b6f3c): when the stream has no track and DAT_10463940 is set, FUN_100378b0(DAT_10463940) starts that
  track again. 2 bytes. DAT_10463940 is the track the music change task last started (0x1003748e / 0x100376ce, from
  its +0x3c), and FUN_100378b0 sets it too.
- Zones 210, 232, 236 and 239 use the pair in the same ambient loop: it sets music slots 0 / 1 to Z48 and, for tracks
  168, 131, 130 and 166, checks every frame whether the music stopped and restarts it.
- Ours: the VM stores the host's state for 0xb0 (the mixer has a track: 1 / 0; -1 without audio), and 0xb1 asks the
  audio to start its last task track again when the mixer has none. Ours skips the restart while a music change is
  under way, since that change starts its track, and for 2 s after its restart until the mixer has the track
  (the scripts ask every frame, and each request reads the whole file).

## Event op 0xab 0x0f / 0x10: unbound player characters keep the sent height (2026-11-02)

- FUN_100bac90 0x0f / 0x10 set DAT_10489900 to 1 / 0 (2 bytes each). The event's end clears it (FUN_100ae3f0).
- The s2c 0x00D handler (LAB_10099ae0 at 0x10099e89) stands a player character's sent position on the floor
  (FUN_10181290, 50 up) unless DAT_10489900 is set, the player is held
  (FUN_10087060: DAT_10487e48, which events set and their end clears), and the character is neither bound
  (+0x120 bit 7) nor part of the event (bit 8, set by FUN_100aeea0). Then the sent height stays.
- Ours already leaves heights alone while an event runs. The one place it stood a player character on the floor was
  the first update (FUN_10091220's spawn). That now keeps the sent height while 0x0f is on and the character is not
  bound. Used in zones 51, 65, 243, 244 and 256 (7 uses; 0x10 in 9).
- Traced, unchanged: 0x12 / 0x13 set and clear +0x128 bit 24 on the thread's actor. The only reader is FUN_100883e0
  (0x10088426 / 0x10088466), which runs only for our character (+0x1d0 bit 9, FUN_1008e290) and moves its
  fishing state (+0x128 bits 21..23) to 3. Every use (zone 48, nine, actor 0x206) names an NPC, so nothing happens;
  0x13 is not used.

## Event op 0x50: stop an actor's scheduler (2026-11-02)

- Op 0x50 (FUN_100b4d10, current build 30261006_0), 13 bytes: actor@1 and actor@5 must both be in the zone with a
  model (+0x120 bit 9), then actor@1's model vtable +0x29c(4cc@9, actor@5's model). For CXiSkeletonActor (vtable
  0x10330f40) that is FUN_10084cc0: the type-7 resource of that name, the actor's files first (FUN_100ce480), then
  FUN_10056ef0 deletes every CMoSchedularTask ('sM') of it on that pair (actor1, actor2). The task's destructor
  (FUN_100574a0) only drops its actor references (vtable +0x16c = FUN_100833a0, a count): the motion already playing
  is not reset.
- Used 98 times in 21 zones of 0..299, after a 0x2c / 0x5b start: doors' 'open' (wait 90, stop) in the cities, an
  NPC's 'tlk0' stopped once its line is closed (Port Bastok npc005).
- Ours: an event start still loading loses its name, a running Play stops where it is (no later motion, not busy for
  0x53; its current motion runs on), and the effects side stops (Effects::stop_actor_scheduler). Tests:
  `scheduler_stop_keeps_current`. Not checked live.

## Event op 0xae sub 0: weather change (2026-11-02)

- Op 0xae sub 0 (FUN_100bb620, from the dispatcher table at 0x100bc960; the old FUN_100b9790 name was off) calls
  FUN_10094040(val@2, 0, val@4): weather val@2 through FUN_101874f0, blended in over val@4 x 60 clock units
  (0x1009405d..66; the clock runs 3600 units a Vana minute, 1500 a second, so val@4 / 25 s), the same call the
  s2c 0x057 path makes. It does not touch the server's number (DAT_10485fe0), and the event's end does not undo it;
  a later 0x057 or op 0x78 (FUN_100940f0, back to DAT_10485fe0) does. 57 uses in 11 zones (zones 9, 10, 17, 19,
  21, 70, 79, 85, 90, 210, 277).
- Ours: the weather chain and the weather effects as for 0x057, `w.weather` unchanged. Op 0x78 now also puts the
  chain back to the server's weather at once when it differs, as FUN_100940f0 does whatever set it.

## Event op 0xb3: the Fishing Ranking (2026-11-02)

- Op 0xb3 (FUN_100bbaf0, current build 30261006_0) is the Fishing Ranking, used in Jugner Forest (104), Pashhow
  Marshlands (109), Meriphataud Mountains (119), Ru'Lude Gardens (243), Upper Jeuno (244), Selbina (248) and Mhaura
  (249). Ours sent every sub to the host as an unhandled effect, so the request never went out and sub 1 / 5 left
  their variables untouched.
- Subs (every one ends the frame): 0 / 3 / 4 / 6 / 7 start request 1 / 10 / 11 / 12 / 13 with val@2 (FUN_100a3310:
  only while no transfer runs, the server message's included; a value of 0 or over 7 is 0). 1 waits for a result,
  then set@2 = the result (i8), @4 the entry count (i16), @6 our contest rank, @8 our main job (only for values 1..4,
  6, 7), @10 dataset_b, @12 share. 5 does the same and also @14 score and @16 submit time, and also waits while no
  request was made. 2 opens "menu    ranking" when the request's value is 1..7, 8 closes it, 9 set@2 = it is open.
- The request (DAT_10480aa8) uses the server message's transfer (c2s 0x04B / s2c 0x04D) with kind 2:
  - Command 1 asks the table in 0xb4-byte pieces (five 36-byte entries), up to four at once after the first, each
    piece asked twice at most (3 s apart); 450 ticks without a reply starts over once, then fails. The reply carries
    the entry count @0x18, our entry @0x1c and the piece's data @0x40 (FUN_100a2dd0). Any piece out of order, past
    0xe10 bytes or with another timestamp fails the request.
  - Commands 10..13 send one empty request; the reply's result byte is the answer, with the entry count and our
    entry when it is -3, -2 or 1 (FUN_100a2d20).
  - A request that ends with result 0 reads -1 (FUN_100a2810), which the scripts check before their "no ranking"
    messages.
- The window (FUN_10209b90, list base FUN_101f67c0): 15 rows 16 apart from (+0, +4), rows with a contest rank
  only (FUN_100a3500). Columns and cells by type (FUN_1020a2a0):
  - 1..3 (0, 18, 160, 243, 275, 305): rank, job / level cell (FUN_101ca6c0 over the entry's jobs, levels, race,
    allegiance and fishing rank), name, "[score]", the submit time as a Vana'diel date (FUN_101c92b0(t, 2)).
  - 4 (0, 18, 24, 120, 243, 305): rank, fishing rank icon (keytops3 0xc0 + rank + 1), name, "[score]".
  - 5 (0, 18, 185, 200, 265, 305): rank, name, score, "[%d-%d-%d]" of +0x14 (short), +0x17, +0x16, the submit time
    moved to Earth time (t - game clock + time()) as a long date (FUN_101c8fd0(t, 7)).
  - 6 / 7 (0, 24, 160, 250, 265, 305): rank, name, "score P", the Earth date when on or after 2002-04-01.
  - The rank is right-aligned, dimmer above 10. Up / Down move, Left / Right page by 15. Escape closes it *(inf:
    the generic window handler)*, which ends the scripts' sub 9 loop. Modern mode lists the same rows as a panel.
- Ours: client/ranking.rs, Host::ranking / ranking_open. Tests: `table_in_pieces`, `bad_piece_fails`,
  `answer_result`, `fishing_ranking_b3`. Event sweep of the seven zones: unchanged but Selbina 0x2717, which now
  takes the script's failure path (message 7669, then `ret`) since a headless run has no server; 0 faults. Not
  checked live or on screen.

## Login events start on a black screen (2026-11-02)

- Bug: after creating a character, the opening cutscene briefly showed the player out of bounds of the starting city
  before its first shot. The world faded in as soon as the zone was up, while the event still waited for its actors
  (about 3.6 s live) and then for its first 30 ticks: the San d'Oria opening 0x1f7 starts with
  `actor_flag17 1`, `camera_mode sub 1, 1`, sound / weather ops and `wait #30`, and only then starts its camera
  `s043` and its fade-in `fdi1`.
- Retail (FFXiMain.dll, the 30261006_0 build; function names as elsewhere in this log): FUN_10093db0 (sends c2s 0x00C
  after the zone load) sets the zone fade state DAT_104807f3 = 1 only when the 0x00A's EventNum (+0x40d90) is 0.
  State 1 is what runs the zone's fade-in (FUN_1008abe0: file 30904 `fdi0`). With a login event there is no zone
  fade-in, so the scene's colour multiply stays black until the event fades it in itself.
- File 30904 (sched_file #200): `fdi0` is op 0x0f to 0x80 over 30 ticks, `fdi1` op 0x0f to 0x80 over 60, `fdo0` /
  `fdo1` to 0 over 30 / 60. Each starts from the colour drawn now, so a fade-in only shows on a black screen. Ours
  started every zone at 1.0 (the zone fade is our separate World::fade), so `fdi1` did nothing and the world was
  visible from the zone load on.
- Fix: a zone-in that carries a login event sets the scene multiply to black (Screen::hold_black); the event's first
  0x0f (scheduler or effect task) fades it in from there. Ours, not retail: if the event ends, is cancelled or has
  no script without any 0x0f, the scene fades in over 30 ticks as `fdi0` would.
- Other retail details seen on the way, not changed here: FUN_10094190 (the world start) with a login event skips
  FUN_100955d0 and, with EventMode & 0x80 (LSB's OPENING_MODE), sets DAT_10485ff4 = 1, which makes the event end
  (FUN_100ae3f0) put the camera behind the player as Mode & 1 does.
- Unit test client::event::tests::login_event_holds_black_until_its_fade. Not checked live yet (needs a new character).

## Cinema mode: only the event text box draws (2026-11-03)

- Retail (docs/re/notes/2026-11-03-modlog-gaps-batch5-build.md §1): rem4line +0x48 is cinema mode. While it is on,
  FUN_101177d0 draws no window but rem4line's own (and mapframe / cnqframe, registry flag 0x40): no log, top bar,
  netstat, party, target, status icons, gauges or chat line, and the compass skips its draw. The 3D passes (name plates)
  are not gated. FUN_1015dce0 (cinema or UI hidden) blocks the menu keys, targeting, macros, hotkey categories 3 / 4 and
  opening the chat line; movement still works and the event text still advances.
- Set by event op 0x67 (x, y), text code 03 (y, with the x code 02 stored) and a zone-in event with Mode bit 0x80 (at
  0, 0); cleared by op 0x68, the event end, and the select / logout path. Code 02 alone does not turn it on.
- Ours had placement only (the narration drawn at x / y) and kept every window. Now `event::cinema` is the flag:
  `world_hud` ends by clearing the frame and drawing the name plates, an open map and the event text box only; the
  modern layer is off; Ctrl / Alt chat shortcuts and paste can't open the chat line. Code 02 alone no longer places the
  window, and a login event with Mode 0x80 starts in cinema mode (`EventStart::login`). Test
  `login_mode_80_starts_cinema`.
- Not done: the log's shrink / fade is not frozen (its state still updates underneath); the compass's fade update; the
  OS cursor's shape limits; hotkey categories 3 / 4 (event keys already take precedence).
- Seen live (2026-11-04, the openings of all three nations replayed on Lnxcsfix: Southern San d'Oria 0x1f7, Bastok
  Mines 0x1, Windurst Woods 0x16f): each login event (mode 0x83 / 0x93) starts in cinema mode and every choice in them
  ("First time in Bastok?", Windurst's three) could be answered, cinema mode being off by then (what ended it in each
  was not traced), so none soft-locks; the scenery draws
  and the narration box stands where code 03 puts it. A character still flagged inside the Mog House logs in to the
  room's scene instead, and the opening then plays in the void around it: a test setup to avoid, not a client fault.

## Event gender values and dialog speaker picks (2026-11-03)

Checked in Steven's unpacked FFXiMain.dll (sha256 8097dbf8..., 2026-11-03); notes in
`docs/re/notes/2026-11-03-modlog-gaps-batch3.md` §2 and `-batch4.md` §2..3.
- Actor +0x124 bit 25 is the gender bit, 1 male. s2c 0x00D and 0x00E write it from u32 @0x20 bit 15 under update
  mask 4, for every actor kind (NPCs and monsters too); the actor reset leaves it 0 (female) until then. Ours: the
  bit is now read for every kind, and an entity made from a packet without mask 4 starts female.
- Event values 0x7f0b / 0x7f8b (FUN_100af4c0) read it for the event owner / the player: scripts branching on
  gender (~475 sites). Ours read 0 (female) for both; now the speaker's and the player's bit (ours from the race,
  inf: retail copies 0x00A @0x20 bit 15).
- Dialog `7f 85` picks the `[a/b]` form by the player's bit, `7f 90` / `7f 91` by the message's actors 1 / 2
  (+0xbfe / +0xc00, FUN_100c2e20; male the first form). 0x036 / 0x043 / 0x02A set both to the speaker; 0x029,
  0x02D and 0x05A the actor and the target. Ours used the player's gender for all three; now event and zone text
  use the speaker for 7f 90 / 7f 91 (one not here: the first form, inf).

## Event model filter: doors, lifts, ships and reserved actors keep their model (2026-11-03)

- Retail (docs/re/notes/2026-11-03-modlog-gaps-batch5-build.md §2): FUN_1008e4d0 only marks an actor for unloading
  (+0x120 bit 23); FUN_10095900 acts on the mark. It never unloads an actor that is bound, takes part or is held
  (FUN_100961d0, +0xf2), nor a door, elevator or ship (+0xee 3..5, FUN_10096200), nor a client-made local actor
  (+0x130 bit 3). The event's filter of non-participants ((DAT_104808fc | Mode) & 0x02 for PCs, & 0x10 for the rest)
  also skips an event-reserved actor (+0x138 bit 31, op 0xac sub 2); /hidetrust's mark does not.
- Ours (`event::hidden`, which the model and the name plate both follow) took doors, elevators, ships and reserved
  actors out with the filter. Now `unloads` applies both exemptions. The server hide bit (0x00E @0x20 bit 1) still hides
  them, as retail's separate hide. Test `unload_exemptions`.
- Not done: the hold count +0xf2 (FUN_100833b0 / FUN_100833c0, callers not traced) and the +0x1ff status rule (P+0x130
  bit 11 with statuses 2..6 / 40..43).

## Events: op 0x46 sub 1 hides the status icons (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch5.md item 5): op 0x46 sub 1 (FUN_100b6440 at
  0x100b652f) also calls FUN_10221c30 on "menu    buff" (DAT_106671b8): window +0x69 / +0x6a = 0 (not drawn), every
  item disabled, +0x62 = 0 (no cursor), +0x5c |= 2 (changes kept for later). Sub 0 doesn't undo it. The event end
  wrapper FUN_100ae960 (0x100ae98b) shows it again through FUN_10221c70, rebuilding the icons if anything changed.
- Ours: event_vm emits Effect::HideBuffs after sub 1's camera flag. client/event.rs sets World::buffs_hidden and drops
  the buff focus (log focus 2). The key 0x78 focus cycle skips the buff list while hidden, and buffs::draw draws
  nothing. finish() clears it. Our icons come from the live 0x037 / 0x063 state, so nothing needs a rebuild.
- The party icon object (DAT_106671bc) is a separate window and stays up. The modern status panel is ours and is
  left as it was.
- This answers MODLOG L7359: retail hides the buff window in a cutscene only when the script runs 0x46 sub 1, or
  when cinema mode hides everything.

## Event text codes 0x1d and 0x13 (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch5.md item 1), text expander FUN_100c1650:
  - `1d` (1 byte, asm 0x100c2754..0x100c27c9): the 45° sector message actor 1 faces,
    k = ftol(wrap2π(yaw + π/8) × 4/π) & 7, appended as message group 0xf word k (0 east, 1 southeast, .. 6 north,
    7 northeast; yaw 0 = east, increasing toward south). Nothing without an actor.
  - `13 n` (2 bytes): no text. With the player as message actor 2, n = 0 sets the K.O. offer state DAT_10485ff8 = 2
    (raise, FUN_10096620) and n = 1 sets 3 (tractor, FUN_10096630), as s2c 0x0F9 does. MODLOG's "Japanese" guess was
    wrong.
- Ours had neither. dat/dialog.rs expands both (Ctx.facing / actor2_me, Texts::compass from group 0xf,
  Expanded.offer); event_vm.rs passes the speaker's yaw (Host::yaw) and emits Effect::Offer, which sets
  World.ko_offer like 0x0F9.

## Events: idle motion ops stop the event motion scheduler (2026-11-05)

- Ops 0x6b (`FUN_100b7070`) and 0x5e (`FUN_100b71e0`), reached through the jump table at 0x100bc960, call
  `FUN_10087d40` on the actor before they set the idle motion (+0x1a4, model +0x7c8, +0x7d8 = "    ").
  `FUN_10087d40` calls model vtable +0x29c with actor +0x1ec (scheduler 4cc) and +0x1f4 (second actor's model).
  It needs both fields set and +0x120 bit 9. This is the same call that op 0x50 makes, and it deletes the scheduler task.
- +0x1ec / +0x1f4 are written only by the motion op body `FUN_100b5210` (0x100b5466). Ops 0x5b / 0x66 and 0x5f
  subs 3..6 reach it. Unbinding clears both (0x100bd355).
- Client: `State.event_sched` keeps the last motion-op scheduler for each actor, and `Effect::IdleMotion` stops it
  through `LiveHost::stop_scheduler` (the op 0x50 path) before it cuts the motion.
- Seen in the Records of Eminence intro (Bastok Markets 235 event 24). The memorandoll (npc 0x0b2, model 970) gets
  `motion_file #252 'bru0'` and `set_idle_motion 'idl0'` 120 ticks later. Scheduler `bru0` (file 32356) plays `bru` once,
  then loops `br1` (`br10`, a shake) from tick 480. Before this change that loop started anyway and ran to the end.

## s2c 0x03B: an NPC line in the event message window (2026-11-08)

client/net.rs (0x03B), event.rs (`zone_text` 0x03B arm, `loose_*`, `cancel_queues`), fishing.rs `send`, mod.rs (Enter,
zone-out). LSB never sends it; built from the DLL for retail servers, not seen live.
- Handler LAB_100a1600 (FUN_100fc340(0x3b, ..)): u32 UniqueNo @4, u16 ActIndex @8, u16 MesNum @0xa. Dropped unless the
  index is valid (FUN_10086fc0) and that actor's id (+0x78) is @4 and not 0, named or not. Text: FUN_100964a0(8, MesNum
  & 0x7fff), source 8 = DAT_10487e84 = the zone's dialogue (FUN_1008a7d0: language slot 0x6b + zone, 0x6e + zone -
  0x100, 0x6d + sub-zone - 1000 for 1000..0x513), the same file as 0x036 in ours. Sets DAT_104804cc, both message actors
  (DAT_10482f40 / DAT_104855aa) to the index and DAT_10488208 = 1.
- Bit 15 clear: FUN_100ad5e0 with "%s : " (0x1035bb48) and the shown name (+0x214 in Monstrosity, else +0x7c); set:
  FUN_100ad660, no prefix. Mode {0x96, 2, 0}: the event message mode, so the line goes into both event message queues
  and the rem with its pages and key waits (written to the log as each page opens, mode 0x98), not printed at once.
- Ours: World.loose_msgs, shown through the same message accessors as an event's message (the rem, the kaipage
  arrow, the log pages). Enter pages it (SE 0015) when no event message is up; a line without 7f 31 closes after its
  wait. With an event's message open the event's shows first *(inf: retail keeps one queue for both)*.
- FUN_10127ea0 (both queues cancelled, DAT_10488208 = 2) drops them: after each successful fishing c2s 0x110 mode 3
  (0x1008936e / 0x100894a1), at an event's end (FUN_100ae3f0 -> FUN_100ae3a0, also ops 0x25 / 0x7f), and on leaving
  the field (FUN_1015ef60 game mode 0x70 / 0xe0).
- Not done: the speaker's mouth (FUN_100c14d0 runs for event messages; not traced for this path); Escape on such a line
  (the rem's Escape needs DAT_10485a70, which only event ops set: nothing outside an event).

## Grammar blocks 0x17 / 0x18: weather words (2026-11-12)

- Reported (from the LSB side): weather reporters (Leffquen, Port Jeuno, event 0x2726) said "The weather in that area
  today will be ." The forecast lines (Port Jeuno 6880..6891) name the weather with 0x01 blocks 0x17 / 0x18 on num[],
  which the expander skipped.
- FUN_100be760 case 0x17 / 0x18: the index from num[] (+0xc64), then FUN_101673e0 / FUN_101673f0 on the object at
  DAT_10621950 = FUN_102578d0(index, field 1 / field 0). That object loads language slot 0x14 (this build's numbering,
  FUN_10167340 via FUN_1025b580(0x14)): files 55537 / 55657 / 55777 / 56197 (ja / en / de / fr), 20 entries by
  weather id, field 0 the noun ("rain", "fine patches"), field 1 the adjective ("rainy", "fine"). 0x17 takes the
  adjective ("will be sunny"), 0x18 the noun ("a chance of clouds").
- Ours: Names::weather, dialog grammar_expand 0x17 / 0x18, the disassembler prints {weather adj / noun}. Op 0x72's file
  read moved to dat::weather::forecast_day so `event-run` reads the real forecast too (it gave weather 0 before).
  Headless, Port Jeuno 246 #10022 at Earth second 784700135: Valkurm Dunes "sunny with a chance of clouds", Qufim
  Island "snow with occasional clouds ... slight chance of blizzards".

## Event op 0x34 / 0x35: every model freed, fades on modelless actors lost (2026-11-13)

- User report: Rise of the Zilart's opening (Norg event 1) showed the Throne Room part with nobody in it: Zeid,
  Raogrimm, Eald'narche and Kam'lanaut spoke over empty rooms.
- The scene starts with `zone_env #165` (op 0x34), then thread entry 2 on npc04a..04d: `22 0` (shown), `2f 0`,
  `6c self #0 #1` (alpha 0). No later event fade brings 04c / 04d back; they walk and talk long before file 5066's
  'main' (scheduler op 0x2a to 0x80808080) runs on them.
- FUN_100b3df0 (op 0x34; 0x35 FUN_100b3ed0 the same): its first frame calls FUN_10091150 on every entity, freeing the
  model and clearing +0x120 bit 9; each of its three frames sets DAT_10476ef1, which makes FUN_10094ea0's entity loop
  return before FUN_10094150 (the model pass), so the frame ends with no models. The op's last frame loads the area
  (FUN_10184380) and the threads it starts run the next frame, still modelless; FUN_10094150 makes the models again at
  that frame's end (FUN_1008f740: colour 0x80808080).
- FUN_100b5800 (op 0x6c) acts only on an actor with +0x120 bit 9; without it the op advances and the fade is lost.
  FUN_100b26f0 (scheduler starts) needs bit 9 on both actors too. So in retail the alpha-0 fades right after an area
  switch do nothing and the actors come back opaque.
- Bit 9 is read by ops 0x6c, 0x99, 0x76 and the scheduler starts and waits only; messages (0x2b / 0x49 / 0xb0), face,
  0x44 and 0x70 need the actor to resolve (FUN_100afb00) and nothing more.
- Ours: Host::ready (resolves) and Host::modelled (bit 9, the ops above). Op 0x34 / 0x35 make every actor opaque
  (remade) and no actor modelled; the VM runs no ticks while the area loads in the background (retail loads it inside
  the op's last frame), and the tick that ends the wait and the next are modelless (ModelGate; tests fade_needs_model,
  area_switch_models). Live (Lnxcsfix, the full event 1 from the Tales' Beginning params): the Throne Room scene has
  Zeid, Raogrimm, Eald'narche, Kam'lanaut and the Knights. Other per-model state a free loses (motions, attached
  effects) is kept *(ours: only the colour is reset)*.
- Op 0x62 with tag 0xfefefe00 (25 sites in this scene) finds no scheduler (FUN_10071310 compares the name exactly) and
  only loads and pins the file (FUN_10072200, +0x1a |= 0x10); ours logs "no scheduler" for them.

## NPC names: a space after the colon (2026-11-13)

- The zone name files (0x1a40 + zone) write door and gate names with no space after the colon and keep quotes around
  shop names: Upper Jeuno 17776739 is `Door:"Marble Bridge"`, 17776740 `Door:House`. Prefixes over every zone: Door
  (302), Gate (22), Liseran Door, Rally Point, Entrance, Exit; 44 names already have the space (Aht Urhgan zones).
- Retail shows them as stored: FUN_101c9fa0 (the target window) breaks a name after its first colon onto two lines
  and keeps the quotes ("Door:" / "\"Marble Bridge\"").
- Ours (user, 2026-11-13): the modern UI, which draws names on one line, puts a space after every colon that has none
  (colon_space: the target panel, the other-target rows, the right-click menu's title, the compass's tracked name,
  the Wide Scan rows and the modern plates); quotes kept. The battle menu's title is left: it breaks after the colon
  as retail's target window (name_lines). Entity names stay as the files and the server give them, so the classic UI,
  the chat log and a mod's plate name (render.look) are as given.

## Event VM audit fixes: 0xac, the door ops, 0xb5 (2026-11-15)

From a full pass over retail's dispatcher (FUN_100bc280) against event_vm.rs / client/event.rs:
- Op 0xac (FUN_100bb180) sub 1 writes the event actor's +0x174 = val@2 whatever 0xab 3's lock says (asm
  0x100bb1ee..0x100bb215; 2019 FUN_100b92f0 alike). The scripts lock with 0xab 3, set 1 with 0xac 1, then 0 and
  unlock (about 450 of its 655 sites), so those scene poses never showed. Subs 2 / 3 act on actor@2 (FUN_100afac0(2)),
  not the event actor: 1,377 / 53 sites name other NPCs (e.g. zone 280 at 0x0679).
- The door ops 0x4c / 0x4d / 0x4f / 0x8e / 0x8f (FUN_100b6950 ..) skip their +0x174 write while the event actor's
  +0x120 bit 2 (0xab 3) is set. +0x174 is one field: a door state and an event status replace each other (ours
  keeps them in w.doors.event and event_status, each write now removing the other).
- Op 0xb5 sub 0 (FUN_100b10f0 -> FUN_10093430) renames only when +0x210 (the Monstrosity word) is 0.
- Ops 0x2c / 0x2d / 0x51, 0x59 7 / 8, 0x71 0x50..0x55 (the credits roll, not a picture window), 0xac 0 / 4, 0x9c and
  the ops with no site in the event files: "Event VM audit fixes 2".
- Op 0xb3 is the Fishing Ranking, all subs done (2026-11-02); 0x9e writes a flag nothing reads.

## Event VM audit fixes 2: the credits roll, ops 0x59 7 / 8, 0xac 0 / 4, 0x9c, 0x60, 0x74, 0x63, 0x9b, 0xaf, 0xb2 1, 0x2c / 0x2d / 0x51 (2026-11-15)

- Op 0x71 subs 0x50..0x55 are the ending credits roll (DAT_10621944, a 0x14-byte object made at UI init; ctor
  FUN_10163090), not a picture window. One user: zone 291, npc 0x01123304 event 9.
  - 0x50 val (FUN_10163130): the scroller (FUN_1019e800, the install-credits class) with the text of file 0x18892 +
    val (ROM/342/14, 1,754 CRLF lines) after 20 empty lines, and file 0x18891 (a `cred` folder with the font
    texture); drawn in the game font (+0x57 = 1, FUN_1011c080 style 0x44) scaled (W / 640, H / 480). `+` becomes the
    player's name (entity +0x7c, at most 31). FUN_1019e150 keeps letters, digits, `/ & . , - '` and space, `{` / `@` as
    spaces, maps 0xa9 to the (c) glyph and `] [ ^ } ~ | \ #` to the font's accented codes (`[` is e acute: Clement,
    Sebastien; `~` u umlaut: Kruger), and drops the rest without advancing (the file's one `!`).
  - 0x51 (FUN_101632a0) closes it; so do the event end (FUN_100ae960) and the zone teardown.
  - 0x52 val (FUN_1019ec00(val, 1)): starts once; ticks per virtual pixel = val x 60 / (lines x 14), so val is the
    roll's length in seconds (420 in the data).
  - 0x53 waits for the end (+0x54) or no roll. 0x54 v2..v8: the panel as screen percentages (x0 = W v2 % or 0 for v2
    <= 0, y0 = H v4 % or 0, x1 = W v6 % or W, y1 = H v8 % but H when v4 <= 0: retail tests v4 there); default x
    294..746, y 0..H. 0x55: the panel's ARGB (default 0xff000000).
  - FUN_1019ead0 each frame: the tick count rises by the frame's ticks (at least one), off = ticks / speed, each 14
    pixels the top line goes; past the last line it is done. Ours counts real 60 Hz ticks (the one-tick floor would run
    5x fast at a 300 fps limit).
  - FUN_101630e0, first in the UI pass: the panel (no blending, opaque), then up to 37 lines at x 310, y 14 i - off,
    colour 0x80808080, leading spaces centring. Ours: client/credits.rs, drawn after the name plates and under every
    window in both UIs (the modern UI's font at the vertical scale), and not dimmed by op 0x51's 2D level (UiBatch
    set_unleveled): the event fades the windows out with it before the roll *(inf: its own quads and colours
    ignore that level, or retail's roll would not show)*. Cinema mode (FUN_101177d0), which the event is in, trims
    only the window loop, so the roll is drawn there too. The modern UI's TrueType face takes the font's Latin row as
    Unicode (0x85 xx is Latin-1 xx + 0x21: 0x85C8 e acute, 0x85D5 o umlaut; 0x87C8 the (c)), seen in the roll's names.
- Op 0x59 subs 7 / 8 (FUN_1008a790 -> vt+0x22c FUN_10082370): model +0xa8 = val (the event actor's val@2, or actor@2's
  val@6). The getter vt+0x230 has two callers, the actor update (0x100a5cf8 -> FUN_1018b9a0) and the draw (0x100cb8cb
  -> FUN_1018b9e0 / FUN_1018ba20), both passing mode (+0xa8 == 0): set, the actor takes the scenery's light, colour and
  ambient instead of the actors'. Scheduler op 0xc1 writes the same field (actor 1 through its dolls, FUN_10062770).
  Users: sub 8 seven times in zone 72 event 0x7d, all resetting to 0; 0xc1 none. Ours: Actor.bg_lit, pose header bit
  0x10000, lit_actor's select *(inf: a rebuilt model keeps the flag; retail's new object starts at 0)*.
- Op 0xac sub 0: the event actor's server status +0x16c = val@2. Sub 4: actor@2's +0x13c |= val@6 & 3 (cleared only by
  the entity reset): bit 0 makes 0x00E skip its position (mask bit 0, 0x1009b9f3); at the event end (FUN_100ae3f0) an
  entity with +0x138 bit 31 (op 0xac 2) takes +0x16c = +0x170 = +0x174 (its event status) and is reseated only with
  bit 0. Bit 1 has no reader. The 4 sites (zone 280) write 0.
- Op 0x9c (FUN_100ba100): L = DAT_10456a28 +8 (0 ja, 1 en, 2 de, 3 fr); with +0x18 bit 7 (set by current retail's
  launcher) de / fr count as en; then 1 -> 2, 2 -> 3, 3 -> 4, else 1. 85 sites in 20 zones.
- Ops 0x60 0 / 1 (+0x124 bit 30) and 0x74 (bit 31): s2c 0x039 (FUN_1009dd20, 0x1009de81) and 0x03A (FUN_1009d9d0,
  0x1009daf7) drop a scheduler naming either actor with the bit; the event end clears both (0x100ae5ad).
- Op 0x63: waits while the event actor's +0x1bc is not 0, then +0x1c0 = val@1 and +0x1bc = 9; FUN_1008b460 then sets
  the emote motion set (FUN_100d1c30: model +0x8a0 = val below 0x40, kinds 0..2 / 6 / 7), loads the race's upper file
  + set and the skirt's (FUN_100d1c80, tables 0x1035d7fc / 0x1035d80e) and plays `emot`. Op 0x9b waits while +0x1bc is
  not 0.
- Op 0xaf subs 0 / 1: set@2 / @6 / @4 = ftol of the game camera's (DAT_104568fc +0x50) eye +0x44 / +0x48 / +0x4c
  (0) or target +0x50 / +0x54 / +0x58 (1), plain world units; other subs stall.
- Op 0xb2 sub 1: on once the Delivery Box send UI (DAT_10578198) exists and FUN_1012f100(0) allows it (no blocking
  window, not healing; post::can_open).
- Ops 0x2c / 0x2d / 0x51 (FUN_100b4c20 / 4f10 / 5000): only when both actors resolve with +0x120 bit 9, which means the
  model object exists, not that its files are in; ours tests it as ops 0x45 / 0x55 do. The MODLOG reason for leaving
  them (background model loading) was wrong.
- Op 0xab subs 0x14..0x18 set bits 4..5, 6, 7, 0 and 1 of DAT_1047d6a8[ActIndex] (also set by 0x00E @0x28 bits 19..20
  and @0x20 bits 17, 18, 11, 12). FUN_100c1190 copies them into the message's fields; the English expander
  FUN_100be760 (also German and French while +0x18 bit 7 is set) reads only bits 2 and 3 (our 0x00E name flags), and
  the rest feed only the German (FUN_100bf3e0) and French (FUN_100c0500) grammar. No event uses the subs, so they
  stay unread.
- Update op 0x46 (0x1004b6e8): the clone's frame is euler x the camera object's +0x294 (FUN_10015240), which
  FUN_10015120 sets to the rigid inverse (FUN_100283c0) of the LookAt view (FUN_10021c10 -> FUN_102d8019), with the
  translation cleared: the inverse view rotation. Ours took c10. Math slot +0x20 is a thunk to +0x24, so 0x33 and 0x46
  multiply the same way.
- Scheduler ops never present in any shipped scheduler (the scheduler audit's census): 0x06, 0x11..0x14, 0x1a, 0x1b /
  0x1c, 0x58, 0x82 / 0x83, 0x87, 0x9c / 0x9d, 0xae, 0xbb, 0xc2, and 0x81 in a root event scheduler. Nothing can run them.

## Ro'Maeve's spring in an event area: the sub-area trigger (2026-11-15)

- User report, with retail footage: Yve'noile's scene in the Shrine of Ru'Avitau (zone 178 event 53, params 917 1408
  1550) shows Ro'Maeve (op 0x34 #122) with a hole in the floor where the spring is, and violet stars and a violet band
  around Yve'noile when she appears.
- Ro'Maeve's scene (DAT 222) places 61 `id_*` names whose MMBs are 64-byte stubs: a bounding box and 0 pieces.
  `id_f_a01..d01` (mirrored) are the spring's ring and horns, `id_cath_min` / `id_cath_hnd` the cathedral's spire and
  hands, plus `id_m_*`, `id_room_p1` / `p2` and others. A scan of all 72,377 MMBs in the install found no other copy
  of any of them, and retail's MMB loader (FUN_1016fcd0: version > 1 takes the piece count) draws nothing for 0 pieces.
  They stand in for sub-area geometry: RID records `m3e0` (param 518, two boxes over the centre), `m3e1` (522) and
  `m3e2` (523). Sub-area 518 (file 618) holds the spring's ring and horns, the arch and the cathedral front.
- The per-frame trigger (FUN_10014390's caller, current decompile): while the zone renderer is up, the player actor's
  position (vtable +0x1bc) -> FUN_10181540 -> FUN_10178a20(1, id). There is no event-area check: it runs against the
  scene shown, an event's area too. In this event our actor's position falls inside 518's trigger, so retail loads
  518 with the area.
- Ours took only an event's op 0x75 requests while an area showed (an inference, now dropped). The trigger now runs
  there too (client/mod.rs update_sub_area), and only an unload an event asks for (FUN_10178900) sends no 0x0F2
  (subarea::Step::Unload carries it).
- Live (Lnxcsfix, the event above): 518 loads with the area; the spring's ring and horns, the arch, the cathedral spire
  and the honeycomb gate in the near rim match the retail footage at the same camera.

## Event scenes: data/weat, the first-folder fallback, the default env (2026-11-15)

- Some event-only scenes keep their envs one folder deeper, under `<zone>/data/weat/<tag>` (516 and 517, the Rise of
  the Zilart ending, event 7 of zone 163; ordinary zones have `<zone>/weat/<tag>`). Our parser read that `data` folder
  as a scenery area named "data", so the scene had no env of its own and drew unlit: 516's hills black against a
  plain blue clear colour. Now `data` is the scene's own.
- FUN_1018a7a0 picks the weather folder: the asked weather, else `suny`, else (FUN_10072290 on `weat`) the env keys
  of the whole `weat` folder, nearest at or before the time; with every key at 0000 that is the first folder. 516
  has only `rain` / `thdr` (and the event asks for weather 2 then), so it takes rain: dark, fog to about 290.
  ZoneWeather::first.
- A scene with no `weat` folder at all is lit by DAT_1065ca58 as FUN_1018b170 fills it (FUN_101880c0's payload
  without a weather object): grey 0x80 light and fog, fog 80..100, a black clear colour, draw distance 100, no dome
  (Env::retail_default, ZoneWeather::retail_default); ours drew such a scene unlit. zone-shot takes it too.
- Test event_scene_weather. Live (Lnxcsfix, event 7 replayed in zone 163): 516's storm plain textured and lit, 517
  clean.

## Zone schedulers run through the event runner (2026-11-15)

- Event op 0x2d (zone_sched) / 0x51 (its stop) start and stop a scheduler of the zone's (or event area's) effect file
  by 4cc, the same CMoSchedularTask as op 0x45 (sched_file). Ours started only its effects side, so its camera paths
  (op 0x04), fades (0x0f / 0x51) and crossfades (0x10), which the event runner plays for 0x45's, never ran: in the
  Rise of the Zilart ending (zone 163 event 7) the event-area scenes 516 (`kon0`, `lat0`), 517 (`mel0`) and 519
  (`sha0`) kept the last shot's camera, pointing at nothing (the "floating knights" were the cave scene's actors
  seen from that stale camera). Now 0x2d / 0x51 go through the same Scheduler / SchedulerStop path as 0x45 / 0x52.
- Live (Lnxcsfix, event 7 replayed; compared with the user's retail recording): the Ark and the Zilart crowd, the
  band of light over the purple plain, the Ark breaking, the 519 forest ruins all show as retail.
- Not done: scheduler op 0x7c (FUN_101874f0: the zone env's weather to the 4cc @8 over u16 @6) and op 0x7d
  (FUN_1018c210: the clock), which `kon0` uses: retail's first 516 shot has a lighter purple sky.

## Event crossfade: the captured frame has the effects (2026-11-15)

- Op 0x10's crossfade (FUN_1005f020) fades from the last frame as drawn. Ours redraws that frame offscreen from its
  camera (client/mod.rs cross_capture) and drew only the scenery and actors, so whatever was an effect blinked out
  at each crossfade cut: in the Zilart ending's Qufim shot (area 126, camera paths cp02 -> cp03) the whole sea,
  which is effect meshes. The capture now draws the effects too (their GPU state is still last frame's).

## Grammar 0x81 / 0x83 and the choice mask's sign (2026-11-17)

Addresses are 30261006_0's.
- 0x81 / 0x83 (FUN_100bdc50 cases 0 / 2): a table byte by FUN_100bdb80 (0x40 | k: slot k's byte; low 6 bits 1:
  (b1 & 0x7f) ^ (b2 << 7) as a byte; else 0xff), then entry num[n] by FUN_100bdbe0. Nothing is appended when the
  lookup gives no string.
  - 0x83 FUN_1022ec10: mission log table (objects at 0x10667a90 + t * 0x94, t < 0xf, else none) entry n, its leading
    '_'s skipped. The 15 tables are language slots 0x49..0x4c, 0x4d..0x51, 0x55..0x57, 0x52..0x54 (FUN_1022d7a0):
    dat/journal.rs MISSION_FILES in that order.
  - 0x81 FUN_1022f330: quest area table (0x10668380 + t * 0x94; slots 0x40..0x48, 0x58, 0x59, FUN_1022f3d0) entry n,
    one leading '+' skipped (no bound on t). dat/journal.rs QUEST_FILES.
  - Both index the file's entries in order (FUN_1022edf0: none past the count).
- First seen in Beaucedine Glacier [S]'s Regal Pawprints (event 0x17, message 8608 "Attempt which objective?"): row
  1 mission log 7 num[0], row 2 log 8 (WotG) num[1], rows 3..8 quest area 7 (Crystal War) num[2..7]; the script
  hides each row whose param is 0. LSB's params [0, 22] show "None." and "Dungeons and Dancers.". Ours printed the
  rows as "." before.
- FUN_100b0960 shifts the choice's hide mask as a signed int (`(int)mask >> 1`), so past row 32 its sign bit hides
  (or shows) every further row. Ours shifted a u32: rows 33 and on always showed (the battlefield menus' trailing
  "." rows, e.g. Horlais Peak 7611).

## Event op 0x2c on a door: the zone file's scheduler (2026-11-30)

FFXiMain 30261102_0. Seen in Eastern Adoulin's event 0x5dc (the dinner at the castle, event area 584): the hall's
doors stayed shut and Arciela walked through them. The event swings the door with op 0x2c ('open', then 'clos') on
the door's entity (0x11010b3); no door op (0x4c / 0x4d / 0x4f / 0x8e / 0x8f) and no status change is involved.

- Op 0x2c is FUN_100b4c20: actors @1 and @5 both resolved with +0x120 bit 9, then actor@1's model vtable
  +0x298(4cc@9, actor@5's model, 0). Op 0x50 (FUN_100b4d10) is the same with +0x29c, op 0x53 (FUN_100b4e10(0, 0))
  with +0x2a0, waiting while it returns true.
- A door (entity kind +0xee 3) has an XiDoorActor for its model: ctor FUN_100ac8e0, 0x894 bytes, vtable 0x10330d58.
  Its +0x298 / +0x29c / +0x2a0 are the plain model's FUN_10084c30 / FUN_10084cc0 / FUN_10084d40, and +0x1dc is
  FUN_10082200 (returns +0xb4).
- FUN_10084c30: the first type-7 resource of that name under the model's resource +0xb4 (FUN_10072430), started on
  (model, target) with FUN_10056c70. FUN_10084cc0 finds the same resource and deletes every scheduler task of it
  whose actors are that pair (FUN_10056ef0). FUN_10084d40 finds it (vtable +0x1ec, then FUN_100724c0 under +0xb4)
  and returns whether such a task exists (FUN_10057010: the resource, actor1's id, actor1 the model, actor2 the
  target); it returns 1 while the model or the resource is not ready.
- The search FUN_10072430(out, node, type, name) walks the chunk list from `node` by +8 in file order, counting
  folders (type 1) in and end chunks (type 0) out, and stops at the end chunk that closes the folder it began in.
  From a file's root that is every chunk of the file, nested folders included, and nothing after it. The first match
  wins: a door's own folder has no priority.
- A door's +0xb4 is set once, in the ctor: FUN_10085010(*(zone +0x1ac) + 0x14), the zone resource's handle
  (zone = DAT_1065dcbc). FUN_10085010's other callers (FUN_10047960, FUN_10085e40, FUN_100c4290, FUN_100d0b50,
  FUN_100d0d40, FUN_100d0d70) work on other model classes. FUN_100acba0 (the door's id) keeps the folder's own open /
  clos at +0x884 / +0x888 for the status changes of FUN_1008c6c0 and leaves +0xb4 alone.
- Zone +0x1ac has three writers: the ctor FUN_1018c740 (0), FUN_1018cbf0 (0, on unload) and FUN_1018cc70(root),
  called only by FUN_1018cad0(id) with FUN_1017a3c0(id)'s result: the root chunk of the file read into the zone
  renderer's slot 0 (zr +0x60 +0x54; file 100 + id, or id + 0x144f7 from 600).
- Event areas: op 0x34 (FUN_100b5a90) calls FUN_10092900 on every entity on its first frame *(inf: the model
  free, as "Op 0x34 / 0x35's models" has it; not read again here)* and two frames later FUN_1018c970(val@1) ->
  FUN_1018cad0, so +0x1ac is the area's root when the doors are made again.
- Sub-areas: both loaders (FUN_10179d90 async, FUN_10179ed0 synchronous) read the file with FUN_10072fd0 into slot 1
  (zr +0x12c) and never touch zone +0x1ac. The parser FUN_10073430 makes each file its own root folder and stops at
  its closing chunk, so a sub-area's chunks are not under the zone's root. Op 0x2c on a door never finds a scheduler
  that only the sub-area's file has. (The status path is another search: FUN_100acba0 finds the door's folder with
  FUN_10072290 / FUN_100722c0.)
- The door's state (+0x170) and its box (FUN_1017c210) are not touched by any of this, unlike FUN_100ad1e0 /
  FUN_100ad270 (the status changes).
- Event end (FUN_100ae3f0): an entity with +0x138 negative gets +0x16c and +0x170 back from +0x174 by plain stores
  (FUN_1008c6c0 is not called); a bound one loses its event flags and is unbound (FUN_1008ee30: idle names,
  position, the event body freed). The idle motion reset that follows skips kinds 3 / 4 / 5. Nothing stops a
  scheduler op 0x2c started or moves a door's parts back, so a door an event opened and did not close stays drawn
  open with its box as its status has it.
- Ops 0x5b / 0x66 and 0x5f subs 3..6 (FUN_100b5210) also end in +0x298, but only for two actors with +0x120 bits 7
  and 9, and only after FUN_100d2110 / FUN_100d2220 (which load for kinds 1 / 2 / 7 / 8 and 0 / 1 / 6: nothing for a
  door) and FUN_100d12d0 on the model. FUN_100d12d0 is the skeleton actor's: it reads the byte at +0x8a4, past a
  door's 0x894 bytes, and calls vtable +0x400, which is past the door's vtable (0x10331158 holds 0x103502a4, not
  code). Those ops cannot be used on a door.
- Ours: Effects::zone_scheduler(actor, target, name) is FUN_10084c30 on a door (the first scheduler of that name in
  the zone library; the event area's after a swap, never the sub-area's); zone_scheduler_running and
  stop_zone_scheduler are the +0x2a0 and +0x29c sides. client/event.rs: op 0x2c, op 0x50 and the op 0x53 wait take
  them for an entity with a door id. The wait does not carry op 0x53's second actor, so it passes any; retail wants
  the pair. Nothing is done at the event's end, as retail.
- Test: client::doors::tests::castle_hall_door_schedulers (area 584: `_gi0`, `_gi1`, `_gi2` with two parts each; one
  'open' / 'clos' pair in the file, in `_gi0`'s folder; running and stop by pair). Seen in game: the hall's doors
  open and close in event 0x5dc. The wait and the stop are not seen in game yet.

## Event maps under zone 0 have no place name (2026-12-01)

FFXiMain 30261102_0. Seen in Western Adoulin's event 0x8: three illustrations (zones -100, -101, -102), each logging
"no place name (group 0x14) for zone 65436" (65435, 65434). Nothing was wrong on screen: we took the zone as a u16,
found no name and showed none, as retail shows none; only the error line was ours.
- FUN_101fb060 (the map's open, every mode) calls FUN_101f9970 with the zone as the signed short at +0x100.
- FUN_101f9970 asks FUN_101cd1e0(zone, 1) (group 0x14 through FUN_101544f0) and writes +0xb4 (and 0 to +0xb8) only
  when a name comes back.
- FUN_101544f0 goes to FUN_10258ee0 when group 0x14's object at 0x10579800 holds data (an unsigned test of the
  index against the count) and to FUN_10154690 otherwise (`-1 < index`): an index under 0 gives nothing either way.
- FUN_101f01a0 gives helpwind slot 2 its text (FUN_1013b720(text, 2)) only for a +0xb4 that is not 0; -1 clears
  the slot. The other writers of +0xb4: FUN_101efb50 (a method in the frame's vtable; sets +0x14 bit 0x40, clears
  slot 2 and zeroes +0xb4 / +0xb8), and FUN_101fa9e0 and FUN_101fab40 (mode 6's -1 and its name per point).
Ours: `MapWin::help_zone` is none for a zone under 0 (illustrations and region maps), so the lookup and its error
are skipped (test help_zone_only_for_a_zone).

## A look an event sets makes the model anew: its `init` runs again (2026-12-01)

- User report: in zone 261's event 0x22 Iroha's bow and Balamor's hammer lay at their feet through the scene.
  Their models (2449, file 52744; 2742, file 53037) each have `wep3` / `wep4` meshes bound to carry bones that rest
  on the ground, and the model's own `init` hides them: Balamor's with op 0xa3 on 3 and 4, Iroha's by starting
  `w4of` / `w3of` with op 0x57 (each an op 0xa3). An event shows them with `w3on` / `w4on`; this one does not.
- Retail (Ghidra, FFXiMain 30261102_0). Op 0xb6 (FUN_100b1150) subs 0..0xe on the event actor, and 0x16 on the
  player, store the new look words, mark what changed (+0xf4, +0x120 bit 0) and set +0x130 bit 17. FUN_10095dd0:
  when FUN_10095850 allows and something is marked, bit 17 is cleared, FUN_10092900 runs and the marks are cleared.
  FUN_10095850 holds a look back while the actor is busy (+0x11c, +0xf2 >= 1, +0x120 bits 7 / 8, statuses 4, 0x1a..
  0x1f, 0x2c, 0x31, +0x12c bit 5) but returns 1 at once for SubKinds 6 / 7 / 8 and for +0x130 bit 17: an event's
  look is never held. FUN_10092900 frees the riding animal (FUN_10092870, +0xa4), the +0xa8 object (FUN_10092800),
  the ten +0xac slots (FUN_10092760 / FUN_10092780), +0xcc and +0xd0 (FUN_10092710 / FUN_100926c0), then the model
  (+0xa0, +0x120 bit 9 off). FUN_1008f740 makes a model for an entity without bit 9 and clears +0x128 bits 29 and
  31 (`& 0x5fffffff`); FUN_1008c480 plays `init` when bit 29 is clear and sets it, and bit 31 gates the weapon glows
  (FUN_100cf100). Nothing else clears bit 29. So every look change gives a new model whose hide bytes start clear
  and whose `init` runs.
- Ours played `init` once per entity (Entity::init_done) and swapped a changed look in under the same actor
  (Actor::next, adopt without a seed), so an event actor that started as the blank model 52 never ran the `init` of
  the model it was dressed in.
- Now: a look set by op 0xb6 on an actor other than the player goes through client/event.rs `remake_look`:
  free_model (the model, its riders and what ran on them; init_done cleared) and a new actor that loads the look, so
  `init` runs and the hides are seeded from it. What retail keeps on the entity and ours on the actor is carried
  over (+0x204 scale, +0xdc / +0xe0 speeds, +0x168 face motion, +0x130 bits 5..6, +0x128 bit 7).
- **Left different from retail on purpose.** Retail does the same for a look the server sends: that is the gear-swap
  blink (the character gone until its files load, faded in from 0, dropped as a target, what ran on it ended). Ours
  keeps the swap for those looks so a gear change does not blink; fx/tasks.rs and fx/equip.rs imitate the parts that
  show (the changed files' tasks end, `!in?` runs again). Following retail there would also need the state our
  Actor holds for the entity moved off it, and the +0xac slots, +0xcc and +0xd0 named. The player's own look in an
  event (sub 0x16) keeps the swap too *(not followed)*.
- dat/npc.rs `weapon_ops` (the hides `init` leaves, seeded on a new actor until `init` itself runs) followed op 0x3b
  calls only; it follows op 0x57 too (the named scheduler on the task's own actor, fx/tasks.rs), which is how
  Iroha's `init` reaches its hides.
- Test: dat::npc::tests::iroha_init_hides_both_weapons. It reads Iroha's model from the game files and returns
  early without them, so CI does not run it. Seen in game (the user, 2026-12-01, a local LSB, `!cs 34` in zone 261),
  with `remake_look`: both actors are made anew when dressed, each new model's `init` runs, and neither weapon is
  drawn in the scene. An earlier form of the change (`init` again only when the model file changed) showed the
  same. `npc-shot` draws every mesh and cannot show it.

## Event op 0xb5 0: the actor's name is the string's text (2026-12-01)

- User report: in zone 261's event 0x22 (Iroha and Balamor, played on a local LSB with `!cs 34`) every line's
  speaker was empty (" : Master..."). Both actors are blank model-52 NPCs without a name of their own (retail's
  0x00E for them carries none); each one's `event_0022` names it: op 0xb4 0 puts "Iroha" / "Balamor" in a string
  variable and op 0xb5 0 gives it to the actor.
- Retail (Ghidra, FFXiMain 30261102_0): op 0xb5 is FUN_100b10f0. Sub 0 calls FUN_10093430(FUN_100af960(2)) when
  the VM's own actor exists, and advances pc by 4 whether or not it does; every sub ends the frame (+0x25a = 1), and
  no other sub advances.
  FUN_100af960 -> FUN_100af970(arg, 0): the variable at u16@2 (locals below 0x50, zone 0x1000.., memorize 0x1100..,
  0x1700..) as 16 bytes, the last one zeroed. FUN_10093430: unless the entity's +0x210 is set (a Monstrosity name),
  24 bytes go to its name +0x7c and +0x94 = 0.
- Ours: client/event.rs had the handler (it takes the text and sets the entity's name), but the VM sent the op
  through the opcode table's path, whose Kind::Str operand is the variable's number, so the handler never matched.
  event_vm.rs now has an arm for sub 0 that reads the string (str_at, decode_sjis) and ends the frame.
- Test: event_vm::tests::actor_name_b5_is_the_string. `event-run 261 0x22` prints `op b5.0 npc1fc [Name("Iroha")]`.
  Seen in game: the scene's lines read "Balamor : ..." and "Iroha : ...".

## City openings: the hidden player, no position packets, event maps (2026-11-12)

From a survey of the nine city openings (LSB `New_Character_Cutscenes.lua`: Bastok Markets 0 then 7, Bastok Mines 1,
Port Bastok 1, Northern San d'Oria 535, Southern 503, Port 500, Windurst Waters 531, Woods 367, Port Windurst 305; all
Mode 0x83) played live on the test bed and set against retail footage. Addresses are 30261102_0.

- Reported: in a Windurst opening NPCs floated on the water and the player's own character stood among them.
  Reproduced on Port Windurst (event 305): the three Windurst openings film their night narration in Windurst Walls
  (op 0x34 #239 at the start, cameras from DAT 30843, op 0x35 back to the city before the talk), and during it our
  player (at its zone-in place, -140, -7, 172) and the port's NPCs (Calixte, Alizabe, Machichi, Yapam-Alpam, Skopopo,
  Tujaja ...) were drawn at their own coordinates inside the Walls scenery.
- **Our own character starts a zone-in event hidden.** s2c 0x037 Flags0 bit 0 (HideFlag, u8 @0x28; FUN_1009d0f0 at
  0x1009d1d6) is our actor's +0x120 bit 14, bit 1 its bit 18, bit 2 its bit 20 and bit 3 its bit 22. FUN_1008e4d0
  hides an actor no running event has bound by bits 14 / 15, and the bind (FUN_100bb300) copies them into the
  script's hide flag 0x20000, so the event begins without us until an op 0x22 / 0x4e shows us. LSB sets the flag for
  every zone-in event (`luautils::OnZoneIn`, `m_isPCHidden`). The scripts count on it: Port Windurst's 305 never
  hides the player, it only runs `4e 0, player` after the flyover; Port Bastok's 1 opens with `22 00`. Ours read
  none of the four bits. Now `event::self_hidden` (bit 0): hidden while no event has us bound, and hidden at the
  bind.
- Seen: retail shows only the actors the event binds. In Port Bastok's first shot (the gate plaza from above) retail's
  plaza is empty; ours had Argus, Flying Axe, I.M., the Voidwatch Purveyor and the home point crystal standing in it,
  and they stood behind Cornelia and Nicadio in the talk too. The same in every city (guards and crystals behind the
  San d'Oria knights).
- The client has no rule that hides them. FUN_1008e4d0 (the per-actor hide) unloads an NPC that takes no part only
  with (DAT_10481aac | Mode) & 0x10, a player with & 0x02; Mode is the 0x00A's EventMode (+0x40e44, FUN_10096640
  0x1009679a), 0x83 here, and none of these scripts but Southern San d'Oria's runs op 0x38. The model loader
  FUN_10095900 has no event gate and the 0x00E handler FUN_1009b550 reads no event state.
- What differs is what the client sends. FUN_100983f0 (c2s 0x015, each frame from FUN_10096640) builds nothing
  - while the actor is bound to the running event (+0x120 bit 7 with DAT_104819a5) unless (DAT_10481aac | Mode) & 4
    (0x1009842c: the return; with bit 4 the event body's place goes out), and
  - while the control lock DAT_104840c8 is set (0x10098530).
  FUN_10094190 sets that lock (and DAT_10488ff8) in the zone-in set-up itself when the 0x00A carries an event
  (0x1009533e), before the event starts; the event's end clears it (FUN_100ae3f0). So from the zone-in to the end of
  an opening the server hears no position at all, and the retail server sends the area's NPCs by position: they fade
  in once the opening is over *(inf: the server half)*.
- Ours sent 0x015 through events; LSB spawns NPCs, monsters and trusts on every 0x015 (`0x015_pos.cpp`). Now
  none while we are bound to the running event without Mode bit 4 (`event::no_position`, `mode::SEND_POSITION`; unit
  test `position_packets_stop_in_events`), on top of the control lock gate (`SelfState::locked`, 0x10098530), which
  the zone-in set-up sets (FUN_10094190, also on the net thread at the 0x00A) and the opening keeps to its end. The
  datagram itself still goes, as for riders.
- Also in FUN_10094190 with Mode & 0x80: DAT_104871a4 = 1 (the event's end then resets the camera as Mode & 1 does),
  the message window's cinema place (FUN_10137c70(1, 0, 0), built), first person off (FUN_100a8cc0(0)), and
  DAT_10489179 = 1, which nothing reads.
- LSB still sends the bystanders once: its SendResRdy handler (c2s 0x01A action 0x14, `0x01a_action.cpp`) spawns
  NPCs, monsters and trusts whatever the player is doing, and its 0x00A says SendCount 1 with no King NPC, so ours
  sends that packet 600 ticks after the zone-in (retail sends it in the frame the zone-in event starts, FUN_100882d0,
  after the same wait). A server change, not a client one.
- **Event maps never show NO MAP.** FUN_101fb060 (the map window's open) calls FUN_101f9970 with its "owned"
  argument 1 in modes 1..3, the event maps (ops 0x89 / 0x8d / 0xc8 through FUN_100b2570 -> FUN_101f8ef0); only modes 0
  and 5 ask FUN_10097e80 for the area's key item. Ours tested the key item there too, so a character without
  Windurst's map got the NO MAP sheet in the Windurst Woods opening (seen live with a Bastok character). (The
  negative sub-key under the loaded area's origin, FUN_101f8ef0's last argument 0, was already right here.)
- Ops 0x34 / 0x35 (evop_34 0x100b5a90 / evop_35 0x100b5b70), first frame: FUN_10092900 on every entity, ours
  included, so all models go and load again in the new area with their load fade; the scripts' `80 <actor>` waits
  after the swap wait for that. Already handled here by the event models' area swap (`models.free`, `remade`).
- 0x037 Flags0 bits 1 and 3 on our own actor (+0x120 bits 18 and 22): see 2026-11-19, SleepFlag and the unload marks
  (item 166). Not retail, and already so before this change (left open): a zone-in event starts as soon as its bound
  actors are there, where retail first waits for the King NPC count of the 0x00A (DAT_104840f3, or 600 ticks); LSB
  sends a count of 1 and no King NPC, so retail's order would hold every zone-in event 10 s on black.
- Live (test bed, character Opencs, 2026-11-12): Port Windurst 305 and Windurst Waters 531 start with 6 and 4 actors
  hidden, ours among them; the player is not drawn through the flyover and appears from the script's `4e 0` on, and
  after the swap back every actor is there again for the talk.
  The port's bystanders still arrive with LSB's answer to SendResRdy, 10 s after the zone-in (see above).
- Checked against retail footage and matching: camera paths and their order, narration timing, the player's
  walk-ins (Port Bastok's tunnel, Bastok Markets, Bastok Mines' three walks through `s000` / `s002` / `s003`), the
  scripted placements, name plates and the log during the talks, in Port Bastok, Bastok Markets (event 0), Bastok
  Mines, Northern and Southern San d'Oria and Windurst Waters. Windurst Woods has no footage; Port San d'Oria and
  Bastok Markets' event 7 were not compared.

## Events of the second event file with number 0: Aht Urhgan Whitegate's cutscenes (2026-11-13)

<!-- dll-build: 30261102_0 -->

Symptom: NPCs in Aht Urhgan Whitegate do not play their cutscenes. Seen live on the test server with
`!cs 3000 0 0 0 0 0 0 0 0 0` (Treasures of Aht Urhgan mission 1, Naja Salaheem): the event bound its actors, ran
nothing, and was cancelled after 10 s.

- The event start packets carry two zone numbers (s2c 0x034 EventNum @0x2a and EventNum2 @0x30; 0x032 @0x0a and
  @0x10; the 0x00A login event EventNum @0x62 and EventNo @0x40). FUN_100aed00(EventNum, EventPara, EventNum2,
  our zone) picks the event and dialogue files (0x100aedee..0x100aee24): our zone when it is 1000..0x513, else
  EventNum when the two numbers are equal, else EventNum2 + 1000. There is no test for 0 (`cmp si, ax; je` is the
  only comparison).
- Ours (`event::file_zone`) also took EventNum when EventNum2 was 0. LSB's `text_table = 0` events send EventNum 50
  with EventNum2 0, which in retail is file 1000 (event DAT 57881, 339 blocks). Zone 50's own file (5870) holds
  only one-byte `end` stubs for those ids in the NPC blocks and nothing for the player, so nothing ran. The test
  for 0 is removed.
- LSB uses `text_table = 0` for 35 scripts: Treasures of Aht Urhgan missions, Aht Urhgan quests, Rhapsodies
  missions, the Assault globals, hidden quests and Hugo (Whitegate's map marker NPC). All were broken the same way.
- Checked live after the fix: event 3000 plays (cameras dn00..dn16, Naja Salaheem's lines).

**The whole game, and every start parameter (same day).** The fix is not limited to one NPC:
everything LSB can send with an event start was checked.

- Second event files: of the 300 possible (event DATs 57881..58180, file zones 1000..1299) only file 1000 has
  scripts: 339 blocks, all of zone 50 actors. File 1001 is one empty player block and the rest do not exist. So
  Aht Urhgan Whitegate is the only zone with a second file, 0 is the only meaningful second number, and 203 event
  ids have their script only there (73..75, 150..216, 269, 582..584, 823..978, 3000..3217 and 5000..5093 in part).
- LSB's 490 Whitegate event calls checked against the two files: 488 name the right
  file. Two do not, and are LSB script bugs (branch `claude/whitegate-text-tables` on akreao/lsb): event 3114
  (Seal of the Serpent) is only in file 1000 and is sent without the text table; event 923 (Embers of His Past) is
  only in the zone's file and is sent with it. The old test for 0 hid the second one.
- Mode (s2c 0x032 @0x0e, 0x034 @0x2e, 0x033 @0x0e) is stored as `Mode | 0x2000` by all three handlers
  (FUN_100a0200 / FUN_100a02d0 / FUN_100a03c0); the 0x00A login event keeps its Mode. Ours kept the packet's value,
  so a 0x052 mode 0 during a packet event took the control lock off and allowed cancelling. FUN_100a2050 case 0
  does nothing at all while (DAT_10481aac | Mode) & 0x2000. `net::event_start` sets the bit and `event::release`
  follows the gate.
- Mode bits read by the DLL (every reader of DAT_10480cf0, always or-ed with op 0x38's DAT_10481aac), against ours:
  0x01, 0x02, 0x04, 0x10, 0x80 (login only), 0x200 and EventPara2 bit 0 (FUN_100870e0) were built. Built now:
  0x40 drops s2c 0x036 / 0x02A / 0x027 / 0x043 (FUN_100a0ef0 / FUN_100a12a0 / FUN_100a1dc0 / FUN_100a1070);
  0x800 drops s2c 0x038 / 0x039 / 0x03A through the whole event and 0x20 drops them when either actor is bound
  (FUN_1009dee0 / FUN_1009dd20 / FUN_1009d9d0); 0x400 drops an s2c 0x028 whose actor or first target is bound, and
  our own finishing actions (categories 3..6, 0xb, 0xd..0xf) are dropped while an event runs unless 0x1000
  (FUN_1009e400). 0x08 and 0x4000 have no reader.
- 0x100 (LSB NO_IDLE_WAIT), FUN_100aeea0 at 0x100aef86..0x100af0f3. Once every bound actor is here with its
  model, each is passed in block order or the start waits on it. Without the bit (the packet's Mode alone, not op
  0x38's flags): the wait is DAT_1048aabc 7 while the actor's status machine is not at rest (FUN_1008b460's state
  byte +0x1bc: engaged or sheathing, resting or getting up, on a mount, leaving a chair) unless its applied status
  is 0x2f or a chair's (FUN_10095790) or the event is being cancelled (FUN_10087030: a 0x052 mode 2 for the waiting event sets `Waiting.cancel`, the state tests are skipped and the event is released with mode 2 as soon as it has loaded); a player
  character that passes has its casting effect ended (FUN_10085450(0), then model +0x7d8 = "    "); then the wait
  is 8 while an actor the server does not hide (+0x120 bits 14 / 15) still plays an action (model +0x70 -> +0x11c,
  the count FUN_100a4140 raises and FUN_100a4160 lowers, cleared after 1800 ticks; ours `World.loads`). With the
  bit nothing waits and every actor's casting effect ends. Ours never waited, so an event began over a drawn
  weapon or a kneeling character: `event::actors_idle`. Not carried over: model +0x88 bit 0x20 (set from +0x1d0
  bit 10), which lets the second wait pass.
- 0x8000 (LSB GROUND_SNAP_ON_END), FUN_100ae3f0 at 0x100ae452: at the end every actor's place (+4 and +0x24)
  becomes its model's (+0x44, which FUN_1008cd90 keeps each frame), the height put on the floor: a player
  character's by FUN_10182860 (50 down, else up), an NPC's by FUN_101828d0 unless +0x128 bit 14 or +0x120 bits
  20 / 21 hold it or it is a door or lift (+0xee 3 / 4). It runs before flag 1's return to +0x24, so with both we
  stay where the event left us. Ours does it for the bound actors, whose models the event moved (`event::finish`). An NPC that op 0x33 lifted with bit 21 keeps its height (`Live::no_ground`).
- Answer and update packets, read again, all as ours already has them. c2s 0x05B (FUN_100a0660 end, FUN_100a0510
  update): UniqueNo @4, EndPara @8 (0x40000000 for a cancel), ActIndex @0xc, Mode @0xe (0 / 1), EventNum @0x10
  (the packet's first number, not the second), EventPara @0x12. c2s 0x05C (FUN_100a05e0): position @4, UniqueNo
  @0x10, EndPara @0x14, EventNum @0x18, EventPara @0x1a, ActIndex @0x1c, Mode 1 @0x1e, direction @0x1f. s2c 0x05C
  (FUN_100a00f0) copies num[8] @4 and nothing else; s2c 0x05D (FUN_100a0110) copies the four strings @0x28 into
  both string tables; neither lets a waiting script go, that is 0x052 mode 1.
- Params: 0x034 copies num[8] to DAT_104899b0 and 0x033 copies Data[8] only with Mode & 8. 0x032 and FUN_100aed00
  leave them alone, so retail keeps the previous event's numbers; ours zeroes them. Kept on purpose: LSB sends
  0x032 whenever a script passes no parameters, where a retail script would expect zeros.
- Seen in LSB, no client change: 0x032 goes out with Mode 0 where 0x033 / 0x034 default to 8 (no reader of 8),
  and a text table without parameters still picks 0x034, so EventNum2 is always sent when it matters.
- Checked live: `!cs 893` (0x032) and `!cs 3000 ... 0` both run to their end; an event sent to a resting
  character starts 1.4 s later, after `res2` has it standing; an event with Mode 0x8008 ends cleanly.

## No c2s 0x015 under the control lock: the airship berth doors (2026-11-16)

<!-- dll-build: 30261006_0 -->

- Report: on retail, Port Jeuno's departures door for Windurst (`_6ue`, event 39) played the walk through the door and
  then left us where the event started. LSB lets us through.
- Event 39 (actor 0x010f605f): choice, `cm54` walk, `fdo0`, op 0x47 sub 0 to (3.064, 8.001, -59.25), the 0x05C round
  trip, `fdi0`. Our 0x05C is byte for byte what FUN_100b62b0 / FUN_100a05e0 build (x val@2, y val@6, z val@4,
  dir val@8). The retail server's answer (capture, two tries) is s2c 0x065 mode 1 plus 0x05B mode 0 at our stored
  place, to 0.001, with our facing: the pre-event spot. FUN_1009d500 case 1 puts that into our event body and the end
  keeps it (FUN_10089a60), so we stood back at the door. LSB answers with the 0x05C's own coordinates, so it worked
  there.
- Why the server had the old place: we sent c2s 0x015 every datagram through the event, the one carrying the 0x05C
  too, all at the pre-event place (our place waits while bound). Retail sends none: FUN_100983f0 builds the 0x015
  only while the control lock DAT_10482f18 is clear (0x10098530), and the talk request that started event 39
  (FUN_1007bf30, 0x1007c17b) set it. So the 0x05C is the only position the server has from us during the event.
- Who sets the lock (all 25 references in 30261006_0): the talk request; the zone-in set-up when the 0x00A carries an
  event (FUN_10094190 0x1009533e, FUN_10096640 0x1009679a, both under EventNum != 0); op 0x20 (0x100b34d0); the
  zone requests (0x1008af02 / 0x1008b15d); menus (0x101d55f8 / 0x101d5627). FUN_100aed00, the set-up every event
  runs, sets only DAT_10488100, and the 0x032 / 0x034 path only reads the lock (0x100ad59d). Ours set it at every
  event start: an event the server starts on its own (a trade, an item, a region) has none in retail.
- Ours: event::begin sets no lock; event::queue sets it for a zone-in event (after the zone-in cleared it), and the net
  thread's 0x00A handler marks SelfState::locked when EventNum != 0 so nothing goes out before the first frame.
  SelfState::locked mirrors World::control_lock each frame, and `sends_position` (test `position_gate`) queues no
  0x015 while it or the rider gate holds. The first datagram after the lock goes carries the place the event left us
  at.
