# UI framework

Menus and fonts from the DATs, window animation and groups, prompts, scroll bars, the mouse on windows.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Menus / UI (FFXiMain + DATs; title and HUD rendered offscreen and checked by eye)
- PC menu DATs: US 39541 lobby/title + 39542 in-game menus (JP 39533/39532; 55745/6, 56165/6 other
  languages; 78/79 and 1/2 are the PS2-era "lobbyps2" sets, renamed lobbyps2 -> lobbywin by FUN_10118090).
  Window frame styles ("window type") are files 14..21 (FUN_10159a70 loads 14 + style), each with a
  "win00" 0x31 library of 10 pieces and its newtex/hfr1/vfr1/corner. Names are global: a sprite's
  texture or a library may live in another loaded file (FUN_1011cd60 searches all).
- Chunk 0x31 = sprite library (format checked against all 41 libraries in 39542, ends inside padding):
  name[16], u8 ntex, ntex x name[16], u16 nsprites, per sprite u8 ncells + 61-byte cells:
  4 x (i16 x, i16 y) corners TL TR BL BR in sprite space; u16 w, h, u16 u, v (texture rect, pixels);
  u8 flip (bit0 U, bit1 V); 4 x RGBA corner colours (PS2 scale, 0x80 = 1.0); u8 blend on, then PS2
  alpha fields A, B, D of (A - B) * As + D (0 source, 1 frame, 2 zero; FUN_1011bc10 maps them to
  D3D blend states); texture name[16]. Draw (FUN_1011c590 -> FUN_1011b290): vertex = corner * scale +
  pos - 0.5, colour = cell colour * tint >> 7 per channel (FUN_1011c9c0, tint ARGB 0x80 = 1.0),
  ADDRESSU/V = WRAP. Colour bytes read as RGBA (buttons and windows come out blue; inferred, not traced).
- Chunk 0x30 = menu layout: name[16], u8 @0x10, u8 children @0x11, then elements from 0x20, each
  u16 size @0, i16 x @2, y @4, @6/@8 cursor offset, u16 w @0xa, h @0xc, i16 frame offset @0xe/@0x10,
  u8 anchor @0x13 (window); window counts @0x14 (refs) @0x15/@0x16 (string lengths), child id u16 @0x12,
  cursor links @0x15..0x1a, counts @0x1b/@0x1d/@0x1e; then refs {u16 state kind, u16 sprite index,
  library name[16]} and two strings. Kind 0 = normal sprite, 4 = disabled, 6 = cursor (anc) library.
- Menu registry: FFXiMain .data 0x10366460, 0x2c-byte entries {name[32], handler ptr, u32 flags, ...}
  (FUN_10158060); flag 0x100000 = scaled by (W/640, H/480).
- Placement (FUN_101160d0): pos = file x, y (scaled if flagged); anchor 1 adds W - 512, 2 adds H - 448,
  3 both. Layout space is 512x448 and is not scaled for HUD windows. Children: window pos + child pos.
  Frame rect = pos + (@0xe, @0x10), size w x h, drawn by FUN_1022a290 with the style library: piece 0
  background tiled 1:1 over w x h (9 alternate), edges 2/7 (24, 0 / h-5, w-48 x 5), 4/5 (0 / w-5, 24,
  5 x h-48), corners 1/3/6/8 24x24. Then the window sprite with its first cell skipped.
- UI area W x H = 0x105dc35c..0x105dc362 (x0, y0, x1, y1) = UI resolution DAT_104441b0 / DAT_10444178,
  falling back to the backbuffer size (FUN_10010080; a separate render target when they differ).
- Title (loby1win draw FUN_1023a9c0, loby2win draw FUN_10235810, init FUN_10235620): 1024x768 design
  stretched by (W/1024, H/768). Clear colour 0x808080 with no zone (FUN_10183ff0(0)). lobbywin sprite 0
  is the art (titlwin 1024x1024 texture; first cell is a newtex wash drawn 2x full screen at 0x40808080),
  sprite 1 the same laid out for 1280x720 (no caller found yet). Buttons = loby2win children 1..5, sprites 126/128/130/
  132/183 (Select, Create, Delete, Back, Config; on screen Config is above Back), selected tint
  0x80805020 and -1 px; disabled variants +1. Captions are baked into the sprites as keytophd glyph cells.
  Enable flags at object +0x20 + i * 4 (FUN_102333b0 on the character list): Select and Delete need a
  character, Create a free slot; Config and Back always on. The cursor still lands on disabled buttons;
  confirming one (Create excepted) plays the error sound "0004" and does nothing (FUN_10235ec0 case 5).
  Logos: table 0x1037bf00, sprites 141 157 159 172 173 174 175 177 178 179 180 at (768..960, 80 + 46 n),
  owned 0xff808080 else 0x50404040. Copyright year: digit sprites 145.. (',' 155, '-' 156) from design
  x 278, y 608, "- %d" after 2003. Version text at (W - 512 + 370, H - 448 + 364) (FUN_10159920 mode 3).
  lobyhelp: frame (0, H - 69) W x 26 (anchor 2, frame offset -256, 155), help text centred at +5.
  Cursor hand: anc_s sprites 0..5 at child pos + header @6/@8, frame every 3 ticks (FUN_10116c00).
- HUD (39542, unscaled): logwindo (16, 298) 366x134 anchor 2; partywin (384, 298) 112x134 anchor 3,
  rows = children at (3, 7 + 20 n); targetwi (384, 252) 112x44 anchor 3; menuwind (384, 48) 112x202
  anchor 1, items are windowps label sprites at (16, 6 + 16 n). Gauge FUN_101c1190: fill sprite at
  (+4, +1) scaled in x by the fraction with blending off, frame sprite at (x, y); HP = windowps 38/97,
  MP = 39/98. Party row (FUN_101f9560): HP gauge (+26, +7), MP gauge (+49, +17), HP number (+88, +1),
  MP number (+98, +10). Target (FUN_10149900): name (+5, +6), HP gauge (+28, +29).
- HUD text (FUN_101bf0c0 sprite arrays DAT_1061d8f0: [0] "font    fontshp", [1] windowps, [0xd] hpcol...):
  party names, numbers and the target name use the fontshp sprite font, glyph = byte - 0x20 (0x8c of
  them; 0x85 0xDA / 0x85 0xC8 -> sprites 95 / 96), each advancing its width - 1 (FUN_101bff20); numbers
  are drawn right-aligned from the last glyph (FUN_101c02c0). Names over 8 bytes = 7 + ellipsis sprite
  0x6c (FUN_101c08f0). HP number tint = hpcol sprite 3 (<25 %), 2 (<50), 1 (<75), else 0 (FUN_101f93e0).
  TP (FUN_101f9940, shown when option 0xae is set) right-aligned at row (+0x30, +10), 0x80606060, or
  0x802060d0 from 1000. Target name fitted into the window width - 13 (FUN_101c04c0).
- Not decoded yet: the main menu's arrow pages (children 13/14) and where Log Out lives in them; the
  chat log's line height and per-type colours. The client uses 16 px lines, white, /logout and /shutdown.

## Font (FFXiMain + menu DAT; text-shot renders checked by eye)
- Menu DAT per language (FUN_10250de0; first u32 of tables at FFXiMain file 0x60828 / 0x60280 / 0x600d0 /
  0x60438): ja 39532, en 39542, fr 55746, de 56166. It holds IMG "font    moji" (1024x2048 DXT3, 64 x 128
  cells of 16 px), shape chunks (0x31) "font    usgaiji" / "font    fontshp", and 16x16 "font    el*" icons.
- Font quality DAT_10444188 (FUN_10119400, table .rdata file 0xa198): 0 the DXT3 moji; 1 file 39543
  (1024x2048 PNG); 2 file 39544 (2048x4096 PNG, 32 px texels, still 16 px quads; falls back to 39543 on
  low video memory).
- Glyph index FUN_10119830: single byte -> byte - 0x20; lead bytes 0x81-0x9F, 0xE0-0xEF, 0xFA-0xFC
  (FUN_1011a3e0); pairs via FUN_10119620 (JIS rows packed: SJIS 0x8140 -> 96, 0x889F -> 1024, > 0x931F ->
  0xCB). 0x2115..0x2125 (SJIS 0xEF1F..0xEF2F) are usgaiji shapes: 8 elements, green/red auto-translate
  brackets, 6 badges.
- Advance FUN_1011a1f0: i8 table of 0x440 at FFXiMain file 0x42bb0 (MD5 592a3523505144cc5dd1314f41421fca),
  beyond it 14; gaiji advance = shape x extent. Pen += trunc(advance * scale + 0.5); French pulls index
  0x87 8 px left. Quad = whole 16x16 cell at (pen - 0.5, y - 0.5) (FUN_101188b0, FVF 0x144). '\n' = 16 px,
  wrapped line 15 px (FUN_10211860).
- Draw FUN_10118d60 / FUN_10118aa0, UI state FUN_10159ae0: stage 0 MODULATE2X (vertex 0x80808080 neutral),
  alpha test GREATER 0, glyphs additive SRCBLEND = DESTBLEND = ONE. The atlases hold coverage in RGB with a
  binary alpha mask: there is no outline or shadow. Gaiji use their PS2 blend.
- Chat colour codes 0x1E / 0x1F: MODLOG "Log lines: in-line colours and indents" (2019 FUN_10125fb0 is the mode
  colour, current FUN_10129c70); auto-translate 0xFD blocks. fontshp is the sprite font for numbers, party / target names and name plates.

## Window open / close animation (2026-10-23)

From the popup spec (scratchpad popupanim/SPEC.md; current [2019] addresses there).
- Registry at .data 0x103722d8 (0x2c-byte records from "menu    menuwind": name[32], handler, u32 flags @0x24,
  u8 @0x28, layer @0x29, i16 @0x2a; FUN_1015e950 copies flags to window +0x34). Flags 8 = no open / close
  animation (20 of 370 windows: inline, fep, macro palettes, loby1win / loby2win, ptcbgwin, dbnamese, ...), 0x20
  frameless, 0x100000 scaled. Unlisted windows (e.g. "menu    yesno") are 0 (inf).
