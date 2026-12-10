# Sound

The sound module, levels, UI sounds, actor sounds, cast tones, the zone's ambient loop.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Sound (FFXiMain sound module 0x1023b000..0x10242000 + the install; WAVs and device recordings checked)
- Roots: `sound`, `sound2` .. `sound9` + `\win\music\data` / `\win\se`, searched in that order, first hit
  wins (strings 0x10346608 / 0x1034662c, FUN_10035xxx init; FUN_1023bed0 / FUN_1023f6f0 try 16 slots).
  Music file = `music%03u.bgw` of (BGM id & 0x3ff): the id is the file number (traced, no table).
  Effects `se%03u\se%06u.spw` (id / 1000, id).
- BGMStream (0x30-byte header, copied whole by FUN_102408b0): "BGMStream" @0, u32 format @0x0c (0 ADPCM,
  1 PCM16 LE, 2 PCM16 BE, 3 ATRAC3), size @0x10, id @0x14, length @0x18 (ADPCM blocks, else sample
  frames), loop start @0x1c (-1 = none, same units), rate = (u32 @0x20 + u32 @0x24) & 0x7fffffff, data
  offset @0x28, volume level @0x2c, bits @0x2d, channels @0x2e, @0x2f ADPCM samples per block or ATRAC3
  mode. SeWave: size @0x08, format @0x0c, then the same fields 4 bytes earlier (id @0x10 .. data @0x24),
  volume @0x28, flags @0x29, channels @0x2a, bits @0x2b, block/mode @0x2c (FUN_10240090, voice +0xc).
  Every bgw/spw in the install parses; format-0 sizes = 0x30 + length * ch * (block/2 + 1) exactly.
  Install: 209 bgw (127 ADPCM with 4..128-sample blocks, 81 ATRAC3, and mov/music999.bgw, a plain RIFF
  WAVE that FUN_1023f3c0 plays as PCM with id 0x400), 11806 spw (9659 ADPCM, 1141 PCM16, 1006 ATRAC3),
  all 44100 or 48000 Hz; every one parses and decodes (test every_installed_sound_parses).
- ADPCM (FUN_1023c3a0): per channel per block a byte (filter << 4 | shift), then block/2 bytes, low nibble
  first; s = ((k0 s1 + k1 s2) >> 6) + ((i16)(nib << 12) >> shift), k from 0x1037c538: {0,0} {60,0}
  {115,-52} {98,-55} {122,-60}. The history keeps the unclamped int and the output is a (short) cast (a
  few wrapped samples exist, e.g. 8 in music119). Stereo = channel 0 block then channel 1 block. History
  carries across the loop.
- ATRAC3 (format 3; ported from FUN_102bf920..FUN_102c4970 into audio/atrac3.rs, all tables from the DLL):
  key = the rate's low word (bgw u32 @0x24, spw @0x20); k = rotl(key, 11), 100 u32 t[i+1] = t[i] +
  rotl(t[i], 3) (FUN_1023c310), every frame XORed from the table start (FUN_1023c360). Frame bytes by
  mode (FUN_1023d230 / FUN_1023d9b0): 1 -> 0x130 (105 kbps), 2 -> 0xc0 joint (66), else 0x180 (132);
  mono spw half, decoded as the frame repeated into both halves, channel 0 kept (FUN_1023cb20). Every
  format-3 file in the install uses mode 0. Frame k = samples 1024k.. (no delay); the first frame after
  init is decoded twice (FUN_102bfb30 returns nothing on its first call; callers retry). Loop: read
  from frame (L >> 10) - 1 as priming, then copy frame L >> 10 from L & 0x3ff (FUN_1023c620). Output is
  ffmpeg's atrac3 negated, within 1 LSB (music040 200 frames, se000040, se032140). The last 3 frames
  of music069/071/900 fail to decode in the client too (silence).
- Sound thread: one BGM stream (DAT_10623b28, two 0x1c0 slots, play uses the first), 12 effect voices
  (DAT_10623b38, 0xf4 each, free one from the end else stolen by priority FUN_1023fb90), 14 cached
  spw. Ticks at 50 Hz; fades are given in 60 Hz ticks and converted * 50 / 60. Command queue
  FUN_10241950 -> table 0x1037c560: 1 play embedded SeWave, 2 play se id, 6 stop music, 7 play music
  (path, level, fade; ignored while the same id plays), 8 music level (fade), 9 fade out then stop,
  10 save the music position for its id (DAT_10623b2c[0x400]; a later play of that id resumes there),
  11 clear saved positions (id or all).
- Levels 0..127 -> 0..4096 by 0x1037c338 (0, 2340, 2511 .. 4096). Music g = T[file vol @0x2c] *
  T[level] >> 12. DirectSound volume (FUN_1023e1f0) = ((P * g >> 12) * 10000 >> 12) - 10000 cB, P from
  0x1037c238 (3974 at the 0x40 centre); pan p != 0x40 -> +-((p & 0x3f) or its complement) * 10000 / 63.
  Ramps are value << 12 with step (target * 4096 - cur + 0x800) / steps; fade-ins start at T[1].
  Config factors: music level = vol * DAT_10346650 * DAT_10346654 (both init 1.0); menu effects level =
  DAT_10346568 * 127. Verified live: PipeWire recording of music108 = decoded track x 0.5383, the
  predicted -538 cB for file volume 100 (correlation 1.00000); effect peak 1271 = 1791 x 0.7096.
- Music change (CYyMusicLoadTask, FUN_10036530 -> update FUN_100365e0, per frame): optionally save the
  position (cmd 10), fade out over max(fade, 30) ticks, silence, 4 ticks, stop, start the new id at once,
  ramp to vol2 after 10 ticks if it differs, then an optional follow-up track. Strictly sequential:
  the client never crossfades. Asking for the id already wanted does nothing.
- Title music FUN_1023ae50(config 0xaf) -> FUN_10036980(0x6c ..): option -> (mode, n) at 0x10331ed8:
  0 newest owned, 1 random (timeGetTime % 5), 2..6 fixed n. n -> (expansion bit, entry) FUN_1023ae80:
  0 (0, 1), 1 (2, 2), 2 (3, 3), 3 (4, 4), 4 (11, 5). Entries {id, ticks, next} at 0x10346580:
  1 (108, 0, 108), 2 (242, 8100, 108), 3 (179, 7140, 108), 4 (140, 8160, 108), 5 (58, 8160, 108);
  entry 0 = 0x6c. Mode 0 plays the expansion track, fades it over 360 ticks, then loops 108; random and
  fixed stay on their track. The mask (DAT_10444110 + 0x10) is the installed-ROM mask, not the lobby's (traced, see lobycwin).
