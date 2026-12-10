# DAT files

DAT formats and readers, item and name tables, textures, MZB names, malformed files.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## DAT files
- Index: VTABLE{n} byte per id = ROM number; FTABLE{n} u16 = dir<<7 | file -> ROM{n}/dir/file.DAT.
  102961 ids, 79226 present, none missing, no id in two ROM sets (verified).
- Chunk header 16 bytes: name[4], u32 type:7 | size_in_16B:19, 8 zero. Types seen in zones: 0x01 folder,
  0x00 end, 0x1C MZB, 0x2E MMB, 0x20 IMG, 0x2F, 0x3D, 0x05, 0x19, 0x21, 0x4A, 0x36, 0x07.
- MMB/MZB key tables: FFXiMain.dll file offsets 0x4CE60 / 0x4D188 (256 B each, MD5-checked).
- MMB: decoded payload = 16 B head (`MMB` id or u24 size; byte 4 == 2 -> 48-byte vertices), header @16
  (name[16], pieces, bounds x1 x2 y1 y2 z1 z2, first offset @60), pieces of models: texture[16],
  nverts u16, blending u16, vertices (pos, normal, BGRA colour, uv), u32 index count, u16 indices
  (+2 pad if odd). Strip unless (`MMB` id && type == 0). Zone 231: 1054 models, 0 bad indices.
- MZB: 32 B header (u24 len, version, u24 count @4, end-of-records @20), records of 100/84/92 bytes
  (name ^ 0x55, translate, rotate, scale). Matrix = T * Rz*Ry*Rx * S. All 1898 placements in zone 231
  resolve to an MMB by name.
- IMG: flag @0, name @1, width @21, height @25; 0xA1 = "1TXD"/"3TXD" (DXT1/DXT3, size @61, data @69);
  0x01/0x81/0x91 palette @57, 0xB1 palette @61; BGRA palette, 8-bit rows stored bottom-up.
- Texture alpha is PS2-style for paletted and DXT3 images (0x80 = opaque; doubled on load). DXT1 is not.
- Most scenery is opaque: texture alpha is not coverage unless the MMB name starts with '_' or the model's
  blending has bit 0x8000 (then alpha-test). Verified: N. San d'Oria lawn `san_siba` (mean alpha 14) is
  the floor, and disappeared under a blanket alpha test.
- Collision mesh (decoded MZB): table at u32 @8 (skip zeros); grid offset @table+0x10; grid is
  (byte@0xc * byte@0xe / 4) x (byte@0xd * byte@0xf / 4) u32 cell offsets (see "Collision grids past 512 cells").
  Cell list: u32 head with own x @bits14..22 and y @bits23..31 (mod 512), then (matrix, geometry) offset pairs
  until 0. Matrix: 16 floats, translation at 12..14. Geometry: u32 verts, u32 normals, u32 tris,
  u16 tri count, u16 flags (bit0: no line-of-sight block); triangle = 4 u16 (v0 v1 v2 normal, & 0x3FFF).
  Same (matrix, geometry) pair repeats across cells: dedupe. Zone 231: 58970 triangles.
- Renderer is Direct3D 8 (FFXiMain imports d3d8.dll / Direct3DCreate8): fixed-function pipeline.
- World axes: x east, z north, y down (right-handed). Vertex colours are half intensity (x2 in shader).
- Rendered zone 231 from the spawn point offscreen: geometry, textures and placement correct.

## Item DATs, name tables, item and key-item names in dialogue (dat/items.rs, dat/names.rs)

### Item records (FUN_101550f0, FUN_101535e0, FUN_10154e50)
- Range table DAT_103662e8: 0x14-byte entries (file, first id, end id, base, parser). The file comes
  from language slot FUN_10250e50(slot); the record is at (id - first) * 0xc00.
- Decryption (FUN_10156f00): every byte rotated right by 5, over the whole 0xc00 bytes.
- Language tables (FUN_10250de0): 0 ja 0x1037e428, 1 en 0x1037de80, 2 de 0x1037dcd0, 3 fr 0x1037e038
  (dat/msg.rs labels 0x600d0 as fr; it is the German table).