- N = DAT_1036c190 = 25 ticks; config 0xa4 sets it 0 (no animation). Open (FUN_1015e530): frame part +0x26 = N; close
  (FUN_1015e6e0 -> FUN_101187f0): +0x10 = 0xe, +0x64 = N when it opened animated.
- While opening or closing only the frame draws (FUN_101177d0 at LAB_10117ac8): no window sprite, children, text or
  hand cursor. f = (N - c) / N (0 -> 1 opening, 1 -> 0 closing), linear in ticks.
- FUN_1011a250 (framed): the style frame at scale f^2 about its centre (x - (w >> 1)(s - 1), truncated), full colour;
  then an echo at 1.6 f, alpha blended, alpha ftol(96 - 128 f) clamped unsigned to 0x80 (opaque past f ~0.76: the
  last three 30 fps frames of an open). FUN_1011a150 (frameless): the window sprite likewise, echo alpha 128 - 128 f.
- Keys still act during the open (FUN_10118260 tests only the closing state). No sound from the window system.
- Ours: game_ui.rs menu_registry, win_gate / zoom_frame / end_frame; the named-window helpers (window, window_alpha,
  window_off, menu_sel, lobby_window and so yes / no and OK prompts) return None while opening. Since done: frameless windows
  (bare_window through zoom_sprite; dbnamese has flag 8, no animation), the press pulse ("The generic press on every
  window"), in-game prompts as their real windows (comyn / merityn).

## In-game yes / no prompt: comyn (2026-10-23)

From the yes / no spec (scratchpad yesno/SPEC.md). Correction to the 2026-10-22 popup notes: the prompt is
"menu    comyn" (FUN_10210e30 on DAT_10664520), not "menu    yesno" (that string is not in the current FFXiMain;
39542's yesno layout is dead data). FUN_10210f10 only swaps the callback / texts of a prompt already up.
- Log out (FUN_101609f0), Shut down (FUN_10160960), the Mog House door (LAB_101d6040) and conf6win's key reset all
  open it. Frame 252 x 88 at layout (130, 208), window sprite windowps 336 from cell 1; Yes child 1 (windowps 68) at
  (+58, +66), No child 2 (windowps 69) at (+154, +66), 88 x 16; selected child at (-1, -1) tint 0x80805020 with the
  anc_s hand.
- Registry flag 0x1000: stacked on the log (FUN_1015f790): frame top = log top - 88 - 2, at least 16. The log holds
  its lines while a 0x1000 window is up (FUN_101626e0).
- Text inside: (x0 + 4, y0 + 4), wrapped to w - 8, 16 px lines, 0x80808080 (FUN_10211050). Callers pass no help-bar
  text; the help bar shows comyn's (empty) item text while it has the focus.
- Default No (FUN_10118e90(2)); only Left / Right move (its links); Enter answers (SE 0002), a move plays 0001,
  Escape is No. The main menu stays open under it, unfocused: highlight kept (socialme lacks flag 0x80000), no hand.
- Not done: conf6win's key-reset prompt still draws 39542's yesno (configui2.rs).

## Window groups, region stacking and the raise prompt (2026-10-24)

- Menu registry (30261006_0: 0x103722d8, 0x2c-byte rows): name, handler, u32 flags @0x24, u8 state @0x28, u8 layer
  @0x29 (draw order), u16 group @0x2a. Flags 0x1000 / 0x2000 / 0x4000 / 0x10000000 put a window in region 0 (on the
  chat log), 1 (on the party window), 2 (on the target window), 3 (query); masks 0x1037629c. 0x20000 marks the
  main-window class.
- FUN_1015fa00 suspends a lower window whose group bits an open higher one holds: its close animation plays, then
  its open when the bits are free. Groups: scresult 0x1c, scoption 0x81, inspect 0x10, mapframe 0x5e, gaugewin 0x10,
  playermo 0x04, targetwi 0x02, buff 0x40. So the search results hide gaugewin and the action menu, not the status
  icons (they draw under it, layer 0 against 2); the map hides the icons.
- Region 2 (only subwindo, the MP Cost box): on the target window when it is up, else on the party window; regions
  restack 0..4 every frame. subwindo's text is fontshp throughout, labels too; MP Cost and Next on one line each.
- FUN_101626e0 holds the log (no decay, Escape does not shrink it) while a flag-0x1000 window is open
  (FUN_1015ecc0(0x1000)): the raise prompt, comyn, the event choice, shops and lists. When the held log changes
  height with the pointer on such a window, the pointer moves with it (asm 0x10162a52); ours shifts the drawn
  software cursor (no warps on Wayland). Stacked windows sit on the log's bottom (h - 16) while it shows no lines
  (FUN_1015f790).
- resynus (FUN_102110c0, FUN_10125360): the hover moves the cursor only when the child under the pointer changes
  (SE 0001); the release confirms it (FUN_1015de50, SE 0002); Up = Accept, Down = Decline, no wrap; Escape is
  refused (+0x39 = 0: SE 0004) and does not reach the log or the target.
- Status icons: the focus box is the window's cursor, anc_equi at 0.74 over the icon (FUN_10227970); placed on the
  icon as in the user's retail shot. Escape leaves the focus (seen in retail).
- Arrow keys go to the camera only while no window holds them (`world_window_open`, palettes, the log focus, the
  K.O. window and the raise prompt, the event choice and input).
- F12 lines: the windows holding the keys, log focus, lock, party cursor and the held DIK codes (for the intermittent
  stuck-input reports).

From the research notes:
- resynus: registry 0x10374bec (handler DAT_10664524, flags 0x00011002); names by language at 0x1038a8d0 (resyn,
  resynus, resynde, resynfr). The generic yes / no class (FUN_10210da0, vtable 0x1033bc30) built with +0x38 = 0 (not
  cancellable; comyn gets 1). FUN_10096c90 mode 2 opens it with FUN_10210e30(LAB_10097370, &state[5], 0, 1, 0, 1, 0):
  the cursor on Accept *(inf: the default child)*, +0x39 = +0x38 = 0, +0x40 = 0, +0x86 (the confirm sound) = 1, and
  the log focus reset (DAT_1057876c +0x68 = 0). The callback sets state[5] = 1, state[6] = !yes, sent as c2s 0x01A
  0x0D's parameter.
- resynus layout: (16, 240) anchor 2, frame offset (0, -8), 112 x 64; strings: title 101, children 407 / 408; Accept
  (21, 22) and Decline (21, 38), both 88 x 15, 1 px apart. Escape (message 6, also the right release): the generic SE
  0003 (+0x84; it does not close: registry flags & 2), then the class's SE 0004 (+0x39 == 0) *(inf: whether 0003 is
  heard too depends on the voice stealing)*.
- The pointer follow (FUN_101626e0, asm 0x10162a26..0x10162ab7, right after FUN_1011a5a0 resizes the log): when new_h
  != old_h, the keep is set and the active window (UI manager +0x54) has flag 0x1000 with the pointer inside
  (FUN_10118c10), the pointer's y += old_h - new_h through FUN_10124700 (SetCursorPos too with the hardware cursor,
  config 0x21 != 0). The region pass runs before the log update, so the window follows a frame later: a 2 px (rarely 8
  px) one-frame mismatch; the first line after an empty log moves the prompt 10 px but the pointer 2 px (retail leaves
  that).
- Region pass (FUN_1015fa00, game state 0x60, regions 0..4 in order): FUN_1015f8f0 reads the holder's rect (top y0
  while shown, else y1) and re-places the masked windows only when it changed, and every frame the holder has no
  window. Holders (UI manager +0x8c + 4i): 0 logwindo (logwin2 through FUN_1015f980 unless config 0xb4 == 2), 1
  partywin, 2 targetwi, 3 query, 4 logwin2. FUN_1015f790 fails when the holder has no window, when the window is the
  holder's, or when rem4line (DAT_105781cc) +0x48 is set and FUN_10087070(0) holds; it floors y at win+0xbe when
  +0xbe != +0xc2 (both 0 by default) and at 16, moves the window by FUN_10119110 without easing, and sets +0x88 = (x -
  8, y) *(inf: the hand)*. FUN_1015e530 places a window once at open (0x4000: region 2, failing that region 1);
  FUN_1015f760 clears a region's stored top (layout swaps; region 2 from the target window's open FUN_10150870). The
  target window's update FUN_10150090 closes it without a target, so region 2 then fails every frame.
- subwindo: object DAT_10578474 (FUN_1014f840, vtable 0x10334eb8, draw FUN_1014f960); registry flags 0x00004001 group
  0x80 (the only 0x4000 window); targetwi 0x02002401 group 2; partywin 0x83; the magic / ability / emote / mount lists
  0x20001002 group 0xc. Layout (384, 208) anchor 3, 112 x 42, framesus 4 (only the background cell: the frame is the
  window style); targetwi (384, 252) 112 x 44; ptw0 (384, 398) 112 x 34. Solo in 448-unit space: targetwi's top 352
  and subwindo 308..350 with a target, subwindo at 354 without.
- For magic the opener sets +0x20 = 0, +0x24 = 0, mode +0x28 = 1, +0x2c = 1000; per row +0x20 = FUN_10101d00(spell MP,
  spell type +2, spell +0x44, own statuses DAT_10485a30), +0x24 = (recast + 0x3b) / 0x3c whole seconds, drawn
  "%d:%02d" (from 3600 s "%d:%02d:%02d"). Not modelled: FUN_10101d00 / FUN_10101f00 adjust the cost by our statuses
  (0x2f / 0xe5 -> 0; 0x179, 0x166 / 0x191, 0x167 / 0x192, 0x168, 0x169, 0x16e, 0x16f, 0x247 scale it by 50 / 90 / 120
  / 150 / 200 % through FUN_10102030 by the spell type (1, 2, 0x63) and +0x44 bits 0 / 1) *(inf: the SCH arts,
  Manafont, Manawell, Penury, Parsimony family)*; ours shows the record's MP. Mode 3 is group 0xb 0xbd "TP Cost"; mode
  6 puts the pet's gauge at (x + 0x1c, y + 0x11) and name at (x + 5, y + 3) above MP Cost (y + 0x1a).

## Window group walk (2026-10-24)