- Lobby (FUN_1022ef00): the dancer creator plays the race BGM; its step DAT_10623a58 reaching 7 (the nation step,
  ours 6: the same block tears the dancer down, FUN_10246f10) -> FUN_10036530(0x78 ..), cancelled (-1) -> title
  music. The city choice itself changes no music (files 24..26 have no music op; checked against retail video by
  the user). Back on the dancer steps the race BGM returns at the next performance wrap (FUN_10036a90). Race BGM: FUN_10036b40 fades out at race load
  without starting; FUN_10036a90 starts it when the performance time wraps (FUN_10245920); 0xa9 on
  the low-poly path. No music call on the select screen (title music continues).
- Zone music FUN_100926a0 (on 0x00A, then per frame): slots DAT_104735dc[8]: 0..4 = 0x00A MusicNum
  @0x56 (day, night, solo battle, party battle, mount), 5 = 0x6f (death), 6/7 from events; volumes
  DAT_10472b94 (0x7f). 0x05F handler 0x10098150: u16 slot @4 (< 8) gets u16 id @6, forcing a
  re-choice; event ops 0..7 / 0x80..0x87 set slot (+ volume) too (FUN_100b5070). Choice: dead (status
  2/3) -> 5; status 5 or 0x55 with slot 4 set -> 4; fishing 0x26 / 0x39 -> 7 if set, else no change;
  status 1 (engaged) -> 2 with one party member, else 3; Vana'diel hour < 6 or > 17 -> 1; else 0.
  On a change: leaving slot 0/1 saves its position and remembers the slot; coming back to it from
  2/3/7 fades in over 60 ticks and resumes; anything else clears all saved positions first and starts
  at once. Fade-out is always 60 ticks.
- Menu sounds: helpers FUN_10036d10.. look up type-0x3d resources by 4-char name (FUN_100712e0). DAT 0
  (ROM/0/0.DAT) has SeSep chunks "0001".."50xx" whose u32 @8 is the se id (= the name). Menu events
  (FUN_10208f30 and friends): 1/2 cursor -> "0001", 5 select -> "0002", 6 cancel -> "0003", refused ->
  "0004"; FUN_10157290 (close) -> "0013"; FUN_1013b080 (main menu opens) -> "0014".
- Creator foley in the client: 31728 + race track 0 type-0 events {frame, value} play SeSep "value"
  from 31736 + race (e.g. 4017 -> se 24017), checked live (HumeM: 240xx footsteps and cloth).
- Not traced: positional effect volume (FUN_10035e50 distance curve, used by the creator foley at the
  hip bone; we play it centred at full level), FUN_1023fb90 voice stealing, slot 6's condition
  (DAT_1047054c), the 0x10c sub-state test on fishing, battle flag DAT_1046e0f4, FUN_10096560 (sets
  slots 2/3 to 0x46).
- In-game footsteps (found, not implemented): actor FUN_100d2970, only within a distance of the camera,
  builds a 4-char name '0', '0' + vtable+0x218 (likely the ground kind), a digit/letter from actor
  +0x879, '1' + actor +0x87a, and looks it up in the type-1 folder "fses" ("fser" in rain, squall or
  thunder weather unless actor +0x17c is set), then plays it positioned through FUN_10036180. The
  inputs (+0x218, +0x879, +0x87a) and the step timing are not traced.

## Event sound volume and the scheduler stream (2026-10-22)