| ids | parser | kind | ja / en / de / fr |
|---|---|---|---|
| 0000-0fff | 101557b0 | general | 4 / 73 / 55815 / 56235 |
| 2200-27ff | 101557b0 | general 2 | 55551 / 55671 / 55791 / 56211 |
| 1000-1fff | 10155920 | usable | 5 / 74 / 55816 / 56236 |
| 2000-21ff | 10155a90 | automaton | 8 / 77 / 55819 / 56239 |
| 2800-3fff | 10155bf0 | armor | 7 / 76 / 55818 / 56238 |
| 5a00-6fff | 10155bf0 | armor 2 | 55548 / 55668 / 55788 / 56208 |
| 4000-59ff | 10155da0 | weapon | 6 / 75 / 55817 / 56237 |
| 7000-73ff | 10155f70 | ? | 55547 / 55667 / 55787 / 56207 |
| 7400-77ff | 101560e0 | equipment-like | 55550 / 55670 / 55790 / 56210 |
| e000-eff7 | 10156270 | Records of Eminence objectives | 55552 / 55672 / 55792 / 56212 |
| eff8-efff | 101563d0 | no strings | 95 (all) |
| f000-f1ff | 101564c0 | monstrosity species | 55549 / 55669 / 55789 / 56209 |
| f200-f5ff | 10156630 | RoE categories (dat/roe.rs) | 55553 / 55673 / 55793 / 56213 |
| f600-f613 | 10156790 | no strings | 55504 (all) |
| f620-f62f | 10156a20 (current 1015d310) | the Adventuring Primer's categories (guide00, id - 0xf620) | 55558 / 55678 / 55798 / 56218 |
| f630-f71f | 101568d0 (current 1015d1c0) | the Primer's topics (guide01; +4 image number, +5 image count) | 55557 / 55677 / 55797 / 56217 |
| ffff-1000e | 10156b70 | currency (gil) | 9 / 91 / 55820 / 56240 |

- Common header: +0 id, +4 flags, +6 stack, +8 type, +0xa resource, +0xc targets.
- Armor: +0xe level, +0x10 slots, +0x12 races, +0x14 jobs (u32), +0x18 superior level, +0x1a shield
  size, +0x1c charges, +0x1d cast time, +0x1e use delay, +0x20 reuse delay (u32); strings at +0x2c.
- Weapon: as armor to +0x18, then +0x1c damage, +0x1e delay, +0x20 dps, +0x22 skill, +0x28 charges,
  +0x29 cast, +0x2a use delay, +0x2c reuse; strings at +0x38. (Bronze Sword: level 1, DMG 6, delay 231,
  skill 3.)
- Strings at +0x18 (general), +0x1c (usable), +0x2c, +0x38, …: u32 count, (u32 offset, u32 type) pairs
  (FUN_1024cde0); type 0 text 0x1c bytes in after a u16 marker 1, type 1 a u32 (FUN_1024d0f0).
  - ja: name, descriptions. en: name, article (number), singular, plural, descriptions (FUN_10156d00).
    de: name + 7 grammar fields. fr: name + 4.
- Icon (FUN_101557b0 +0xcec / +0xce8): +0x280 u32 size (0x839), +0x284 data: flag byte, 16-byte name,
  BITMAPINFOHEADER (32x32, 8 bpp), 256 BGRA colours (alpha 0..0x80), pixels bottom-up.
- Fields the parsers map but whose use is not traced are kept raw (`Item::extra`, keyed by object
  offset, e.g. 0xd34).
- The German and French weapon / armor files are smaller and use an older record layout (no field at
  +0x18): only their general items decode correctly.

### English articles (FUN_100bc8a0 grammar blocks, phrase builder FUN_1024f820)
- Item string object (vtable 0x10329b1c, FUN_1014fda0): article type 0 "a", 1 "an", 2 "pair of",
  3 "suit of" (then a/an by the vowel test FUN_1024e280, "aieuoAIUEO").
- Key items (slot 0x3d, FUN_1014d7e0, en fields [id, type, -, -, singular, plural, desc]): type 4 is
  a mass noun ("some"); 2/3 countable with "a"/"an" (3); 0/1 article by vowel (vtable 0x10329aa0).
- Grammar kinds: 0x01 indefinite article, 0x02 "the", 0x03/0x04 n (n != 1 prints n);
  0x20-0x28 items, 0x30-0x35 / 0x42-0x44 key items: form (k % 3) = bare (mode 2/3) / singular with
  "pair of" (mode 3) / plural (mode 4); source by k / 3 = index, num[], work[].
  0x37/0x38 place (message group 0x14), 0x12 title, 0x39/0x40/0x41 objective (item id + 0xe000).
- Articles render as: indefinite + mode 3 = "a"/"an", modes 2 / 4 = "some"; definite = "the".
- Plain codes 10/11 = spell name of work / num (FUN_100bbaf0, slot 0x5a); 16/1a = weapon skill name
  below 0x100 (FUN_100bba90, slot 0x5c; job abilities are 0x200 + id).

### Name tables (dat/names.rs, d_msg)
- d_msg XOR is flagged by u16 +0xa == 1 (spell and ability files are plain), +0x1c table size 0 means
  fixed-size entries of +0x20 bytes.
- Files (ja / en / de / fr): key items 55585 / 55705 / 55825 / 56245; spells 55582 / 55702 / 55822 /
  56242 (help 55614 …); abilities 55581 / 55701 / 55821 / 56241 (help 55613 …); places 55535 / 55465 /
  55775 / 56195; titles 55584 / 55704 / 55824 / 56244; jobs 55467 / 55467 / 55776 / 56196.

### Commands
- `vana-client item-dump [--lang en|ja|de|fr] [--key] ID...`
- `vana-client item-icon-shot ID... --out PNG`
- `event-run` loads the English names: zone 230 event 0x029a prints "a magical shell called a linkshell",
  and event 0x01f7 with `--param 536` prints "Here, take this adventurer coupon."