More at the end of this entry.
- The window list (0x10621838) is in raise order: the head is the bottom, the tail the window created or raised
  last; layer only decides draw order (every layer >= 5 row has group 0). FUN_1015fa00 walks it from the tail
  (0x1015fe10..0x1015fe9c) with mask 0: a visible window sharing a bit with the mask is suspended
  (FUN_1015e6e0(w, 1, 1, 0, 1)) and adds none of its bits, even the free ones; any other visible window adds its
  group; a hidden one that is resumable and wanted is resumed (FUN_1015e530) and adds its group. No flag exempts a
  window; group 0 never takes part (the party window is "menu    partywin", group 0).
- A suspension is a hide, not a close: the close zoom plays, the handler, cursor, contents and list place stay. The
  walk itself brings it back once nothing above holds its bits: the open zoom, no raise.
- Deferred reopens (FUN_1015e350 with defer, registry flag 0x400: gaugewin, targetwi, playermo, mp_pmode): an
  existing hidden window whose bits are taken goes under every window sharing a bit (the requeue loop
  0x1015fb35..0x1015fbb6) and waits; a new one goes on top.
- Consequences read from the code: abiselec (0x04) suspends playermo; the magic / ability / emote / mount lists
  (0x0c) suspend playermo, money, magselec, abiselec, iteminfo, chatctrl; subwindo (0x80) hides the 0x81 menus below
  it; loot, persona, trade, shop, inspect hide gaugewin; iuse (0x81) replaces itmsort2 (0x01).
- Ours (GameUi::want / run_walk): every window that passes the gate, and the ones drawn outside it (playermo, the
  target window, the main menu, the status icons), says it is open each frame; its stamp is the frame it opened
  (a new top), targetwi's under the windows holding its bits *(inf: gaugewin and playermo taken as new)*. At the
  end of the frame the walk runs over them newest first and a suspended window is not drawn next frame. Not
  modelled: raise tickets (a window re-raised while open), handler hides with their flags.
- Live (Lnxcsfix): the main menu's Abilities page and the action menu's ability types show alone, as before (our
  code closes their parents too); the item list's Use / Drop window takes the Options window's place.

From the research notes:
- The list: head at manager +0, tail +4; a node is next +0, prev +4, data +0x10, a "free" byte +0x14 (FUN_10126520 /
  FUN_10126550 iterate, skipping free nodes; FUN_1015ee00 / FUN_1015ee20 also stop at a dying window).
- Window fields (ctor FUN_101172c0: +0x73 = 1, the rest 0): +0x10 state (0xe hidden: closing or suspended; 0 after a
  show); +0x34 / +0x38 / +0x60 the registry flags @0x24 / group @0x2a / layer @0x29 (FUN_1015e950); +0x64 / +0x66 the
  close countdown / its delay; +0x68 animates (0 with flag 0x8); +0x6e closing (a real close); +0x70 dying (destroyed at
  the next pass); +0x71 raise ticket (1-based, this frame); +0x72 holds its group while hidden; +0x73 resumable by the
  walk; +0x75 wanted (show once its group is free); +0x76 requeue request.
- Insertion (FUN_1015db10): layer >= 5 at the tail; layer < 5 after the topmost layer < 5 window, so above every layer <
  5 one and under the layer >= 5 ones. Every registry row with layer >= 5 has group 0 (all 370 rows checked), so layer
  never matters to the walk; it only decides who draws over whom.
- Raise tickets: every FUN_1015e350 show issues FUN_1015db80(w, 0), also for a window already visible, and 151 other
  sites re-raise (handlers raising themselves, e.g. after a child closes). The raise pass (0x1015fbb8..0x1015fc7e) moves
  tickets 1..n in order to the top of their class and focuses each (FUN_1015e850) unless registry flag 0x1 without
  +0x98; the counter goes back to 1. Focus each frame: FUN_1015e850(FUN_1015e7e0()), the first window from the tail that
  is not (flag 0x1 without +0x98), closing, dying or hidden. Draw (FUN_1015f6a0): layers 0..8, head to tail in each.
- FUN_1015fa00's passes in order: destroy dying windows except the focus (0x1015fade..0x1015fb33), the requeue loop, the
  raise pass, the focus, region stacking (0x1015fc94..0x1015fd9e), the focus flag to each handler (vtable +0x28), the
  walk.
- The walk also lets a hidden window with +0x72 = 1 add its group; hidden windows under the mask are left as they are (a
  closing one keeps closing, a deferred one keeps waiting). It reads only +0x38, +0x10, +0x6e, +0x72, +0x73, +0x75 (and
  +0x70). A partly overlapping window adds none of its bits: mapframe 0x5e under scresult 0x1c is suspended and does not
  hold 0x40, so buff stays up.
- Hide FUN_1015e6e0(w, a2, a3, a4, a5): stores the cursor child in the menu template (FUN_10118830 -> FUN_1011b360)
  *(inf: cursor memory)*; already hidden: only +0x75 = a5; else +0x73 = a3, +0x72 = a4, state 0xe with the close
  countdown DAT_1036c190 (25, or 0 with the window-animation config) when animated (a2 unused); without flag 0x1 and
  with a4 == 0 it gives back its +0x6f count from DAT_1057876c +0x6a *(inf: the input lock count)*; clears the manager's
  previous focus (+0x58) if w; +0x75 = a5; calls the window's +0x7c callback *(inf: an on-hide notice)*. The handler's
  close (vtable +8) is not called, so the object, cursor and contents stay at their list place. Argument sets: the walk
  (w,1,1,0,1); most handler hides (w,1,1,0,0), never brought back by the walk (FUN_1013f880 hides abiselec, abimenu,
  menuwind, playermo; FUN_1013f970 shows them); (w,1,0,1,0) at 0x1022429c / 0x102242c1 / 0x1022c85c / 0x1022c87c, hidden
  and still holding its group. Close FUN_1015e790: +0x6e = 1, then +0x70 at once when already hidden, else +0x72 = 0 and
  (w,a2,1,0,0).
- Show FUN_1015e530 (needs +0x6e == 0, a registry entry and state 0xe): FUN_10117ee0, state 0, the handler's vtable
  +0x14 *(inf: an on-show refresh; FUN_1015e350 calls the init +4 before it, the walk does not)*, the region restack for
  flags 0x1000 / 0x4000 / 0x2000 / 0x10000000, the open zoom (frame +0x26 = DAT_1036c190, +0x68 = 1; none with flag
  0x8); with flag 0x20000 it closes every flag-0x40000 window (mcr1pall, mcr2pall, mcr1long, mcr2long, cnttime;
  prvdungp, registry 0x00420002, is one of the closers).
- Deferred opens: FUN_1015e350(name, show, defer) with a visible window sharing a bit (FUN_1015ed10(group, w, 0)): an
  existing hidden window is reset, init (+4), +0x75 = +0x76 = 1, neither shown nor raised; a new one gets +0x75 and goes
  in at the top of its class, hidden. The requeue loop (0x1015fb35..0x1015fbb6) moves each window with +0x75 and +0x76
  before the first window from the head sharing a bit (under all its group-mates: FIFO), else to the tail, and clears
  +0x76. Callers: FUN_1015f3e0 mask bit 0x20 for the registry flag 0x400 windows (0x1015f578), playermo / mp_pmode
  (FUN_101585f0, FUN_10158db0), targetwi (FUN_101590c0, only while not visible).
- Flags: none exempts a window from the walk. FUN_1015e6e0 reads only 0x1; FUN_1015e530 0x8, the region bits and
  0x20000; 0x200000 is read only at creation (FUN_101190f0), 0x10000 only in FUN_10118870 (cursor start).
- Who suspends the HUD windows (rows sharing a bit): gaugewin 0x10: the 0x10 rows (inspect, trade, loot, persona, shop,
  auclist, mp_stat ...), every 0x1c row (fulllog, scresult, the merit pages, quest00, miss00, the Config pages ...),
  0x5c chocobor / racecard, 0x5e mapframe / cnqframe, 0x91 mcresed. playermo / mp_pmode / money 0x04: the 0x04 rows
  (abiselec, itemctrl, the moogle, storage and shop menus, mp_abisc ...), the 0x0c lists, 0x1c, 0x5c, 0x5e. targetwi
  0x02: ut_point, moneyctr 0x0a, 0x5e, searchjo 0x83. buff 0x40: 0x5c, 0x5e, prvdungp 0xc1. subwindo 0x80: every 0x81
  window, searchjo, macro 0x89, mcresed, prvdungp. iteminfo / chatctrl 0x08: each other, magselec, moneyctr, 0x0c, 0x1c,
  0x5c, 0x5e, macro. titlewin / titlehan 0x20: each other only. The party window "menu    partywin" is group 0 (layer 3,
  flags 0x83; opened by FUN_1024c550, closed by FUN_1024c6a0); ptw0 and the others are its layouts (FUN_1011a8f0).
- Read from the code, not seen *(inf: the bits look like screen areas)*: subwindo opened by a list over the main-menu
  chain hides menuwind / mgcmenu / abimenu below it; money and playermo hide each other; a fresh playermo (new,
  deferred) comes up over a visible shopmain / abiselec and suspends it.

## List scroll bars (2026-10-24)

Per-window detail at the end of this entry.
- A window has a bar when its handler calls FUN_10118530 (11 sites): the generic row list (base vtable 0x1033a730,
  open FUN_101f68b0: scresult, inventor, bank, shop, cmbhlst, maplist, scanlist, the social, merit and auction lists),
  the paged list (base 0x1033bf78, open FUN_10221ef0: magic, ability, emote, mount, key items, quests, missions,
  guides) and own handlers (query, fulllog, cfilter / fxfilter, k1assign / k2assign, textcol1, faqmain / faqsub,
  hnhead). No bar: loot, delivery, the moogle storage menus, conf11s, arealist, chswin, logwindo, itmsortw / itmsort2
  / itmstora / iuse / shopmain.
- Every bar is the same (FUN_10234680, drawn by the window draw at 0x10117e97 after the contents and the hand, focused
  or not, while window +0x69 / +0x74 are set and visible < total): `menu    scroll` 0 top cap (x, y) 8 x 4, 3 thumb
  (x + 1, y + 4 + off) 6 x len, 1 track (x, y + 4) 8 x (h - 8), 2 bottom cap (x, y + h - 4) 8 x 4, colour 0x80808080;
  len = ((h - 9) visible + total) / total, off = (h - 8 - len) top / (total - visible), integer.