- Event op 0x69 / 0x6a (FUN_100b5c30 / FUN_10034be0; XiEvents 0x0069 agrees): mask 1 Effect (world sounds,
  DAT_1034656c), 2 System (interface sounds, DAT_10346568), 4 Zone (the zone's looping ambient voice
  DAT_10450fd8, started by FUN_10035350 from a sound object, level DAT_10346570), 8 Master (all of them and the
  stream DAT_10450fe8, FUN_100352d0), 0x10 a flag for special chat-message sounds (DAT_10346578). The music is not
  among them: openings mute the world (San d'Oria 0x1f7: 0x69 1, #5 at 0x37f9, back at 0x3daa) and keep the music.
  Ours had mapped 4 and 8 to the music, so the opening flyover had no music.
- Scheduler op 0x60 (FUN_10057000 case 0x60): the named SeSep (type 0x3d) played as the stream through
  FUN_100360e0 (centred, not attenuated); only mask 8 changes its level. Used by e.g. hrp1 / hrp2, fan2 / fan5, s021
  in DAT 30834; not by the San d'Oria opening's flyover schedulers (ops 01 / 04 only).
- Interface sounds (menus, targeting, prompts) follow mask 2 / 8, world effects mask 1 / 8.
- Creator: on the nation step the dancer is torn down (FUN_10246f10(.., 0)), so its foley stops.

## The zone's ambient loop (2026-10-23)

- Every zone has one looping ambient voice (West Ronfaure's se 1005 is wind, not the stream: streams are sound
  generators along Sph chains, below); ours played none. Retail
  (30261006): each frame FUN_1018b860 (all.c 13257) runs FUN_101874a0 (copies the weather object's +0x2c into
  world+0x20) and FUN_10036170(world+0x20): 0 stops the voice (FUN_10036b90); a different resource starts its SeSep
  through FUN_10036f00, pan 0x40, level ftol(DAT_10351708 x 127.0), voice DAT_10463910, resource DAT_10463914. The
  level is the zone channel: FUN_10035fb0 (config x event mask 4) re-levels the running voice. (The 2026-10-22 entry
  below named FUN_10035350 / DAT_10450fd8 / DAT_10346570; those are the old build's.)
- The choice (FUN_10189ca0 via FUN_1018a220): type-0x3d chunks under the weather folder (weat/<tag>, else suny);
  with an "indo" folder, covered (world+0x1bc, FUN_1018b5e0 from the eye ray) takes only those inside it, else only
  those outside; names pass FUN_10189bd0 (four digits HHMM, the first '0' / '1', the third at most '5', the parent
  not "extr"), the time by FUN_10072180; the latest at or before now (FUN_10189c60: DAT_1065cb18 or the event
  override world+0x1c8), else the last valid one in file order. West Ronfaure (DAT 200): 0600 se 1005, 1800 se
  1007, indo/0000 se 1056; East Ronfaure 1005 / 1007; La Theine 1001 / 1003, rain 1042, wind 1002 / 1004.
- Ours: Effects::ambient (fx/mod.rs) picks it each frame with our covered flag; Audio::ambient plays it centred on
  handle 0xffffff00 at 127 x effects x the zone channel (event masks 4 / 8, fades as the others), re-levelled when
  that changes, stopped outside the world. Not traced: how retail ends the old voice at a change (we stop it), the
  event override of the time.
- Positional sounds in DAT 200 (effe/aose insects, effe/aotr birds, mode/ligh/taki bonfires) are generators and
  already played; none sits on the stream.

## Sound levels against retail (2026-10-23; spec in the session scratchpad volume/SPEC.md)

- Retail's chain matches ours step by step: the level table 0x103889f0 and pan table 0x103888f0 are our LEVEL /
  PAN_SCALE; FUN_10248920 cB = ((P x v >> 12) x 10000 >> 12) - 10000 -> SetVolume; effects T[level]
  (FUN_1024a7c0), music T[file vol] x T[level] >> 12; config 9 / 10 x 0.01 (FUN_10035e80 / FUN_100372a0); the
  ambient ftol(DAT_10351708 x 127); positional ftol(attenuated x DAT_10351704) (FUN_100364e0); the distance curve
  FUN_10036c70 is ours. The ambient files are mastered about 15 dB under the music (se 1005 rms 859, music 101 4528).
- Fixed: flag-0x20 files (every ambient loop: se 1001..1007, 1042, 1056) play at priority 20000 and are never
  stolen (+0xd0 = 0x40, FUN_1024a2c0); running effect voices are re-levelled when the effects factor or an event
  channel changes (retail compares the level after the factors); the event channels go back to 1.0 at zone-in
  (FUN_1008abe0). Not done: the resets at event end / an SE slider change (FUN_100ae3f0 / FUN_10035e80), retail's
  ambient crossfade (FUN_1024a1b0).
- Our volume factors are gone (the user's call): the game's values alone set the levels, as retail. In game
  the Gameplay page's sliders (config 10 / 9) are the only volume controls (Settings' Sound page leaves them out);
  on the title Settings' two volume rows edit the lobby's one volume (0xa8).

## UI sounds and window animations along the menu chain (2026-10-24)

- Retail's generic window event method FUN_10118260 gives every window cursor 0001 (when the cursor child changed),
  Enter 0002 (0004 on a disabled child) and Escape 0003, unless its open hook clears one (+0x84 / +0x85 / +0x86, set
  by the constructor). SE functions: 10037b30 0001, b90 0002, bf0 0003, c50 0004, d70 0009 (target from none, sub-
  target confirm, NPC talk), dd0 0010 (target switch), e30 0011 (action menu opened), e90 0013 (focus to another
  window), ef0 0014 (main menu page opened), f50 0015 (spool next page), fb0 0016 (shutter), 10038010 0039 (netstat).
- Done: the main menu's row picks play 0002 (they read as a cancel before: the menu closing), a page swap 0014; the
  action menu's open 0011 and Enter 0002; every item list's Up / Down 0001 (list_keys reports a move), the item list's
  Escape 0003, the equipment grid's moves / Enter / Escape, itmsort2's moves. Left: event choices' moves / Enter,
  NPC talk 0009, the chat line's Enter / Escape, the full log's Escape, mogdoor, map0, the macro palette, the tell and
  `<call>` sounds.
- Windows placed by screens-level drawers went around the open / close animation (FUN_101177d0): the category windows
  (mgcmenu, abimenu, abiselec, magselec, commenu), the magic / ability / emote / mount lists, subwindo, the item list
  (and the direct-use list), the equipment windows (persona, money, equip, the candidate list), the picker beside the
  delivery box / trade / hand-over, money, the shop list. Now GameUi::gate_layout / gate_rect: each zooms in, and
  closes with its zoom when it stops being drawn (a list hidden for a target prompt too). A list that swaps its
  contents in place (an ability type list over its parent and back, an emote folder) plays its open again
  (replay_on_change; retail's close of the old contents is not drawn).
- Live: battle menu -> Abilities -> Job Abilities -> Escape: each step's close and open zooms seen.

From the research notes:
- Every SE function looks a type-0x3d SeSep up by its 4-character name (FUN_10072290) and plays it centred
  (FUN_10036f00(0x40, level)); 0x10037cb0..0x10037d6f have no callers *(inferred: 0005..0008, unused)*. FUN_10038070(n)
  plays the alarm window's (FUN_10205cc0) sound from table DAT_1032a8e4[n]; FUN_10037f50 0015 also serves the map's
  4-state cycle FUN_101fdbf0 (not identified); FUN_10038010 0039 when the counter DAT_104df908 grows with config 0x48
  on (FUN_102010a0 / FUN_102010e0; *inferred: a mail / delivery notice*).
- FUN_10118260 also counts a mouse hover onto a child (event 9) as a cursor move; Escape closes unless registry flag
  2. The window constructor sets +0x84 / +0x85 / +0x86 = 1. Open hooks that clear one: menuwind / socialme +0x86,
  playermo +0x84, the magic / ability lists +0x86, delivery +0x86, query (event choices) +0x85, fulllog +0x85, loot
  +0x85, itmsort2 / itmsortw +0x84, mapv3 +0x86, alarm +0x86, flistmai +0x86, rem4line / spool +0x84 and +0x86, the
  lobby's chmk* and dbnamese all three; the config pages (conf2win, conf3win, conf6win, textcol*, conf11s, k*assign)
  toggle +0x85 per row. All others (mgcmenu, abimenu, abiselec, commenu, inventor, equip, mogdoor, map0, comyn /
  resyn*, mcr1pall / mcr2pall, dead, ...) keep all three. Holder vtables: [1] the open hook, [6] the event handler,
  [10] per frame (324 windows; loby1win / loby2win have no constructor).
- Main menu: the open hook FUN_10140090 plays 0014; the rows (FUN_10140400 case 5) 0002; Trade 0004 when FUN_1013fe70
  refuses; row 9 0004 + 0002 when refused; the other page's open hook FUN_1014e720 0014; the social rows FUN_1014e7b0
  0002 (Mog row 4: 0004 + 0002 when refused). The action menu's 0011 (FUN_101585f0 / FUN_10158db0) only when it was
  not open (+0x6e == 0); FUN_1012b880's Trade refusals 0004 (cases 0x12 / 0x13).
- Others: the item list base FUN_101f6c70 0001 on every row move, scrolling included; iuse FUN_101f33a0 0004; storage
  FUN_101f3e60 0013; Manual FUN_101f0b30 0002; recycle FUN_101db690 0002 / 0004 / 0013; equipment FUN_101322b0 0004 /
  0013, its candidate list FUN_10131810 0001; the paged lists FUN_10222150 0001; magic FUN_1022ca30 / ability
  FUN_10224460 0013 / 0004 / 0002; emote FUN_10225c70, mount FUN_102269a0; sort windows FUN_1022c290 / FUN_10223cf0
  0013; yes / no prompts (comyn, resyn*, merityn, shopbuy, shopsell) FUN_102110c0 0004, FUN_10211340 0003,
  FUN_10211370 0002; fep FUN_1018f3a0 0001, feppalle FUN_1019f5b0 0002 / 0004; the full log FUN_10138230 0001 /
  0002 / 0004; the macro editor (FUN_101a4950, FUN_101a5010, FUN_101a5690, FUN_101a6180, FUN_101a6350) 0013 (+0004);
  mapscan / mapframe FUN_101fbb30 0004; mogdoor FUN_101d6540 0004 on refused rows. The text engine FUN_101b00b0 also
  plays 0004 for over-long input and 0001 for caret / candidate moves (passinpu uses it; the chat line *inferred*).
- Not traced: the number windows (quantity / gil; delivery FUN_1012ed50 / FUN_1012edd0 / FUN_1012ee50 0002 / 0004,
  the trade gil window); FUN_100a3ac0 case 0xb, which buzzes 0004 for a message with byte +6 == 0xf6 (the packet not
  identified); FUN_1007e630 / FUN_1007e7a0's Mog House exit / layout refusals 0004 *(inferred)*.

## UI sounds: the rest of the audit (2026-10-24)

More in "UI sounds and window animations along the menu chain".
- Event choices (FUN_1014e410): SE 0001 when Up / Down or a click moves the cursor, 0002 on Enter.
- NPC talk (FUN_10158db0): SE 0009 once the talk packet went out.
- Chat line (text engine FUN_101b00b0): Enter 0002, Escape 0003. The full log's Escape 0003.
- Map menu (map0), Mog House door menu, macro palette: the generic handler's 0001 cursor / 0002 Enter / 0003
  Escape. Ctrl / Alt + H (key 0x3d): 0002 before /heal.
- Not done: the `<call>` sounds 0017..0023. The tell sound: see "<ncall> / <scall>" below (ours plays 0017).

## Actor sounds 1: voices, model init, sub-animations (2026-10-24)

More from the research notes at the end of this entry.
- Every actor sound is a SeSep from a scheduler op (0x0a / 0x0b / 0x53 / 0x60 / 0x78), a generator sound element or
  the footstep code; motion chunks carry no sound track.
- Voices: scheduler sounds start through FUN_100370d0 -> FUN_10036130 and a full voice table (0029, 12) steals the
  oldest non-looping voice of lower or equal priority (FUN_1023fb90); only the plain call FUN_10037510 refuses at
  DAT_1044417c. At most 20 distinct SeSeps start a frame, repeats free (FUN_10036460; MODLOG's 12 was wrong).
- FUN_1008c480: once a model is in (kind not 3..5), `init` once (entity +0x128 bit 29), `inte` too for status 0x22,
  none seated (0x3f..0x53) or fishing (6 / 0x32 / 0x38; those run their status scheduler instead).
- FUN_1008ef60 every frame: entity +0x124 bits 1..3 = the wanted sub-animation (0x00E mask 0x04: @0x2A & 7 when @0x20
  bit 0 or u32 @0x28 bit 26; LSB animationsub), bits 4..7 applied (8 = none yet), +0x8a5 the model's. Names
  `init ini1 ini2 ini3` by value & 3. Below 4: on a change the monster runs `ini<n>` unless first sight or already
  running; 4 <-> 0 only records; 4 and up (LSB spawns a sub-state as 4 | sub) stops `ini<applied>` and runs
  `ini<wanted>` once init ran.
- Tunnel Worm (model 424, DAT 1724): `init` = emerge (alpha 0, se 17024 at t30, `sp0?`, dirt, fade in), `ini1` =
  burrow (`sp1?`, se 17025 at t16, fade out by t112, invisible until the next init); LSB burrows with animationsub 1
  and surfaces with 0. `ntob` cries se 252001 on engaging; `dead` plays `vded` (252014..16).
- Live: every model's init on arrival; the Tunnel Worms near Lnxtest emerged with se 17024. A burrow (ini1) was not
  seen in 45 s.

From the research notes:
- Status schedulers (FUN_1008c6c0) for the other new statuses, from the table at "noidbtiddead..." (DLL file offset
  0x4898, 4 bytes a status): 0 / 4 / 7 / 0x21 and riding only the 0x22 special; 5 / 0x55 `idle`; 6 / 0x32 / 0x38
  `fsh0`; 0x26..0x2b `fsh7 fsh2..fsh6`; 0x33..0x35 `fsh7..fsh9`; 0x39..0x3e `fsh7 fsh2..fsh6`; the rest `noid` (no
  model file checked has it). Fishing statuses run the same name on the rod model (+0xa4); leaving one stops
  `fsh0`..`fsh9` (+0x29c).
- FUN_1008c480 also runs `hen0` (and clears the bit) after `init` when entity +0x128 bit 30 is set: the switch to
  model kind 2 (asm 0x10095f8c, a transformation).
- Where the melee sounds live: PC voices (`vatk`, `vdam`, `vswy`, `vded`) in the face part file (Hume M 7080..7111, se
  5010xx: vatk 501003..6, vdam 501007..10), the PC's `sdam` in the body part file (Hume M 7368..; 7376: se 6002),
  `skaz` and `se h` -> `shit` in the main weapon part file (8413: 6028 / 6029; `sinr` 6083 and `sotr` 6084 for the
  draw and sheathe); monsters' all in the model file (Tunnel Worm 1724: sdam 6009, skaz 6062, shit 6063, atk1..4
  252003..6, dam1..4 252007..10, swy1..3 252011..13, ded1..3 252014..16). `vatk` / `vdam` pick one of 7 entries, 3 of
  them silent (op 0x50); `vswy` always speaks. Guard / parry for a PC: the pose only; a monster's `gurd` plays `vatk`,
  `pary` `vswy`.
- Tunnel Worm on LSB (mob_controller): burrow = animationsub 1 with the name hidden and untargetable -> `ini1`, then
  the Invisible status 3 s later; emerge = a position update with status Update (still sub 1, alpha 0 from ini1), then
  animationsub 0 two seconds later -> `init`. 1724's `pop0` fades in over 86 (0x05B / 0x065 mode 3); `idl2` (252002)
  is named by no scheduler (unused, inf). Retail keeps a hidden actor's model (+0xb2 bit 1, inf); a model rebuilt at
  the show would play `init` twice.
- The Effects filter (config 0x92) gates generators only, not the sound ops.
- Not traced: ops 0x07 / 0x1f in init / ini1 (locks), the voice priority value, whether 0x00D carries @0x2A for PCs
  (the reader at 0x1009a194, inf).

## Actor sounds 2: status schedulers and the fall thud (2026-10-24)

- FUN_1008c6c0 on an applied status change: a model-id actor (not a PC skeleton) leaving battle runs `bton`, engaging
  `ntob`; a death runs `dead` (not done: `1ead`..`3ead` by entity +0x130 bits 5..6, `sdep` for trusts, the fishing
  names). Ours runs `dead` with its motions off: die() plays the same ded? / cor?. combat::status_schedulers, from
  apply_status and the entity update.
- Op 0x78 (correction: not a race death voice): the body hitting the floor, SeSep `0a` + actor1's footstep kind
  (+0x879) + '1' + shoe (+0x87a) in the zone folder its last footstep used (model +0x800: fses, or fser in the
  rain), at a snapshot, near f32 @0xc, far @8; nothing for an actor that never stepped. PC `dead` runs it at t92.
- Live: a Forest Hare's `ntob` played se 204001 when it engaged; its `dead` played `vded` se 204016 (no op 0x78 thud:
  the hare model has no footstep kind).

## Actor sounds 3: swing pick at op 0x24, whole schedulers behind motion-only paths (2026-10-24)

- FUN_100d4600 picks the melee swing inside op 0x24 once the attacker's files are in; ours picks at the packet when
  it can (combat::start_attack) and otherwise op 0x24 picks (retrying while the model loads; `atf?` moving, a random
  `ati?` standing) and the attacker's tasks play the swing motion and holds themselves (ActionCtx.client_swing).
  Before, such a hit had no swing, sparks, hit sound or grunt.
- Schedulers whose motions actmotion plays (event motions, the engage draw `in N` and sheathe `out N`, event steps
  `@tl0` / `@tr0`, synthesis results) now also run in fx with their motions off (actmotion::fx_too), so their sounds
  and generators come: `in 1` -> `sinr` -> se 6083 live.
- Not done then (done since: "Actor sounds 4" and after): the `shi<n>` / `ska<n>` sound variants and the swing
  letter by sub-animation (multi-form monsters), op 0x53's nearest-to-player target, `pop0` / `pop1` (0x05B / 0x065
  modes 3 / 6), the entity +0x138 hide skip, `?ead` / `sdep`.

## Actor sounds 4: sub-animation variants, op 0x53, pop0 / pop1 (2026-10-24)

- +0x8a5 (the model's sub-animation): `shit` / `skaz` SeSeps take it (& 3) as their last digit when such a SeSep
  resolves (all.c 68810..68830), and FUN_100d4600's swing names take `"t123t123"[sub]` as their second letter
  (combat::swing_patterns; `ati?` / `atf?` for 0).
- Op 0x53: the action target nearest our actor (FUN_1005e300 -> FUN_10081550), actor1 without a player.
- 0x05B / 0x065 Mode @0x16 (entity +0x144, FUN_1008f740): 3 runs `pop0`, 6 `pop1` on the actor.
- Left: the hide skip (entity +0x138 bit 31 with model +0xb2 bit 1; +0x138 not traced), `?ead` / `sdep`, fishing.

## Chat call sounds (2026-10-24)

- FUN_10127990 (from the chat line print FUN_10127c00 with the text and the line mode byte): modes 5 / 0x0d (party)
  with a tag "<...>" not wrapped in quotes that matches a row of DAT_1036eba0 (0x14-byte rows: name, u32 byte-swapped
  SeSep name) play that SeSep through FUN_100380f0 (one at a time): <call> / <call0> 0017 .. <call21> 0038. Linkshell
  lines are not checked.
- <ncall> / <ncall0..21> (flag 0x800000) and <scall> / <scall0..21> (0x400000) follow in the table with the same
  SeSeps; the flag is subtracted from the name (asm 0x10127c9a / 0x10127cb6) and only picks FUN_100380f0's third
  argument: FUN_10127ab0 for ncall (the "(name)" in the line is us, or stands within 4 units: dx^2 + dz^2 < 16), 0 for
  scall, 1 for call. That byte (+0x3c) only sets a blink (DAT_10455c20 +0xdbc, +0xdb4 += 0x3c) while DAT_10351710 is on
  (FUN_100381d0) *(inf: a window flash)*; the sound plays for all three. Ours plays all three (2026-10-26).
- Tell (mode 0x0c, a received one) with config 0x47 (Chat Filters' Tell "+icon" states, on by default): FUN_10127990
  names SeSep "0p40" (0x30703430, byte-swapped as DAT_1036eba0's names: "7100" there is 0017). FUN_100380f0 looks it
  up among the loaded type-0x3d resources (FUN_10072290) and no DAT of the 30261006_0 install holds one (every file
  scanned, 2026-11-03), so retail plays nothing. Ours (2026-11-03): the <call> sound, 0017.

## Cast tones and the sound grace (2026-10-24)

- The cast-start tones are generator sound elements: neri gn2s se 5032 (25.3 s, no loop), gn1s 5015, gn4s 5037,
  ner5 5039, element life 30. st?? / sp?? kill them with op 0x1e on (caster, caster); the clone is (caster, caster)
  (FUN_10052710 takes the task's actor1 / actor2 as they are, asm 0x10058b4c..0x10058b60).
- FUN_10083d60 stores its argument after running a stored st?? (asm 0x10083d83). The decompile's 0 is a stack
  misread: +0x298 takes three arguments and returns with RET 0xc.
- Sound element grace +0x1e4 = 3 passes, -1 a pass, once a frame at retail's 2 ticks a frame = 6 ticks; ours counts
  ticks (it counted frames: at 300 fps the grace ran out before our mixer had taken the voice, so the element
  dropped it as finished).
- FUN_10035cd0 fades the voice (cmd 5, element life) whenever a generator's sound element goes, however it went;
  ours now does too.
- Our audio counts a voice alive from the play request until the mixer has taken it (ours, for the callback
  latency; a failed read counts as taken).
- Op 0x11 follow lerps per 2-tick frame (k^(dt/2)).
- `switch_zone` clears the stored casts *(inf: retail rebuilds the actors)*.
- Tests: FFXI_AUDIO_DEVICE=null is a silent output mixed at real time. ALSA's null device is not paced (cpal's
  thread spins a core and every sound ends within milliseconds), so sound timing could not be checked under it.
- Live (Lnxcsfix WHM 20, Cure on self, null output): 5032 starts with the cast and gets its 30-tick stop at the
  finish (2.07 s later) and at an interrupt (category 8 `spwh` after walking off). The Cure sound 3037 starts twice
  in one frame from ops 0x53 and 0x0b; FUN_10036460 lets the same resource start again in a frame, so retail does too.
- Left (done since): a file that fails to load blocks the +0x298 lookups ("Effect lookups: failed files and the
  +0x298 order"); the start cap per pass (12 a pass in the 2019 FUN_10035640, 20 distinct a frame in
  FUN_10036460; "Motion name bases, `sdep`, ...").

From the research notes:
- Start (FUN_1009caa0, asm 0x1009cd0e [cur 0x1009e620 / 0x1009e67c]): a category 8 cmd_arg whose low 16 bits are
  "ca" runs FUN_10083d60(caster, cmd_arg) [cur FUN_10085450], then the caster's vtable +0x298(cmd_arg, actor2 =
  caster, action 0). +0x298 ends in FUN_10055cc0(sched, this, actor2, 0, action): `cawh` and `stwh` run on (caster,
  caster) with no action, at speed 1.0.
- FUN_10083d60's other callers all pass 0: the finish loads (0x100a8fe7 / 0x100a924f / 0x100a9543) and the entity
  re-sync FUN_100aeea0 (0x100aef99 / 0x100af06c, state machine DAT_1048990c; *inferred: the zone-in replay*).
- Finish: the file 0xaf0 + animation loads (LAB_100a7640), FUN_10083d60(caster, 0) runs the stored `stwh` on
  (caster, caster), then `main` on (caster, first target); its op 0x3c `shwh` runs `stwh` again on (caster, target),
  which misses the (caster, caster) clones in retail too (the first stop always runs before it). Interrupt `spwh`
  (cmd_arg not "ca"): no FUN_10083d60, +0x298("spwh", caster, 0) on (caster, caster).
- Schedulers (the same in every PC skeleton): `cawh` (length 93): op 0x03 `hwmg`, op 0x05 `mw0?` dur 93 count 23
  blend 16, op 0x03 `ner2`. `ner2` (DAT 0 syst/effe/neri, length 1800): op 0x02 `gn2s` dur 0, `gn20` / `gn21` dur
  1800. `stwh`: op 0x5f `ner2`, op 0x1e `gn2s`, op 0x2d `gn21` / `gn20`; `spwh` the same with op 0x28 (20.0) after
  the 0x5f. `shwh`: op 0x03 `hwmg`, `stwh`, `eis4`, then op 0x03 `sswh` and op 0x3b `wash`.
- Generators (neri): `gn2s` attach 0x11 mode 1, one SeSep `5032` element (flags 0x2cc, no loop bit), life 30,
  emission op 0x4c near / far 0; `gn20` D3m `hit3` every 30 ticks, life 90 (a pillar growing to 3 units in 1.5 s);
  `gn21` D3m `e41 ` every 40 ticks, life 80, update op 0x2b (a sine wobble), child `gn23` (D3m `ei30` every 5 ticks,
  life 30). `ner3`'s gn3s (se 5035) has element life 60.
- Op 0x1e / 0x2d (asm ~0x10058d5f): an unattached generator (FUN_1005d100: mode 0 / 0xe / 0xf / 0x14) that is
  persistent, or the SeSep-element case (FUN_1005d6a0), acts on the generator itself (FUN_10052930 kill,
  FUN_100528e0(0) soft); otherwise FUN_10052a50. Hard deletes the clone's elements; soft clears running bit 0x800 and
  sets elapsed = life, so the live elements finish. Op 0x5f (FUN_10055f00) kills every task running that scheduler,
  on any actors.
- Sound element (FUN_100356c0 [cur FUN_100364e0], manager FUN_10035410 once a frame): FUN_10035590 starts the voice
  (cmd 2, a new handle) with +0x1e4 = 3.0; each pass, while DAT_10450fd0 is set and +0x1e4 > 0, +0x1e4 -= 1.0.
  Playing (FUN_100359a0) = +0x1e4 > 0, or the handle is among the voices the sound thread reported alive at the start
  of the pass (FUN_1023ba50 into DAT_1044fc58). Not playing and not persistent, or out of range (FUN_10035e50 == 0):
  destroyed. The destructor FUN_10035cd0 [cur FUN_10036af0] fades (FUN_10035dc0(handle, ftol(+0x114)) [cur
  FUN_10036be0]) when the SeSep is valid, its generator (+0xfc) still is, and the handle +0x1e0 != 0.
- Effect clocks: each frame's whole ticks (DevCtrl +0x28 = the last 4 frames' average, at least +0x30, at most 20;
  FUN_10014000 = max(1, +0x28), copied to DAT_10469678 +0xeb0) drive the task countdown (FUN_10056e60), the
  generator interval (FUN_10048740), op 0x02's life (FUN_1005d5e0), the element life (FUN_10043ca0) and the element
  update (FUN_100499d0). Generator op 0x11's follow (FUN_10052cd0) and the spin ops 0x0e..0x10 step once a
  FUN_10048740 pass, i.e. once a 2-tick frame.
- FUN_10055cc0's 0.7 test is holder +0x1c > 1, read as the target count *(inferred)*; ours counts records outside
  categories 14 / 15, the same for one target with one result.

## Motion name bases, `sdep`, event-reserved silence, the sound start cap, one-at-a-time loops (2026-10-25)

- Ops 0x8c / 0xa4 / 0xa5 (FUN_1005e740 / 760 / 750) write actor1's current idle / run / walk names and, with an
  entity, its copies and bases (FUN_1005e6b0..6f0: +0x1a4 / +0x1a8 / +0x1ac / +0x190, +0x1b4 / +0x19c, +0x1b0 /
  +0x198); FUN_1008a1a0 (model creation FUN_1008f740, status changes, the sit / chair machine) rebuilds the current
  names from the bases and FUN_1008a2f0 pushes them into the actor, so an op-set idle survives a new model and a
  dismount; the battle name (0x79) has no copy and starts over. Scheduler op 0xab (case 0x1005c18f, FUN_1005e720):
  entity +0x130 bit 4 = @8 & 1; while set each model creation resets the bases first (FUN_1008a160). Ours:
  Entity::motion_bases / reset_bases (World::my_motion_bases for us), Actor::rebase / fresh at a model attach and a
  ride's end. Not done (done since: "MonStat idles"): the idle variants +0x1a8 / +0x1ac (`dft` / `df1` alternation, FUN_1008da00): FUN_1008a1a0
  picks them (walk `ark`, run `hsr`) only when FUN_10087dc0 = 2, the two bits of +0x124 13..14 that a non-monster
  0x00E sets from u8 @0x2a bits 0..1 (asm 0x1009be5d; LSB's Flags3.MonStat, which LSB never sets); FUN_1008da00 then
  swaps an idle NPC between them every 600..1199 ticks at random. Never reached on LSB.
- `sdep` (FUN_1008c6c0, a new status 2 / 3, model kinds not 3..5): entity +0x12f bit 0 (0x00D / 0x00E u8 @0x28 bit
  3, LSB: a monster with HP in its death animation) or +0x12c bit 22 (u8 @0x28 bit 0, a trust) -> `sdep` through
  vtable +0x298 (motion files, model files, DAT 0: DAT 0's runs file 3417 `main`, the trusts' file 3722), its
  motions the actor's (ours: on_scheduler, and die() plays no `ded`); else the death pick's table. Marks::death_flag.
- The hide skip (asm 0x1005b760..0x1005b78e): a scheduler sound op's actor with entity +0x138 bit 31 and a hidden model
  (+0xb2 bit 1) plays nothing. +0x138 bit 31 is event op 0xac sub 2 (set) / sub 3 (clear, then c2s 0x016 for the
  entity through FUN_100aec70, which yields only when no packet slot is free): Entity::ev_reserved,
  Actors::sound_muted.
- FUN_10036460's start cap (cur 20; 2019 12): at most 20 distinct SeSep resources start voices per manager pass
  (FUN_10036230, once a 2-tick retail frame, the list cleared at its end); once full every start waits, repeats too.
  Ours had 20 se ids a frame of ours with repeats free: now Sound::res and Effects::start_window.
- FUN_10038330: se 2239 / 2063 (looping zone emitters, 44 files) start only while the shared flag DAT_104638f4 is
  clear, and take it; a voice of either stopping or its sound going clears it (FUN_10036b90 / FUN_10036af0). Ours:
  Effects::solo, voice_ended at every stop. Tests start_cap_per_pass, one_at_a_time.

From the research notes:
- The interpreter FUN_10057fb0: jump table 0x1005dc1c, index op - 2; op record `u8 op, u8 len/4, u16, i16 wait @4,
  i16 dur @6, operands @8..`; ticks = dur x task speed (FUN_1005e590). Sub-tasks are children of the scheduler task
  (task +0x10 = parent, FUN_100747d0) and die with it (FUN_10074ad0 -> FUN_10074890 kills the child list +0x24 /
  +0x28).
- Name tables: op 0x79 battle (actor +0x7d4, FUN_1005e770; no entity copy) DAT_1032b804 `btl 1tl 2tl 3tl`; 0x8c idle
  (actor +0x7c8) DAT_1032b814 `idl 1dl 2dl 3dl`; 0xa4 run (+0x7d0) DAT_1032b824 `run 1un 2un 3un`; 0xa5 walk (+0x7cc)
  DAT_1032b834 `wlk 1lk 2lk 3lk`. The entity copies are written only with an entity (FUN_1005e2e0).
- Bases (FUN_1008a160): +0x190 idle `idl`, +0x194 `si1` (sitting), +0x198 walk `wlk`, +0x19c run `run`, +0x1a0 `ci1`
  (chair); current: +0x1a4 idle, +0x1a8 / +0x1ac the idle variants, +0x1b0 walk, +0x1b4 run. FUN_1008a1a0: idle =
  status 0x2f ? +0x194 : +0x190 (chair statuses: +0x1a0 or +0x194).
- FUN_1008da00 runs every frame from FUN_1008e9a0 (and the event idle ops 0x6b / 0x5e, FUN_100b7070 / FUN_100b71e0)
  for a non-PC (id & 0xff000000 != 0), status 0, kind not 3..5, not bound, +0x120 bit 13 clear, outside the special
  NPC ids: the idle timer +0x1ba runs down *(inferred: by frame ticks)*, re-armed to rand() % 600 + 600; then actor
  +0x7c8 = +0x1a4 every frame, so without the entity copy an op-0x8c idle would last one frame on an idle monster.
  FUN_1008d980 (entity init, bind / unbind FUN_100bd1a0, FUN_1008cd20, FUN_100983f0): +0x1a4 = +0x1a8, the timer
  re-armed. Event unbind (FUN_100ae3f0, FUN_100bd5f0): +0x1a4 = +0x1a8 and actor +0x7c8 = +0x1a8, so an op-0x8c idle
  comes back after an event idle. Op 0xab: 4 uses (models 2451 / 2452 `ded0` / `ded1`).
- Data: 0x79 605 ops / 204 files, 0x8c 615 / 210, 0xa4 401 / 150, 0xa5 403 / 151, mostly NPC model files (`ids0..2`,
  `ini1..3`, `init`: multi-form monsters, e.g. 1561, 1563, 2454).
- `sdep`'s bits come from the 0x00E handler (asm 0x1009a891..0x1009a8af, 0x1009a795..0x1009a7c1); LSB sets u8 @0x28
  |= 0x45 for every trust and 0x08 for a mob with HP > 0 in its death animation. DAT 0 `sdep` = op 0x19 0x269 (file
  3417 `main`: ops 0x59 / 0x07 / 0x2e 108, generators `ln00` `ds00` `gp00`, SeSep `7089`, the colour to alpha 0 over
  55 at t77: the dematerialise; no motion, so a trust keeps its pose). Trust model files 99907.. carry `sdep` = op
  0x19 0x39a (file 3722); model files 1308..1315 op 0x57 `dead`; 1316..1330 / 2091..2098 op 0x19 0x260..0x275.
- The hide skip covers sound ops 0x0a / 0x0b / 0x53 / 0x4a / 0xb3 (path 0x1005b61c..0x1005b7ef; 0xb3 = 0x0a gated
  by config 1, /bellsw, case 0x1005b601), after the SeSep is resolved; the tests are FUN_1005e700 (+0x138 bit 31) and
  FUN_1005e2f0 (+0xb2 bit 1). Event op 0xac (FUN_100bb180, dispatch 0x100bc960[0xac]) is the only writer of +0x138
  bit 31; sub 2 is 6 bytes, the actor named @2 (sub 2 at 1,377 sites, sub 3 at 53). Other readers: FUN_1008e4d0 (a
  hidden entity with +0x120 bit 18 and the bit clear is not drawn: +0x120 bit 23), FUN_1008ee30 (unbind: the
  position restored from +0xd4 when set).
- The start cap: 2019 FUN_10035640 refused at count > 11; cur FUN_10036460 at DAT_1046390c > 19, checked before the
  repeat scan. The list fills from FUN_10036f50 (every SeSep voice start: scheduler sounds through FUN_100370d0 ->
  FUN_100363b0, generator sounds, footsteps FUN_10036fa0) and is cleared at the end of FUN_10036230, which
  FUN_10011a00 runs once a frame *(inferred: FUN_10011a00, called from the main loop at 0x10001b74, is the frame)*. A
  refused start leaves the handle 0 and FUN_100364e0 calls FUN_100363b0 again each pass (the grace back to 3) while
  in range; a start refused for busy voices (-1) deletes the sound.
- One at a time (FUN_10038330 [2019 FUN_10037510]): below the busy limit (DAT_10456a94, or 20 when FUN_10087060()
  and DAT_10463924), se 0x8bf / 0x80f take the flag or are refused (handle 0, retried each pass). The flag clears at
  a voice stop of either (FUN_10036b90 from FUN_10036420: voice over, out of range, persistent re-trigger), at the
  sound's destruction (FUN_10036af0) and at init. Both SeSeps loop (@0xc bit 31: 2063 0x8000004c, 2239 0x80000110).
  2239 is in files 277 / 278 (zones 177 / 178); 2063 in zone scenes 109, 110, 114, 202, 208, 214, 217, 224, 230,
  238, 239, 244, 246, 249, 255, 257, 258, 261, 262, 266, 268, 269, 270, 278, 279, 280, 284, 287, 292, 304, 306, 308,
  339, 351, 527, 643 and 2639, 52613, 52614, 52742, 57021, 57022, 83931. The next one in range starts the pass after
  it stops (a persistent one takes the flag again at its re-trigger if it comes first in the pass order).

## Zone ambient loop: crossfade at a change (2026-11-03)

Checked in Steven's unpacked FFXiMain.dll (sha256 8097dbf8..., 2026-11-03); notes in
`docs/re/notes/2026-11-03-modlog-gaps-batch3.md` §7.
- FUN_10036170 starts a new ambient resource without stopping the old one. The sound engine (FUN_1024a7c0 ->
  FUN_1024a1b0) fades every other playing flag-0x20 voice to level table[1] over 0x96 sound steps and keys it off,
  while the new voice ramps in over the same 150 steps (about 2.5 s). So a time of day, weather or indoor change
  crossfades.
- FUN_10036170(0) keys the voice off at once. It comes from the zone's SeSep release (FUN_10037ac0) at a zone
  change, and when a weather has no ambient: a hard cut, then the new zone's loop fades in.
- Ours: the old loop now fades out over 150 steps while the new one fades in (two voice handles take turns). A
  scene change or no loop still cuts at once. A loop still fading from a change moments before is cut when the next
  change comes (retail lets it finish).

## Event op 0x69 mask 0x10: the chat call sounds' level (2026-11-03)

- Retail (docs/re/notes/2026-11-03-modlog-gaps-batch5-build.md §4): op 0x69 with mask 0x10 sets DAT_10351710 to the
  level (1 if u8@1 is 0, else 0). FUN_100380f0, the chat `<call>` sound, plays at DAT_10351710 x 127; at 0 it starts
  silent and its task (and the pad rumble) ends the next tick. The sound init sets 1; nothing else resets it (not the
  event end, not a zone change). Op 0x6a ignores mask 0x10.
- Ours ignored mask 0x10 and played call sounds as interface sounds (at the mask 2 level). Now `Audio::event_volume`
  keeps the level for a 0x69 with mask 0x10 and the party call tags go through `Audio::play_call` at it (effects
  setting x call level, not the interface level). At 0 ours plays nothing. The received-tell sound (ours) stays an
  interface sound. event_ops.rs's 0x69 text names the channels as this build has them.
- Not done: the call task's one-at-a-time slot (120 ticks) and its rumble pulses.

## Sound levels: the resets at zone-in, the event end and a slider move (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch6.md item 18): one reset a zone, guarded by
  DAT_104804c3, which the zone / world init clears. Whichever comes first sets it:
  - the zone-in, once the player's model is loaded (FUN_1008abe0): the ambient loop to full at once, the world
    effects and the interface effects over 30 ticks;
  - an event end (FUN_100ae3f0), only while the flag is still clear, i.e. a zone-in cutscene: the ambient and the
    world effects over 30 ticks. The interface effects, the stream and the `<call>` mute are left alone.
  - So after the zone's reset, a normal event's end restores nothing an op 0x69 / 0x6a lowered. It stays until
    another op, a slider change or the next zone; scripts put their levels back.
  - A volume slider's apply (config 9 / 10, FUN_101aa650 -> FUN_10035e80 / FUN_10035ec0) puts every channel's event
    level back to 1.0 at once, so moving a slider during a cutscene undoes the script's mute.
- Ours: World::sound_reset is the flag. The zone-in path clears it, the settle step runs the zone reset, and
  event::finish runs the event-end reset only while it is clear. Our zone-in cutscene waits for the settle step
  (event::zone_ready), so the zone reset waits while an event is running or waiting: that event's end is the one
  that restores, as retail's zone-in cutscene does. An event that goes without finishing (no script for it) leaves
  the flag clear, and the zone reset then runs on the next frame. audio::reset_event_levels is called from
  apply_settings only when config 9 / 10 themselves changed (App::applied_volumes, the raw slider values, recorded at
  every apply and when the device opens); other settings and our mutes leave an event's levels alone.
- Inferred: that retail's zone-in cutscene ends before the player's model comes up (the note's reading of
  "whichever comes first").