## IMG textures: 4-bit and 32-bit pixels (2026-10-26)

- The user's log (Gusgen Mines) warned 16 times "DAT 296 texture: IMG m_dup ji: pixels out of range". The IMG
  header after the name is a BITMAPINFOHEADER; its bit count (@31) is not always 8. The retail converter
  (FUN_10039e50, by source bits +0x28) takes 4 (two pixels a byte, the high nibble first, a 16-entry BGRA palette),
  8 (256 entries), 16, 24 (alpha 0x80) and 32 (BGRA as is), rows bottom-up, for every non-DXT flag.
- Install scan (`scratch/mq2/img4scan.py`): flags 0x01 / 0x81 / 0x91 / 0xB1 hold 4-bit images in 8 files (the
  'ji' wall writing of DAT 296 and kin, 128 x 128, 'ev_eff ji') and 32-bit ones in 7 (B1: 'm_lv lvu1' in DAT
  3816, the "M.Level Up!!" banner; 'moon_wrpglow' 52705, 'altana fans' 52763, 'alex_brigrde' 51114, 'kyu_tamafr01'
  70862; 0x81: two goblin textures in an unused file). Ours read every one as 8-bit: the 4-bit ones failed, the
  32-bit ones decoded as garbage. Now 4 / 8 / 24 / 32 (dat/zone.rs parse_img); alpha stays PS2-style (doubled).
- Flag 0x05 (20 images, 'r_3ba63' / 'r_3ba64') lives only in ROM/0/110 and 111, files no table points to: left out.

## MZB names are XORed only in the encrypted versions (Jeuno interiors, 2026-10-29)

- User report: inside Lower Jeuno's Chamber of Commerce only the sky, the sea and some rails showed. The user's log:
  sub-area 464 loaded. Its file (564) has an MZB of version 0x1a, not encrypted, with plain placement names
  (`r3ju11_ligjt2`, the MMB's spelling). We XORed every name with 0x55, so none of its 23 placements found a mesh,
  while the zone's stand-in for it was hidden.
- FUN_10179430: `bVar5 = mzb[3]`; the 0x55 XOR of each record's 16-byte name runs only when 0x1a < bVar5, the same
  bound as the decryption (decode_mzb, versions >= 0x1b). Ours now does the same (dat/zone.rs parse_mzb).
- Files with an MZB of version <= 0x1a in 30261006_0: zone 0 (0x17), sub-areas 326, 407, 464..466, 468..470,
  472..477 (0x1a). All of them drew nothing before. Checked offscreen (zone-shot 245 --sub 464) and live (Lnxcsfix
  inside the Chamber of Commerce, modern UI).
- The trigger point: FUN_10014390 passes our actor model's position (vtable +0x1bc, the +0x404 the doll moves; the
  second call is the same getter) to FUN_10181540 -> FUN_101760f0, so an event that moves our model moves it too.
  Ours took the network position. Event 20089 in Lower Jeuno (`!cs 20089`, Mumor) puts us at (-84.27, -6.0,
  -167.49), inside m6td (param 466, Mumor's room): before, the stand-in box showed; now 466 loads (seen live). Its
  op 0x75 request is skipped with params 0, as LSB's `!cs` sends.
- That event ends on fdo1 with no fade-in (the server warps the player to Batallia Downs after it), so with `!cs`
  the screen stays black until the next zone change; the fade outlives the event, as retail's does.
- zone-info lists the sub-area triggers ('m' / 'M' records: class, param, box).

## DAT parsers: malformed files are errors (ours, 2026-11-02)

- A corrupt DAT (from the install or a mod pack) could panic or abort the client; found by fuzzing. Now errors in
  event::parse (a block count past the size table reserved up to 77 GB), zone::parse_mmb (offset table read past the
  end), zone::parse_mzb (short header, records past the end), zone::light_list (read before its length check),
  zone::parse_rid (a bad count looped up to u32::MAX times), character::parse_skeleton (short chunk),
  title::parse_ops (ops too short for their argument come out as Other), ui::parse_sprite_lib (sprite count cut),
  sched::loops (an offset below 0x10 wrapped) and the counts that sized allocations in autotrans, dialog and names
  (d_msg). zone::decode_mzb and zone::decode_mmb need their 8-byte header.
- title::Title::parse: a camera path (kind 0x06: 0x20 header bytes, then 0x30 per key) whose key count runs past its
  chunk is skipped with a warning; the file's other paths and schedulers still load. Every 0x06 chunk of the
  30261006_0 install (1,393 files, 82,563 chunks) is exactly 0x20 + 0x30 * keys long. A path with no keys (title
  flyover, eventdump, the title dump) is skipped instead of sampled.
- Files that parsed before parse the same. dat/fuzz.rs runs about 50 parsers on 4000 random and chunk-shaped
  inputs each (plus each chunk's payload) and fails if any panics or aborts; new parsers go on its list.