- Rect: x1 - 8, y0, the frame height at open; a later move or resize (FUN_1011a5a0, asm 0x1011a6d9 SUB 6) puts it at
  the new x1 - 6 (inventor, moved at every open; the shop, resized; cmbhlst when placed; fulllog); region stacking
  (FUN_1015f790) back at x1 - 8 on the stacked frame (magic, ability, emote, mount, query, maplist).
- Ours: screens::push_scroll_bar / GameUi::scroll_bar on the item lists (inventor x1 - 6, bank x1 - 8), the magic /
  ability / emote / mount lists (12 rows), the shop (10), the event choice (3), the full log (bottom-anchored top),
  maplist (5), scanlist (10), the synthesis history (11) and scresult (15).
- The mouse on a bar (focused window only): caps 0x16 / 0x17 one line, the track 0x18 / 0x19 a page, the thumb drags
  (0x1b, top = start + dy total / (h - 8)); the wheel sends 0x16 / 0x17 to the focused window. Not done in ours.
- Left: the config list pages (cfilter / fxfilter / k1assign / k2assign 14 rows, textcol1 11, which also scrolls in
  retail: its category 0 has 13 rows, ours stops at 11), the key item / quest / mission lists.
- Live (Lnxcsfix, 25 items): the item list's thumb at the top, at the bottom on the last row; the magic list's bar.

From the research notes:
- The bar object (window +0x88, 0x2c bytes): +0 x, +4 y, +8 h, +0xc visible, +0x10 total, +0x14 top (the drag writes
  it), +0x18 colour 0x80808080, +0x1c 0 *(inf: a blend word)*, +0x20 / +0x24 scale 1.0, +0x28 the mouse hit code 0..5,
  +0x29 dragging. FUN_10118530(window, total, visible) allocates it and calls FUN_10234630(x1 - 8, y0, height,
  visible, total); visible -1 = window +0x58 (the layout's cursor children). Freed by FUN_10117460. Window defaults
  +0x69 = +0x74 = 1 (FUN_101172c0). A window of type 0xe returns before the hand and the bar.
- Draw FUN_101177d0 at 0x10117e97; FUN_10234680 draws at (x - (sx - 1) c, y - (sy - 1) h / 2). The sheet
  FUN_10220cf0(3, k) (DAT_10666e88[3]) = "menu    scroll" (texture "menu    hnf999"): cells 0 / 2 8 x 4, colour (128,
  128, 128, 192); 1 8 x 64, alpha 49 (a faint track); 3 4 x 64 (cell x 2..6), colour (128, 65, 65, 145): a red-tinted
  thumb. The stacking that puts the bar back at x1 - 8 is FUN_1015f790 (registry flag 0x1000 on the log, 0x2000 /
  0x4000 on the party / target windows; from FUN_1015e530 / FUN_1015f760 / FUN_1015fa00).
- Row lists (FUN_101f6700 sets the rows; FUN_101f69d0 copies total and top every frame; visible fixed at open), bar
  (x, y, h): scresult 15 (374, 48, 248); inventor 10, moved by its +0x44 FUN_101f1fe0 to x 16 / 200 / 314 for provider
  modes 0 / 1 / 2, so the bar at x + 176 (192 / 376 / 490: 2 px past the frame's right edge, as coded; to check
  against retail footage); bank 10 (190, 48, 190); shop 10, resized every frame (FUN_10210880): x 284, 389 with the
  requirement column; cmbhlst 11 (x1 - 6 when placed: 376 at x 200); bluinven 10 and mp_invnt 11 ((488, 48, 190), or
  x1 - 6 when placed); bluequip 10 (304, 48, 190); maplist / roomlist 5 (374, the stacked y0, 88); scanlist 10 (120,
  48, 248); auclist / auchisto and link5 / link12 10 (374, 48 or 106, 190); msglist, friend, blklist, levelsyn and
  ranking 15 (374, 48, 248); meritcat / merit2ca 11 and jbpcat / fp_cat / fp_cat2 10 (374, 48, 190); worldsel 14
  (lobby; moved after open: x1 - 6).
- Paged lists (ctor FUN_102217c0): +0x30 cursor, +0x38 top, +0x3c max top, +0x40 total, +0x48 visible, +0x54 first
  child, +0x58 step, +0x5c flags (bit 0 Left / Right do not page, 1 disabled, 2 clamp instead of wrap, 3 silent),
  +0x5e bar shown. Setup FUN_10221900 -> FUN_10221920 (visible, total, top 0); FUN_10221a80(total, paged): in paged
  mode (the key item description view FUN_1022a360) visible = total - pages; FUN_10221e50 on every cursor change
  writes top and total while +0x5e is set, else top 0 and total 1 (hidden); FUN_10221c50 / c60 clear / set +0x5e;
  FUN_10221c30 / c70 clear / set window +0x69 / +0x6a around sub-windows (key items, quests, missions, guides; never
  magic, ability, emote or mount). Visible: magic / ability / emote / mount 12 ((190, the stacked y0, 200); magic in
  German / French is widened to 0xc6, its bar at 208); buff 36 (never shows); evitem 8, quest00 5 (8 in its
  sub-views), quest01 / miss00 / guide00 / guide01 / evitem01 8, all at (374, 48, 248).
- Own handlers: query (open FUN_1014de10; visible 3 from the layout, total = the options, top +0x32; (374, the stacked
  y0, 88); German / French resize it -> x1 - 6); gmtell (the same class, its handler ignores 0x16..0x1b); fulllog
  (open FUN_101376a0; visible trunc((H - 448) / 16) + 23; update FUN_10137840: h = H - 64, top = total - scrolled -
  visible, inferred for the main tab; (16 + w - 6, 48, H - 64)); cfilter / fxfilter 14 (open FUN_10197b80) and
  k1assign / k2assign 14 (total 30, or 28 / 29) at (374, 48, 248); textcol1 11 (374, 106, 206); faqsub / faqmain in
  percent (total 100, visible = 100 view / content); hnhead (lobby) 3 of 64, fixed at (screen w - 16, 64, 170), drawn
  by FUN_1023ef80 itself. An unregistered paged list DAT_106671c0 (vtable 0x1033c328, visible 14, FUN_10228c10)
  exists; its code at 0x10228940 was not followed.

## Closing the window in the world (2026-10-24)

- Retail takes Close off its window menu (RemoveMenu(SC_CLOSE), all.c 16267; WM_CLOSE / WM_DESTROY both
  PostQuitMessage at 0x100168f7), so the window cannot be closed while playing. Ours (the user's choice): a close in
  the world runs "/shutdown on" and the client exits when the server ends the session; at once outside the world or
  with the link quiet for 10 s; a second close exits when no logout could start (engaged, K.O.). Live: closed by the
  user, logout 1 s later (LSB leavegame.lua: GMs and the Mog House log out at once, others count 30 s).

## List scroll bars: the mouse and the wheel (2026-10-24)

client/scrollbar.rs (retail detail at the end of this entry): the focused lists register their
bar each frame (GameUi::bar_site, whether it shows or not); the next frame's HUD runs FUN_102347f0's zones (1 / 2
caps, 4 / 5 the track, 3 the thumb), the press and the key repeat (16 ticks, then every 2; FUN_10234930) as 0x16 /
0x17 / 0x18 / 0x19, the thumb's drag top = trunc(start + dy x total / (h - 8)) as 0x1b (FUN_10234a20), and each wheel
notch as 0x16 / 0x17 to the focused list (FUN_10125360; else the wheel zooms the camera, the user's FOV choice). While
the bar holds the mouse the windows see no press and no pointer.
- Messages per list: the row lists (inventory, the equip pick, both storage sides, the read-only container, shop,
  Change Map, Wide Scan, search results; FUN_101f6c70): a row moves the top under the hand, a page as Left / Right,
  0x1b the top. The paged lists (magic, ability, emote, mount; FUN_10222150): rows move top and cursor together,
  0x18 back by min(top, 12) (cursor 0 at the top), 0x19 the cursor a whole page (the top with it, clamped). query
  (FUN_1014e410): rows the selection (clamped, as the keys), pages 3 keeping the screen row, 0x1b the top with the
  selection shifted. The Config lists (cfilter, fxfilter, k1assign, k2assign, textcol1): rows move top and hand
  against each other (the selection stays), 0x1b silent. The full log: its handler is not traced *(inf: the
  scroll-only Up / Down, Left / Right pages, 0x1b the bottom-anchored top)*.
- Script step `act:wheel:N`. Live (Lnxcsfix, Items, 23 rows): wheel -3 scrolled 3 with the hand on its row; the
  bottom cap 1 row, the track a page and at the end the hand to the last row, the thumb dragged to the end with the
  hand kept. Unit tests scrollbar::{row_list, paged_list, hit_zones}.
- Not done: the post / delivery / trade / synthesis lists (post.rs draw_rows) and the synthesis history.

From the research notes:
- Only the focus window (manager +0x54) takes the mouse: FUN_1015f6a0 runs FUN_10234930 for it and FUN_10125360
  hit-tests FUN_10160c90(). FUN_102347f0 (needs total != 0; inside x..x + 8, y..y + h): 1 my <= y + 4, 2 my >= y + h -
  4, 4 above the thumb, 5 below it, 3 the thumb. A press on a bar with total > visible is consumed (+0x86 = 1); on the
  thumb it starts a drag (state 3). FUN_10234930 runs only while visible <= total; key modes 0 press or repeat, 1
  press edge, 5 release; messages through FUN_1015dd00. The drag clamps to 0..total - visible and sends 0x1b only when
  the top changes. The wheel (asm 0x10125dad..0x10125dcd) sends its message whether or not the window has a bar.
- Row lists (FUN_101f6c70; scresult, auclist, auchisto, link12 and levelsyn wrap it in FUN_1020a580; jbpcat has its
  update copy FUN_1014a930): 0x16 / 0x17 top -/+ 1 (0001 when it moved); 0x18 / 0x19 top -/+ visible, at the ends
  the hand jumps to row 1 / the last (0001 if anything moved); 0x1b top = the bar's top (0001); the tail clamps the
  hand to the count. Left / Right reach the page branches only with +0x47 set or the 0xa8 modifier.
- Paged lists (FUN_10222150, tables 0x10222410 / 0x10222450): 3 / 4 with step < 2 and flag bit 0 clear resend
  themselves as 0x19 / 0x18; 0x18 back by min(top, visible) (FUN_10221d60); 0x19 forward by visible (FUN_10221da0);
  0x1b cursor += bar top - top; 0001 whenever the cursor changed (unless flag bit 3).
- query (FUN_1014e410): the view follows the selection (sel - top <= 2); pages via FUN_1014e0f0(.., 1). The Config
  lists (FUN_10197be0 cfilter / fxfilter, FUN_1019c9b0 k1assign / k2assign, FUN_10198800 textcol1): 0x1b moves the
  hand by the difference, clamped to 1..visible. faqmain / faqsub (FUN_1021a240) scroll by pixels (0x19 / 0x1b seen:
  FUN_102180b0 / FUN_10218110). hnhead takes 0x16 / 0x17 / 0x1b in its handler.

## List scroll bars: the pickers (2026-10-24)

- The inventory list at x 200 (post_rows / draw_rows: the post send picker, the hand-over, player trade, synthesis and
  its crystal list) registers its bar while focused; one owner (Picker) finds whichever is open (FUN_101f6c70 rows).
  Live: the synthesis picker, focused, scrolled 4 on 4 wheel notches with the hand kept; unfocused (the slots
  focused) it did not.

## Cursor memory and the held action menu (2026-10-24)

- FUN_1015e6e0 (every hide, and FUN_1015e790's close) runs FUN_10118830: the window's cursor child goes into its
  layout entry (window +4, the menu DAT's element, alive all session: +0x1a / +0x1c). FUN_1015e350 (open by name, new
  or existing window) runs FUN_10118870: without registry flag 0x10000 the cursor comes back from there (1 the first
  time); with it, child 1. Flag 0x10000 in this build: playermo, inventor, iuse, link5, quest00, quest01, miss00,
  evitem; not: menuwind, socialme, statcom2, prty*, missionm, chatctrl, mgcmenu / abimenu / magselec / abiselec,
  commenu, myroom / mogext, configwi, cmbmenu, searchma. Handlers' open hooks may set it after (chatctrl does).
- The action menu's Magic / Abilities / Items / Trust rows open their list without closing playermo (FUN_1012b880
  cases 7 / 8, abiselec); the lists' groups (magic / ability 0x0c, abiselec 0x04) share playermo's 0x04, so the walk
  only suspends it, and resumes it with its cursor when the list closes (the cast callback LAB_1022d140 closes only
  the list), in battle or not. Reopened by name (Enter on a target, engaging) it starts on its first row.
- Ours: World.held_menu replaces reopen_menu (which rebuilt the menu on row 0, in battle only); World.cursor_mem
  per window name (kept every frame: statcom2, the party windows, missionm, the category menus) and menu_mem per main
  menu page (Minus opens on the last row). Not done: the other KEEP windows' cursors (myroom, configwi, cmbmenu).
- Live (Lnxtest): action menu Items -> the item list -> Escape: the menu back on Items; the main menu closed on Magic
  reopened on Magic.

## Sprite cells with blending off (2026-10-25)

- A cell's blend byte 0 is the enable: 0 makes FUN_1011e980 -> FUN_1011f2d0 -> FUN_1011f300 set ALPHABLENDENABLE
  FALSE, so the cell draws opaque (texel x vertex colour), cut only by the UI's alpha test (GREATER 0); its low vertex
  alpha only feeds that test. Ours drew those cells alpha-blended, so the Equipment window's element balls (framesus 13
  cells 1..8: 10x10 quads of "menu    colorbal", vertex alpha 25 / 49) came out near-black. Now Blend::Replace.
- About 350 cells have byte 0 = 0 (gauges, the hand cursor, icons, colorbal balls in windowps 492..497 and framesus
  13 / 31 / 106..113 / 125 / 169, keytops3 icons ...); checked offscreen: the equipment, topbar (menu, target and party
  gauges) and inventory shots are unchanged apart from the balls, now red / green / violet / white / cyan / yellow /
  blue / dark as the user's retail shot.

From the research notes:
- No code draws the Equipment window's element balls: they are cells 1..8 of its frame sprite framesus 13, drawn with
  the frame, each a 10 x 10 quad of a 32 x 32 ball in "menu    colorbal" (128 x 128), vertex colour (128, 128, 128)
  with alpha 25 (49 the dark one), blend bytes (cell +0x29..+0x2c) [0, 0, 2, 1]. Quad (from the window origin), texel,
  element (number field): (6, 162) (64, 0) red fire (0); (6, 176) (96, 0) cyan ice (1); (50, 162) (32, 0) green wind
  (2); (50, 176) (32, 32) yellow earth (3); (94, 162) (96, 32) violet lightning (4); (94, 176) (0, 0) blue water (5);
  (138, 162) (0, 32) white light (6); (138, 176) (64, 32) dark (7).
- The path: FUN_1011e980 (blend word 0) -> FUN_1011f2d0 -> FUN_1011f300(enable 0) -> SetRenderState(ALPHABLENDENABLE,
  FALSE) (asm 0x1011f300..0x1011f31a -> 0x1011f85e); texel x vertex colour is MODULATE2X (0x80 = 1.0).
- Most of the blend-off cells have alpha 192 (-> 255), so only soft-edged texels change; windowps 488 (the newtex
  plate, alpha 49) becomes an opaque dark plate.

## The page modifier (0xa8) in the other lists (2026-10-25)

The 0xa8 tests (FUN_10123a70(0x3e, 0xa8, 4, -1)) outside the item
lists and the storage view:
- FUN_1022e760 is miss00 (Missions), not magic: plain Right / Left cycle the 15 mission logs (expansion bits
  DAT_10386984 tested against the lobby and the installed content by FUN_1022dad0; log 11, The Voracious Resurgence,
  skipped while the RoV value DAT_1047fea0 < 340), with 0xa8 a page (FUN_1022e710: a header landed on steps to the next
  row; SE 0001 only when the cursor ends on another row: ours played it on the header bounce at the top).
- quest01: FUN_102330b0 modes 0 / 1 (quest areas) and FUN_10232b80 modes 2..4 (Records of Eminence) as ours.
  FUN_10231ac0 modes 5 / 6 (Unity ranking weeks): 0xa8 pages an empty list to nothing (ours switched the week), the
  plain switch needs FUN_102319c0 (0x119 seen and both week tables complete; ours tested the other week only).
- FUN_1014aae0 is jbpcat (Job Points categories / gifts): 0xa8 pages the row list by 10 keeping the screen row
  (FUN_101f6c70 0x19 / 0x18; ours moved the cursor by 10); a page switch restores the other page's row with top =
  min(row, the last top) (FUN_101f7080). fp_cat / fp_cat2 (Alter Ego Points) the same paging through the base.
- FUN_10234370 is guide01, the Adventuring Primer (not built): plain Right / Left cycle its categories, 0xa8 pages.
- FUN_101a5f40 is Edit Macro's per-frame Ctrl / Alt hold counter (macroedit.rs).
- Not 0xa8: the magic / ability / emote / mount lists pass plain Right / Left to FUN_10222150 as 0x19 / 0x18, a page
  of the view with the screen row kept (ours moved the cursor 12 with the view trailing); meritcat and merit2ca page
  the same way through the row-list base (ours moved the cursor by a page). All now go through scrollbar::paged /
  rows_abs.
- Not done: the arrows' hover state (message 9 disables the paged list until a row is hovered, so a Ctrl-click on an
  arrow does nothing in retail; ours switches).

From the research notes:
- Every 0xa8 test is FUN_10123a70(0x3e, 0xa8, 4, -1) (Ctrl or Alt; pad 0x200 / 0x2000); 17 call sites in FUN_1014aae0
  jbpcat, FUN_101a5f40 mcrbedit, FUN_101db690 the storage view's sides, FUN_101f6c70 the row-list base (when +0x47 ==
  0), FUN_1022e760 miss00, FUN_102330b0 quest01 (its vt+0x18: modes 0 / 1 itself, 2..4 jump to FUN_10232b80, 5 / 6 to
  FUN_10231ac0) and FUN_10234370 guide01. Registry (flags, group): jbpcat 0x00030002 0x1c, miss00 0x00030002 0x1c,
  quest01 0x0001000a 0, guide01 0x0001000a 0, guide00 0x00030002 0x1c.
- The paged list FUN_10222150 (miss00, quest01, guide01; magic FUN_1022ca30, ability FUN_10224460, evitem's categories
  and guide00 FUN_10233e30 resend plain 3 / 4 as 0x19 / 0x18 when the step +0x58 < 2 and flag bit 0 is clear): +0x30
  cursor, +0x38 top, +0x3c max top, +0x40 total, +0x48 visible, +0x5c flags (bit 1 disabled, bit 3 silent); nothing at
  total 0 or with bit 1. 0x19: max top 0 -> cursor = total - 1; else, unless the cursor is last, top = min(top +
  visible, max top) (FUN_10221e10) and cursor = min(cursor + visible, total - 1). 0x18: max top 0 -> cursor 0; else d
  = min(top, visible) (top 0: d = cursor), cursor -= d, top -= d. SE 0001 when the cursor changed, unless bit 3.
- The row list FUN_101f6c70 (jbpcat, fp_cat, fp_cat2, inventor, bank; +0x1e top, +0x20 count, +0x18 visible, +0x24 the
  hand's child, +0x22 max top): 0x19 at max top moves the hand to the last row (SE 0001) unless it is there; else top
  = min(top + visible, max top) with the screen row kept, SE 0001; 0x18 the mirror. Then the class hook +0x58. Plain 3
  / 4 go to the hook when +0x47 == 0 and 0xa8 is not held, or when vt+0x6c(msg) is true (FUN_10148fa0, false, in the
  base and in jbpcat / fp_cat / fp_cat2); else they page. The default +0x47 is 1 (FUN_101f67c0: meritcat, merit2ca,
  scanlist, link5 ...).
- The disabled bit (the open item above): FUN_10221cd0 sets it while the pointer is on the arrows (children 9 / 10,
  message 9) and while a description is up (FUN_10221c90); FUN_10221ce0 clears it when a row is hovered, and every
  rebuild clears it (FUN_10221920: u16 +0x5c = 0, the bar on, cursor and top 0). While set the list ignores every
  message, keyboard pages too. A click on an arrow is Enter on child 9 / 10, resent as Left / Right through vt+0x18,
  which tests 0xa8 again: with Ctrl / Alt held it is a page on the disabled list (nothing); without, the log / area /
  week / category changes. RoE's arrows and jbpcat's page areas skip the 0xa8 test.
- miss00 (FUN_1022e760; +0x64 0 waiting for the s2c 0x056 store, 1 the list, 2 a description): log titles (group 0xd)
  0x15 San d'Oria, 0x16 Bastok, 0x17 Windurst, 0x18 Zilart, 0x83 Promathia, 0x86 Assault, 0x87 Aht Urhgan, 0x8f
  Campaign, 0x90 WotG, 0x9f Adoulin, 0xb7 RoV, 0xbc TVR, 0x98 ACP, 0x99 AMK, 0x9a ASA; name file codes 0x49..0x51,
  0x55, 0x56, 0x57, 0x52, 0x53, 0x54; DAT_10386984 = 00 00 00 01 02 03 03 04 04 0b 00 00 05 06 07. The TVR skip tests
  the log index left in EDX (0x1022e8a2), not the table value 0xb (log 9's). FUN_1022e710: a silent page, a header row
  -> cursor + 1 clamped (FUN_10221b90), SE 0001 when the cursor ended on another row.
- quest01's areas (FUN_10233060, DAT_10386998, 4 bytes an area, a negative byte ends): area 5 bit 1, 6 bit 3, 7 bit 4,
  8 any of 8 / 9 / 10, 9 and 10 bit 0xb. Unity ranking (FUN_10231ac0) switches only when FUN_102319c0(week) holds:
  DAT_10485824 bit 0 (s2c 0x119 seen) and both week tables complete (FUN_10087c90(0) and (1)).
- jbpcat (FUN_1014aae0; open FUN_1014a8c0 sets +0x47 = 0, close FUN_1014a920 back to 1; visible 10): Ctrl / Alt +
  Right / Left do nothing while the hand is on a page area (children 0xb / 0xc through message 9: window +0x62 = 0);
  the hook FUN_1014acc0 stores the cursor row (+0x60 page 0, +0x62 page 1); a page switch rebuilds (FUN_1014b0d0 /
  FUN_1014b300) ending with FUN_101f7080(saved row, 0). fp_cat / fp_cat2 (FUN_1014b670 / FUN_1014ba60) have vt+0x18 =
  FUN_101f6c70 and hooks that take only 5 / 6.

## The command gate's window lines (2026-10-26)

- FUN_10081230 for a command with flag 0x10, unless DAT_1047d499 bit 0 (set by the full log's menu commands,
  FUN_10138b50 cases 3..5: `/target`, `/partyrequestcmd`; ours has none): the full log open (DAT_1057876c +0x68) ->
  refusal index 0; layout mode (myroom +0x1c == 1) -> 0xd; FUN_1015ecc0(0x20000) (a main-class window open) -> 3.
  Table 0x103763b0 (4-byte entries, the group 7 id at +3): 0 -> 0x42 "You cannot use that command while viewing the
  chat log.", 3 -> 0x45 "You must close the currently open window to use that command.", 0xd -> 0x50 "You cannot use
  that command while changing the layout of your room."; also 1 -> 0x43, 9 -> 0x4b, 0xb -> 0x4d, 0xc -> 0x4f (ours
  already). The flag-0x10 commands: /keyitem /quest /mission /search /blacklist /mutelist /friendlist /supportdesk
  /recruitlist /displayhead /layout /remodel /garden /furcc /mentor /equipset /befriend.
- Ours: textcmd::state_gate; the window test is `World.main_open`, the registry flag 0x20000 of the windows drawn
  this frame or the last (GameUi::open_with_flag). Since done: the charmed line 7 0x97 ("Command gate: busy states
  and the charmed line").
- Layout mode's keys no longer swallow Space and '/' while no layout window is up: the chat line opens there as in
  retail (WM_CHAR FUN_101ab630, apart from the key functions context 0x42 masks).
- Live (Lnxcsfix, its Mog House): `/layout`, Space, `/keyitem` -> the 0x50 line. With the main menu up `/keyitem`
  ran (menuwind has no 0x20000).

## Command gate: busy states and the charmed line (2026-10-26)

- FUN_10081230's event bit 0x80 is FUN_10087070(0), not only an event: own +0x128 bit 15 (0x037 flags1 bit 13,
  FreezeFlag), +0x12c bit 13 (flags1 bit 30, CharmFlag; asm 0x1009d5ac..), or a fishing / digging status
  (FUN_100956f0: 6, 0x26..0x2b, 0x32..0x35; FUN_10095750: 0x38..0x3e). When any state bit is outside the command's
  flags, the line goes by the states held, first match: dead (0x20) 7 0x4f, mounted (0x40) 0x4b, status 6 0x4d, then
  bit 0x80: charmed 7 0x97 "You cannot use that command while charmed.", else 0x43. Ours went by the disallowed
  bits and knew only events.
- Not seen live: LSB marks a player charmed only through a monster's charm (battleutils::applyCharm); `!addeffect`
  does not set the flag.

## Shops: the mouse; windows recorded as drawn (2026-10-26)

- client/winhits.rs: windows drawn at a runtime place (stacked on the log, beside a row, offset) record their frame
  and children each frame (`World.win_hits`, cleared before the windows draw); `generic` is the generic window
  handler's mouse on the focused one (hover takes the cursor with SE 0001, a click on the cursor's child is Enter, a
  right click over it Escape). MacroPalette (macroedit.rs) uses it now.
- Shops (shop.rs `pointer`): shopmain / guildsho and shopbuy / shopsell as the generic window; the list's rows (18 px
  from (3, 4), short of the bar) as the item list: hover moves the row, a click on it is Enter, a right click on the
  list Escape; itemctrl / moneyctr as retail's (MODLOG "itemctrl / moneyctr: the mouse").
- Live (Lnxcsfix at Capucine, Southern San d'Oria): hover Sell, click Buy, hover and click Mitts (the purchase
  confirm, cursor on Cancel), right clicks closing the list and the shop. The windows stacked on the log move as it
  shrinks or grows, so a click must land where they are that frame (the recorded rects follow them).

## The generic press on every window (2026-10-26)

- The generic handler FUN_10118260 sets window +0x5e = 9 on Enter (message 5); the generic draw FUN_101177d0 then
  draws the cursor child at (+1, +1) instead of (-1, -1) and FUN_10119f80 (N = 0x14, scale 1) its two gold rings
  (screens::press_rings(20, c): from c 9 only the ripple's tail, k0 s 1.264 a 15 / k1 s 1.174 a 53 at c 9) while it
  counts down a tick at a time.
- Ours: GameUi keeps the window drawn with the hand and its cursor child's rect (this frame, last frame);
  GameUi::press (an Enter that is not a repeat, outside text entry, in the world and on the title's Config pages) and
  press_at (a click on that child) start the count for that window; lobby_window_full sinks the child and draws the
  rings; end_frame counts down. Every lobby_window window gets it; windows that close on the press show none (only the
  frame plays its close).
- Live: Status's Profile row in the Enter frame sinks two pixels with the ring around it, and is back at (-1, -1)
  after.

From the research notes:
- Addresses: FFXiMain 30261006_0, 2019 ones in brackets.
- FUN_10118260 sets +0x5e only when the cursor child exists and is not disabled (state 5): child state 1,
  FUN_1011b2a0, +0x5e = 9; before the holder's handler, whatever the holder then does. Counted down each frame by
  FUN_10014cf0's whole ticks, clamped at 0: 9, 7, 5, 3, 1, 0 at 2 ticks a frame (0.15 s). The cursor child's rect
  (FUN_10118900 [101155e0] with its last argument set) is +1, +1 while +0x5e > 0; a disabled cursor child is at +1, +1
  always. The generic draw FUN_101177d0 [101144b0] calls FUN_10119f80(sprite, x + 1, y + 1, N 0x14, c) = FUN_10119fb0
  at scale 1.
- N = 20 frames (c: ring k0, ring k1): 9: s 1.264 a 15, s 1.174 a 53; 7: none, s 1.222 a 33; 5: none, s 1.270 a 12; 3
  and 1: none; 0: back at -1, -1. Windows that close on the press (ok, ptc6yesn) show no ripple: while closing only
  the frame draws *(inf)*.

## The page arrows disable their list while hovered (2026-11-03)

The paged-list base has a disable / enable pair (confirmed with the helpers read for batch 5 item 5):

- `FUN_10221cd0` (disable): window +0x62 = 0, so no cursor and no hand, and list **+0x5c |= 2**.
- `FUN_10221ce0` (enable): +0x62 = 1, and if bit 1 was set it rebuilds (`FUN_10221ed0`) and clears it.

Hovering an arrow (children 9 / 10, message 9) disables; hovering a row enables; every rebuild clears the bit. While
the bit is set the list ignores **every** message, keyboard pages included. A click on an arrow is Enter on child
9 / 10, re-sent as Left / Right through `vt+0x18`, which tests the page modifier 0xa8 again
(`FUN_10123a70(0x3e, 0xa8, 4, -1)`): with Ctrl or Alt held that is a page on the disabled list, so **nothing
happens**; without it the log / area / week / category changes.

Built for the three windows whose arrows take the test: miss00, questlst and primer. RoE's arrows and jbpcat's page
areas skip it (a Ctrl-click switches there), so they are left as they are.

`World::list_arrow_hover` carries the disabled bit. It is set when the pointer moves onto an arrow and cleared by an
arrow's click (the rebuild) or by the pointer moving anywhere else, so a pointer that leaves the window cannot strand
the keyboard. It was first recomputed every frame from where the pointer stood, which kept the list disabled after a
click on an arrow until the mouse moved: the keys, Escape too, did nothing. Seen live (classic, Quests): click the
right arrow, then Right and Escape with the mouse still, both work.

## Number windows: no sound on the arrows (2026-11-03)

Checked in Steven's unpacked FFXiMain.dll (sha256 8097dbf8..., 2026-11-03); notes in
`docs/re/notes/2026-11-03-modlog-gaps-batch3.md` §8.
- Only two digit-entry windows exist: "menu    itemctrl" (quantity, OnKey FUN_1013a6c0) and "menu    moneyctr"
  (gil, FUN_10140bc0). Every quantity or amount screen reuses them (delivery, hand-over, trade, recycle bin,
  bazaar, guild and NPC shops, auction).
- Neither OnKey calls a sound helper: Up / Down / Left / Right and hitting a limit are silent. The generic key layer
  FUN_10118260 plays OK 0002 and cancel 0003; its cursor sound 0001 never fires because the number item has no
  neighbours. The openers play their 0002 when the window opens.
- Ours played the cursor sound on every arrow in both windows (delivery, hand-over, trade, shops, auction, storage
  and the synthesis quantity); now silent. The synthesis repeat count (ours) keeps its sounds.

## The key that opens the list search is no hotkey (2026-11-05)

- The modern list search (listsearch.rs) opens on the first typed letter or digit, but `key_functions` runs before
  the frame's egui events reach `listsearch::events`, so that first key still ran its key function (later keys were
  fine: `list_search` is set and counts in `text_field_open`). `key_functions` now looks at the frame's typed text
  still queued in egui-winit (`egui_input().events`): a letter or digit while `listsearch::can_run` makes the frame
  a typing one, and key functions with mask 0x41 fail for it.

## Cursor memory: myroom, mogext, cmbmenu and configwi (2026-11-08)

- The last KEEP windows from "Cursor memory and the held action menu": myroom / mogext (open hook win_myroom_v04 only
  dims rows), cmbmenu (FUN_101e2950 only dims rows) and configwi (menu_configwi_open) are opened by name without
  registry flag 0x10000, so FUN_10118870 puts the cursor back on the child they were closed on. Ours: World::cursor_keep
  keeps them and moogle::open, synth::open_menu and the Config opens (the main menu, the software keyboard) recall
  them; 1 the first time.

## List cell kind 0x4d: the celestite list's icon (2026-11-15)

<!-- dll-build: 30261102_0 -->

Queue row 152, left open by "Re-baseline to 30261102_0" (2026-11-10): build 30261102_0 added a 78th list cell
kind, and the open points were which window sets it and what it means for our list cells. This is an audit: the
cell has one user, the new window "menu    fe_inven", which is not built (queue rows 155 to 159). No drawing code
changes; a test holds the records the cell reads. All addresses are build 30261102_0.

**The cell.**
- The setter FUN_101f60f0(column, kind, value, colour) takes columns 0..7 and kinds 0..0x4d (`cmp dl, 0x4e` at
  0x101f6105; the bound was 0x4d in 30261006_0's FUN_101f4b20). A row is 0x54 bytes: kind bytes at +0, colours at
  +8, values at +0x28, a row id at +0x48, a help string at +0x4c, +0x50 cleared by every set.
- The draw FUN_101f6180(this = row, window, column, x, y, width, alpha) switches on kind - 1 through the 77-entry
  table at 0x101f7b98 (`cmp eax, 0x4c; ja` at 0x101f61a4). Kind 0x4d is the last entry, 0x101f7b57:
  FUN_1015d340(the value's low word, x, y + 2, 0.5, 0, the cell's colour, 0).
- FUN_1015d340(id, x, y, scale, count, colour, flag) is the item icon: FUN_1015cfb0(id) returns the item record
  from the 100-slot store, or 0 while its 0x1400 bytes are still being read, and FUN_1015cb50 then draws the
  record's 32x32 icon at the scale (FUN_10026ad0 for a scale other than 1.0), so here 16x16. The first call after
  the record arrives only makes the texture. With count 0 no stack number is drawn.
- Three older kinds end in the same call and differ only in the place: 0x15 at (x, y), 0x42 at (x + 3, y + 3),
  and 0x45 at (x, y + 2) after the frame FUN_10120ff0(x, y + 2, 0x80808080) when FUN_10222300(4, 0x219) is set.
  Kind 0x4d is 0x45 without the frame.

**Who sets it.** A scan of all 211 call sites of FUN_101f60f0 (the pushes read in Rizin; Ghidra drops the
arguments at most of them) finds kind 0x4d pushed once, at 0x1011802d in FUN_10117e60. That is the row builder of
fe_inven (object DAT_104e2d24, vtable 0x10334058), called from its vtable function FUN_10117d90.
- It walks n = 1..0xff and keeps each n whose bit is set in the 0x08F block (FUN_10118110: bit n of the dwords at
  FUN_10117af0()), counts them into +0x58 and allocates that many rows at +0x5c.
- Each row: column 0 is kind 0x4d, value 0x72f0 + n, colour 0x80808080; column 1 is kind 0x19 (the item's name,
  fitted to the column width - 8), value 0x72f0 + n; row id (+0x48) = n; help (+0x4c) = string 0x452 + set
  (FUN_101179d0, sets 0..5) of group 0xe (FUN_101544c0).
- The name's colour: 0x80804020 on the row whose position is +0x50; 0x80509050 when n is already one of the
  current set's ten slot bytes (FUN_10118150); else 0x80404040 unless all of these hold, which give 0x80808080:
  fe_equip's byte +0x50 is set, the row is within ten rows of the cursor (FUN_101f8710) and its record is loaded
  (only those rows ask FUN_1015cfb0 for it), the record's level byte (the first byte of its +0x14 block, record
  store +0x1530) is not above the main job's level (FUN_101181a0, DAT_104867f1), and bit `set` + 1 of the block's
  second byte is set (FUN_101181d0: 1 shifted by FUN_10117b10(set), which maps sets 0..5 to 1..6).
- FUN_101f8630(rows, count, 1) hands the rows to the list; a pending row id at +0x54 then moves the cursor to its
  row (FUN_101f8690).

**The records.** Items 0x72f0..0x73ef are in the 0x7000..0x7400 range (parser FUN_1015de30, our `Kind::K7000`;
the range table DAT_10373198 is unchanged from the one `dat/items.rs` holds). The 30261102_0 files hold 31
celestites at 0x72f1..0x730f ("Celestite (Acc.)" to "Celestite (Weaken)", each with an icon and level byte 99),
"nullitem" at 0x72f0 and empty records after.

**Ours.** There is no shared cell table: each window draws its own rows, and the half-size item icon is already
drawn that way by the windows that have one (the auction list, the shop, the automaton and Monstrosity lists). So
nothing draws kind 0x4d until fe_inven exists, and it is built with that window (queue row 159). The item store
reads the celestite records and their icons from 30261102_0 files today; `celestite_records` holds that.

## Menu captions do not take the mouse; the shared hit test (2026-11-16)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 161 ("Menu captions take the mouse cursor", found by item 139; also FUN_10191710 on the comment
editor's drawn lines). The item's claim is wrong.
Addresses are 30261102_0. Decompiled with Ghidra; the hit test, the window open, the frame part and FUN_10191710's
language gate checked in Rizin.

- A caption is a part like the rows (FUN_1011ad60, type 1), and the hit test FUN_1011a140 takes any type-1 part
  whose state (+0x10) is not 0x10 (`cmp dword [eax + 0x10], 0x10` at 0x1011a1e4). That much of item 139 holds. But
  the open of a window (FUN_1015f920) tests the registry flags after the parts are built (`test eax, 0x200000` at
  0x1015fa80) and with the flag calls FUN_1011a580, which sets the state of the child whose number is the child
  count (+0x58), the last one, to 0x10 (FUN_10119ff0(0x10, n) -> FUN_1011ae00: +0x10 and the base state +0x18).
  Nothing clears it. FUN_1011a580 has no other caller and windows are built nowhere else.
- In the menu files the flag and the caption go together: 74 registry rows have the flag, 70 of them layouts in the
  files we load; in each the last child has no cursor link (links 0xff), so no flagged window ends in a row (test
  `flagged_windows_end_in_a_caption`). The linkshell submenus are flagged (link1 .. link4, link7 .. link10, link13:
  0x210000), as are the party, search, auction, status, magic / ability, config, macro and friend list menus.
- Windows with a caption and no flag set the state themselves when they open: menuwind and socialme child 15
  (0x1014161f, 0x1014fcfa), bazaar 3 (0x101de55b), mp_cstm 13 (0x10144cf3), post1 9 (0x1014de2f), passinpu 1
  (0x10207bda), ptc9dele 3 (0x10165ca5), keypadus 1..5 and 0x54 (0x101b05b5..). No caption in the game is left in
  another state: the scan of every FUN_10119ff0 call and of the registry against every layout finds none.
- So no caption takes the cursor, by mouse or by a link (FUN_101196f0 refuses a move onto a part in state 0x10 too),
  and case 4 of link2 / link3's handlers (menu_link2_fn / menu_link3_fn -> menu_comment_fn, the comment editor in
  mode 3 on the linkshell message) never runs: MODLOG "Linkshell menu" was right to call it dead code. menu_comment_fn
  has no other caller.
- The hover is not FUN_1015f360. That one runs while the left button is held (FUN_10124f00(0x3e, 0x8b, 4)): inside
  the window frame (FUN_1011a0a0, window +0x3a .. +0x40 = the frame part's place and place + size, both ends in) it
  moves the cursor to the child under the mouse, and on the same child counts +0xb0 up to message 0x1d past 0x1e
  (the held repeat). The hover is the tail of the mouse routine FUN_101267f0 (0x10127220: mode +0x4d = 2, pointer
  shown +0x4e, an active window): every frame FUN_1011a140 on the active window with no frame test, the hit child
  kept at mouse +0x52, and the cursor moved (FUN_1011a240, then message 9) only when the hit is a child and not the
  one of the frame before (`jle` / `cmp ax, di; je` at 0x1012722c). The release FUN_1015f420 (0x8b, 5) is message 5
  when the hit child is the cursor's, with no frame test either.
- The hit box of a child is its place moved by its own header offset (+0xe, +0x10 of the child's 32 bytes, part
  +0xc), both ends in (`jg` / `jl` around each bound); the first child in file order wins. The header offset is
  where the sprite is drawn from the place: (19, -3) for a caption, (-2, 2) and (0, 2) for the page arrows of
  quest01 / miss00 / guide01.
- Children no cursor link leads to that are live (no flag, no state call), all buttons for the mouse: itemctrl /
  moneyctr 2..5, the page arrows quest01 / miss00 / guide01 9, 10, jbpcat 11, 12, conf11s 15, 16, mcrselec / mcres20
  21, 22 (linked up and down to row 1, flagged windows whose last child 23 is the caption), menuwind 13, 14, the
  creator's chmk* arrows, and chatctrl 8, the arrow beside the tell name: menu_chatctrl_fn (0x1012e6b0) sends message
  5 on child 8 to the code of Right on the Tell row (FUN_1012e610(1, 1), the next name), and the window stays open.
- FUN_10191710(text, length, room) is for the German client only (`cmp eax, 2` on the language at 0x1019172e, and
  not when byte +0x18 of the same block is negative): each ASCII `"` becomes 0x85 0x44 or 0x85 0x53 in turn (the
  opening and closing German quotes), when twice the length fits the room. English, French and Japanese text is
  returned as it is, so there is nothing to draw differently here.

Ours:
- `Menu::hit` (dat/ui.rs) is the hit test: boxes at place + header offset, both ends in, file order, the children in
  state 0x10 passed over. `GameUi::caption` gives the flagged caption and `GameUi::hit` leaves it out. The generic
  mouse of winhits.rs (65 call sites) uses the same boxes and skips the same caption (`winhits::parts`), whatever range
  of children the window asks for: linklist's member windows asked for 1..=4, which took link7 / link8's caption at
  its place (0, 0) and sent the sack / pearl change from it (link9 / link10's too).
- The linkshell pointer took only children with a cursor link up (link 0xff passed over) at their place without the
  header offset; it, and the party, search, status, quest and mission pointers, use `GameUi::hit` now. `select` has
  no case for the submenus' caption, and nothing opens the editor's mode 3 (its store and close stay as the window
  class has them).
- chatctrl: child 8 takes the cursor, Enter there is the next tell name, and the arrows leave the cursor on it (its
  links are 0xff).
- mcrselec: the page arrows 21 / 22 take the cursor like mcres20's; Enter there turns the page (message 5's cases
  0x15 / 0x16, FUN_101a7fc0 / FUN_101a7fa0, where Left / Right go).
- Not built: the hover's rule that the cursor moves only when the hit child changes (ours moves it on any mouse
  move over another child than the cursor's); the frame test and the held repeat of FUN_1015f360 outside itemctrl /
  moneyctr; the mouse on the page arrows of jbpcat (win_jbpcat_onkey 0x1014bf50: message 9 on 11 / 12 turns the
  list off, +0x61 / +0x62) and conf11s (0x1019ba40: message 5 on 0xf / 0x10 is Left / Right); the mouse on windows
  ours gives none: iuse, sortyn, bluesibo and the map menus.
- Tests: `dat::ui::tests::hit_boxes`, `client::winhits::tests::hit_test_skips_the_caption`,
  `client::game_ui::tests::flagged_windows_end_in_a_caption` (needs the game files). Not checked live.

## The pointer put on the cursor at every focus change (2026-11-19)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 163 ("Window manager: the pointer put on the new cursor child at every focus change, FUN_1015e850 ->
FUN_10124b70, pointer +0x48 = 18.0"). Those are 30261006_0 addresses; in 30261102_0 they are FUN_1015fe20 and
FUN_10126000 (funcmap, both "same"). Decompiled with Ghidra; FUN_10126000, FUN_1015fe20, FUN_1011c080, FUN_10125b90
and the glide in FUN_101267f0 (0x101268ae..0x10126921) checked in Rizin.

Retail:
- FUN_1015fe20(window) is the window manager's focus setter (+0x54 the focused window, +0x58 the one before). On a
  change, the old window gets FUN_1011a690(0) and +0x98 = 0, the new one FUN_1011a690(1), then FUN_10126000 runs on
  the mouse object (DAT_104e2f04). A change to no window calls nothing. It is called by the manager's frame pass
  FUN_10160fd0 with the topmost window that can take the focus (FUN_1015fdb0: not flag 1 without +0x98, not +0x6e,
  not closing +0x70, not hidden state 0xe), so every open, close or raise that moves the focus goes through it.
- FUN_10126000: mouse +0x48 = 18.0; then, when the focused window exists, is not hidden (state 0xe) and not closing
  (+0x70) (FUN_10160380), FUN_1011c080 finds its type-1 part whose id (+0x3a) is the window's cursor (+0x4c) and
  returns that part's centre, x + w / 2 and y + h / 2 on its shorts (+0x2a / +0x2c / +0x2e / +0x30, absolute UI
  pixels, set by FUN_1011af60), and FUN_10125b90(centre, 0.0) puts the pointer there.
- FUN_10125b90: nothing while the mouse is in modes 3..6 (+0x4d: scroll thumb drag, move drag, camera drag,
  autoscroll). Else +4 / +8 (the game's pointer) = the point (+0x48 is left alone for 0.0). The Windows cursor itself
  is moved (SetCursorPos, UI pixels mapped to the window's client area) only with the Windows cursor shown
  (DAT_10457da8 = config 0021), DAT_10457c2c (config 0034) 0 or 3, the input device up (DAT_1045781c) and the window
  active (DAT_103d4d64 +0x1c == 1).
- +0x48 is a glide: each frame of FUN_101267f0 (0x101268ae) with +0x48 > 0 takes FUN_10014cf0's ticks off it; at 0
  or below it is set to 0, else the drawn position +0xc / +0x10 goes half way to +4 / +8 (C division on ints). With
  no glide left, +0xc / +0x10 = +4 / +8. The sprite cursor (FUN_10126340) draws at +0xc / +0x10.
- While +0x48 > 0 the children's hit test FUN_1011a140 returns -1 (no child takes the pointer, no hover state), and
  FUN_1011a240's hover SE 9 is skipped.
- The next WM_MOUSEMOVE (FUN_100016c0) more than 2 pixels from +4 / +8 sets them from the mouse (FUN_10125ad0, which
  also sets +0x48 = 0). With the sprite cursor the Windows cursor never moved, so the game's pointer goes back to
  where the mouse is.
- The focus itself (FUN_10160fd0 -> FUN_1015fdb0 -> FUN_1015fe20): each frame the window list is walked from the top
  and the first window that is not suspended (+0x70), not closing (+0x6e), not in state 0xe and without registry flag
  bit 0 (+0x34 & 1, unless +0x98) takes the focus. Bit 0 is set on 74 of the 373 registry windows: the log windows,
  the gauges, the party and alliance lists, the help line, the title and info windows, the lobby backdrops.

Ours had no pointer warp. Now:
- GameUi takes the focus from its window walk (`walk_focus`: the windows wanted this frame, top first by raise
  stamp, not suspended, registry flags & 1 clear), as FUN_1015fdb0 does. A change of focus owes the pointer warp to
  the new window's cursor child centre (game_ui.rs `Focus`), paid as soon as that window's hand is drawn (an opening
  window draws it once open). The hand drawn is recorded in one place (`UiBatch::set_hand`: the generic window draw,
  the disabled-children draw, invwin's hand, the main menu, the title buttons, the character list, the push_menu
  windows); only the focused window's hand is what Enter presses. With no window that can take the focus up, the
  screens outside the walk (the title, the lobby lists) have it by their hand; with no window up at all (Scroll Lock,
  the download screen) the focus stays.
- The windows that draw their own hand give its cursor part with it (`GameUi::cursor_on` / `cursor_child`): the
  config windows (their layout children, and our rows and buttons on them), the colour list, the party menu, the
  linkshell naming window, the quest and Unity choosers, the key items list, the shop and auction lists and history,
  the celestite, blue magic, automaton, Monstrosity and maze lists, the mannequin grid, the event choice, the
  Monstrosity mode menu and the Mog House door menu. A row list's part is its row (its layout child where the rows
  are children). Left as they were: the auto-translate list and the full log (feppalle, logwindo: registry bit 0, they
  never take the focus) and our own windows outside the window list (Settings pages, the updater, the notes, mod
  windows).
- A window opened again in place under the same name is a new focus (`GameUi::renew`): the event choice renews
  "menu    query" for each op 0x24 / 0xd4 menu.
- The app (client/ptrwarp.rs, mod.rs) applies it unless a drag is on (mouse kinds 3..6 by name, and the scroll
  thumb's drag, which ours keeps on the bar's hold rather than as kind 3): the game's pointer goes
  there, the sprite glides (stepped at 30 a second, 2 ticks each), the windows see no pointer during the glide, and
  a mouse motion more than 2 UI pixels away ends it. The Windows cursor is moved only with config 0021 on, window
  mode 0 or 3 and the window focused; elsewhere only the game's pointer moves, as in retail. Where the system refuses
  the move (Wayland, not a retail case) the game's pointer stays with the arrow too. With the mouse outside the
  window the windows see no pointer, warped or not, and leaving the window ends the warp.

Not done (deviations to flag):
- +0x98 (a flag-1 window asked to take the focus) and state 0xe are not modelled; the pointer warp of an opening
  window waits until its hand is drawn, where retail's comes at the focus change.
- Retail sets +0x48 = 18 even while a drag is on or when the window has no cursor part (hover held off for 18 ticks
  without a move); ours does nothing then.
- FUN_10160fd0's deferred raise also puts the pointer on the cursor (FUN_10125b90(centre, 0), no glide) when the
  raised window already had the focus; ours only on a change.
- The cursor moves with a pointer warp from window code (FUN_1011a240(child, 1), and FUN_10241c00 / FUN_10246840
  calling FUN_10126000 after setting a cursor), and FUN_1015fb00's own FUN_10126000 when a window opens: queue row 177.
- The field's pick and the press / drag positions keep using the mouse's window position, not the warped pointer
  (retail picks at +4 / +8); only the windows and the sprite use the warp. A later stacked-window shift
  (World::ptr_dy, FUN_101626e0) moves the warped pointer with it.
- Not checked live.
