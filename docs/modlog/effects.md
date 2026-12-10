# Effects

The effect engine: generators, schedulers, elements, effect sounds, distortion, camera shake, the audits.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Effect generators: zone, weather, sprites (fx/, render/effects.rs, effects.wgsl) (2026-10-22)

Facts with addresses: the research notes copied at the end of this entry.
Summary of what the client does, and where it departs from them:
- **Libraries** (fx/lib.rs): a DAT as a folder tree; generators, keyframes, D3m / MMB meshes and D3a sprites by
  scope (FUN_10071310: the folder subtree, enclosing folders, then DAT 0). A D3m that is not found falls back to an
  MMB of the same name (FUN_100485c0). Textures: FUN_1003a0d0 (16-byte name from the first IMG of the resource
  folder to the end of that IMG's folder), then the last 8 bytes among the zone and DAT 0 `syst/effe` IMGs.
  MMB type 2 draws nothing as an effect.
- **Start**: at zone load every generator with flag 0x1000, attach mode 0 / 0xe / 0xf / 0x14 and no `weat`
  ancestor (FUN_10046d30). Weather: `weat/<tag>` (fallback `suny`, then `weat`) on zone-in and on 0x057
  (u16 @0x0a Vana minutes x 2.4 s crossfade, weight into update op 0x50; FUN_10183780 / FUN_101804d0).
- **CPU** (fx/emit.rs, fx/mod.rs): FUN_10048740 (generator stream ops 0x04-0x14, 0x17, 0x0a; persistent single
  element; countdown with rand(+0xd4) + 1 + +0xd6), FUN_1004d920 (op 1 and the emission ops of B.4), life
  countdown and the end stream (op 5 restart, flag 0x20000000 hold), child generators 0x3c / 0x44 / 0x53 / 0x6a.
- **GPU** (effects.wgsl): the element update stream FUN_100499d0 (the C.4 ops listed in the shader), then the
  transforms of FUN_10043f00 / FUN_100440d0 / FUN_10044f00 (Euler = Rz·Ry·Rx in row vectors, view matrices b90 /
  d10 / d50 / c10, billboard L·Rx(pi) with the near clamp, sort key, projection depth bias). A CPU reference of the
  update stream checks the GPU in tests (render::effects::tests). Sort keys, expire requests and positions come
  back a frame or two late.
- **Draw**: CMoOT order (keys clamped 0..512, larger first). Blend by +0x16c (unknown modes keep the previous);
  z test LESSEQUAL, z write by flag 0x1000 (never for D3a); stage maths of FUN_1017c840 (MMB), FUN_1003f3e0 (D3m)
  and FUN_1003db60 (D3a); TFACTOR alpha = A x fade only below 1; scenery fog on view depth (black in mode 0x48,
  none for D3a or flag 25). Batched D3a (CMoVuAnmElem): particles from op 0x56 (FUN_10063060), positions in the
  vertex shader (FUN_10062cd0, with the inverse view rotation and the (2n+1)/3 drawn count as coded).
- **Inferred / left out**: our random sequence is not retail's MT19937 (only the value mappings are); sun / moon
  (modes 0xe / 0xf) lack the rotation of DAT_105ec978; shading is done in gamma space (textures uploaded as plain
  UNORM) and, since 2026-10-23, blended in gamma space as D3D8 did (the world scene below); batched sprites use
  normalised UVs (retail draws raw UVs there; differs only for D3a with byte 7 = 0); the MMB cull, the zone-0xed MMB
  offset and the orientation bit-0 basis: "Effect audit fixes 7"; weather density (config 0x3b) is taken as 1.0; the
  covered (roof) flag is not computed; ops not handled yet are
  logged once at debug level (point lists, paths, ground snap, sounds, point lights, distortion, rings, lens flares,
  class-specific ops). Scheduler-started effects (battle, spells) come next ("Effect schedulers").
- Checks: `zone-shot 232 --effects N --weather fine` (sea layers, entrance shadows, cloud domes, sun, tower and
  wall lamps); live in zone 101 (cloudy dome).

From the research notes:
- Chunk kinds (name table 0x10349110): 1 folder, 5 Generater, 7 Scheduler, 0x19 KeyFrame, 0x1f D3m, 0x20 D3s, 0x21
  D3a, 0x22 DistProg, 0x23 VuLineProg, 0x24 RingProg, 0x25 D3b, 0x2e Mmb, 0x39 Lfd, 0x3d Sep, 0x3e Vtx, 0x47
  PointLightProg, 0x4a Sph, 0x57 NullProg, 0x5a DisgregaterProg, 0x5c DamValueProg; emission op 1's kind byte uses the
  same numbers. Resource header: +0x08 next sibling, +0x14 its handle, +0x18 u16 ref count (15 bits), +0x1a flags (bit
  2 clone, bit 3 inited), +0x20 4cc, +0x24 type:7 | size16 << 7, +0x28 parent, +0x3c first child. The loader inits in
  three passes (FUN_10072ab0: textures and sounds, geometry, the rest), so a generator's FUN_10046d30 runs after its
  file's meshes and textures; FUN_10047270 then links its names.
- Generator chunk (FUN_10046c80: data 0x00..0x0f -> +0x34, 0x10 / 0x14 -> +0x70 / +0x74, 0x1c -> +0x98, data 0x50.. ->
  +0xc0.., i.e. object = data + 0x70 from 0x50): 0x00 attach word (mode `(byte2 & 1) << 4 | byte0 & 0xf`; caster point
  `bit 18 << 6 | bits 4..9`, target point bits 10..15; bits 20..23 the actor-size source of scale A (1-4 caster, 5-8
  target; & 3: 0 the larger size uniform, bit 1 y, bit 0 x / z), byte 3's low nibble the same for scale B); 0x10 /
  0x14 f32 blend of A / B (0 = 1.0; s = (size - 1) x blend + 1); 0x1c the op 0x7b record cache; 0x58 elapsed; 0x5c
  countdown; 0x60 f32 life in ticks (0 endless); 0x64 / 0x66 i16 random / base interval (next = rand % [0x64] + 1 +
  [0x66]); 0x68 flags (bits 0..8 extra elements per emission, 0x200 op 0x11 seen, 0x400 single element, 0x800 running,
  0x1000 auto-start, 0x20000000 one (batched) element per emission); 0x70..0x7c the four stream offsets from the chunk
  start (generator update, emission, element update, element end); 0x80 small values (0x100, 0x211, 0x40a), no reader
  found. Op word everywhere `op | len_dwords << 8 | slot << 13`; op 0 ends a stream.
- Init FUN_10046d30: a name `~N` (resource not a sound) sets +0xde = ((N - '0') & 0xfb) | 0x80; under a `weat` folder
  (or one with a negative type word, inf) +0xde |= 0x83 and no auto-start; a `dryw` tag |= 0xc3, `dust` |= 0x20. +0xde
  0x80 = weather-dependent (not updated or drawn while the density is 0), bit 0 count x density x 0.3, bit 1 countdown
  step x density (FUN_10002b40: 1.0 while DAT_104754ed, else config 0x3b x 0.01; the event op that sets DAT_104754ed,
  0x100b8fcf, is not identified). Zone tweaks set +0xdf (zone file 0xde35: bit 0, a height test in FUN_100440d0;
  0x147b7.. with names 0b10..0b32 / pb41: bit 1, read in FUN_10045950), meaning inferred.
- Link FUN_10047270: emission keyframe binds (ops 0x21..0x2f, 0x33..0x39, 0x50..0x52, 0x59..0x66, 0x68, 0x69,
  0x6c..0x70, 0x74..0x78, 0x7c, 0x7d, 0x80..0x85, 0x8b..0x8d, 0x93, 0x95..0x97) resolve a KeyFrame `[1] <- (0x19,
  [2])`; child generators `[1] <- (5, [2])` for 0x3c / 0x44 / 0x53 / 0x6a; Vtx for 0x4e / 0x4f / 0x54 (they also set
  gen +0xa0, the path the generator rides); TexInfo for 0x55; Sph for 0x6b; element update 0x47 TexInfo, 0x65 a
  scheduler; end stream op 1 a generator, op 2 a scheduler. Generator update op 0x04 is linked only for clones
  (FUN_10052710), so an unresolved one on a non-clone blocks emission (countdown 32767). Op 0x5d appears in a few zone
  generators' update streams but FUN_10048740 has no case for it.
- KeyFrame (0x19): (f32 t, f32 v) pairs from data 0, t rising over 0..1, the walk stops at t >= 1. FUN_10053550 linear
  (x clamped; equal t gives k1), FUN_100537f0 quadratic ease (f < 0.5: g = 2f^2, v = k1 g + k0 (1 - g); else g = 2(1 -
  f)^2, v = k0 g + k1 (1 - g); x not clamped); `op[3] & 0xf` 0 linear, else eased.
- Generator update FUN_10048740 (jump table 0x10049864, ops 4..0x17), x = 1 - (life - elapsed) / life: 0x04 rate v =
  key(x) elements a second (interval min(60 / v, 0x7fff), count v / 60; v <= 0: countdown 32767); 0x17 the same at the
  day fraction; 0x05..0x09, 0x0b..0x0d, 0x12..0x14 write keyed values into emission ops (0x08 +4, 0x1f +4 / +8 and its
  angles fmod(key, 2) x pi at +0x18 / +0x1c, op 1's position, op 0x02); 0x0e..0x10 spin the attach matrix by keyed
  angles at t = elapsed / (op-1 life + life); 0x0a distance gate (far [1], 0 = the scene draw distance; near [2]; [3]
  & 1 soft-stops); 0x11 follow (k = ((op[1] >> 2) & 0xff) / 255, bit 0 translation, bit 1 rotation); 0x15 view-box
  gate (diag([3..5]) at op 1's position, 8 corners clipped plus an occlusion query). dt is clamped to 10 ticks; a life
  budget stops catch-up emissions.
- Emission FUN_1004d920 (jump table 0x100514c0, ops 1..0x9e): op 1 = {flags @4 -> elem +0x10c, handle @8 (0 abort, 1
  none), 4cc @0xc, position @0x14..0x1c, slot count u8 @0x20, kind i8 @0x21, life i16 @0x22 + rand % i16 @0x24, u8
  @0x28 -> +0x179 (1: the mesh came from an MMB)}. Slots follow the class (elem + i16 +0x176) and are shared with the
  element update stream by slot index. Class by kind (0xb / 0xc -> 0x1f, 0xe -> 0x21, 0x1d -> 0x25): D3m (flag
  0x200000 glow, 0x100000 CMoDistModelElem, 0x1000000 CMoD3mSpecularElem), D3a (gen 0x20000000 CMoVuAnmElem, flag
  0x200000 CMoD3aLightmapElem, else CMoD3aElem), DistProg (CMoVuDist batched, else CMoDist), VuLineProg, RingProg
  (0x100000 CMoDistRingElem), D3b (0x100000 CMoDistMorphElem), Lfd, Sep (CYySoundElem), PointLightProg, NullProg,
  DisgregaterProg, DamValueProg; any other kind (Mmb) the CMoElem base. Op-1 flag 0x800000 snapshots the emitter frame
  into a 0x60-byte block (+0x108); 0x4000000 takes the position in view space. Random helpers (MT19937 FUN_1006ae70):
  FUN_1006afd0 U[0, x), FUN_1006b020 U[-x, x), FUN_1006afb0 rand % n.
- Element (CMoElem, FUN_10043a50, 0x194): +0x54 position, +0x60 local matrix, +0xa0 world x view, +0xe0 Euler, +0xec
  scale, +0xf8 colour B, G, R, A (0x80 = 1.0), +0xfc / +0x100 generator handles, +0x104 resource, +0x108 frame
  snapshot, +0x10c flags, +0x110 / +0x114 life / max (0 endless), +0x118 / +0x11c frame countdown / period, +0x120 /
  +0x124 UV offsets, +0x128 depth bias, +0x12c sort key, +0x134 alpha factor, +0x138 per-frame fade (1 at each
  update), +0x13c view z, +0x164 child clone, +0x16c blend mode (low byte; high byte a parameter; 0x48 default),
  +0x170 frame, +0x176 class size, +0x179 MMB path, +0x17a hidden, +0x17b UV scroll bits, +0x187 dirty, +0x188 view
  position.
- Flags (+0x10c): 0x1 billboard, 0x2 scale after rotation, 0x4 camera-relative (rotation-only view), 0x8 with 0x4
  already in view space, 0x1c0 orientation (1 face the motion, 2 yaw only, 3 face the eye), 0x200 Rx·Ry·Rz, 0x1000 z
  write, 0x6000 view matrix (b90 / d10 / d50 / c10), 0x10000 lighting, 0x20000 parent translation + an offset in
  camera axes, 0x40000 visibility test, 0x400000 key = bias only, 0x800000 frame snapshot, 0x2000000 no fog, 0x4000000
  view-space spawn, 0x8000000 key = bias - z + 400, 0x10000000 vertex alpha only, 0x20000000 held at life 0.
- Per frame FUN_10044c00: life -= dt; below 1 the end stream runs (FUN_1004d770: 1 burst a child, 2 a scheduler, 4
  release, 5 restart, 6 chain), then the element goes unless flag 0x20000000; the update stream FUN_100499d0 (jump
  table 0x1004d08c, ops 1..0x6e; op 0x0e must come before the life-keyed ops); FUN_100440d0 the view position and key;
  nothing drawn when +0x138 is 0 or below 0.01.
- Transforms (row vectors; FUN_10043f00 / FUN_10043e00 / FUN_100440d0 / FUN_10044f00): L = diag(s ⊙ k)·R (R =
  Rz·Ry·Rx, or Rx·Ry·Rz with 0x200; scale after rotation with 0x2; k = gen +0x84 when gen byte +0x37 & 0xf); world w =
  (p ⊙ gen +0x78)·P (P = +0x108, else the generator's +0xa4); view e = w·V; 0x20000: P's translation·V + p (y negated
  for billboards); 0x4: p·rot(V); 0x4 + 0x8: p (z at least 0.6 with +0xdf bit 0). Draw M = [L·rot(P) | w]·V;
  billboards L·Rx(pi) with row 4 = e and a near clamp at |z| 0.2 (closer ones scale by 0.2 / z, which mirrors x, as
  coded); orientation modes post-multiply Rz(pitch)·Ry(-yaw).
- View matrices (FUN_100691d0): V = LookAtRH; b90 = V without translation; d50 = V with rows 1 / 3 replaced by unit X
  / Z; d10 = V with row 2 = (0, 1, 0) and the y parts of rows 1 / 3 zeroed (world +Y to view +Y, det < 0: a vertical
  mirror as coded; flag 0x2000 in 11 zone generators, e.g. zone 164 'hi12'; not checked on screen); c10 = d10·d50;
  inverses at +0xbd0 / +0xc50 / +0xc90 / +0xcd0.
- Sort key: bias - e.z (0x400000: bias; 0x8000000: + 400; with 0x4 + 0x8 and |bias| > 0.03: (1 - bias) - e.z). CMoOT
  (DAT_10469360): 512 buckets over 0..512, drawn from the top bucket down.
- Draw state (FUN_10045230 / FUN_10045950): TFACTOR = the colour with A x (+0x138 x +0x134) only below 1 (no
  brightening). Blend by mode: 0x00 ONE / ZERO; 0x03, 0x44 SRCALPHA / INVSRCALPHA; 0x48 SRCALPHA / ONE with fog colour
  0; 0x49 SRCALPHA / ONE (D3m: DESTCOLOR / SRCALPHA); 0x46 / 0x47 ZERO / INVSRCALPHA; 0x41..0x43, 0x62 reverse
  subtract (a screen-invert fallback without the cap); 0x64 alpha blend and 0x68 additive with A = min(2 x high byte,
  255); other modes keep the previous element's. Alpha test ends ALWAYS; z LESSEQUAL; cull none; ZBIAS DAT_10616f78
  (15); fog = the scenery fog of the generator's environment (FUN_10184a00).
- Projection bias (FUN_10045230): when +0x128 != 0 and neither 0x400000 nor 0x8000000, at view depth z <= 32 near and
  far move by f = (1 - z / 32)^3 x 0.03 x bias (positive pushes back). The screen-space billboard (0x1, 0x4 + 0x8)
  takes a fixed fovy 2 atan(192 / 350).
- MMB elements (FUN_1003fde0 -> FUN_1017c840): FUN_1017c520 returns the scene's mesh node by the MMB's 16-byte name,
  so +0x104 holds the node, not a handle; MMB type 2 builds no VB. Per submesh: untextured rgb = sat(2·D·F), a =
  sat(4·Da·Fa); textured rgb = sat(sat(T·F)·D·4), a = sat(sat(2·Ta·Fa)·Da·4); with the alpha flag (mode 0x64 or flag
  0x10000000) rgb = sat(sat(T·D)·F·4), a = sat(4·Da·Fa). The MMB's blending bits are not read. The cull and the zone
  0xed offset: "Effect audit fixes 7" (a side and near cull, no far plane; the names are awan brac col1 sh-u suim).
- D3m (FUN_1003f3e0): no texture groups rgb = sat(2·D·F), a = sat(4·Da·Fa) (mode 0x44: sat(2·Da·Fa), Fa = 0xff above
  0x7e); groups rgb = sat(sat(2·D·T)·2·F), a = sat(sat(2·Da·Ta)·4·Fa) (flag 0x10000000: sat(Da·4·Fa)); mode 0x49:
  F's rgb white, DESTCOLOR / SRCALPHA (dst x (1 + a)); the untextured tail as no groups. Layout (FUN_1003f0a0, data
  offsets): u16 @0 format k (bits 0..3; bits 4..15 become the radius at init), u8 @4 texture count n, u8 @5 m, u16
  @6 triangles T; for k 5..7 per-texture triangle counts (u16) at 8 and the 16-byte texture names after them (at 8 +
  ((n + m) & 3 ? ((n + m) & ~3) x 2 + 6 : (n + m) x 2); k 7 with n 0 at 8; other k at 0x10), then T x 3 vertices of
  36 bytes (pos, normal, BGRA, uv; other k from 0x50); colours doubled at init when DAT_105ec9cc +0x54; k 5 / 6 with
  n 0 become 7 when the first triangles fail a finite check.
- Lighting (flag 0x10000): lights 0 / 1 of the generator's environment, material diffuse 1, ambient 0.7, power 50;
  parented non-MMB elements transform the light directions by Ry(3pi/2)·P^-1 as coded (not confirmed with a lit
  effect).
- Zone side: sun / moon generators (modes 0xe / 0xf) sit at W +0xb4 / +0xd4 = eye - direction x 1000 / 900 with the
  rotation of DAT_105ec978 (FUN_1003afd0); mode 0x14 takes DAT_105ec978 whole, 0x15 its rotation. FUN_10183780 starts
  the weather tag folder's 0x1000 generators with gen +0x64 = the weather object; while covered it skips transient
  ones with op-1 flags 4 / 0x4000000 (persistent ones: 0x4000000 only). Update op 0x50 multiplies +0x138 by the owning
  weather's weight +0x1c; when the crossfade ends the old set is killed (FUN_10183b90). Sky keys (stars 50000, clouds
  30000 / 40000, sun 20000) clamp into the top bucket and draw first; the sea (-100) last.
- Not traced: data 0x80; DAT_10443fe4 +0x28 (ticks a frame); the purposes of the view matrices; the draws of
  CMoVuDist, CMoVuLineProgElem (its +0x48 is empty), PointLight, DamValue and Skeleton; render priority 0xc against
  the opaque scene; the d10 / d50 / c10 translation leaking into bit-2 elements; MIPFILTER, COLORVERTEX and the
  material sources (inherited, not set here); FUN_1000bf60's alternate double draw; bit 31 of a folder's +0x24
  (treated as `weat`).

From the research notes (D3a sprites, texture lookup, batched particles; 2019 FFXiMain):
- D3a chunk 0x21 (factory FUN_100702c0, vtable 0x10321590, init FUN_1003d870 in link pass 2 after the IMG chunks;
  object = data + 0x30). Header: i16 0x00 h0 (UVs divided by the texture size at init when h0 >= 1 and byte 0x07 is
  0) *(inf: texture count)*; i16 0x02 frame count F; u8 0x04 layout (0 sprite frames, else the lens-flare layout of
  CMoLfdElem, no vertex buffer); u8 0x05 F again; u8 0x07 1 = UVs normalised (all effect files), 0 = texels (zone
  `moon`, `hi52`); 0x08..0x17 the IMG name (16 bytes). After init obj+0x38 holds the texture entry, +0x3c the vertex
  buffer, +0x44 the frame table {u16 count, u16 start}.
- Frames from data 0x18: {u8, u8, u8 q quads, u8} then q x 6 vertices of 24 bytes (f32 x3, u32 BGRA colour, f32 u,
  v); next frame at +4 + q x 0x90; q = 1 in every file seen. A quad is two triangles v0 v1 v2 / v3 v4 v5 with v3 = v2,
  v4 = v1. Texel UVs are divided by the loaded texture's size, so an HD pack that resizes such a texture changes them.
- CMoD3aElem draw (FUN_1003dcf0 -> FUN_1003dad0): the frame wraps at draw time only (`frame >= F` -> 0, stored);
  one texture per D3a; count x 2 triangles from the frame's start, WORLD = elem+0xa0, VIEW = identity.
- Texture stages (FUN_1003db60): stage 0 colour = diffuse x texture x 2, alpha the same (flag 28: diffuse alpha
  only); stage 1 colour = x TFACTOR x 2, alpha = x TFACTOR x 4; then TFACTOR = DAT_104692cc, lighting, fog and z
  writes off (D3a sprites are never fogged and never write z). Mode '@' (0x40): alpha = TFACTOR alpha only, and the
  blend keeps the previous draw's *(never in the data)*. So `out.rgb = sat(2 sat(2 vtx tex) tf)`, `out.a = sat(4
  sat(2 vtx.a tex.a) tf.a)`. Blend survey of 1389 D3a generators: 0x48 x1235, 0x44 x140, 0x42 x11, 0x41 x2, 0x46 x1.
- Texture names (FUN_10074570 -> FUN_1003a0d0): the IMG chunks of the resource's folder subtree in file order,
  compared on all 16 bytes; once one IMG is found the walk only continues to the end of that IMG's folder. Fallback:
  the global texture list, entries from `syst/effe` (flag 0x100) or the current zone (+0x34), compared on name bytes
  8..15 only, the most recent first *(inf)*. Not found: SetTexture(NULL) *(inf: D3D reads (1,1,1,1))*. Every texture
  reference sampled resolved on the main path.
- Batched particles (generator flag 0x20000000; D3a -> CMoVuAnmElem, DistProg -> CMoVuDist): the emission stream
  runs once per interval and the low 9 bits of gen+0xd8 become the particle count. Block P (elem+0x194, +0x198 for
  CMoVuDist), written by op 0x56: +0 point list (op 0x4e / 0x4f), +4 t, +8 speed (op 0x08), +0xc spawn half-size R
  (op 0x06 / 0x07), +0x10 seed, +0x14 point index (-1 random), +0x18 d = k - 1 (k from update op 0x2c), +0x1c base
  velocity (op 0x02), +0x28 gravity (update op 0x03), +0x34 box scale (op 0x07), +0x40 particles (N x 0x24), +0x44 N,
  +0x46 density flag (gen+0xde bit 0). Op 0x07 still offsets the element position in batched mode; update op 0x03 is
  skipped; op 0x2c is `S *= rec[1]^dt` (__CIpow) on a slot that is 0.
- Creation (FUN_10063060): N + 1 particles, each pos0 = (r3 R sx, r2 R sy, r1 R sz) with r uniform in (-1, 1) (a box),
  dir = normalize(r3, r2, r1), vel = dir x speed + base; never respawned.
- Placement (FUN_10062cd0): n = N below 20, else `D x N x 0.5` with the density flag (D = config 0x3b / 100); n = 0
  draws nothing and does not advance t. `p = pos0 + vel t + t^2/2 (gravity + d dir) (+ a list point)`, then
  `p x inverse(view rotation)` (times the parent rotation) + the element's view position; t += dt after a draw.
  The inverse is as coded *(its look under camera pitch not compared with retail)*.
- Quads (FUN_1003e2f0): 6 strip vertices per particle (v0 v0 v1 v2 v3 v3) from the frame's first quad, raw UVs (not
  normalised, unlike CMoD3aElem); drawn as a TRIANGLESTRIP of 4n - 2 triangles from vertex 1, so only the first
  floor((2n + 1) / 3) particles show *(as coded; not confirmed against rain density)*. No per-particle colour, size
  or frame. Example: La Theine rain (DAT 202 `f_la/weat/rain/~1ra`) N = 300, n = 150 at full density, 100 drawn.
- Frame animation: emission op 0x1d sets the period to life / F; update op 0x0d counts it down and may skip several
  frames in one update; the wrap happens at draw time. Open: the warp path of FUN_10074750 (elem+0x148, no writer
  found), math +0x6c (flag bit 9), CMoDisintegrateProgElem's use of P, CMoD3aLightmapElem's glow.

## Effect schedulers: melee sparks, casting, spells (fx/sched.rs, fx/tasks.rs) (2026-10-22)

Every 0x028 action goes to `Effects::on_action` besides combat.rs (which keeps the motions,
reactions and battle messages):
- Categories 1 / 2: the cmd_arg scheduler ("atk0") from the attacker's motion files newest first, then its model
  files (FUN_100cc440), else DAT 0; actor1 = attacker, actor2 = first target; op 0x24 runs the swing combat.rs
  picked. Categories 3-6, 11, 13-15: file base (FUN_100a7380) + the first record's animation, loaded in the
  background, then FUN_10083d60(caster, 0) and its "main". Starts (7-10, 12): the cmd_arg scheduler on the
  caster itself, "ca??" through FUN_10083d60 (stored 4cc; the next start or the finish runs "st??").
  Several records outside 14 / 15 run at speed 0.7 (FUN_10055cc0). 0x038 runs its 4cc on the actor.
- Tasks (CMoSchedularTask): countdown -= ticks, ops run while it is <= 0, each adding wait x speed. Ops: 0x02
  generator clone on the pair (life = duration x speed, 1 when 0, unless persistent or flag 0x1000; flag 0x1000
  soft-stops older clones on the pair), 0x1e kill, 0x2d soft stop, 0x03 / 0x73 child, 0x3b and 0x3c
  call-and-wait, 0x09 on actor2 swapped, 0x57 / 0x85 on actor1, 0x5f kill tasks, 0x24 / 0x5d / 0x5c swings
  (+0xa0 = 10: the parent resumes 10 ticks early), 0x15 / 0x16 / 0x22 / 0x23 dolls (clones move to the doll),
  0x17 / 0x18 undo, 0x31 / 0x32 record loop, 0x30 per target, 0x19 effect file by id, 0x3d..0x3e random op,
  0x6b stack ops with the scheduler variables (0x21..0x39), 0x64 / 0x65 conditional clones of the 0x69..0x6a
  blocks (else after 0x67).
- Actor lookups: part files (vtable +0x1ec), then motion and model files; Character now records `files` and
  `part_files`; actor files load in the background when a model arrives (Effects::preload).
- Attachment (FUN_1003afd0): modes 1-8, 0xd, 0x10-0x13, 0x16-0x1b with points from the rest pose; 9-0xc (bone
  matrices) use the point and the actor's rotation *(inf)*; two-point modes set +0x90 and scale A x. Special
  points 0x30 (actor position *(inf: retail rays to the ground)*), 0x31 / 0x32 (body point 0xd..0x14 nearest the
  other actor), 0x33 (nearest the eye), the rest point 0 *(inf)*. The matrix is taken at start and again every
  frame only with generator op 0x11 (lerped by its k, translation bit 0, rotation bit 1).
- Child clones 0x53 / 0x6a: Euler(element rotation) through the emitter rotation (and c10 for 0x6a) at the
  element's world position, scales from the element; 0x44 keeps the clone's placement.
- Not done: sound ops 0x0a / 0x0b / 0x53 / 0x60 / 0x78 (no positional SE playback yet), colour fades 0x29 /
  0x2a, op 0x80, weapon ops 0x75 / 0xa3 and their !w schedulers, per-race weapon-skill files (FUN_100d0570),
  element ops 0x25 / 0x33 / 0x46 (per-frame child emission), the config 0x92 effect filter, scheduler-owned
  children waits, stores 0x14..0x18.
- Checks: tests `fist_hit_sparks` (Hume fists on an orc: hit1 g010..g013 at tick 45 = dada 40 + 5; the orc back:
  hit2 g020..g023), `cure_cast` (ner2 circle, stwh, shwh sparkle, tgt0); `fx-shot 232 --category 1` and
  `--category 4 --anim 144` (Fire: flare, ring, burst).
- Melee timing (combat.rs): battle messages at the swing hit (dada) + 4 ticks, the damage reaction at + 5 (atpr
  wait 4 before op 0x2b; dam0 op 0x01 wait 1), as the schedulers time it (below); it used to be both at the hit.
- Weapon skills on PC skeletons (FUN_100d0570): tables at 0x10353be4..0x10353cb8 by race code 0..8 (read from
  the DLL): kind 3 anim < 0x100 file 33227.. + anim, its second file (body info byte 9 > 0; 0x...c30 table when
  it is 1, else c32), anim >= 0x100 61451.. + anim - 0x100, kind 14 58041.., kind 15 88035... The files go on
  the actor list as motion files (actmotion Kind::Skill) and main runs once they are there. Retail drops them at
  the task end (+0xac = 0x100a7440); ours stay until the next skill *(not traced)*.
- Covered (FUN_100136a0 / FUN_101845c0): a ray from just above the eye 100 down, else from just below it 15 up;
  the nearest face's collision object +0xa4 bit 2 sets it. A change stops (elements killed) or restarts the
  transient weather emitters with op-1 flags 4 / 0x4000000; new weather sets skip them while covered
  (client/ground.rs `covered`, fx `set_covered`).

From the research notes:
- Scheduler chunk (type 7, FUN_10055a20 / FUN_10055aa0): data u32 @0x10 / @0x14 / @0x18 are offsets from the chunk
  start (its 16-byte header included): list A (seen holding only 0x69 / 0x6a / 0x00; inf: an on-start list), the op
  stream (at data + @0x14 - 0x10), list C; @0x1c is recomputed as the max of (start tick + i16 @6). Normal schedulers
  have @0x10 = 0x40, @0x14 = 0x50; the conditional ones in DAT 0 (`dam0`, `crtl`, `atpr`, `daml`) 0x30 / 0x3c, so
  reading the stream at data + @0x10 starts 4 bytes early there. A scheduler starts at load when list C holds op 0x01
  or the stream op 0x52, and the stream has no op 0xa2 (FUN_10055ea0 / FUN_10055ed0). Op = {u8 code, u8 length (low 5
  bits, dwords), u16 @2, i16 wait @4, i16 duration @6, operands @8}.
- Task (CMoSchedularTask, 0x14a bytes, FUN_10055d30, tag 0x4d730000, list DAT_1046a810 +0xd50): +0xc / +0x10 actor1 /
  2, +0x80 resource, +0x84 parent to resume, +0x88 current op, +0x8c first op, +0x90 the action, +0x98 countdown,
  +0x9c speed, +0xa0 early end, +0x145 finished. After its end op a task waits for its scheduler-owned children
  (FUN_10056c70). Children (FUN_10055c00) inherit the action, +0x144 and, when the parent has +0x142, the speed.
  FUN_10055f00 kills every task of a resource, FUN_10055f40 those of a pair.
- Action object (FUN_10185670, 0x10 bytes): +3 current record, +4 scheduler 4cc ("main"), +0xc holder (FUN_101860b0:
  +0xc category, +0x10 cmd_arg, +0x14 info, +0x18 res_sum, +0x1c record count, +0x1e target count, +0x20 records of
  0x34, +0x24 printed flags [64]). FUN_10185ea0 = the current result, FUN_10185df0 steps the record.
- Variables (op 0x6b push, FUN_10061950): 4 rand(10) - 5; 0x11..0x20 task registers (task +0x38 + idx x 8); 0x21
  category; 0x22..0x25 cmd_arg, info, res_sum, count; 0x27 count (short); 0x28 miss (0 hit, 1 miss, 2 guard, 3 parry,
  4 block); 0x29 kind; 0x2a animation; 0x2b info (bit 1 critical); 0x2c scale; 0x2d / 0x2e value / message; 0x2f..0x32
  proc kind / info / value / message; 0x33..0x36 react kind / info / value / message (spikes 1..10, counter 63); 0x38
  the action's actor is a PC; 0x39 actor1's id >> 24 == 1; 0x3a actor1 vtable +0xa4 & 3; 0x3b actor +0x840 bit 6 (dual
  wield and an off-hand 'b' swing, FUN_100d4600); 0x3c entity +0x124 >> 8 (& 0xf if that nibble is 8, else & 3;
  meaning not traced); 0x3d / 0x3e entity flag tests (+300 bits 13 / 22, not traced); else 0.
- Stack machine (op 0x6b, sub u16 @8): 0x1c push (u16 @10: 1 int, 2 f32, 3 variable; value @0xc); 0xb !=, 0xc ==, 0xd
  <=, 0xf > (var op const; FUN_10068180 returns const < var), 0xe / 0x10 the other two orders (inf); 0x11 AND, 0x12
  OR, 5..8 arithmetic (inf), 9 shl, 10 shr, 0x14..0x18 store to a register. Ops 0x64 / 0x65 pop: true clones the task
  into the following 0x69..0x6a block (the original skips it, and the else block after a 0x67); false skips the block
  and clones into the else block. Clones end at their block's end: branches run as parallel tasks from the same tick.
- Melee timing (T = the swing's `dada`; speed 1.0, x 0.7 with several targets): `atpr` (op 01 wait 1) by proc kind
  (var 0x2f): `wapr` (op 0x20 20 ticks, op 0x71 1: the added-effect line at T+21) and the spark at T+1: 1 hit3, 2
  hit5, 3 hit9, 4 hit8, 5 hit4, 6 hi10, 7 hit6, 8 hit7, 9 hi15, 10 hi16, 11 hi17, 12 hi18, 13 hi19, 14 hi20, 15 hi22,
  16 hi21, 17 hi23, 18 hi24, 19 hi23, 20 rifu, 21 hi26, 22 hi30, 23 hi31; `crtl` (info & 2) hi14 for a PC actor, else
  hi29, at T+5; op 2b the line at T+4; `dam0` at T+5: `damg` (off-hand `damh` with `chih`, ranged `ldam` with `lhit`)
  on the target: `chit` back on the attacker, `sdam`, op 21 (the reaction), `vdam` 2 ticks later. `chit` decides the
  spark and sound: PC (7072) op 57 `se h` / `ef h` from the main weapon part file (Hume M: `ef h` = hit1, `se h` =
  `shit`); monsters op 0a `shit` + hit2.
- Hit sparks (DAT 0 effe): hit1 = g012, g010, g011, then g013 (wait 10); hit2 = op 16 (a doll at the target), g021,
  g020 (+1), g023 (+1), g022 (+10), op 18 (+20); hi14 = g14s, g140, g143, g141, g144, g142 (+10); hi29 = g29s, g294,
  g295, g293, g292, g291, g290, g296 (+10), g297 (+30); proc sparks tint the target (op 0x2a, e.g. hit3 to 0x805d90b9
  over 20, back to 0x80808080 at +60); sb00 = op 20 (80), op 15, gs00, op 0a 5045, gs02 (+15), hit3 (+40), op 71
  (+55).
- Casting (PC 7072): `cawh` = hwmg, op 05 mw0? (93), ner2; `cabk` hwmg, mb0?, ner1; `casm` ms0? + ner4; `canj` mn0? +
  sei5; `caso` op 76 + ner5; `cabl` ma0? + neao; `cage` op 76; monster 1300 `cawh` = ner2 + `cast`. ner2 = gn2s, gn20
  (1800), gn21 (after a 1800 wait, 1800): 30 s. The finish runs `stwh` (op 5f ner2, op 1e gn2s, op 2d gn21 / gn20),
  then the file's op 3c `sh??` runs `st??` and the release sparkle (`shwh` = hwmg, stwh, eis4, sswh, op 3b wash; eis4
  = op 56, ge4s, ge42, ge40 (+10), ge43 (+20), ge41). An interrupt (`spwh`): op 5f ner2, op 28 (blend 20), op 1e gn2s,
  op 2d gn21 / gn20; the caster's +0xa0 keeps the old 4cc, so the next start runs `st??` and does not store the new
  one. Items `cait` = op 2e, hwmg, mi0?, mi1?; ranged `calg` = op 76 (lcNN) + hwso, `shlg` = hwso, op 77 (lsNN:
  `ldad`), op 3b wash.
- Categories 3..6, 0xb, 0xd..0xf are dropped when the caster is us, DAT_10475440 != 0 and (DAT_1046df04 |
  DAT_1046d210) & 0x1000 is clear (those globals not traced). 'ca' starts also call FUN_10221520 (cat 8) /
  FUN_10219060 (cat 10) for our UI.
- Worked examples (the tests' data): Hume fists on an orc: battle file 9672 `atk0` -> `ati0` (op 05 at0? 98 ticks; t34
  `skaz` se 6028; t40 dada) -> dam0 t45 -> the orc's (1300) `damg` -> `chit` in 7072 -> part file 8392 `shit` se 6029
  and `ef h` -> DAT 0 hit1, g010..g013 at t45; the orc's `sdam` se 6009; `ati0` ends at 98, the parent resumes at 88
  (+0xa0 = 10). The orc back: orc `ati0` dada t36, its `chit` se 6063 at the orc, hit2 on a doll at the Hume. Cure
  (file 2801): `cawh` starts ner2; the finish runs stwh, then main: t0 op 3c `shwh` (eis4 on the caster), t2 op 53 /
  op 0b `0303` (se 3037), t3 op 31, t4 `tgt0` per target (kr11, prn1 +10, prn0 +15, kr12 +26, kr10 +49, gr00 +119,
  kr30 +120, mdam +200), t7 op 32. Fire (2944): op 23 (doll), g006, gs00, g000, g005 + g001 (t10), op 2a 0x800080ff
  over 30, op 3d one of two op 25 reactions, g004 + mdam (t50), op 2a back (t120). Weapon skill Combo (16) for a Hume
  M: 33243 `main`: a20?, eis1 (+10), op 0b 8089 (+20), a22?, g006 + op 25 + g000 (+40), a02?, g004 + op 25 (+57),
  a52?, op 25 + g005 (+80), mdam (+100), proc.
- Not traced: scheduler op 0x56 (an actor drive task); op 0x6f / 0x70 details; what the 0x100a7440 end callback drops.

## Effect sound (fx/sound.rs, audio voice handles) (2026-10-22)

From the research notes:
- Sound elements (kind 0x3d, CYySoundElem): SeSep data @8 = se id, @0xc bit 31 = loop. Emission ops 0x4c (near
  op+8, far op+4, volume 127; a persistent sound generator stops emitting; world generators height mode 1), 0x6b
  (the source rides the nearest point of an Sph capsule chain: points from block u32 @0x10 + 0x10 at 0x20 bytes
  (x, y, z, r), segment pairs from block u32 @0x14 + 0x10; pulled in by the radius, zero inside *(inf: the clamp,
  FUN_10054fb0 is garbled)*), 0x8a keep, 0x92 / 0x9e height mode 1 / 2; update op 0x43 volume = round(key x 127)
  at the day fraction. Generator sound elements never run out of life; a removed one fades its voice over its
  life (FUN_10035cd0).
- Scheduler ops 0x0a (actor1), 0x0b (actor2), 0x53 (*(inf)* actor2; retail: the action target nearest the
  player): a snapshot of the actor position, far f32 @0x14, near f32 @0x18, flag 0x100 = height as is (corrects
  an earlier reading, which had the fields swapped and the sound following the actor). 'shit' / 'skaz' digit variants
  are not done.
- FUN_10035e50 per frame (manager FUN_10035410): listener = the camera eye; far 0 -> 30, near 0 -> 3; height x3
  (mode 0); linear volume between near and far, beyond far stop (or volume 1 with keep); behind the camera (view
  z > 0.1) x 0.65; pan = 64 + 64 clamp(focal / max(|z|, 1) x / 512, -1, 1), focal = 192 / tan(fovy / 2). Voices
  start with a 3-pass grace, update pan / level when they change, persistent ones restart when over (loop by
  re-trigger), others end with their voice; at most 12 distinct sounds start a frame.
- audio: `play_voice(handle, id, level, pan)` (refused at the busy limit), `voice_level`, `voice_pan`,
  `voice_stop(handle, ticks)` (cmd 0 / 5), `alive()` (handles the mixer still plays, refreshed every mix).
- Not done: footsteps (FUN_100d2970 needs the posed foot points 8 / 9 / 0xa / 0xb every frame; our poses are on
  the GPU), the race death voice op 0x78, the one-at-a-time se ids 2239 / 2063.

From the research notes:
- SeSep chunk (resource type 0x3d): "SeSep  " @0 (5 bytes compared, FUN_1023b920); u8 @7 (0, 0x14, 0x1e, 0x28 seen)
  and u32 @0x10 (2, 3, 4, 6) are not read by the PC paths; @0xc low 31 bits a length *(inf)*; the bytes from @0x14 are
  never read on PC (command 2 passes only the id) *(inf: PS2 sequence data)*. Survey: 207264 SeSeps, 3412 with bit 31.
  A resource that is not "SeSep" plays as an embedded SeWave (command 1).
- CYySoundElem (vtable 0x1031f7a0, ctor FUN_10035bd0, filled by FUN_100362b0 / FUN_10036200): +0x54 position (through
  the attach matrix when its generator has one), +0xfc owner generator (0 for scheduler sounds), +0x104 SeSep, +0x194
  next in the list DAT_10450fc0, +0x198 Sph (op 0x6b), +0x19c flag and +0x1a0 the snapshot position, +0x1b0 near,
  +0x1b4 far, +0x1b8 pan scale, +0x1bc / +0x1be volume sent / volume 0..127, +0x1c0 / +0x1d0 pan sent / pan input (64,
  0, 0, 0), +0x1e0 voice handle (0 not started, < 0 refused), +0x1e4 grace (3.0, -1 a pass), +0x1e8 keep, +0x1e9
  height mode.
- Persistent (vt+0x40 = FUN_10035950): a valid owner generator with flag 0x400 or element life (op1 +0x22) 0, or SeSep
  @0xc < 0. Scheduler sounds (no owner) are not stopped when their element dies: the voice plays out; the destructor's
  fade (command 5, ftol(+0x114) = the element's max life) is only for generator-owned elements with a live voice.
- One-shots: FUN_10036180(SeSep, pos, near, far, scale, pan input, level) runs FUN_10035e50 once and plays (no element,
  never updated); FUN_100360e0(pan, level) the same without a position (menus: pan 0x40). Footsteps pass pan input 0:
  centred, but hard left within 0.1 of the listener, where FUN_10035e50 leaves the pan input as it is (retail quirk).
- FUN_10035e50 also: pan scale 0 -> 512, else x 512; within 0.1 the volume comes back unchanged; the listener is
  cam+0x60, the eye as of the last view build (FUN_10020d40 copies +0x44), while the footstep 30-unit gate uses the
  live eye +0x44; the callers then multiply by DAT_1034656c (effects factor = config x event fade, FUN_10035230) and
  truncate. The creator's foley call (0x102486cf) is positional with near 3, far 20, pan scale 512 x 512 (centred).
- Starting (FUN_10036130 -> FUN_10037510): 0 when sound is off or the frame's list DAT_1044fc20 already holds 12 other
  SeSeps (the same one may start again; cleared at the end of the manager pass); -1 when the sound thread's busy
  voices >= DAT_1044417c (12, set in FUN_10016b00 *(inf: a config value)*); then "SeSep" -> command 2 (id, handle, pan &
  0x7f, vol & 0x7f), pan = ftol(vec[0]). The thread's voice stealing (FUN_1023fb90) is unreachable while the client
  refuses at 12 busy voices *(inf)*.
- Sound thread commands (table 0x1037c560): 0 stop now (FUN_10240010), 1 play a SeWave, 2 play an id (FUN_10240470), 3
  pan (FUN_10240740: voice+0x80 = pan << 12, ramp over ticks x 50 / 60, 0 immediate), 4 level (FUN_102404c0: T[vol] <<
  12, T = 0x1037c338), 5 fade out and stop (FUN_102405f0).
- Scheduler sound ops in files 0..12000 (op / flags / far / near): 0a/0/0/0 x 21634, 0b/0/0/0 x 1625, 0b/0/20/3 x
  1567, 0a/0/60/0 x 1473, 0b/0/15/3 x 1316, 0b/0/60/0 x 967, 53/0/60/0 x 826; flag 0x100 about 80 times. Op 0x78 uses
  FUN_10036200 (near @0xc, far @8, the position copied once).
- Worked examples (tests cure_volume, harbour_loop): Cure (file 2801 'main') op 0x53 '0303', far 59.99998, near 0 ->
  3; SeSep '0303' = se 3037, one-shot; a target 12 out and 1.5 up: distance 12.816, volume 105, behind the camera 68;
  in front at view x 5, z -11: pan 83. Zone 232 effe/soun/se00 (a world generator, flags 0x1000, life 0): op 01
  resource '2009' (se 2009, @0xc 0x80000088: persistent), op 6b Sph 'se-s' (9 points at y 0, r 9.6: the harbour edge),
  op 4c far 30, near 3, height mode 1; with the eye at (10, -6, 20) the nearest point (on segment 2-3) is 14.04 away,
  minus 9.6 = 4.44: volume 120; past 30 the voice stops and starts again back in range.
- Open: FUN_10054fb0 (the capsule's nearest point) needs a clean asm read; FUN_100528e0's effect on the generator's
  +0xa8 object, and whether a soft stop (op 0x2d) ends persistent sound elements.

## Lens flares (CMoLfdElem; render/flare.wgsl, vs_flare / vs_glare) (2026-10-22)

From the decompile (more at the end of this entry):
- Kind 0x39 takes a D3a in the flare layout (byte 4 != 0): groups {u8, u8, quads, u8, f32 t, 12 bytes} then the
  quads' vertices; drawn instead of the common draw (FUN_10053920), last (sort key -10000).
- Visibility FUN_1006b350 / FUN_1006b580 / FUN_1006b900, as a compute pass on this frame's scene depth: the
  direction normalize(parent translation - eye) x 65535 through rot(V) and the projection (behind the camera: no
  flare); a box of +-W/32 x +-H/32 pixels around it, clamped to the viewport (0 on screen: nothing) and squeezed into
  cw16 x ch16 of a 16 x 16 grid; samples at even rows and columns pass where the depth is still at the clear value;
  vis = 4 x samples (0..256). Retail renders black / white quads into a scratch target and reads it back the same
  frame; ours samples the depth directly *(equivalent by construction, not compared on screen)*. Our sky and cloud
  domes write no depth, as retail's.
- Sprites FUN_1003ddb0: centre of group = light + (mirror - light) x t (mirror = (W - sx, H - sy)); vertex x
  file x W/16, y file x H/16 (anisotropic); alpha min(255, A x vis >> 8); colour diffuse x texture x 2 (TFACTOR rgb
  not applied), alpha x TFACTOR x 2; additive, no depth test.
- Glare FUN_10014280 / FUN_100125c0: g = max(0, 1 - r x 2/3) of the light's distance from the screen centre (in
  half-screens), f = g x 0.5 x (vis >> 3) / 128, colour = op 0x4b's (0 -> 0x80808080) x f per byte, added to the
  whole view after the effects. Op 0x4b's two floats have no reader.
- Check: `zone-shot 102 --weather fine --hour 9 --eye 0,-5,0 --target 60,-50,10 --effects 30` (lf02).

From the research notes:
- CMoLfdElem: ctor FUN_10052080, vtable 0x103203a8, size 0x1a0; vt +0x2c (FUN_10053920) replaces the common draw, so
  none of FUN_10045950's states apply; it is ordered by the CMoOT like any element. Kind 0x39 becomes type 0x21 at
  link time. elem+0x17f..+0x186 hold the query state (i16 slot, i16 hold, the readback surface).
- Op 0x4b: +0x194 / +0x198 the two floats (lf02 50 / 0.1, moon kas1 300 / 0; no reader), +0x19c the glare tint
  (file RGBA -> BGRA).
- Op 1 flags seen 0xc40001 / 0xc00001: bit 18 the visibility test FUN_10044ae0 (skipped for weather generators,
  gen+0xde < 0); bit 22 the sort key +0x128 = -10000 (op 0x30), clamped into bucket 0: drawn after every other
  effect; bit 23 a parent-matrix copy at spawn, refreshed each frame by gen-update op 0x11 0x3fd (translation follows,
  rotation not). Element-update op 0x50 multiplies +0x138 by the weather blend. Attach mode 0xe sun, 0xf moon.
- far = camera +0x2e0 = 65535.0 (set once at 0x1001470f). Retail's direction is eye-relative but goes through the
  whole view matrix (an error of |eye| / 65535 rad); ours is a pure direction through rot(V). With no parent matrix
  or no camera, d = elem+0x54 raw.
- The test draws into DAT_10444438 (scene-sized, the screen filters' target) with the main depth buffer; the scene
  target is device+0x194 (inferred: so the test only touches a scratch copy). Open: whether that holds in every mode
  (a filter making DAT_10444438 the scene target would let the test overwrite scene pixels). The flare tests depth
  0.99999988; the other callers (ops 0x15 / 0x53 FUN_1004d680, actor tests at 0x100aae11 / 0x100ca5e8 / 0x100caf7a)
  pass a real z. FUN_1006b900 sums bit 7 of the blue byte at even rows and columns, >> 5.
- Glare: FUN_10014280 adds R, G, B (saturating) into camera +0x324..+0x326; each frame FUN_10018890 resets +0x324 =
  +0x328 (default 0x80000000) and adds the brightness setting (DAT_1034500c > 0x80 adds value - 0x80 per channel);
  element-update op 0x60 (screen flashes) feeds it too. FUN_100125c0 (called at 0x1001178c, after the scene; before
  the UI inferred) draws it when rgb != 0: a = min(255, 2 A), one viewport quad, SRCALPHA / ONE, so dst += rgb / 255.
- Data: zone 290 weat/fine/lf02 (attach 0x0e, 18 groups / 19 quads, texture lf02 512x1024; groups with zero x extent
  are disabled). Zone 202 weat/{fine,suny}/moon/kas1: op 1 0x2c400c1, kind 0x39 molf (2 groups at t 0, A 0x48 /
  0x30), scale 20, the colour from the moon-phase ops 0x4e / 0x4f, fade key k000.

## D3b morph elements (CMoD3bElem; fx/lib.rs Morph, vs_morph) (2026-10-22)

Chunk 0x25 (byte 2 bit 7 alpha test, low 7 bits signed = K keys; V @4, N @6, index
table @8 (+ byte 3 << 16), T @0xa, corner colours @0xc, corner UVs @0xe (+0x10000 when not past the colours),
texture name @0x10, K blocks of V positions and N packed normals from 0x20; position then normal indices). Weights
+0x194.. from update ops 0x1e..0x22 (life t, or the day fraction with parameter bit 4, repeated (param >> 5) &
0x1ff times), divided by their sum on the GPU (FUN_1003ea60; no weight -> last frame's largest gets 1.0); corners
blended in vs_morph; colours doubled at load; stages as D3a (texture x diffuse x 2, x TFACTOR x 2 / x 4) with the
common fog and z write; alpha test GREATER 0x60. Not done: normals / lighting, op 0x6e (camera-distance
crossfade), the texture warp (elem+0x140..0x148), the distortion-morph variant.
- Moon (2026-10-22): update op 0x45 sets the frame to the phase FUN_10184dc0 (((Vana day of now + 12 h) / 7) % 12)
  and rotation z = pi/2; op 0x4e sets the colour bytes (R, G, B, A) from an 8-entry weekday table at op+8 (day &
  7, FUN_10184d70), op 0x4f multiplies the colour by a 12-entry phase table / 128 (FUN_1003d290, truncated); both
  lerp from the previous entry in the day first minute. Emission ops 0x4e / 0x4f add a point of a Vtx list (u32
  count, vec4 points from +0x10; random / by emission count). zone-shot takes --moon PHASE.

From the research notes:
- Factory vtable 0x10321564 (+0x1c FUN_10070e50 copies the chunk to obj+0x20, so data offset d = obj offset d + 0x30;
  +0x20 init FUN_1003e5e0 = texture lookup). Data 0x00: u16 1 in every file, not read. K: 2 in the data, weights
  for up to 5. Kind 0x1d also gives a D3b. File order: keys, colours, UVs, position indices (3T u16), normal indices.
  Packed normal: x = sext10(n & 0x3ff) / 512, y = sext10(n >> 10) / 512, z = sext10(n >> 20) / 512.
- Element: ctor FUN_1003ed30, size 0x1c0; weights +0x194..+0x1a4, the previous +0x1a8..+0x1b8 (copied after each
  draw), +0x1bc the morph buffer (stride 0x24: position, normal). Sum below FLT_MIN: the previous frame's largest
  gets 1.0.
- Draw FUN_1003ed70 -> FUN_1003e600: skipped for weather generators (gen+0xde < 0) when FUN_10002b40() == 0.
  Texture FUN_10074750(holder obj+0x40, stage 0, elem+0x140, +0x144, +0x148): a plain SetTexture when +0x148 == 0,
  else a sine-warped copy rendered into DAT_1046a828 (the writer of +0x140..+0x148 not traced). UV scroll (+0x17b &
  3): texture matrix _31 = +0x120, _32 = +0x124, TTFF COUNT2. FVF 0x152, so op-1 flag 16 lights it.
- Example: zone 202 f_la/mode/hato (pigeons): kind 0x1d, D3b hato (K 2, V 30, N 93, T 31), ops 0x33 / 0x34 bind
  pt01 / pt02 to slots 9 / 6 with repeat 200; update 0x1e / 0x1f -> w0 / w1: the two key meshes crossfade 200+ times
  over the life (inferred: wing flaps).

## Footsteps (FUN_100d2970; client/footsteps.rs, render/points.rs) (2026-10-22)

From the research notes.
- Actor bytes from the 0x45 info chunk bytes 0..2 (Character.cib; first file wins, the feet part file overwrites
  1 and 2): leg mode +0x878 (2 = also points 0xb / 0xa, 3 = steps standing too), footstep kind +0x879 (<= 0: none),
  shoe +0x87a. Hume M feet 8136 = (0xff, 1, 1); orc 1300 = (0, 9, 0).
- Gate before reading: kind >= 1, status 0 / 1 / 4 / 0x1c / 0x1f / 5 / 0x55, within 30 of the eye. Points 9, 8
  (0xb, 0xa) of the posed skeleton minus the actor root, in world axes, come from a compute pass on the frame's
  pose buffer (render/points.rs), read back one to three frames late. A step = some point's height going from < 0
  to >= 0 (several in a frame = one step).
- Surface: the floor face under the feet (Ground::surface: the nearest face at or below p.y - 0.5, its type = the
  four bit-15s; 0 when more than 0.4 below, FUN_10162470) and its covered flag (actor+0x17c).
- Sound: name '0', '0'+surface, kind char ('0'+k, 'a'+k-10 from 10), '1'+shoe; looked for in the zone's 'fses'
  ('fser' in rain / squl / bolt when not covered) subtree (FUN_10071510), else DAT 0 'foot' (se 12). Played at the
  actor, pan input 0 (always centred), level 101 walking (ratio < 0.5) or 127. Test port_sandoria_step: fses/0112
  = se 101001 at 95 (run) / 76 (walk) for the worked example below.
- Motion gate (inferred): retail tests the base motion against the idle 'idl?' (+0x7d8 != +0x7c8) and a few
  flags (scheduler op 0xbc's counter, a landing); here moving = movement ratio > 1e-4, or leg mode 3.
- Live (zone 101, Lnxtest running 4 s): 11 steps "0212" (grass, kind 1, shoe 1), about 2.75 a second.
- Dust (FUN_100d41a0): generator "w" or "0", '0'+surface, "00" (type 5) in the same folder's subtree, unless leg
  mode 3; cloned on (actor, actor), started, one emission, then ended (life 10000, elapsed 10001). The fefs
  generators are attach mode 1 at caster point **0x34 = actor+0x63c, the foot contact** (FUN_1003abe0; 0x35 =
  actor+0x64c the wade point, 0x36..0x3c = skeleton points 0x7e, 0x7f, 0x66..0x6a); not op 0x8e. Zone 232
  w100: batched D3a hi11, 20 particles, R 0.09, speed 0.0005, base (0, -0.0015, 0), gravity (0, 0.00005, 0),
  scale 0.1, additive 0x12262626, life 60 (a faint puff; invisible on pale stone). Retail keeps one clone per
  actor and restarts it *(inf: a new instance per step)*. East Ronfaure (101) has no grass dust. Test walk_dust;
  fx-shot --dust NAME bursts one at the caster.
- Footprints on surfaces 3, 4, 8 (not leg mode 3): 'fmrk' from the actor's part files (vtable +0x1ec), else DAT
  0 syst/effe; scale B = the actor size; source actor set; one element straight from the template (FUN_1004d920,
  no generator update). DAT 0 fmrk: world mode, D3a fmk1 life 180, bias -0.1, rot (-pi/2, 0, pi/2), scale
  (0.15, 0.19), alpha blend 0x44, colour 0x4e141414, alpha keyframe 'fmrk' = (0, 0), (1, 0) (a fade from the
  base, see "Keyframe sampling"), op 0x8f (area-light tint, not done), op 0x8e. Only DAT 0 carries an fmrk in
  this install.
- Emission op 0x8e (0x1004e7af): FUN_100d3750(actor) builds rows side = down x front, down = -vtable +0x210,
  front = side x down (front first = the actor's (0, 0, 1) through its rotation, FUN_10027400), all normalised
  (FUN_10026680; cross FUN_10026720 = a x b); elem+0x60 *= it, pos = actor+0x63c, +0x187 = 0, so FUN_10043f00
  (rebuilds only when +0x187, or without +0x108 when the generator has an attach matrix) keeps it. Here: element
  words GROUND (54..62) and state bit GROUND, multiplied into the local matrix in the update shader; the element
  header is 64 words. *(inf: the sign of +0x210: the floor normal turned to +y, so flat ground gives identity,
  which is what fmrk's flat-lying rotation needs.)* Not modelled: an update op that rewrites rotation or scale
  sets +0x187 and drops the ground frame (fmrk's stream has none).
- Not done: the zone flag +0x1cf alt name (surface 3 -> 2), the model-scope fses retry, the culled-pass skip
  (+0x840 bits 20..21), 'fvib', the footstep-effects option DAT_10444158 (taken as on). The i900 wading ripple and
  point 0x35: done (section "The bone-0 drop, the wade point 0x35").
- Sneak (2026-10-26): the sound needs entity +0x128 bit 8 clear. 0x00D / 0x00E set it from u32 @0x28 bit 21 (asm
  0x1009a5d2, 0x1009c228), 0x037 from u32 @0x38 bit 2 (0x1009d591); LSB's SilenceFlag, set while GM-hidden or under
  Sneak. Dust and footprints still happen. Ours: Marks.silent, footsteps::steps. Seen live: Silent Oil on Lnxcsfix.

From the research notes:
- FUN_100d2970 is the 2019 name; the current one is FUN_100d4bc0, called from the actor update FUN_100c63d0 (asm
  0x100c7671). It returns at once, keeping the stored heights, when actor+0x8ac bit 0 is set (invisible, vt+0x260 =
  FUN_100a2e40) or the entity's +0x128 bit 0 is clear *(inf: shown / active; 1 at creation, set by the event op
  FUN_100b56b0)*, and beyond 30 of the eye (full 3-D, unweighted).
- Stored heights: +0x7e8 (point 9), +0x7ec (8), +0x7f0 (0xb), +0x7f4 (0xa), 0 at creation, written at the end of
  every pass past the camera gate. The last contact tested (order 9, 8, 0xb, 0xa) gives +0x63c.
- Riders: the point's y += h x k, h = vt+0x110 if >= 0, else +0x75c, else +0x754; k = -1.3 for status 5 / 0x55, -0.5
  when vt+0x36c == 0 and FUN_10082c40(), both only when FUN_1002b7a0(index, 0) == 0; else 0 (FUN_1002b7a0 and vt+0x36c
  not decoded).
- The culled-pass skip (not done): in range with actor+0xb2 non-zero (not drawn), +0x840 bits 20..21 = 2; a pass with
  that field non-zero decrements it and makes no step: none while culled and for 2 passes after.
- The footstep-effects option DAT_10444158 (default 1, set by FUN_10002be0; DAT_10456a70 in 30261006_0) gates the
  wade loop, the dust, the footprints and 'fvib'; off, the i900 clone is killed.
- The alt name (not done): zone flag zone+0x1cf (DAT_106175ac) and surface 3 -> byte 1 = '2' *(inf: a zone whose
  surface 3 borrows surface 2's sounds; the flag and the weather getter FUN_10181090 not read)*. 'fser' needs the
  weather tag 'rain', 'squl' or 'bolt' and +0x17c == 0 (cover: the floor hit's collision object flags @0xa4 bit 2,
  FUN_10162120 -> FUN_100a94b0).
- The folder: when +0x804 is not the wanted 4cc and the zone resource zone+0x1ac is set, FUN_100712e0(type 1, 4cc) in
  the zone's scope (the zone DAT, then DAT 0, which has no fses); none -> no step; found -> +0x800 / +0x804, caches
  +0x7fc (sound) and +0x80c / +0x810 (dust) cleared. 263 of the zone DATs 100 + z (z < 256) have fses; the others get
  no footsteps. Zone 232's fses holds SeSeps "0111".."0ar2" (surfaces 0, 1, 2, 5..9, 'a'); names with 'a' in byte 1
  cannot be formed (surface 10 gives ':').
- The motion gate as retail has it (ours above is inferred): a step needs actor+0x8ab != 0 (a counter held up by
  scheduler op 0xbc, FUN_10060cc0 / FUN_10060c80 *(inf: for the scheduler's remaining time, FUN_1005d5e0)*), leg mode
  3, +0x7d8 != +0x7c8 (the base motion 4cc against the idle 'idl?'; +0x7d8 from FUN_100c6b70 / scheduler op 0x28,
  +0x7c8 from op 0x8c / FUN_10088be0), entity+0x128 bit 1, or actor+0x8b6 (set in FUN_100c4390 when FUN_10082fe0() and
  +0x8bc < 0, which then becomes 32.0 *(inf: a landing)*; a step clears it).
- The sound plays only with sound on (DAT_10450fbd): FUN_10036180(SeSep, actor+0x5fc, near 0, far 0, scale 0, pan 0,
  level ftol(101.6) = 101 walking, else 127).
- Footprint scale s = max(vt+0x98, vt+0x9c) into gen+0x84 / +0x88 / +0x8c; the template is cached at actor+0x818.
- 'fvib' (not done): actor+0x814 = a clone of the type-5 'fvib' from the actor's files (made at model load,
  FUN_100cd1d0 / FUN_10084000), restarted as one burst on every step *(inf: a heavy-step effect)*.
- The floor hit: H+0 = collision +0x34148 (the face's four bit-15s), H+4 the water height, H+8..+0x10 = -normal, H+0x18
  cover; the actor floor update (FUN_100a3560 for the player) calls vt+0x20c(normal), vt+0x214 (+0x174), vt+0x21c
  (+0x178) and FUN_100a94b0 (+0x17c). Moving platforms (FUN_1017a660 -> FUN_1016f800) set the surface from
  platform+0xec.
- Worked example (test port_sandoria_step): zone 232, Hume M feet 8136 (kind 1, shoe 1), clear weather, running on
  surface 1: "0112" -> fses/0112 = se 101001 ("0111" = 100001), level 127; 8 out and 1.8 up: distance sqrt(64 +
  5.4^2) = 9.652, volume ftol((1 - 6.652 / 27) x 127) = 95, pan 64; walking: level 101 -> 76. Dust: "0100" is missing
  from 232's fefs (none); walking, "w100" bursts once. An orc (1300: 0, 9, 0) on surface 1: "0191".

### Keyframe sampling in the update stream (FUN_100499d0, jump table 0x1004d08c = op - 1) (2026-10-22)
- FUN_10053520 / FUN_10053740 (linear / eased, by S[s+1] & 0xf) sample with the **first key's value (+0x34)
  replaced by the third argument** for the call; FUN_10053550 / FUN_100537f0 do not. FUN_1004d530(R, x) =
  override with R[2] = S[s+2] (0 when R[0] = 0); FUN_1003d040 = override with S[s+2], then fmod(v, 2) pi wrapped.
- Life-keyed with the S[s+2] override: 12-14 (rot, wrapped), 15-17 (scale), 18-1b (colour, byte), 1c/1d (U/V =
  fmod(key, 2)), 1e-22 (morph weights), 24, 30-32 (then + S[s+2] again, into the op-02 velocity slot), 35-37,
  38-3b, 5b/5c.
- Override with a literal 0, plus S[s+2]: 0f-11 (life), 6b-6d (day fraction).
- No override: 54/55 (U/V = fmod(U + key dt, 2)), 56-58 (rot += wrap(fmod(key, 2) pi) dt, wrapped), 5d/5e, 5f;
  day fraction: 3c-3e, 40-42, 43, 49, 4a-4d, 61-63 (as 56), 66-68 (rot = wrap(fmod(key, 2) pi)); 3f uses the day
  fraction repeated (S[s+1] >> 5) & 0x1ff times, the others take the plain day fraction.
- Effect: a keyframe starting at 0 with a base from the emission (e.g. fmrk alpha 0x4e) fades from the base;
  render/effects.wgsl key_t / key_0 / key_n / key_g / key_rep, mirrored in fx/elem.rs update_ref.
- Drive note: --quit logs out only after the --screenshot shot; a script `shot:` step does not count.

## Distortion / heat haze (CMoDist, kind 0x22; render/effects.rs, vs_dist) (2026-10-22)

Emission op 0x32 (vtable +0x34 = FUN_10051dc0) sets +0x194 = op+8 (element word
DIST_OFF); update op 0x24 sets it to key(t) (first value S[s+2]; 0 without a keyframe). Draw (FUN_100418b0): the
cross (0,0,0), (-1,0,0), (0,-1,0), (1,0,0), (0,1,0) through +0xa0 (our draw matrix A); a fan whose view translation
is shifted by (off, off) (x right, y up) samples the scene where the unshifted points project; centre = element
colour with alpha x fade, tips 0x00808080; colour = texture x diffuse x 2, alpha = diffuse x 0x80 x 4; SRCALPHA /
INVSRCALPHA, z test, z write by flag 12, no fog. The effect pass is split at each distortion element and the colour
target copied first (retail copies the diamond's screen box into a 256x256 texture; here the whole target at full
size, the 256 cap being a 2002 limit). DAT 214 (zone 114, Eastern Altepa)
`f_ri/weat/heat/dis1`: 21 live elements at 13:00 heat, alpha 0x09..0x1d, off 0.02 (checked with the shift x25: the
background ghosts up and right). Not done: CMoVuDist (batched), DistModel / DistRing / DistMorph (op-1 flag
0x100000 on kinds 0x1f / 0x24 / 0x25).

From the research notes:
- CMoDist: ctor FUN_10051d90, vtable 0x10320108, size 0x198. Drawn inside the common draw (blend mode, fog, WORLD =
  +0xa0, VIEW = I, z write by flag bit 12, alpha test effectively off).
- Retail's copy: the bounding box dX x dY of p1..p4; kx = dX >= 256 ? 255 / dX : 1 (ky likewise); the region under
  the diamond goes 1:1 (shrunk to 255 when larger) into the top-left of a 256x256 target (DAT_10469250 + 4, with a
  depth buffer +0xc, FUN_10043430), ADDRESS MIRROR, TFACTOR 0x80808080; the fan samples it at (X_i, Y_i) / 255. Alpha =
  diffuse a x TFACTOR x 4 = diffuse a x 2.008.
- DAT 214 weat/dryw/dis1 and weat/heat/dis1: world generator, flags 0x1000, interval 4 (heat 2); op 1 flags 0x5
  (billboard, camera-relative), pos (0, 0, -2), 0x24 slots, life 60; scale (12, 7, 5) (heat 13, 8, 5); alpha keyed by
  kdis (op 0x2d slot 2, update op 0x1b); op 0x32 off 0.02; op 0x63 ktds day fade (update op 0x3f). Each element is a
  24 x 14 view-unit diamond.
- The variants (DistModel, DistRing, DistMorph) copy through FUN_10041ec0: the whole scene downscaled to 256x256 and
  flipped; vertex UVs u = (sx + 0.5) / W, v = (H - 0.5 - sy) / H.

## Effect area-light tint (emission 0x8f / 0x90, update 0x69) (2026-10-22)

The env: 0x8f = FUN_101819a0(caster vtable +0x188) = the area the
caster stands in (actor+0x5e4, from the floor collision object's u32 +0xb0; placements carry it at MZB +0x4c; keys
in `<zone>/<id>/<tag>/HHMM`), else the zone; 0x90 and 0x69 = DAT_106175ac, the zone. Of its current 0x2f payload:
c = (actor sun + actor ambient) / 255 (FUN_1017fee0 + FUN_1017ff00), c2 = (actor moon + ambient) / 255
(FUN_1017fef0); c2 when flags bit 0 is clear (FUN_10181af0) and dot(c2, c2) > dot(c, c). R, G, B *= c, ftol, 0 if
negative, & 0xff (wraps above 255); alpha untouched. Update op 0x69 (every frame): R, G, B = the slot's bytes 2 /
1 / 0 x the zone c (no nearest-light rule; an earlier reading had one). Here: Env::area_light, Lighting.area, Frame
area_light, the update Params `area`. Test port_sandoria_area_light: 232 fine 12:00 (1.6196, 1.6235, 1.5451),
00:00 (0.9255, 0.9333, 1.1412). Area environments (later the same day): ZoneWeather.areas from `<zone>/<id>/<tag>` and `<zone>/<id>/weat/<tag>`,
collision Object.area (+0xb0), Ground::area (the floor face under the actor), per-frame tints by area
(World.area_lights), Actors::area_light, Instance.area_light for streams with 0x8f; zone 232 `ev01` (flags bit 0,
so never c2): 12:00 (0.9843, 0.9529, 0.8588), 00:00 (0.9020, 0.8706, 0.7765). Not done: the event op 0xae sub 7
override (entity+0x208), the 120-frame refresh (looked up when asked), the `subl` environment of zones 0xb6 /
0x84, the weather crossfade of area envs. Byte 0x0c of the payload is red (MODLOG's earlier "B,G,R"
note on the env colours is wrong; weather.rs rgb() reads R, G, B).

From the research notes:
- Addresses: 2019 FFXiMain.
- Environment: ctor FUN_10180380(root, id) (0x1ac bytes, vtable 0x1032b100, fields FUN_10180030): +8 id; +0x14 the
  zone root's child folder named id, else the root; linked at the tail of the chain DAT_106175ac -> +4 (FUN_101818f0);
  it takes the previous member's weather (FUN_101804d0) *(inf: arguments garbled in the decompile)*, else +0x18 =
  &DAT_10617500. id 'subl' -> XiZone +0x1c4. XiZone (DAT_106175ac, 0x1dc bytes, FUN_10184110 / ctor FUN_10184150) is
  an environment with id 0 and the zone root: +0x1b4 zone number, +0x1c4 the subl environment, +0x1c8 clock override.
  FUN_101819a0(id): the first environment with +8 == id, else the zone.
- Area environments are made at zone load (FUN_1017fce0 -> FUN_1017fd10 -> FUN_1017fc40), one per distinct non-zero id
  FUN_1017fb60 collects from the MZB placement records (holders scene +0x60 and +0xd8, stride 0x78); FUN_1017fc90
  stores each placement's environment at runtime +0xe0. FUN_1017fb60 keeps a placement's id only when the dword at
  record +0x34 is 0 or starts with '_'. Runtime records (FUN_10172530): runtime +0x3c + 4k = file +0x10 + 4k, so file
  +0x4c -> runtime +0xdc.
- Collision object +0xb0 goes to coll+0x34158 on a floor hit (FUN_10162590 at 0x10162c2d, also 0x101633bd /
  0x101642b8) and out as ground info +0x34 (FUN_10162120). Zone 232: placements and collision objects `ev01` x 159
  (auction house, shops, doors), `ev02` x 5 (`bar_inbox`, `magic_inbox`, ...), the rest 0; zone 101 has no area ids.
- Actor area id: vtable +0x188 = FUN_100a2da0 (actor +0x5e4), +0x184 the setter FUN_100a2d90, in all eight
  CXiCollisionActor-derived vtables. Written only by FUN_100a3560 (slot 0x20; CXiSkeletonActor's update FUN_100c4390
  calls it) after a successful floor probe (FUN_1017a5d0) and every 120 frames (+0x5f0 > 0x78): ground info
  (FUN_1017ab60 / FUN_1017aba0); unless entity +0x13c bit 12, id = ground +0x34, replaced by entity +0x208 when that
  is non-zero (FUN_10081ba0). No hit keeps the old id.
- entity +0x208: event op 0xae sub 7 (FUN_100b9790, store at 0x100b9a8b) = u32 at op+6; sub 8 clears it; zeroed at
  entity init (FUN_10088c40).
- FUN_10181170(env, P) (from FUN_101810a0, which sets env+0x18 = P): +0x64 sun, +0x74 moon ((0, 0, 0, 1) when P[0] &
  1), +0x84 ambient, then fog / bg sun / bg moon / bg ambient / bg fog at +0x94 / +0xe4 / +0xf4 / +0x104 / +0x114,
  bytes x 1/255 (DAT_1031ed04), w = 1. With P[0] & 1 the moon bytes are signed directions (to +0x24 / +0xa4).
- Zones 0xb6 / 0x84 (XiZone +0x1b4) *(inf: Walk of Echoes / Abyssea - La Theine)*: FUN_10181af0 is true when P[0] & 1
  is clear, else only for the subl environment. There, with P[0] & 1 and a subl environment, FUN_10181170 on the zone
  copies into subl: +0x104 bg ambient, +0x84 actor ambient, the fogs (+0x114 / +0x94) and fog floats, +0xf4 =
  P[0x2c..] (bg sun), +0x74 = P[0x0c..] (the actor sun as its "moon"), directions +0xc4 / +0x44; and +0x64 =
  P[0x0c..], +0x24 its direction. So subl picks between the subl sun and the zone's light.
- Per frame XiZone FUN_10184840 -> FUN_10180480 recurses the chain: FUN_101805e0 (directions), FUN_10183dc0 (weather
  list +0x10), FUN_101810a0(weather+0x20) -> FUN_10181170. Weather folder (FUN_10183780): a `weat` folder under
  env+0x14 if any, then the tag (fallback `suny`, then `weat`). Weather changes reach every area (FUN_101804d0
  recurses +4).
- Crossfade (FUN_10183dc0): with an older weather at +8, w = (dur - rem) / dur (+0x18, +0x14) and P = old + ftol((new
  - old) w) per byte (FUN_10182470) *(inf: +0x14 counts down to 0)*. Time keys: colour bytes prev + ftol((next - prev)
  t) (FUN_10182730, truncation); Env::lerp rounds, at most 1/255 off.
- Op 0x8f (0x1004e452..0x1004e796): the caster FUN_1003a890(gen+0x30) (binding +0xc through the entity table
  FUN_1007fe60; kind 0x4000000 at binding +0x1c a raw pointer); no caster or environment skips. Dot compare via math
  vtable +0x38 (DAT_1046a64c, FUN_1006c520); op 0x69 compares lengths (vt+0x94, FUN_1006c5d0); a tie keeps c. sat0:
  FILD, FMUL, < 0 -> 0, else ftol & 0xff (0xff x 1.62 -> 157). Op 0x90 at 0x1004e5f0, skipped when DAT_106175ac is
  null.
- Op 0x69 (0x10049a78..0x10049c1e, jump table 0x1004d08c entry 0x68): S = the slot ((op >> 13) & 0x3f dwords into the
  slot area at elem + i16 elem+0x176), a B,G,R,A dword: R from byte 2, G byte 1, B byte 0; alpha (+0xfb) untouched.
  The slot holds the base colour saved at emission (op 0x91) *(inf: the pairing)*.
- More worked values (float32, keys at 1200 / 0000): 232 `weat/suny` 12:00 c (1.5490, 1.5608, 1.5412), 00:00 c2
  (0.7216, 0.7529, 0.9412); 232 `ev02` (flags 1) 12:00 (0.5255, 0.5961, 0.6000), 00:00 (0.4549, 0.5608, 0.5882); 101
  `weat/fine` 12:00 c (1.4745, 1.4863, 1.4431), 00:00 c2 (0.8000, 0.8196, 1.1176). 232 fine at 15:00 (t = 0.6,
  truncating lerp): c = (1.4706, 1.3647, 1.2471).
- Open: the crossfade's +0x14 countdown and the weather argument of FUN_10180380; where gen+0xc4 (the area id of the
  fog lookup, copied by the generator copy at 0x1005258c) is first set; which effects use 0x8f / 0x90 / 0x69 and with
  which base colours (how often the wrap shows).

## Effect spline paths (Vtx 0x3e, CMoSpline; fx/spline.rs, update op 0x34) (2026-10-22)

Vtx data: u32 N, from +0x10 N vec4 points (w = 1). FUN_10062c80 builds
a CMoSpline once per Vtx (FUN_10062bd0 / FUN_10062600; closed and uniform branches dead): cubic Hermite, Bessel
tangents, chord-length knots: c_k = max(|Q_k+1 - Q_k|, 0.01), c_-1 = c_0, c_N-1 = c_N-2, phantoms 2Q_0 - Q_1 and
2Q_N-1 - Q_N-2; a = c_k-1 / (c_k-1 + c_k), b = c_k / (c_k + c_k+1); m_k = ((1-a)^2/a)(Q_k - Q_k-1) + a(Q_k+1 - Q_k),
m_k+1 = (1-b)(Q_k+1 - Q_k) + (b^2/(1-b))(Q_k+2 - Q_k+1); segment = first with u <= its accumulated c/C, else the
last at t = 1. Emission 0x54 ([2] KeyFrame 4cc, [3] sampler, [5] Vtx 4cc): S[s] keyframe, S[s+1] sampler, S[s+7]
path, S[s+3..5] = p(0), pos += p(0). Update 0x34: u = t, or key(t) without override and fmod 1 above 1; pos +=
p(u) - S[s+3..5]; S[s+3..5] = p(u). Here the segments go to the GPU (update binding 8, `paths`, header + 4 vec4 a
segment; the slot holds first vec4 + 1). Test worked_paths: DAT 202 'lin2' and DAT 265 'a7' match the worked
numbers (below). zone-shot `--start NAME` starts a zone generator: 102 `--start hat2` pigeons fly along 'lin2'.
Corrections: S[0] is the keyframe, not the spline; gen+0xa0 = op[1] of 0x54 is the KeyFrame; op 0x15's
corners are its op[1] (always 0: the unit cube). f_la/mode/hato is started by its five op-0x52 schedulers
(section "Self-starting schedulers"). Not done: scheduler ops 0x26 / 0x27 (CMoPathDriveActorTask), CMoPathObject.

From the research notes:
- Resource: factory FUN_100702c0 case 0x3e, vtable 0x103213cc; init FUN_10070e50 copies the chunk to obj+0x20 (data
  offset d = obj+0x30+d); +0x20 FUN_10062ca0 clears the cache pointer. Data +0x04 the runtime CMoSpline cache, +0x08
  the runtime use count (op 0x54 adds 1; FUN_10062b70 takes 1 and deletes the cache at 0), +0x0c unused; no per-point
  tension, bias or time. Point accessor FUN_10062ba0 = list + ((i % N) + 1) x 16 (IDIV: a negative i gives a negative
  remainder); FUN_10062bc0 = point 0.
- CMoSpline (0x28 bytes, vtable 0x10320ef8): +4 n, +8 total chord, +0xc / +0x10 / +0x14 the x / y / z arrays (n + 2,
  phantoms at 0 and n + 1), +0x18 segment lengths (n + 1), +0x1c one 4x4 basis matrix per segment, +0x24 closed,
  +0x25 uniform. Every caller of FUN_10062500 passes closed 0, uniform 0. The cache is shared by every element on the
  same Vtx. Evaluation FUN_100628e0: w = (t^3, t^2, t, 1) x M_j, p = sum w_i P[j + i]; a negative u extrapolates in
  segment 0; N = 1 reads M[-1] (invalid data). The closed form above matches the matrix form within 2e-4 (retail
  computes in x87 with f32 stores; the SSE / 3DNow math classes, vtables 0x10321038 / 0x10321108, are assumed the
  same).
- Op 0x54's sampler (op+0xc, low nibble: 0 linear FUN_10053550, else eased FUN_100537f0); S[s+2] and S[s+6] unused.
  Survey (files 0..120000): 674 op-0x54 generators, N 2..51 (mostly 7), every one with update op 0x34 and expire op
  0x04; 27 name a KeyFrame (21 'k004' with Vtx 'line' in the hm_0 battle-effect DATs 33245..37899, 6 'f1pm' /
  'f2pm'); the sampler is 0 in all.
- Expire op 0x04 (FUN_1004d770) releases the use count. Elements removed without the expire stream leave the cache
  built (inferred: harmless).
- Generator-update op 0x15: the view-box translation is op 0x01's position plus point 0 of the Vtx at gen+0xa0 (the
  last of ops 0x4e / 0x4f / 0x54 sets it; for 0x54 it is op[1], the KeyFrame handle, 0 in data); the spline is not
  evaluated. Batched particles (FUN_10062cd0) take point this[5] (< 0: rand % N).
- Worked: DAT 202 hat2 'lin2' (N 12, C 622.3758): p(0.25) = (137.8889, -6.2966, 313.4352), p(0.5) = (70.5023,
  -4.3057, 178.0302), p(0.75) = (-27.9632, -9.8760, 111.9538); a pigeon (life 7500 ticks) reaches u 0.5 after 62.5 s.
  DAT 265 g006 'a7  ' (N 3, chords 3.2362, 3.6146): p(0.25) = (-492.9381, -170.8691, -233.2339), p(0.5) =
  (-494.5517, -170.8691, -233.7639). Keyframed: DAT 33291 hm_0/0441/g0b2 ('k004' (0, 0) (0.519217, 0.08) (1.0,
  1.24), Vtx 'line', N 13): at life 1 the key gives 1.24 -> fmod 0.24 -> (-0.3678, -0.3302, 0).

## Effects filter (config 0x92; FUN_100ac4b0 / FUN_100ac560, fx/tasks.rs effects_allowed) (2026-10-22)

Scheduler op 0x02 for an action task (task+0x90), off the
unattached-persistent path, asks FUN_100ac4b0(caster, target, cfg 0x92) with dolls as their owners; no means no
clone (running ones stay). Bit 0 ("All effects during battle") limits the filter to the player's status 1 or 3
(DAT_1046e0f8[DAT_10473572] +0x16c); table 0x10324fb4 rows: bit b = 1..16 hides when caster class & (1 << ((b-1)/4))
and target class & (0x10 << ((b-1)%4)) (you / monster / party / non-party PC -> the same four, labels group 0xb
message 148 + b); bit 17 "Screen shaking" has no row (the op 0x5f quake reads it via FUN_100ac540, except while an
event holds the player). Classes (FUN_100ac560; target the same << 4): 1 the player (vtable +0x304 = FUN_100a2cd0)
or the player's pet (FUN_101c2990 = DAT_1046e0f8[player+0x1f6], +0xa0 its actor); 2 entity +0x120 bit 13 (u8 @0x20
bit 0 of 0x00D / 0x00E); otherwise 4 when in your party's roster (FUN_100e5dd0 / FUN_100e5ec0, same party number) or
a dynamic-range entity (ActIndex >= 0x700) whose master (0x067 sub 3 @0x0C, +0x2a0) has +0x1cc & 4; 8 when not in
the roster. Also read by the Geomancer Indi aura (FUN_1008dfb0: the entity as both caster and target, 0x00D u8
@0x42). Here: Actors::fx_class, Effects::filter, 0x037 u32 @0x34 >> 3 = our pet's ActIndex (World.my_pet). Test
filter_rows.
- Since 2026-10-25 (2019 FUN_100ac560 read whole): class 4 = listed in roster mode 0 (FUN_100e5dd0(0): our party,
  ourselves first), or a dynamic entity (ActIndex > 0x6ff, FUN_1008ca20) whose master (+0x2a0, FUN_1008cb10) has
  +0x1cc bit 2, which FUN_1008cb80 sets for entities in roster mode 0; then 8 is added unless the entity itself is
  listed, so a party member is 4, a stranger 8, a trust of ours 0xc (both rows apply). The master comes from s2c 0x067
  kind 3 (2019 asm 0x1009b6ad: entity at ActIndex @6 with id @8 takes u16 @0x0C; LSB sends it to a trust's master
  only). Ours: fx::filter_class, Entity.master, FxActors.party; test filter_classes. Not seen live. The Indi aura:
  its section once done.

From the research notes:
- Addresses: 2019 FFXiMain.
- FUN_1018c7d0(0x92) returns 0xffffffff while the config store is not up (DAT_1061d174 == 0). It is called with 0x92
  only at 0x1004b12e (op 0x5f), 0x10058b17 (scheduler op 0x02) and 0x1008ff30 (the Indi aura), besides the Config page
  (load FUN_10190de0, which returns 0x12 rows; store FUN_10190e00) and the registration FUN_1018e330(0x92, 0, 4, 0, 0,
  -1, 0, 0) at 0x1018dc05 *(inf: default 0)*.
- Table 0x10324fb4: 12-byte rows {u32 bit, u32 caster mask, u32 target mask}, rows 0..16 (loop end 0x10325084); row 16
  is bit 17 with both masks 0 (never matches). The row after it (0x10325080) is unrelated data. Every caster mask is a
  low nibble and every target mask a high one, so testing both against one combined class word is exact.
- Config "Effects" (fxfilter): 18 rows, row r toggles bit r, label group 0xb message 148 + r; a set bit is drawn
  checked (sprite 88) and means hide. Message 0xa6 "Special actions started on/by others" belongs to another page
  *(not traced)*.
- Op 0x02 (FUN_10057000, asm 0x10058b09..0x10058b46): act = FUN_1005d560(task) = task+0x90; caster / target =
  FUN_100617c0 / FUN_10061820 (the handle pair at task+0x34, FUN_1003a890 / FUN_1003a8c0), a CXiDollActor (type
  0x10324740) replaced by its owner (doll +0xc4). The fast-forward copy FUN_100565f0 has no filter call, so a
  late-started scheduler's catch-up does not consult it.
- The bit 17 event hold, FUN_10085990(0): an event (DAT_10475440), player +0x128 bit 15, player +0x12c bit 13, or
  FUN_10093f10(0xff).
- Class 8 also takes a null actor, an actor with no entity, NPCs that are not monster-flagged and other people's pets.
  The player's pet is entity +0x1f6 (0x00D u16 @0x3C, cleared with mask @0x0a bit 5; 0x037 u32 @0x34 >> 3).
- Party roster (FUN_100e5dd0(mode) / FUN_100e5ec0): base DAT_104cd388; member records of 0x70 bytes at +0x57d0 + list
  x 0x8c4, 20 slots, order table +0x952c + list x 100, presence +0x9540 + (slot + list x 0x19) x 4; member +0x02
  name[16], +0x14 server id, +0x34 flags. FUN_100e5dd0 stores the mode (+0x97f8), resets the cursor (+0x97f4 = 1) and
  returns the first record refreshed with our data (name +0x365f0, id +0x365dc): the roster starts with us. Mode 0:
  list 0, members with ((our flags +0x97f0) ^ member +0x34) & 3 == 0 (the same party number: our party); mode 5: list
  0 unfiltered (the alliance); mode 1: list 1. Flags (FUN_100e62e0): & 3 party number, & 4 party leader, & 8 alliance
  leader, as 0x0DD's member flags *(inf: that 0x0DD / 0x0C8 fill it)*.
- Entity +0x1cc, rebuilt from scratch by FUN_1008cb80: 0x400 when +0x1fb is 2..99; 0x200 us; 0x01 a PC (id high byte
  0), else 0x02 an NPC or 0x10 a monster (+0x120 bit 13); 0x100 from +0x12c bit 13; 0x1000 from +0x12c bit 22, or
  0x800 when FUN_101c29d0(); +0xee 3 / 5 / 4 -> 0x20 / 0x80 / 0x40; 0x04 in the mode-0 roster (party), 0x08 in the
  mode-5 roster (alliance). This corrects "Talk" ("bit 2 NPC, 0x10 pet-like"): 0x02 is an NPC, 0x04 a party member,
  0x10 a monster.

## Effect fixes from the San d'Oria gate lamps; per-pixel point lights and soft alpha (ours) (2026-10-22)

Zone 101's gate tunnel at night (f_ro/mode/ligh/g_li): lights glr1 / glr2 / gll1 / gll2 (kind 0x47, 8 / 20, op 0x49),
glow meshes gl01..gl09 (MMB 'ltla', texture 'light   lanp', 70-tick lives overlapping, update 0x0e / 0x3f (key
'kogl') / 0x2e (30, 0)), glow sprites lk01.. / glk1.. (texture 'light', 256 x 256 DXT3 with alpha levels 0 / 34 /
68 / 102 dithered), and gin1: MMB 'san_' (2214 vertices, no texture, argb 30d08030, flags 0x08001000), the inner
tunnel's lamplight baked into vertex colours over the whole tunnel.
- A model's effect files asked for before the first zone set the DAT index were marked loading for good, so every
  scheduler lookup on the player retried forever (no swing, no hit reactions on the player; crits from DAT 0 only).
  lib_for now marks a file only when it can start loading it.
- Ops 0x2e / 0x48 (FUN_100499d0 case 0x1004a0a2; 0x1031e5b8 = 0.0, 0x1031e5fc = 1.0): d == 0 sets the fade 0 (no
  expire). 0x2e: d < rec[1] keeps it, rec[1] <= d <= rec[2] fades, else 0 and expire on rec[3] bit 0, so near is
  tested first (30 / 0 = shown inside 30). 0x48 ('H'): below rec[1] 0 and expire on rec[5] bit 0, fade in to rec[2],
  kept to rec[3], fade out to rec[4], else 0 and expire.
- D3DRS_ZBIAS 15 for the effect draw: -15 x 5e-6 in NDC depth in to_clip, as Wine's d3d8 maps it *(inferred: D3D8
  left the scale to the driver)*. Without it wall decals z-fought.
- Not retail: scenery point lights per pixel (zone.wgsl point_lights from the fragment shader, the placement's slots
  passed flat): the D3D8 term with the distance floored at 1 and a (1 - (d/R)^4)^2 window instead of the hard cut.
  Per-vertex lighting drew triangles of light on the tunnel's coarse walls.
- Not retail: effect textures dithered between at most 8 alpha levels (DXT1 on / off, DXT3 4-bit; dither = at least
  15 % of covered texels a local alpha extreme on both axes: retail 30261006_0 light is 64 x 64 DXT3 with 7 levels,
  20 %; hit sparks under 10 % stay sharp) get colour spread two texels
  into the clear ones and the alpha blurred (3 x 3 box three times) at upload (render/effects.rs soften_alpha); the
  dither between the levels showed as grain at today's resolutions.
- Left as retail: gin1's baked shell still draws triangles of light (Gouraud over large triangles) and the ltla
  glows cut straight into pillars. zone-shot now keeps one effects renderer for both frames (meshes upload once);
  FFXI_FX_OPS=NAME, FFXI_FX_TEX=SPRITE and FFXI_FX_MESH=1 (with FFXI_FX_LIST) dump streams, a sprite texture and
  the effect meshes.
- Parked (the user chose retail's look for now; not done, may come back): B, real lamp lights in place of baked
  shells. Lamps = zone glow meshes textured "light..." (the ltla glows), merged by position, skipping any within
  ~4 yalms of a kind-0x47 data light (the door lamps). Each gets a light 0.7 yalm out from its wall (Ground::raycast
  in 8 horizontal directions finds the wall) whose colour, range and live intensity come from the nearest data
  light's table entry on the GPU, so dusk / dawn and fades follow the data. Untextured additive MMB shells in the
  same generator folder as such glows (gin1 'san_') are not drawn. The extra lights (nearest 64 to the camera) go in
  a second storage buffer on the zone globals (binding 2: count, then position + template slot), summed per pixel
  in point_lights and offered to actor_lamp. C, soft particles: depth_view gets COPY_SRC; the effects draw copies
  the scene depth before its first pass and binds it as group 2 (texture_depth_2d, a 1 x 1 cleared dummy without
  one); fs fades the alpha of flag-27 elements (sort key + 400: glows and light volumes) by
  sat((scene distance - fragment distance) / 1 yalm), distances from NDC z with the draw's near / far. Only flag 27,
  so footprints and other flat decals keep their look.

## Event schedulers run in the effects engine; the level-5 crystal scene (2026-10-22)

- Event opcodes 0x45 / 0x62 / 0x9f / 0xbb / 0xc5 / 0xcd / 0xd0 / 0xd5 start the same CMoSchedularTask as the
  effects (the stop family 0x52 ... ends it). The event screen runner kept only ops 0x04 camera, 0x0f fade and 0x10
  crossfade; now every event scheduler also goes to fx (Effects::on_event_scheduler / stop_event_scheduler, a file +
  4cc task on the event's actor pair), which runs its generators, sounds and motions. Inferred: the camera ops stay
  with the runner until the two are merged into one task list.
- Zone 230 event 0x7553 ("The crystal resonates deep within your soul!", level 5): zone_env #541 (op 0x34,
  FUN_10184380, area environment: not handled yet), npc 0x25f moved to (-400.0, -19.1, 372.4), motions wap* from
  motion file #3860, sched_play_c7ef #61 'str0' = DAT 51244: generators g101 (screen quad) and gds0 (screen
  distortion rings); cameras s063..s070, s159 from file #760 (DAT 71107) looking at (-400, -23, 372).
- The set itself is npc 0x25f's model 2959 = DAT 0xca53 + 1459 = 53254 (FUN_100c3220's mapping matches
  dat::npc::model_file), absent from every VTABLE of this install: models 2957 and up (and 2442, 2443, 2477) are
  missing, so the install is older than the server's data. Needs the game files updated.
- zone-shot --sched FILE:TAG starts an event scheduler in the effects; FFXI_NEAR=X,Z prints the zone's placement
  bounds and the placements near a point.

## Dolls take only their task's clones (2026-10-23)

- Scheduler ops 0x15 / 0x16 / 0x22 / 0x23 (FUN_10057fb0 cases; doll FUN_100abea0) call FUN_10062d50 with ECX = the
  running task (asm 0x10058b82 MOV ECX,ESI): it walks the actor's attached list and moves only CMoGeneratorClones
  whose +0xf0 is that task. Ops 0x17 / 0x18 move them back (list +0x68, FUN_1003b7b0). Ours moved every instance on
  the actor: a trust's appearance scheduler (eifa, from the cast finish's shfa) dolled the caster and took the
  cast's fa01 / fa02 / 5061 with it, so stfa's stops (0x5f nefa, 0x2d fa02 / fa01, 0x1e 5061) missed them and the
  casting sparkles never ended.

## Effect element life: GPU and CPU in step (Bastok smoke flashes, 2026-10-23)

- FUN_10043ca0 (2019 build, all.c ~49361): life -= dt, then expire / delete at life < 1.0 before the update stream
  (FUN_100499d0), so retail never samples t above 1 - 1/max_life on a dying element (flag 0x20000000 elements are held
  at life 0 instead). Many alpha keys rely on it: they end (0.99999988, 0) (1.0, 1.0), a spike only t = 1 reaches.
  Seen in DATs 330, 331, 334, 335, 337..341 (brsk / skah: Bastok Markets' chimney smoke brs1 / brs2, sk06..sk13;
  awat, tk01, lint, aalf, malf, gsaf, site, awaa, bukb, jkat, ptaf, hatm, fwsa, ptsc, paaf).
- Ours had the GPU decrement a new element on its spawn frame while the CPU's lives had already run, so the GPU was a
  birth frame's dt ahead; an element born on a long frame (dt >= 1 tick) reached GPU life <= 0 while the CPU still
  kept it and drew at the spike's alpha 0xff (additive 0x48 blend: a white puff for a few frames).
- Fix: add_elem's full write sets CTL_LIFE_SET (no decrement on the spawn frame); effects.wgsl update and update_ref
  hide an element whose life drops under 1 and skip its stream (FUN_10043ca0's order).

## Effect sound op 0x6b: the Sph name is at op+4 (2026-10-23)

- FUN_10048220 (link pass, all.c 53240): `case 0x6b: if (op[2] == 0) op[2] = *FUN_10072290(.., 0x4a, op[1])`: the
  chain's 4cc is word 1, word 2 only takes the resolved handle (emission 0x100501c9: +0x198 = *op[2]; per frame the
  element sits at the camera + the chain's nearest point, all.c 39069). Ours read word 2 (0), which matched any Sph,
  so every 0x6b sound rode the folder's first chain: 63 of 160 uses in DATs 100..399 (33 zones) on the wrong chain.
  East Ronfaure (DAT 201 f_ro/effe/sep1): skw1 se 2058 on kaw1 (north), skw2 se 2004 on kaw2 (east river), skw3 se
  2028 on kaw3 (the stream by the gate), far 40, looping; the waterfall steps sta / stb se 2003 have no 0x6b. A
  name missing from its file (DAT 170 'seal') leaves the sound at the generator.

## Model-file generators: the stop match, var 0x3a, op 0x9a (Raminel's dust, 2026-10-24)

More from the research notes at the end of this entry.
- FUN_10083970 [FUN_10085060] restarts a model file's 0x1000 generators when the file comes in (before `init`) and on
  un-hide, gated by vtable +0x124 = entity +0x130 bit 1 (FUN_10084a10, the same in all 16 actor vtables). The bit is
  set only for ship ids {0,1,2,5,6} and by scheduler op 0x9a (u32 @8 & 1). So skeleton NPCs pass, and Raminel's km00
  (model 2474, file 52769) starts in retail too.
- Retail then stops it: `init` -> op 0x57 `mse0` -> var 0x3a == 1 ? `ids1` (`strt`) : `ids0` (`stop`, op 0x2d km00).
  var 0x3a = actor1's sub-animation (vtable +0xa4, +0x8a5 & 3), read in FUN_10061950 before any action. 361 NPC
  model files use this ids0 / ids1 pattern; the names are model-local (nothing in FFXiMain builds them).
- FUN_10052a50 (op 0x1e / 0x2d stop): actor1 null = every clone of the generator; else clones on actor1 whose actor2
  is null or equals the task's actor2 (asm 0x10052b38..51). Ours had the actor2 test reversed, so `init`'s stop (a2 =
  the actor) never reached the (actor, none) model clone.
- Fixed: stop_generator's match, var 0x3a without an action, op 0x9a as an entity flag that keeps model_generators
  off. Live: Raminel walks without the smoke. 257 model files had stops that silently missed and now work.
- Not done: the un-hide restart (FUN_10084320 re-runs FUN_10083970; ours never restarts).

From the research notes:
- The +0x124 gate (entity +0x130 bit 1) is set by the XiModelActor constructor for ships whose entity +0xf8 is in {0,
  1, 2, 5, 6} (table 0x1035d648; skipped for +0x16c == 0x37) and by op 0x9a: 48 model files set it in `init` (760,
  1106..1144, 1316, 1336, 1790, 1791, 2915, 3614..3628), 4 clear it (282, 283, 290, 291). Open: the 1106-type files
  rely on 0x9a and have no stop in `init`, so their generators would run from load unless the actor is hidden then
  (not traced).
- FUN_10083970's walk: every type-5 node under the file, sub-folders included, skipping +0x1a bit 2 (clones); at most
  128 starts (more: a debug print). A PC's race skeleton file does not go through it (FUN_100cecd0 -> FUN_100cd710),
  only the part files.
- Vars 0x3a..0x3e need no action (0x3b vtable +0x254, 0x3c entity +0x124 byte 1, 0x3d / 0x3e entity flags); only 4 and
  0x11..0x39 read the action.
- Of 458 model files with 0x1000 attached generators: 46 never stop them (lamp carriers 1501..1505, flowers 724..734,
  fires 1268..1302 ...), 257 stop them from some scheduler (`stop`, `dead`, `kill`), 52 use op 0x9a.

## Bard songs: ops 0x76 / 0x77 and the range slot (2026-10-24)

- caso / shso run op 0x76 / 0x77 (asm 0x1005adb5): `lc` / `ls` + two digits of actor +0x886 (the range part file's
  info byte 0xe, FUN_100d0b50 case 8; vtable +0x3d8 = &+0x878) on actor1's own files, a plain child; mode 1 above 2
  -> 0, mode 2 not 11 -> 10, nothing while moving (+0xf8).
- lc00 sings (face file `vsng`: se 21003..21008 by race / sex), lc01 wind `sefl` se 21001, lc02 string `sehp` se
  21002, at t60; stso t30 `kf&h` / `ksng` cut them.
- Retail loads all nine look slots, id 0 included; ours now loads the range slot (class only, its wep2 mesh left
  out: `init` hides it). Without a range file the first part file's info byte 0xe >= 0 is the class (FUN_100cf210).
- Live (Lnxcsfix BRD 20, Valor Minuet on self, null output): se 21005 from 1 s into the cast until its stop 0.5 s
  after the finish, then 20069. Before, the song was silent until the finish.

From the research notes:
- Packets (LSB): the start is 0x028 category 8 with the 4cc "caso" (interrupt "spso"), the record value the spell id;
  the finish category 4, record animation 393 -> effect file 0xaf0 + 393 = 3193 (Valor Minuet). `caso` is in every PC
  skeleton (7072, 10248, 13424, 16600, 19776, 23176, 26352): t0 op 0x76 mode 1, t0 op 03 `ner5` (the casting ring).
- Op 0x76 / 0x77: actor1 and actor2 unwrapped from dolls (either missing: nothing); mode other than 1 / 2 (the ranged
  `calg` / `shlg`, mode 0) keeps k, k < 0 nothing. The lookup FUN_100ce480(a1, 7, name, -1, 0, 0): the actor's
  motion-file list (vt +0x400), then the model's file (vt +0x1dc); no part files, no DAT 0. Found: FUN_10056bb0 starts a
  plain child (the parent goes on) with the parent's action, +0x144, and its speed when +0x142. a1 +0x7c4 is cleared
  before and set to the name after (inferred: a record of the last lc / ls; nothing here reads it).
- The class: FUN_100d0b50 case 8 sets +0x886 from the range file unconditionally; FUN_100cf210 takes the first loaded
  file's byte 0xe >= 0 while +0x886 is still < 0 (skeletons and other parts carry 0xff). Hume M range files (base 9416):
  ids 0..21 and 159..255 empty, class 0; bows / crossbows / guns 3..6; wind class 1 (64..71, 84, 105, 111, 116, 124,
  135, 136, 150, 153); string class 2 (72..81, 100, 110, 128, 131); handbells class 11 (113, 121). Range files hold the
  wep2 mesh and `lgin` / `lgot` / `kalg` / `selg` / `eflg`.
- Schedulers (7072; every race the same shape): `lc00` (114 ticks) hides wep0..2, op 05 `sk1?`, t60 op 57 `vsng`; `lc01`
  / `lc02` (800) op 89 800, op 03 `hwso`, `sf0?` / `sh0?` 60, t60 op 02 `sefl` / `sehp`, `sf1?` / `sh1?` 740; `ls00`
  (104) op 5f `lc00`, `sk2?`, t60 op 57 `ksng` (not in Elvaan F 16600); `ls01` / `ls02` (98) op 5f `lc01` / `lc02`,
  `hwso`, `sf2?` / `sh2?`, t25 op 1e `sefl` / `sehp`; `kf&h` op 1e `sefl`, op 1e `sehp`.
- `vsng` / `ksng` are in the face part file (folder `pc_s`: generator `vsng`, schedulers `vsng` = op 02 `vsng`, `ksng` =
  op 1e `vsng` wait 10; the SeSep one folder up). `sefl` / `sehp` generators sit in the skeleton file, their SeSeps in
  DAT 0 syst/acti; attach word 0x11, element life 30 (plays once), op 0x4c near / far 0. SeSep: @8 the se id, @0xc the
  length of trailing note bytes (bit 31 clear: no loop) that nothing on PC reads (inferred: a PS2 leftover). Lengths:
  21001 12.05 s, 21002 12.64 s; `vsng` 21003 Taru F, 21004 Taru M, 21005 Hume / Elvaan M, 21006 Hume / Elvaan F, 21007
  Galka, 21008 Mithra (about 12 s each).
- Finish: `stso` (DAT 0, ner5 folder): op 5f `ner5`, op 2d gn52 / gn51 / gn50, t30 op 57 `kf&h` and `ksng`; 3193 `main`
  t0 op 3c `shso` (op 03 `stso`, `eis6`, op 77 mode 1 -> `ls0K`, op 3b `waso`), per target `hit1` t30 se 20069. The
  interrupt `spso` does not kill `lc0K`: one before t60 still lets it start its sound at t60 (as the data reads; not
  seen). No BGM ducking or song special case in the client (none of these 4cc or se ids is an immediate in the code;
  inferred).
- With the range slot loaded, ranged attacks run their files too: `calg` op 0x76 mode 0 -> `lc03`..`lc06`, `shlg` op
  0x77 -> `ls03`..`ls06`; geomancy `cage` / `shge` (mode 2) -> `lc10` / `ls10`, or `lc11` / `ls11` with a handbell.
- Not done: op 0x89 (FUN_1005f450: actor +0x840 bit 1 and its x / z recorded for dur ticks; inferred: holds the actor in
  place). Retail loads main / sub id 0 too (the fists file 8392 holds `se h`, `ef h`, `skaz`, `sinr`); dat/character.rs
  skips them as parts (not checked live).

## Scheduler op 0x05: the motion rate (2026-10-24)

Corrects "Scheduler op 0x05 (motion) and what ends it"; more from the research notes at the end of this entry.
- FUN_100cb8e0's second argument (op 0x05 f32 @0x10) is the queue entry's weight (+0x1c; FUN_1001a400 blends it into
  the region queue +0xc, which only the overlay regions 5 / 6 use as their pose weight), not a speed. The third is
  the rate (+0x28 via FUN_10019a40). FUN_10019ab0 advances `frame += ticks x speed(+0x36) x 0.5 x rate`.
- FUN_10057000 case 5 (asm 0x1005bc95..0x1005bcd9; 30261006_0 0x1005cc45..0x1005cc83): `rate = 2 x frames /
  speed (the first matching chunk: the scheduler's scope, else the actor's files) / (i16 @6 x task speed)`, or 1
  when that length is <= 0.01 or no chunk is found. So an op 0x05 motion always spans its u16 @6 x task speed
  ticks. Region-digit names take the same rate unguarded (FUN_100cb4a0).
- u16 @0x1c: entry +0x20, the fade-out ticks when the count ends in regions >= 3 (FUN_1001a760). u32 @0x1c >> 28:
  1 = the first half (wrap at (frames + 1) / 2 - 1), 2 = the second half (start at (frames + 1) / 2): `@tr0` /
  `@tl0` walk steps (not modelled).
- Raise: 0x028 category 4 actor = target = self, animation 511 / 512 / 496 / 847 (files 3311 / 3312 / 3296 /
  3647). `main` holds actor2 (op 0x20, 230..320) and runs the skeleton's `stnd` on it (op 0x2e lock 176; op 0x05
  `std?` 200 ticks: the float-up). Elvaan M's std is 51 frames at speed 1 (102 ticks natural), so it plays at rate
  0.51. LSB sets status 0 2 s after the accept; the hold delays it past `std`.
- Op 0x2e (FUN_10061360) / 0x2f (FUN_10061500): timed actor locks, vtable +0x30c / +0x314 for dur x speed (+0x30c
  = FUN_100a8e80, counter +0xfc). The end of op 0x2e runs FUN_100c8970: +0x7d8 is cleared unless the status motion
  is idl / dl1-3 / ltb / lt1-3 / cor / rx1.
- Ours: actmotion::op_rate; one-shots end by real ticks; the engage and death motions take the same rate.
- Live: the Hume M raise `std` ran 3.35 s (200 ticks), as the user had seen it too fast before.

From the research notes:
- Raise effect files: Raise (511) 3311 holds actor2 230 ticks, `stnd` at t29, `mdam` t243; Raise II (512) 3312 260 /
  t57 / t265; Raise III (496) 3296 268 / t64 / t258; Arise (847) 3647 320 / t64 / t320. The spell's file (3295 for
  Raise III: op 0x20 234, `mdam`) has no stand-up.
- `stnd` (every race skeleton, identical): op 0x2e 176, op 0x05 `std?` u16 @6 200, f32 @0x10 1.0, @0x14 1.0, blend 0,
  u16 @0x1c 20, count 1. std natural length: Elvaan M 51 frames at speed 1.0 (102 ticks, rate 0.51), the other races
  51 at 0.5 (204, rate 1.02).
- Op 0x05 lookup: a name ending '?' first in the scheduler's scope (FUN_1005d540 -> FUN_10071610, type 0x2b,
  3-byte mask), skipped for `ded?` / `cor?` when FUN_10081b30 is 0; else the actor's files (FUN_100cc210: model +0x400
  / +0x1dc, then the +0x7e4 list).
- Rates (natural / length): Elvaan M ms0? / mn0? 0.45, mb00 1.76, mi10 0.65, mw20 1.89, mn20 0.42, `@tr0` / `@tl0`
  wlk0 1.67 and idl0 0.57, lc0x 1.6, ati0 0.84; Hume M rx10 1.29, wlk0 1.58, idl0 0.5; emotes, talk and `ded?` within
  5 %.

## Effect lookups: failed files and the +0x298 order (2026-10-24)

The first open item of "Cast tones and the sound grace" (sound.md).
- A DAT whose load fails is remembered (Effects.failed): actor lookups pass it by, a file start ends at once, and
  model generators start from the files that did load. Before, the failed id stayed in `loading` for good, every
  lookup on that actor waited on it, and a pending st?? / sp?? was dropped after 600 ticks: the cast's stop was lost.
- vtable +0x298 (FUN_100cce00, CXiSkeletonActor 0x10330f40 + 0x298) looks in FUN_100cc440 (the motion files, then
  the model's) and DAT 0, never the part files. Ours uses that order for the cast starts, cast_state's st?? and
  0x038; ops 0x09 / 0x57 / 0x85 keep part files first, the others after the motion files.

## Level up / down effects and the jingle (2026-10-25)

- LSB sends level up as s2c 0x02D message 9 (GP_SERV_COMMAND_BATTLE_MESSAGE2, CHAR_INRANGE_SELF). FUN_100c3480 (the
  battle message queue) treats messages 9, 0xb, 0x32, 0x2cf, 0x2d (only with actor +0x210), 0x32b, 0x32d specially:
  after a wait (state 0 -> 600 ticks, state 1 on the actor's +0x170, not traced) it calls the actor model's vtable
  +0x2c4 (FUN_100a9700: prints the text through FUN_10127c00, then FUN_100a98d0 runs file 0xaf0 + id "main") with id
  DAT_1035d570[kind * 4 + language]: level up 0x1fe (3310), level down 0x1fd (3309), merit point 0x2fe, job point
  0x3a0, master level up / down 0x3f8 / 0x3f9; with actor +0x210 set level up 0x388 and message 45 0x389.
- DAT 3310's main: op 0x22 doll, g0s0, op 0x4a '0007', g000 ... g001, op 0x03 'mdam'. Op 0x4a (FUN_10057fb0 case 0x4a)
  is op 0x0b's sound (at actor2) only when actor2's vtable +0x304 (FUN_100a4640: the player's actor) holds: the
  level-up jingle (sound 7) plays for our level up only. Ours had no op 0x4a.
- The doll (FUN_100abea0) copies the actor's two matrices, its scale and its 48 attach points at that moment; every
  generator of 3309 / 3310 attaches to actor1 (mode 1), i.e. the doll.
- Live (Lnxcsfix, !givexp 4800 / !takexp 4800): message 9 ran 3310 with "Level Up !!" and sparkles and sound 7;
  message 11 ran 3309 ("Level Down..."). The user: both look wrong while the character moves (retail has a
  "ghosting" look); not resolved yet. The +0x210 variants and the queue wait: done (section "Actor flow").

## Level up / down ghost trails: following dolls, op 0x45 frames (2026-10-25)

- Scheduler ops 0x22 / 0x23 differ from 0x15 / 0x16 only in FUN_100abea0's third argument (1): bytes doll +0x424 /
  +0x425 / +0x426. The doll's vtable +0x20 (FUN_100ac0f0) then moves its position (+0x404, vtable +0x1bc) to the
  source actor's x / y / z each frame and its 48 copied points (+0x104.., vtable +0x1c4) by the same delta. The
  rotation (+0x414) and the pose stay as copied. Ours: Doll.follow takes the actor's matrix translation; dolls keep
  their points 0..0x2f (the actor's at the time).
- DAT 3310 (level up): g000 emits the "Level Up!!" text (lvu1, life 150) with emission op 0x44 g004 and update op
  0x25, so the element runs g004 every frame. g004 (lvu1, life 30, op-1 flags 0x800001, op 0x45) copies g000's frame
  into each element (0x800000): the copies stay where they were emitted and fade, the trail along the path walked
  (the user's retail shot). g001 (lvu4 every tick, op 0x3c g002) and g002 (op 0x45) are the other generators.
- DAT 3309 (level down): g000 (lvd1 at point 0, y -0.7, falling 0.02 a tick) runs g001 every frame the same way. g001
  has no 0x800000: op 0x45 copies g000's attach fields (point 1 becomes point 0) and actors, so each copy sits at the
  falling text's local position in the same frame and rides with the character: the smear above the text in the
  user's retail shot. Ours had kept g001's own point 1, a second copy a body height away.
- Op 0x45 (MODLOG "Emission op 0x3c and op 0x45") is now complete: FUN_1003b900 copies the parent generator's attach
  word (mask 0xfdffff) and actors; under 0x800000 the element's snapshot becomes the parent element's frame (and the
  scale vectors); without it a frameless element borrows the parent's frame slot, kept alive while borrowed. The GPU
  readback now returns each element's local position (back words 13..15), which op 0x45 adds; it was zero.
- fx-shot takes --file N (that file's "main" on the caster) and --walk x,y,z (caster movement a tick).

## Scheduler op 0x29: the whole model colour (2026-10-25)

- Op 0x29 (FUN_1005f6c0, CMoActorColorDriveTask) drives the actor's ARGB model colour (+0x660, vtable +0x2c / +0x30)
  from its current value to u32 @8, not only its alpha. The skeleton draw (2019 FUN_100c9da0) passes +0x660's RGB
  with the computed alpha to the mesh draw FUN_1002a8c0 as the vertex colour, which lighting takes as the material
  colour of the ambient and diffuse terms (COLORVERTEX, material source COLOR1), then MODULATE2X: 0x80 = 1.0.
- Level down (DAT 3309) runs op 0x29 to 0x80000000 over 40 ticks at the start and back to 0x80808080 at tick 90: the
  black silhouette in the user's retail shot. Ours faded alpha only.
- Ours: Actor.rgb (bytes, 0x80 = 1.0) faded with the alpha (Fade::argb); the pose header's second row carries it
  (area, r, g, b) and lit_actor multiplies the ambient and diffuse terms (not the cloth emissive) by it.
- FUN_1005f6c0's other colour (param 6 = 1, ops 0x46 / 0x47: the overlay colour +0x74c) and the
  CMoLockColorDriveTask check: done (section "Colour drives: op 0x88's lock, op 0xa0, drives with their scheduler").
- The user checked level down's text height against retail again: ours is right (start 0.7 above point 0, the feet;
  elem +0x128 from op 0x72 is only the sort key, FUN_100440d0).
- A zone load makes every actor anew in retail (FUN_10093720 zeroes the 0x901-slot entity table at DAT_10480af0), so
  the player's model colour starts at 0x80808080. Ours keeps the player's actor for its model, so it carried a warp's
  colour over: Home Point (event 0x2200, DAT 70611 `main`) and Instant Warp end on op 0x29 to alpha 0, and the player
  zoned in invisible (user, 2026-10-25). The zone-in now resets the kept actor's colour, its colour drive and the
  +0x204 scale. Live: Instant Warp on Lnxcsfix (home in the same zone), invisible before, drawn after.

## Relogging: the effects' GPU caches (2026-10-25)

- The user's report: after logging out and back in without restarting, the sky and hit effects drew wrong (stretched
  cloud textures over the sky, broken sparks). EffectsGpu (App-level) cached bind groups by (library, texture) and
  meshes by mesh id, both indices into the World's effect registry; a new World starts a new registry at 0, so the old
  session's textures and models came back under the new ids. The World's EffectsGpu is now dropped when a World starts
  (the lobby's LobbyFx owns its EffectsGpu and was not affected). Not yet seen relogged live.
- Open: the gray select screen on the same relog (the select scene loaded, effects and 24 textures, but drew nothing).
  Found and fixed (next section): the window frame style.

## Effects audit: fx-sweep (2026-10-25)

- `vana-client fx-sweep --out F.tsv [--kinds ws,mob,spell,ja,item] [--mob-models TSV] [--only CAT,ANIM]` runs "main"
  of every effect file 0x028 would start (FUN_100a7380's base + animation: 3 weapon skill, 4 spell, 5 item, 6
  ability, 11 mob move with the 0x200 / 0x600 / 0x800 bases) headless against stand-in actors: a Hume at the origin and
  a monster 4 ahead. Mob moves are cast by a model that uses them (the TSV: animation, LSB look hex, from mob_skills,
  mob_skill_lists and mob_pools). A file runs until no task, no pending load and 30 ticks are behind it (900 at most).
- Registry::audit records, per file: task ops that fell to the default arm (motion ops played by combat.rs are not
  gaps), generator / emission stream ops not handled, schedulers and resources not found, and the attachments started
  (mode, caster point, target point). F.tsv has a row per file; F.summary.txt ranks every gap by file count with
  example file ids. `--only` also prints the schedulers' ops.
- First full run: 5564 files. Largest gaps: task ops 0x01 (4271 files), 0x2e, 0x56, 0x2f, 0x1f, 0x75, 0x69 / 0x6a,
  0x2a, 0x40..0x47 (the actor shine overlay, not transforms: see "Effect motions from the effect file"); stream 1 ops
  0x56, 0x32, 0x55, 0x3a, 0x08, 0x46, 0x43, 0x42; stream 0 ops 0x5d, 0x0f; the special attach points 0x30 / 0x31.
  Taken up in the entries "Scheduler task ops", "Effect stream ops" and "The actor shine overlay" below.
- 908 "main not found": LSB mob moves 0xc00..0xcdb and 0xedc..0xefe land on model data (0x14b07 + 0xc00 = 87815:
  textures, skeleton motions), not gaps. 644 item and 14 ability files are effect files with other entry names (4972:
  goal / kill / open / clos; 56695: str0 / str1 / dis0..2 / trg0): which of their schedulers retail starts is not
  traced yet. `dat-info ID --all` lists every chunk.

## Effect motions from the effect file; posed attach points (Pollen, 2026-10-25)

- The user (checked against retail): the bee's Pollen did not spin, and its golden burst sat at the bee's feet.
- The spin is op 0x05 `wz00` (then `wz10` hover x 6, `wz20` settle), motion chunks (type 0x2b) in DAT 3979 itself.
  FUN_10057000 case 5 (cur FUN_10057fb0) looks a motion up in the scheduler's scope first, then in the actor's
  files; ours only searched the actor's. Now op 0x05 checks its library (exact name, or `abc?` as any region
  digit); when found in a file the actor lacks, Effects::effect_motions asks the client to put that file on the actor
  (actmotion Kind::Effect, client Actor::fx_files) and the op waits until it is there. The file comes off when no
  live task that asked for it remains (task uid, swept after step_tasks). A file the actor already has (its model,
  a skill file) plays as it is. `wz00` turns bone 1 (the body root) about 720 degrees over 44 ticks while it rises.
- Attach points read the drawn pose (FUN_100d4560 -> FUN_1002c400 / FUN_1002a780: the bone matrices the skeleton is
  drawn with); ours read the rest pose, and every bee motion lifts bone 1 about 1.2 x scale. FxActors::point now uses
  the CPU pose (Actor::bones) for actors in Effects::posed_actors() (live attached instances, tasks, pending starts,
  dolls), computed in the actor loop like the locked camera's, and cleared otherwise. Point 2 is the root plus its
  offset (no bone, no pose). Seen live by the user: the spin and the burst on the bee ("Perfect").
- Attach point specials (FUN_1003ba20): 0x30 is the ground under point 0 (a segment from 1 above to 6 below,
  FUN_10181590; Actors::ground_hit over Ground::raycast); retail's miss is (0, 0, 0), ours keeps the position. 0x35 is
  the actor position (retail: y on the water surface while wading, not kept); 0x3d..0x7f are point k (they all were
  point 0).
- Scale vectors (FUN_10053e60): the source nibble & 3 picks the axes, 0 uniform, bit 0 x and z, bit 1 y; ours switched
  on (nibble - 1) & 3 (about 140 generators in 60 files had the wrong axes).
- Not done from the specs yet: ops 0x40..0x47 (the shine overlay: an additive, camera-normal mapped texture pass with
  U / V scroll and colour fades; Pollen's green wave), op 0x7b's two-point offsets, 0x33 and modes 7 / 8 at start
  (attach_now has no Frame), the spin ops' attachment rebuild.

## Scheduler task ops: holds, locks, loops, flow (2026-10-25)

- Holds (FUN_100601f0, the busy +0x11c the status changes wait for): 0x56 every record's target (without an action,
  0x20 on actor2), 0x1f actor1, as 0x20 actor2. No reactions (+0x80, FUN_100607e0): 0x07 actor1, 0x08 actor2; 0x59 is
  both on actor1. Effects::holds carries the kinds (HOLD_STATUS, HOLD_REACT). Without 0x56 a target killed by a skill
  fell up to ~165 ticks early (3430's per-target tgt0 and its 0x20 start late), and on area moves every target but
  the first was unheld. +0x80's re-pick skip (FUN_100c83c0): done (section "Actor flow").
- 0x2e: actor1's move input for dur x speed (+0xfc; FUN_100a5ec0 skips FUN_100a6240, the local player's walk, keys,
  pad and autorun). Effects::rooted (ended with its time or its scheduler), our player only; the end's
  status-motion restart (FUN_100ca9b0) done (section "Actor flow").
- 0x2f: actor1's facing for dur x speed (+0x838: FUN_100c63d0 skips the heading ease, FUN_100ab880 leaves the
  rotation of network updates alone). World::face_locks; the entities' yaw ease is skipped while locked.
- 0x2a: op 0x29's model colour drive on actor2.
- 0x73: the child loops (FUN_10055cc0 with 1 -> +0x141; FUN_10057c20 restarts it at its end with speed 1.0) until
  killed: Task::looping, restarted the step after its end op (as end-stream loops, section "Self-starting
  schedulers"). 57 uses in 20 files (lpo0 / lpr1 ..., mostly items).
- No cases in FUN_10057fb0's switch: 0x01 (opens most schedulers), 0x50, 0x74, 0x69; 0x7f and 0x86 write fields
  nothing reads. 0x6a and 0x67 reached in the main flow kill the task (vtable +0x18); 0x64 / 0x65 take their blocks
  as before (the wrapper 0x69 .. 0x6a around conditional schedulers was what reached the default arm).
- TexInfo (kind 0x0a): the current loader (FUN_10073430, cur all.c 86283) makes one beside every IMG chunk (types 0x20
  and 0x1b), same 4cc, pointing at the image; no DAT has the chunk type itself. So ops 0x40 / 0x41 / 0x54 / 0x55
  (the shine overlay) and emission op 0x55 resolve their texture by an IMG 4cc in scope.
- The weapon-skill sweep after this: 0x75 (weapon hide / show), the shine ops, stream 1 ops 0x43 / 0x56 / 0x32 left.

From the research notes:
- Helpers (cur): actor1 FUN_10062770, actor2 FUN_100627d0, the action (task +0x90) FUN_1005e510, record count
  FUN_1005e320, record i's target FUN_1018c980, an actor's entity (+0x70) FUN_1005e2e0, its status (entity +0x170)
  FUN_10084390, sub-task alloc FUN_1005e040(size); ticks = (float)dur x task +0x9c, truncated (FUN_1005e590). Timed ops
  make a small sub-task (vtable +0x18 kills it) that counts down by the frame ticks (DAT_1047bfa8 +0xeb0) and undoes its
  effect in its dtor; sub-tasks are children of the scheduler task.
- 0x56: the hold is sub-task FUN_100601f0 (ctor FUN_10083300 -> FUN_100a4140, busy +1; update FUN_100602a0; dtor
  FUN_100602d0 -> FUN_100a4160). 91 audited files have 0x56 and no 0x20.
- 0x07 / 0x08: sub-task FUN_100607e0 (0x7c bytes): vt +0x160 (FUN_100832d0, +0x80 += 1), dtor FUN_100608b0 vt +0x164
  (-1, floor 0). Readers of +0x80: FUN_100cdd60 (the op 0x25 / 0x21 hit reaction), the function at 0x100cdf00 beside the
  guard FUN_100cde70 (a reaction, inferred), and FUN_100c63d0 / FUN_100c83c0 (the status / move motion choice).
- 0x2e: sub-task FUN_10062310: vt +0x30c(1) (FUN_100aa8b0, +0xfc += 1); dtor FUN_100622c0 then FUN_100ca9b0. The only
  reader, vt +0x310 (FUN_100a46c0), is called from FUN_100a5ec0 on the player's branch: FUN_100a6240 (keys, pad axes,
  /follow) runs only while actor +0x88 bit 0 is clear and +0xfc == 0. FUN_100ca9b0 keeps the status motion when its
  first three letters are idl 1dl 2dl 3dl btl 1tl 2tl 3tl cor rx1, else +0x7d8 = "    " (re-picked next frame).
- 0x2f: sub-task FUN_100624b0: vt +0x314(1) (FUN_100d5460, +0x838 += 1), read by vt +0x318 (FUN_100a4a10) in
  FUN_100c63d0 (the heading choice and its 0.125-a-tick ease of +0x61c) and FUN_100ab880 (a network position / heading
  set leaves the rotation alone).
- 0x64 / 0x65 (pop the stack value): true clones the task (FUN_10074920, countdown included) at the op after 0x64, i.e.
  the 0x69 itself, then skips the block (FUN_1003de40: to the op after the matching 0x6a) and an 0x67 else block; false
  skips the block and, with an 0x67 following, clones at the op after it. The op after the blocks then runs at once by
  recursion, so its wait is not added. FUN_1003de40 also writes 0 into the wait of every 0x69 / 0x6a it walks (in the
  shared resource). In all 817 audited occurrences the body of a conditional scheduler sits in a top-level 0x69 .. 0x6a
  no 0x64 consumes (e.g. 4261 pip0: 01, 69, 6b, 6b, 6b, 64, 69 [03 tar0] 6a, 67, 69 [03 tar1] 6a, 6a), closed by a
  wait-0 0x6a. Ours adds the next op's wait where retail does not (always 0 in the data). Not traced: whether retail
  steps a clone in the frame it is made (ours does, up to one frame early).
- 0x7f (item files 5036, 5069..5071): sub-task FUN_100613d0 drives +0x668 from vt +0x38 to u32 @8 through vt +0x34 (0x80
  at construction; no reader on skeleton actors, inferred). 0x86: entity +0x128 |= 0x80; no test of bit 7 in either
  build (inferred).
- 0x73: op 0x03 starts children through FUN_10055c00 (speed 1, or the parent's with +0x142), 0x73 through FUN_10055cc0
  with length 1 -> FUN_10055d30 -> FUN_100562c0 -> FUN_10056430(res, 1, action), so +0x141 = 1. The action speed rule of
  FUN_10055cc0 (0.7 for several records outside categories 0xe / 0xf) applies to 0x73 children.

## Weapon meshes hidden and shown: scheduler ops 0x75 / 0xa3 (2026-10-25)

- FUN_100d60e0(N, b) sets hide byte b of every mesh named `wepN` (FUN_1002c730); FUN_100d5f10(N, b) clears it; a mesh
  draws while all its bytes are 0. 0x75: byte 0, N = i16 @0xc, u32 @8 1 hide / 0 show, i16 @0xe set: only while
  actor1 is engaged; with a length (dur x speed, truncated) hidden now and, when @8 is 0, shown at the end
  (FUN_10061960, its dtor). 0xa3: byte 1, untimed, ungated. PC weapon parts are `wep0` (main) / `wep1` (sub); a shield
  is `weps` (no op names it). DAT 0 `hwmg` (casting) hides wep0 / wep1 while engaged, `hwat` (before melee swings)
  shows them.
- Ours: SkinMesh groups carry N of their `wepN` part, ActorGpu::hidden_weps (bit N) skips them in the skinned pass;
  the client keeps the hide bytes per actor (Actor::wep_hide, client/wepfx.rs); fx emits Effects::weapons. The CPU-posed path (lobby scenes) has no weapon groups.
- Done since: the glows, init's hides and the timed hides (section "Weapon glows, `!in?` / `!kl?`, timed hides").
- Sweep note: a weapon-skill run of 2026-10-25 (ws2) recorded almost no gaps because no effect file loaded in it
  (every file sat 600 ticks, the pending start's timeout); runs before and after it are normal. The summary now ranks
  only inferred attach parts (modes 9..0xc, point 0x35), not every special point.

## Effect stream ops: ground snap, point offsets, emitter spin, no-ops (2026-10-25)

- Emission op 0x42 (FUN_1004e8d0 0x1004f7d6): the element onto the ground under it (1 above to 6 below, through its
  attach matrix and back); a miss leaves it. emit() takes a ground query (Actors::ground_hit).
- Op 0x7b: a no-op in the emission stream; with generator data 0x1c set (gen +0x98), FUN_10053e60 adds its offsets
  A (words 1..3, caster point) / B (words 4..6, target point), turned by the point actor's yaw, in the two-point modes
  3, 6, 0xd, 0x10, 0x11, 0x12, 0x16..0x1b only (Generator::offsets; who_point's `off`).
- Generator ops 0x0e / 0x0f / 0x10 (FUN_100496f0): the attachment rebuilt fresh, then turned about X / Y / Z at its
  origin by a keyframe (u32 @8, eased by @0xc low nibble) at t = 1 - (L + life - elapsed) / (L + life), L = op 1's
  element life; fmod(v, 2) x pi, wrapped to +-pi. Applied as D3D's A x R (world axes after the attach rotation);
  only the stream's last spin op stands each frame (each rebuilds the matrix). 98 + 2 files.
- Attachments made between frames (attach_now) use the last frame's inputs (eye, camera), so point 0x33 and modes
  7 / 8 have them at start.
- D3m elements with op-1 flag 0x100000 (DistModel) or 0x200000 (the ground projection) are no longer drawn as plain
  meshes (no fallback); their passes are being specified.
- No-ops as in retail: emission 0x56 on every class but VuAnm / VuLine / VuDist / Disintegrate (the `vib?` NullProg
  generators carry it for per-frame op 0x5f); 0x06 / 0x08 in batched mode; generator 0x5d (never read); expire 0x04
  (the spline path's reference count).
- Full sweep after this and the task-op batches: the gaps left are emission 0x32 (distortion, 536 files), 0x3a (rings,
  409), 0x55 (specular, 299), 0x46 (parent velocity, 226), 0x43 (ground projection, 141); task ops 0x40..0x47 / 0x54 /
  0x55 (the shine overlay), 0x88, 0x3f, 0x2c, 0xb2, screen ops 0x0e / 0x72 / 0x0f, 0x7a; attach modes 9..0xb (the bone
  rotation, inferred). 854 "scheduler not found" are the item / ability files with other entry names and LSB mob
  animations outside the effect files (see "Effects audit: fx-sweep").

From the research notes:
- Streams in Registry::unhandled: 0 the generator update stream (+0xe0, FUN_100496f0), 1 the emission stream (+0xe4,
  FUN_1004e8d0, jump table 0x1005247c for ops 1..0x9e, others skip at 0x100523bf), 3 the expire stream (+0xec,
  FUN_1004e720). Stream 2 (per element, +0xe8) runs on the GPU and is not audited.
- Op 0x7b: FUN_10047c30 copies generator data 0x1c to gen +0x98 (0x00..0x0f to +0x34, 0x10 / 0x14 to +0x70 / +0x74);
  after linking +0x98 is 0 when the emission stream has no 0x7b. FUN_10053e60 finds the op (FUN_100492f0(0x7b)); A = op
  +4..+0xc, B = op +0x10..+0x18; the follow op 0x11 (FUN_10053c80) passes them too. 127 generators set it, e.g. 3474
  owm_/bm00 mode 3 B (0, -1.4, 0), 3485 ga_b/* mode 3 B (0, -2.6, 0), 50274 dra_/fr20 mode 0x12 A (0, 1, 0).
- Point table: FUN_10035210 = skeleton data + 0x34 + bones x 0x1e; FUN_100351f0 = table + 4 + k x 0x1a {i16 bone, f32
  rx, ry, rz, tx, ty, tz}, with no bounds check (only FUN_1002a9b0 rejects k > 0x7f). Every skeleton has 128 points (all
  2651 monster skeletons and the race skeletons 7072, 10248, 16600, 19776, 26352); unauthored points are {bone 0, offset
  0}, the feet. FUN_1003ba20's offset is turned by RotY(actor yaw, vt +0x1c0). 0x31 / 0x32 need the other actor (else
  (0, 0, 0)): the point among 0xd..0x14 (posed, offset added) nearest its +0x5fc, strict < (ties keep the lower index);
  0x33 the same against the camera eye (FUN_10015250() +0x44); 0x34 the last foot contact (+0x63c..+0x644); 0x36 / 0x37
  points 0x7e / 0x7f; 0x38..0x3c points 0x66..0x6a. The nearest-hit rule of FUN_101693b0 (point 0x30, op 0x42) is not
  traced.
- Modes (FUN_1003be10; a missing actor gives the identity): 1 pc on the caster, RotY(caster yaw); 2 pt on the target,
  RotY(target yaw); 3 / 0x16 two-point (FUN_1003b980) pc caster, pt target or its associate (FUN_100845e0); 4 / 0x17 pt
  with the caster's yaw; 5 / 0x18 pc with the target's yaw; 6 / 0x19 two-point pt -> pc; 7 / 8 the camera matrix
  DAT_1047bfa8 +0xc10 at pc / pt; 0xd / 0x1a FUN_1003b980 with flag 1; 0x10 / 0x11 both points on the caster / target;
  0x12 / 0x1b pt -> pc; 0x13 point 2 on the target, y + 0.18.
- Spin ops with no keyframe handle use a stale stack value as the angle (as coded).
- Op 0x42 by class: D3m 186 files, D3a 65, ground projection 16, VuAnm 9, specular 7, DistModel 7, D3b 3.
- Op 0x56's real users besides VuAnm: VuDist 79 files, Disintegrate 4 (5036 yam_/mt00, 5069, 5070, 5071; its use of the
  particle block is not traced), VuLine 1 (5024; its draw is an empty RET). Generator op 0x5d: the update jump table
  0x1004a814 covers ops 4..0x17 only and the only finder call on +0xe0 asks for 0x11; it always follows an op 0x11 (dead
  data).
- Expire stream: op 6 (chain to another generator's expire stream) is in FUN_1004e720's switch and not in ours; the
  audit never saw it.

## Effect rings: RingProg (kind 0x24), emission op 0x3a (2026-10-25)

- Op 0x3a (FUN_1004e8d0 0x10051b5b, any class): radii f32 @4..@0x10, colours @0x14..@0x20 (file RGBA -> D3DCOLOR as
  op 0x16), segments S byte @0x24, rings R = byte @0x25 + 2 (at most 4). Element words RING_R / RING_C / RING_SR
  (shared with the morph weights).
- Draw (FUN_100555f0): per ring pair p a strip of 2S + 2 vertices, pairs at angles 0, 0, s .. (S-2)s,
  0 (the literal degenerate first pair), even vertices on ring p, odd on p + 1, at (sin a r, cos a r, 0) in the
  element's frame with that ring's colour; colour diffuse x TFACTOR x 2, alpha x 4 (TSS 0x10348678), TFACTOR the raw
  element colour (+0xf8, no fade). Ours: Draw::Ring / dk::RING, vs_ring builds the vertices from the vertex index
  (one draw of 3 x 2 x 255 x 3 vertices, the rest hidden), fragment variant 3, the element's blend class.
- DistRing (ring + 0x100000) stays undrawn until the distortion pass exists.
- Checked offscreen: weapon skill 85 (file 3485, ga_b/mr00: radii 1 / 2 / 3, colours 0 / 0x80000000 / 0, S 24, R 3,
  blend 0x44) draws its rings, a dark band at the target; not compared with retail yet.

From the research notes:
- Element size 0x1b6: +0x1b4 S, +0x1b5 R, radii +0x194 + 4 i, colours +0x1a4 + 4 i (file RGBA -> BGRA by
  FUN_1003d440). FVF 0x42 (XYZ | DIFFUSE), untextured, 2S triangles per ring pair; the doubled first angle makes the
  closing edge span 2s, so in effect an (S-1)-gon.

## The actor shine overlay: scheduler ops 0x40..0x47, 0x54 / 0x55 (2026-10-25)

- On a skeleton actor (+0x734 bit 0): every mesh batch drawn again (FUN_1002b6e0 -> FUN_10024e10) with the TexInfo
  image +0x750, texture coordinates from the camera-space normal through the inverse view rotation (the world normal)
  x 0.5 + 0.5 plus U / V (+0x73c / +0x740), stages MODULATE2X(TEXTURE, white), MODULATE2X(CURRENT, TFACTOR +0x74c),
  SRCALPHA / ONE, z tested not written, lighting off.
- 0x40 / 0x54 (actor1), 0x41 / 0x55 (actor2): on for dur x speed (truncated) with the TexInfo of 4cc u32 @8 (the
  current loader makes one beside every IMG chunk, same 4cc); at the end, or when its scheduler task dies, off if
  still this task's. 0x42 / 0x43 (actor1) and 0x44 / 0x45 (actor2): U / V linearly from the current value to f32 @8,
  fmod 2, snapped at the end or the task's death. 0x46 / 0x47: the colour per byte toward ARGB u32 @8 (the colour
  drive's channel 1; a new one replaces the running one; the task's death leaves it where it was). U / V / colour stay
  on the actor.
- Ours: fx keeps Shine per actor and ShineDrive (owner = the task uid, swept each frame with the live tasks); the
  client hands Effects::shines() to the renderer (ActorGpu::shine; the image decoded from the effect library and
  uploaded once by (file, node)); render/mod.rs draws the shine pass after the skinned actors (vs_skinned_shine,
  fs_actor_shine, a 32-byte uniform per shined actor at a dynamic offset, 64 a frame at most). Fog scales it out
  *(inf)*.
- Pollen (3979): `nami` (bee_mitunami) for 131 ticks from tick 130; seen live 2026-10-25: the bee's body turns a pale
  olive green under the burst during the fade-in and scroll; not compared with retail.
- Ops 0x48 / 0x49 (+0x734 bit 1, the refraction pass): see "The actor refraction pass" below.

From the research notes:
- Actor fields (CXiSkeletonActor 0x10330f40; accessors 0x100a48a0..0x100a4a00, shared by all 7 actor vtables): +0x734
  effect bits (vt +0x4c OR, +0x50 AND-NOT, +0x54 clear; bits 0..3 read by +0x6c..+0x78); +0x750 the TexInfo (set +0x64,
  get +0x408); +0x74c the overlay colour (set +0x60, get +0x40c); +0x73c U (+0x410 / +0x414; +0x58 sets U and V); +0x740
  V (+0x418 / +0x41c); +0x730 a parameter, 0x48 (+0x7c / +0x80; no reader found, dead, inferred); +0x744 the refraction
  level, 0.1. Only these ops change U, V and the colour; the overlay's end clears +0x750 and bit 0 only.
- Every child task here is made by FUN_10074790 as a child of the running scheduler task (child +0x10 the parent, the
  parent's list +0x24, siblings +0x28); deleting the scheduler task deletes its children (their dtors run). Scheduler
  tasks have no parent, so a `tgt0` started by op 0x03 outlives `main`. Whether a child made during the scheduler's
  update steps in the same frame is not traced (at most one frame).
- 0x40 / 0x41 / 0x54 / 0x55: the TexInfo by FUN_10072290 in the scheduler's scope, cached in the op's u32 @0xc; an
  unresolved name does nothing. Task FUN_100617b0 (0x7c bytes, vtable 0x1032bdc0), dtor FUN_10061730. 0x54 / 0x55 take
  the parameter from u16 @0x10, packed by FUN_1005d260 as (hi byte << 24) | lo byte.
- U / V: task FUN_100615b0 (0x88 bytes, vtable 0x1032bd78), update FUN_10061630, dtor FUN_10061530 (snaps to
  fmod(target, 2)). V for 0x43 / 0x45, U for 0x42 / 0x44. Two drives on one channel do not cancel; the one stepped later
  wins (inferred).
- 0x46 / 0x47: FUN_1005f6c0(sched, actor, &op[8], dur, channel 1, restore 0); channel 1 reads +0x40c and writes +0x60
  (channel 0 is the model colour, ops 0x29 / 0x2a). It deletes the actor's running drive on the same channel; a
  CMoLockColorDriveTask of another owner makes the new one die on its first step. Per byte b = trunc(start + (target -
  start) x k).
- Draw: FUN_100d6d30 copies U, V, the colour and the texture to the pass globals when bit 0 is set; FUN_1002b6e0 builds
  P = rot3x3(inverse view) x Scale(0.5) + Translate(0.5), and FUN_10025c40 draws each batch again: WRAP addressing
  (D3DRS_WRAP0 = 7 when DAT_103c75f8 +0x5c and DAT_1044415c are 0, 2019 addresses), ALPHAFUNC ALWAYS, TEXCOORDINDEX
  CAMERASPACENORMAL, COUNT2, texture transform P x Translate(U, V, 0). The mesh declaration has no diffuse, so DIFFUSE
  is white with lighting off (inferred, the D3D8 default).
- Op 0x05's `ded?` / `cor?` case (0x1005bbd2) skips the scheduler's scope for actors where FUN_10081b30 == 0 (not
  traced).

## Effect attach modes 9..0xc: the bone frame (2026-10-25)

- Modes 9 / 0xa (FUN_1003bd90 -> actor vtable +0x1d0): the generator rides point pc of the caster / pt of the target
  with its whole frame: Rx Ry Rz of the point (the skeleton keeps the three angles, Skeleton::point_rots, bytes 2..13 of
  each 26-byte point) with its offset, times the drawn bone, through the placement (Actors::point_frame). 152 files use
  mode 9 (weapon and limb effects that turn with the swing). Not seen live yet.
- Traced exactly (2026-10-25; more at the end of this entry): FUN_1003be10 -> FUN_1003bd90 remaps
  points 0x36 -> 0x7e, 0x37 -> 0x7f, 0x38..0x3c -> 0x66..0x6a (12 Trust weapon skill files use mode 9 with 0x36..0x39:
  the weapon hand, not the root), then CXiSkeletonActor vt+0x1d0 = FUN_100d49d0 -> FUN_100d4a90 -> FUN_1002a900: O =
  Rx Ry Rz T(P.t) Bone_world, whose rows carry the actor size (ours: the rotation columns times Actors::scale, no
  longer normalised). The "+0x6a8 when +0xa00 == 0" term is retail's skeleton update throttle (stale bones shifted by
  the frame's movement); we pose every frame, which is equivalent. 0xb / 0xc: RotY(-atan2(B._33, B._31)) with the
  translation from FUN_1003ba20 / vt+0x1c4 (the point resolver: point 2 and the specials), not the bone frame.
  Dolls (FUN_10082180): the generator's last matrix times T(doll position), no rotation, the point ignored: a rebuild
  (op 0x11, spin ops) adds the position again (copied); a doll's 0xb / 0xc heading is the math pool's scratch *(inf:
  identity)*. Model / furniture actors: their placement (as ours' fallback). The bone-0 point drop: done (section
  "The bone-0 drop, the wade point 0x35"). Not done: the not-yet-posed skeleton's identity (load edge). Tests attach_bone_frame, attach_voyage_identity.
- Modes 0x14 / 0x15: the voyage matrix DAT_10631ed0 (FUN_10178b30: the rigid inverse of a ship's pose on the zone's
  `c00N` path), whole / its rotation; identity off a voyage (Effects::voyage). Op 0x11 follows mode 0x14 too. The
  voyage itself: done (section "Ship voyages: the moving world").

From the research notes:
- FUN_1003be10 (this = gen+0x30, out = gen+0xa4, from FUN_10053e60): mode = (gen+0x36 & 1) << 4 | (gen+0x34 & 0xf),
  jump table 0x1003c650 (9 -> 0x1003c379, 0xa -> 0x1003c3c3, 0xb -> 0x1003c3ef, 0xc -> 0x1003c497). out is gen+0xa4
  itself, not reset before the call (identity only when first allocated). Caster FUN_1003b6d0, target FUN_1003b700; pc
  = (attach >> 18 & 1) << 6 | (attach >> 4 & 0x3f), pt = attach >> 10 & 0x3f; a null caster / target gives identity.
  FUN_1003bd90's remap has no bounds check: every other point passes through (0x30..0x35 too).
- vt+0x1d0 by class: the skeleton classes (CXiSkeletonActor 0x10330f40, XiSkeletonActor2 0x103313e8, XiChocoboActor2
  0x1032d710, CXiDancerActor 0x1032f4f0, CXiMannequinActor 0x1032f0d0, CXiSklFurnitureActor 0x1032ecb0, CXiGeomActor
  0x1032e890) FUN_100d49d0 (their point vt+0x1c4 FUN_100d4560); doll / control / collision / lift (0x1032f938,
  0x1032dfc8, 0x1032db40, 0x10330288) FUN_10082180: out = out x T(vt+0x1bc()) (doll +0x404), out not reset, so the
  translation accumulates on every rebuild (op 0x11, spin ops 0x0e..0x10); model / furniture (0x10330aa0, 0x103306a0)
  FUN_100c4b50: Rz Ry Rx with the position, the point ignored; doors (0x1032fd58) FUN_100acb50: frame k of the door's
  list (k > count -> 0), rows normalised.
- FUN_1002a900: P = point table + 4 + 26k (no bound check; every skeleton has 128 records); with no skeleton resource
  O stays as it was. FUN_1002c520 runs only when model+0x30 & 0x10 (FUN_1002c2d0 sets 0x12 once the skeleton is
  posed). Bone_world: FUN_100cbde0 builds S(size) R(rot) T(pos) (actor+0x998) and FUN_100347d0 chains the bones onto
  it, then pre-multiplies each by the cumulative motion bone scale, so its rows carry the size and any bone scale.
- The skeleton update throttle behind +0xa00 / +0x6a8 (FUN_100cbde0 asm 0x100cc9b4..0x100ccabe): by DAT_10456c00
  (FUN_101aa834: 3 - value, default 1) and the actor's frame slot +0x9fc against frame & 3, an actor skips its bone
  recompute for one frame (never two in a row): +0xa00 = 0, and its draw (FUN_1002b6e0) reuses the old bones shifted
  by +0x6a8, the frame's displacement (FUN_100c63d0). vt+0x1c4 has no such term, so retail's plain points lag one
  frame's movement on skipped frames.
- 0xb: B = O(caster, remap(pc)) into a pool scratch; p = FUN_1003ba20(pc, caster, target, 0); the heading
  -atan2(B._33, B._31) (FPATAN, FCHS); out = RotationY (math vt+0x64 = FUN_1006e140), out.row3 = p. 0xc the same with
  the target, pt and the caster as the other. RotY(-atan2(z.z, z.x)) turns the generator's +x onto the bone frame's +z
  projected on the ground.
- The not-yet-posed skeleton (not done; model+0x30 & 0x10 clear): out = I (plus T(move) on a throttled frame), the
  world origin; the 0xb / 0xc heading is -atan2(1, 0) = -pi/2. Load edge only.
- Mode-0xb files in the sweep: 3455 (weapon skill 55 and spell 655 share it), 50227, 60730, 60734, 87034, 87064,
  87068, 87070, with pc 5, 0xa, 0x18, 0x17, 0x2b, 0x15, 0x15, 7. The remapped points matter for 12 Trust weapon skill
  files (87053..87056, 87074, 87206..87210, 87218, 87265; mob animations 2310..2313, 2331, 2463..2467, 2475, 2522):
  mode 9 with pc 0x36..0x39; on models 0xc1c / 0xc05, 0x7e / 0x7f are the hand bones.
- Open: whether doll-attached mode-9 generators with op 0x11 really run away in retail (out accumulates as coded).

## Camera shake and rumble: element update op 0x5f (2026-10-25)

- Op 0x5f (FUN_1004a980 0x1004c0d9; words near, far, optional factor): skipped whole when "Screen shaking" is off
  (config 0x92 bit 17) outside events (FUN_10087070(0)); |sort key| > far skips; d = |element world position (+ the
  eye with op-1 flag bit 2) - eye|, k = 1 within near, linear to 0 at far; v = max(0, trunc(key(S[s], t) x S[s+2] x
  k x 255)) adds to the pad's rumble; with the factor, FUN_10021ba0(cam, v x factor) kicks the view shake.
- Emission op 0x82 binds the slot: key, sampler flags, and S[s+2] = the player factor (FUN_1003c7d0): b = actor1
  (unless flags @0x14 & 2) or actor2 (unless & 4) is us; flags & 1 clear: 1 if b, else f32 @0x10 or 0.5; set: 1
  unless b, else @0x10 or 1. Ours left S[s+2] at 0 before.
- The view shake (camera +0x7c x, +0x80 speed, +0x84 scale): the kick sets x and scale 1 only at rest, and the speed
  to a / 8 when 2|speed| < a (FUN_10021ba0); the integrator (FUN_10021900, once a frame, n = whole ticks, 2 at stock
  30 fps) runs x toward 0 by n x speed and on crossing it bounces 0.86 of the overshoot back at an eighth of it a tick
  with a new scale in [0, 2), stopping under 1e-4; the view (FUN_10021c10) nudges the unit look direction's y by scale x
  x (a nod in world y) and rebuilds the view; eye / look are never changed. Every view shakes (free, locked, first
  person, events); a zone load resets it (FUN_1018b500 -> FUN_1001e4f0).
- Ours: op 0x5f runs on the CPU per element after the lives (Effects::step_quakes; ElemCpu::quake from the generator's
  update stream at spawn); Effects::quakes (this frame's kicks) and Effects::rumble (kept for a pad backend; none
  exists); camera::Shake stepped in 2-tick retail frames, held between them (shake_step after camera::step), applied in
  App::camera after the event or game view, never written back; reset at zone-in. Test shake_follows_retail_frames
  against the table below for 3445 gob_/vib1. fx-sweep --only prints the kicks: 3445 gives 49, the largest 0.055.
- 1263 files carry a shake factor (mostly mob moves). Seen live 2026-10-25: Lnxtest (WAR, Bronze Axe) Raging Axe (WS
  64, anim 46, file 3446) on a Valkurm Snipper: quake elements near 2 / far 15 at d 6.15 from the eye, kicks 0.0227,
  x settling over about 30 two-tick steps. The kick and quake-element lines are debug level (client::camera needs
  RUST_LOG).

From the research notes:
- Addresses: FFXiMain 30261006_0.
- Op 0x5f words: header (code, length bits 8..12 = 3 or 4, slot bits 13..18), near f32, far f32, the shake factor f32
  only with length 4. Jump table 0x1004e03c. t = the life fraction op 0x0e stores (1 - life / maxlife, 0 when maxlife
  is 0); every op-0x5f stream begins with 0x0e. The filter test is FUN_100adf70(FUN_10193850(0x92)); FUN_10087070(0) =
  an event or cutscene (DAT_10487e48), player +0x128 bit 15, player +0x12c bit 13, or FUN_100956c0(0xff). Bit 0 of
  0x92 (the battle limit) does not apply.
- The sort key (+0x12c, FUN_100440d0) is the previous frame's (op 0x5f runs first); with bias 0 it never rejects what
  the distance test keeps. The position is FUN_10044c40 (frame matrix x the scaled spawn position); the eye is +0x44
  of the current camera (FUN_10015250, DAT_104568fc+0x50); the length via DAT_1047cf7c vt+0x94. d == far skips. key =
  FUN_1004e530 (0 when S[s] is 0; eased by FUN_100547a0 when S[s+1] & 0xf, else linear FUN_10054500); keys may exceed
  1 and v is not clamped above.
- Op 0x82's player factor uses actor1 / actor2 = FUN_1003b8b0 / FUN_1003b900 (dolls replaced by their owners) and "is
  the player" = vtable +0x304 (FUN_100a2cd0: the player, not the pet). Data (f32 @0x10, flags): (0.1, 2) 1155 times,
  (0, 0) 995, (0, 1) 381, (0, 2) 225, (0.3, 2) 87, (0.2, 2) 81. *(inf: whether the pair is read at emission or at
  instance start; it does not change over an instance.)*
- Rumble: pad DAT_10455c20 +0xdb4 += v and +0xdbc = 1 (even for v 0). Consumer FUN_10007ae0 from the pad poll
  FUN_10005a40, once a frame *(inf)*: level = +0xdbc ? max(+0xdb4, 0) + max(+0xdb0, 0) / 10 : 0 (+0xdb0 is only ever
  cleared), the three cleared; x 2, < 10 -> 0, > 256 -> 256. Hold +0xdb8: while > 0 it loses the frame's ticks, and if
  still > 0 the level is dropped; else +0xdb8 = 5 (the motors change at most every 5 ticks). level x 10000 / 256:
  XInput (pad +0xc9a set, needs +0xc99 and DAT_10455c39) both motors min(level x 4, 0xffff) via FUN_10008ed0 *(inf:
  XInputSetState)*; DirectInput force feedback (DAT_10455c28) SetParameters (vt+0x18, flags 0x20000140) with magnitude
  = level (10000 full), skipped when it and the last level (+0xdc0) are 0. DAT_10455c39 is the second flag of the
  gamepad settings string, the external gamepad tool's *(inf: "vibration on")*. Also added to +0xdb4: a sound task
  FUN_100381d0 (60 a frame while its timer bit 0x20 and a flag are set) and FUN_10252ce0 (a sound level) *(inf: which
  sounds)*. 2019: the same, the fields 4 lower.
- The camera object DAT_10456d6c (0x118 bytes, vtable 0x1032a37c; FUN_1001e470 -> FUN_1001e600, made current by
  FUN_10015100 -> FUN_100151a0). The cutscene camera task (CMoCamera, scheduler op 0x04, FUN_1003d220) writes the
  pending eye +0x8c (flag +0x88), look +0x98 (+0x89) and roll +0xa4 (+0x8a), which FUN_10021900 copies to +0x44 /
  +0x50 / +0x5c before the shake step: one shake for every view. Up vector +0xa8 = (0, -1, 0). Only FUN_1001e4f0,
  FUN_10021ba0 and FUN_10021900 write the three shake fields; FUN_10021900, FUN_10021ae0 (dirty test) and FUN_10021c10
  read them.
- Constants: 0.125 = _DAT_1032a3bc, 0.86 = _DAT_1032a408. n = ftol(min(FUN_10014cf0(), 8)), FUN_10014cf0 = max(1,
  DAT_104568fc+0x28) (a 4-frame average, at most 20). The new scale = FUN_1006bfd0(10) x 0.1 + 1 = (MT19937 % 200000)
  x 1e-5. At n = 2 a steady feed a gives an alternating jitter of at most 0.86 x 2 a / 8 = 0.215 a a frame, times the
  scale; with one element feeding, the speed is set to a / 8 every frame.
- View build FUN_10021c10: d = look - eye; yaw = atan2(-d.x, -d.z); M = RotZ(roll) RotY(yaw); up = M (+0xa8); d
  normalised, d.y += scale x, normalised again; LookAtLH(eye, eye + d, up) (FUN_102d8019), stored at cam+4 when valid
  (FUN_1006ca60). Frame: FUN_10011a00 runs the tasks (the kicks), then near its end FUN_10015510: FUN_10021900,
  FUN_10021ae0 (dirty when x != 0 or eye / look / roll changed), FUN_10021b70 -> FUN_10021c10, FUN_1000bd50(2, view).
  FUN_1001ee60 also calls FUN_10021c10 directly.
- Worked: 3445 gob_/vib1 (life 50, key vb01, near 7, far 20, factor 0.0003, inside 7, S[s+2] = 1, n = 2, the scale
  taken as 1). Frame: v, x after the step, speed: 1: 239, 0.0538, 0.0090; 2: 239, 0.0359, 0.0090; 3: 239, 0.0179,
  0.0090; 4: 224, 0.0011, 0.0084; 5: 197, -0.0117, 0.0015; 6: 170, 0.0009, 0.0001; 7: 150, -0.0089, 0.0011; 9 / 11 /
  13: v 111 / 88 / 76, x -0.0066 / -0.0053 / -0.0042; 23 / 24: v 12 / 6, x -0.0007 / -0.0002; 29: stopped. One
  3-degree nod down that relaxes over 4 frames, then a 15 Hz jitter that fades with the key and stops about 5 frames
  after the element dies. With us as the target (S[s+2] = 0.8) all of it is 0.8 as large.
- Data: op 0x5f sits on 3351 generators (NullProg 0x57 3215, D3m 97, D3a 39), none of which moves its element. The vib
  elements are NullProg anchors placed by the attach word with no offset; a file pairs a rumble-only `vib0` (length 3
  or factor 0) with a shaking `vib1`. Peak kick (max key x 255 x factor): median 0.032, p90 0.055, max 1.87 (50682
  `ten_/vb02`, keys up to 2.44, so v passes 255). near / far mostly (2, 10); no op-1 flag bit 2 in the data.
- Open: retail's element order within a frame (the 2|speed| < a rule depends on it; ours index order);
  FUN_10087070(0)'s +0x128 bit 15 / +0x12c bit 13 against our event test; which consumers read the shaken matrix
  (cam+4) and which the raw eye / look (sound pan, for one); the rumble sound sources and the pad flags +0xc99 /
  +0xc9a / DAT_10455c39; above 30 fps retail runs n = 1 and so shakes faster, ours keeps n = 2 per 2 ticks; the lobby,
  creator and title cameras are not the game camera and do not shake *(inf)*.

## Distortion meshes: CMoDistModelElem (2026-10-25)

- D3m + op-1 flag 0x100000 (1191 generators in 852 files, mostly weapon skills and spells): FUN_10043320 draws the
  mesh unshifted through +0xa0; each vertex's UV is the screen point of pos + (off, off, 0) in model space (off: op 0x32
  / update op 0x24, +0x194) through FUN_10042d00's projection with |w|, into a copy of the scene so far (retail: the
  whole viewport squeezed into one 256x256 target, flipped; ours full size, as CMoDist). An MMB in the D3m's place draws
  nothing (+0x179). FUN_10040670 with its last argument 0: TSS 0x10352740 (+0x10352848 for mode 0x44): colour = the
  copy alone (the mesh texture is never bound), alpha = k x copy alpha (0x80) x sat(2 x diffuse a x TFACTOR a), k 2 for
  0x44 else 4; TFACTOR alpha 0xff when >= 0x7f in 0x44; WRAP addressing; the UV scroll slides the lookup; the common
  draw's blend, fog, z write flag 12, cull none.
- Ranges: the textured runs, then the untextured tail only with header byte 5, from triangle 1 when there are no texture
  groups and the format is 5..7 (FUN_1003fcb0; 870 of the 1191).
- Ours: Draw::DistModel / dk::DIST_MODEL (10), Mesh::dist ranges, vs_distmodel (screen_uv), fragment variant 11, a
  Repeat-sampled bind group on the scene copy; per element a copy then the draw, in the effect order. Seen offscreen
  (weapon skill 41, 3441 fs_i/md00): the band around the burst shows the wall displaced; not compared with retail.
- CMoVuDist (batched kind 0x22, FUN_10043110): FUN_10063c80 runs the CMoDist draw once per particle, but that draw
  rebuilds the element matrix first, so each iteration is the element's diamond at its place, each over a new
  copy that holds the previous one: the shift compounds n times. n = N (gen flags & 0x1ff + 1 with op 0x56, else 0)
  under 20, else half N for weather generators (gen +0xde bit 0, density 1). Ours: Draw::VuDist(n) through vs_dist,
  n copies and draws (64 at most). The particle ops change nothing visible.
- CMoDistRingElem (ring + 0x100000, FUN_10043720): a closed S-gon per ring pair (angle (q mod S) 2 pi / S; the plain
  ring is an (S-1)-gon), the ring colours per byte x the faded element colour >> 7 (wrapping), each vertex sampling the
  copy at its screen point (no offset: op 0x32 goes to +0x1b6, never read), TSS 0x10353378 (colour 2 x diffuse x
  copy, alpha 4 x diffuse a x 0x80, MIRROR). Ours: Draw::DistRing / dk::DIST_RING (11), vs_distring, variant 12. With
  our full-size copy it re-samples the background in place, so it barely shows (retail: a soft band from the 256^2
  copy).
- Seen offscreen: weapon skill 41 (16 VuDist draws per frame for fs_i/ds00 / ds01), weapon skill 83 (evw_/pr00, pr01).
- Not done: DistMorph (13 files; key mesh 0 only, geometry shifted, UVs unshifted, raw corner colours); the D3m
  loader's format-7 fallback (FUN_1003fee0; 4 meshes parse 6 bytes off).

From the research notes:
- Classes (IsType, vtable, size): CMoDist (1, 0x1032b298, 0x198), CMoVuDist (0xa, 0x1032b2f8, 0x1e0), CMoDistModelElem
  (4, 0x1032b418, 0x198; op 0x32 FUN_10052f50), CMoDistRingElem (5, 0x1032b4d8, 0x1ba; FUN_10053000), CMoDistMorphElem
  (6, 0x1032b358, 0x1c4; FUN_10052e50). Factory FUN_1004e8d0 op 1: a D3m tests 0x200000 (ground projection), then
  0x100000, then op-1 byte +7 bit 0 (specular). Kind 0x22: FUN_1004e470 picks VuDist with gen flag 0x20000000. VuDist's
  Exec is the batched FUN_10045ae0 (vtable +0x20 FUN_10052de0 -> +0x54).
- The shared copy FUN_10042d00(verts, n, M, stage): projection FUN_1006eb70 with PROJ DAT_1047bfa8 +0xb10 and half
  viewport +0xdc0 / +0xdc4 (written after each camera update, so the common draw's depth-bias projection does not touch
  it); the returned box is replaced by the whole viewport; u = (sx + 0.5) / W, v = (H - 0.5 - sy) / H. Copy pass: 4
  XYZRHW vertices into the 256x256 A8R8G8B8 target DAT_1047bb88 (shared with CMoDist and the ground projection), RS
  0x1035322c (no blend, no z, TFACTOR 0x80808080), TSS 0x103531c0 (colour TEXTURE, alpha TFACTOR, MIRROR); then blend
  and z on and the copy set on the given stage. Net: a vertex samples the scene at (0.5 + 0.5 c.x / w, 0.5 - 0.5 c.y /
  w); the half-texel terms cancel. The copy's alpha is 0x80 everywhere.
- Open: the RS list leaves FOGENABLE alone, so the copy's fog under vertex fog is driver-defined (ours copies unfogged);
  whether device +0x194 is the 3D target in every mode (the +0x198 target and the after-image path are not traced);
  retail's soft 256x256 look as an optional setting.
- CMoDist pass 1's RS 0x103530d0 sets ZBIAS 0 and pass 2's RS 0x10353178 does not restore it, so the fan draws with
  ZBIAS 0 (ours follows). Pass 1 TSS 0x10353028, pass 2 TSS 0x10353108.
- DistModel steps: gen byte +0xde < 0 (weather) with density 0 draws nothing; N = u16 res +0x36; the alpha test (res
  +0x32 bit 0) is set by no surveyed mesh. TSS 0x10352740: stage 0 MODULATE2X(CURRENT, TFACTOR) both, stage 1 colour
  SELECTARG1(TEXTURE), alpha MODULATE4X(TEXTURE, CURRENT), WRAP; 0x10352848 makes stage 1 alpha MODULATE2X. The UV
  scroll is texture matrix 1 (_31 / _32 = +0x120 / +0x124), 18 generators. The D3m-only blend 0x49 (FUN_10040220) is not
  in this path: 0x49 is plain additive here.
- Survey (1191): blend 0x44 1172; off 0.02 most often (0.001..0.32); fmt 6 A=0 B=1 870, fmt 6 A=1 B=0 264; 57 whose D3m
  is not in their file. Example 3441 fs_i/md00: ring radii 0.65 / 1.6 / 2.0, alpha 0 / 0x80 / 0, scale 0.24, off 0.12 (a
  0.0288-unit lookup shift turning with the ring).
- DistRing: op 0x3a radii +0x194.., colours +0x1a4.. raw (R, G, B, A), S +0x1b4, R +0x1b5 = min(op byte 0x25 + 2, 4);
  per pair a strip of 2S + 2 vertices; normals never written (LIGHTING by op-1 flag 16 would read heap bytes; not in
  data). Survey (137): blend 0x44 121, S / R mostly 8 / 3 or 16 / 3. Example 3483 evw_/pr00: radii 1.4 / 2 / 2.4, S 12.
- VuDist survey (102 / 79 files): N 20 (17 gens), 12 (15), 3 (11), 1 (10), 10 (10), 16 (8), up to 40; blend 0x44 70 /
  0x48 32. Op 0x07 still offsets the element (moves the diamond); 0x06 / 0x08 skip in batched mode.
- Op 0x6e writes +0x194 / +0x198 without an IsType check: on CMoDist / VuDist / DistModel it would overwrite off (no
  generator does).
- The D3m layout probe FUN_1003fee0 (not done): for format 5 / 6 with A == 0 it checks the first three vertices at the
  format-5/6 offset (|normal| in [0.1, 2.0], pos and uv not NaN / inf / denormal); a failure, or for A != 0 group
  triangles summing past 3N, rewrites the format to 7 (vertices from data + 8). Our D3m::parse does not: DAT 3559 /
  50940 pil_/md, 51144 eve_/d2 and 3033 baio/br (all fmt 6, B 1) parse 6 bytes off.

## Specular effect meshes: CMoD3mSpecularElem (2026-10-25)

- A D3m with op-1 flag 0x1000000 and neither 0x200000 nor 0x100000 (FUN_1004e8d0 c:57183; 1104 generators in 554
  effect files, 1391 in zone DATs): its prep (FUN_10041160) turns lighting (flag 16) off and sets flag 25 (no fog)
  every frame; the draw (FUN_100412b0) adds a specular stage. An MMB in the D3m's place draws the plain MMB path.
- Op 0x55 (IsType 7): angles a0..a2 (+0x19c..), a TexInfo 4cc (the IMG of that 4cc; none or a miss: DAT 0's `cubemap
  spec`), the specular colour C (+0x1ac, file RGBA), bits @0x24 & 7; a `!sp` 4cc picks CLAMP. Emission 0x59..0x5f take
  their bases from these fields; per-frame 0x35..0x37 key the angles, 0x38..0x3b the colour (life keys), 0x4a..0x4d the
  colour by the day (ours wrote the element colour with 0x4a..0x4d: wrong for the DAT 161 sea, fixed); keyed bytes
  store 0 below 0 (FUN_1004e220).
- Every IMG named `cubemap ...` is a cube texture with only face -Z (layer 5) filled (FUN_1001d940, FUN_10039e50).
- The stage: the camera-space normal (NORMALIZENORMALS) through T = Rz(-a2) Ry(-(a1 + pi/2)) Rx(-a0) (bit 0; times the
  camera rotation with bit 1), else Ry(-pi/2); COUNT3, no scale or bias; the texel tinted when C != 0x80808080: 2 x T x C
  over a 2D image (C's rgb = element x specular / 128 when bit 0 is clear), black over a cube (its tinted copy samples
  face -Z with 2D coordinates). Groups (TSS 0x103529c8): rgb = sat(2 (2 T0 D) F + a1 S'), a = a1 (= 4 a0 F.a, or a0 for
  mode 0x64 / flag 0x10000000); no groups (0x103528f0): rgb = sat(2 D F + a0 S'); the untextured tail: no specular. No
  mode-0x44 alpha rule, no 'I' blend, no fog.
- Ours: words SPEC_ANG / SPEC_COL / SPEC_BITS (44..48), ElemCpu::spec (the image, cube, clamp); the update pass writes
  the 3x3 matrix and the gain into out words 32..43 for DK_MESH elements of the class; vs_mesh_spec / fs_spec with a
  group 2 (2D, cube, WRAP or CLAMP sampler), per run variants 10 / 11 / 12. Seen offscreen: weapon skill 164 (3564
  toad/hm00): the golden hammer with its sheen; not compared with retail. 3445 gob_/bm00 (no texture groups) runs as
  the class.

From the research notes:
- The class: element kinds 0x0b / 0x0c / 0x1f remapped to 0x1f; 0x200000 -> the ground projection (FUN_10052e90),
  0x100000 -> CMoDistModelElem (FUN_10052f20), else op-1 byte +7 bit 0 -> 0x1c0 bytes, FUN_10041020; else plain D3m
  (FUN_10052f00). Vtable 0x1032ad20: +0x18 dtor FUN_100410f0, +0x30 IsType FUN_100410e0 (== 7), +0x48 draw
  FUN_100412b0, +0x4c prep FUN_10041160 (the plain D3m: 0x1032ad80, +0x48 FUN_10040ba0, +0x4c FUN_10036ab0). The D3m
  -> MMB fallback still makes this class (+0x179 = 1). 2019: ctor FUN_100401e0, prep FUN_10040320, draw FUN_10040470.
- FUN_10041020: +0x1a8 (texture handle) = 0, +0x198 &= ~8; the stage layout from the device caps (+0x1b8: 0 with
  fewer than 3 textures, base stage 0 / specular 1; 2 or 3 with >= 3 (3 with D3DPMISCCAPS_TSSARGTEMP): base 0 /
  specular 2); every current device takes the 3-stage path (the draw tests +0x1b8 & 2).
- Prep FUN_10041160 (from the element draw FUN_10046070 before the common state FUN_100467e0): lighting off, fog off,
  for MMB-backed ones too; no texture groups (res +0x34 == 0) -> stages 0 / 1. C = +0x1ac; with +0x198 bit 0 clear,
  R, G, B = trunc(F x S / 128) & 0xff each (F = this frame's TFACTOR DAT_1047bc0c; 0xff x 0xff wraps to 0xfc), alpha
  +0x1af. The texture: +0x1a8's TexInfo (+0x30) through FUN_100759c0(stage, C), else FUN_10044250 (the global
  `cubemap spec` ref 0x1047bb90).
- The tint copy FUN_100759c0: C == 0x80808080 binds the entry's texture (+0x40 2D, else +0x44 cube); else one shared
  render target DAT_1047d158 of the entry's size (FUN_100755a0), a pre-transformed quad with stage 0 COLOROP
  MODULATE2X(TEXTURE, TFACTOR), ALPHAOP MODULATE4X, TFACTOR = C, then that target on the stage: S' = sat(2 T C),
  single mip, 8-bit *(inferred: a half-texel shift, not reproduced)*.
- `cubemap spec` (FUN_10044270: "cubemap " + "spec    ", resolved by FUN_10075520 in the global texture list): DAT 0
  `syst`, 4cc `spec`, 64 x 64 DXT3 (also `plig` = `cubemap plight`, `test` = `cubemap test32`). FUN_1001d940 sets
  entry +0x2c low bits to 5 for the `cubemap ` prefix; FUN_10039a80 makes +0x40 a 2D texture when +0x2c & 7 == 0,
  else +0x44 a cube; FUN_10039e50 blanks every face (rgb 0) and puts the image in face 5 (-Z) with box-filtered mips.
- Op 0x55 (handler 0x10051835, jump table 0x1005247c), 10 dwords: +4..+0xc the angles -> +0x19c..+0x1a4; +0x10 the
  4cc of a kind-0x0a TexInfo (the link step FUN_10048220 case 0x55 resolves it once into +0x14 -> +0x1a8; kind 0x0a
  is the companion the loader FUN_10073430 makes beside every IMG); +0x18 / +0x1c -> +0x1b0 / +0x1b4 (10.0 / 30.0,
  no reader in either build); +0x20 file RGBA -> +0x1ac; +0x24 bits 0..2 -> +0x198 (bit 2 unread). Bit 3 CLAMP: set
  when the TexInfo's 4cc starts `!sp` (only 50261 `ban_/q000`), cleared with no handle.
- Emission bases: 0x59..0x5b = the angles x 1/pi (0x1032b170), 0x5c..0x5f = bytes +0x1ae / +0x1ad / +0x1ac / +0x1af
  / 255; per-frame (FUN_1004a980, table 0x1004e03c) 0x35..0x37 = wrap(fmod(kt, 2) pi), 0 with no key.
- The draw: ZENABLE 1, TEXTUREFACTOR raw (no mode-0x44 tweak); bit 0 clear T = Ry(-pi/2), else Rz(-a2) Ry(-(a1 +
  pi/2)) Rx(-a0) (math vt +0x58, FUN_1006dcf0), with bit 1 times rot(V) (camera +0xd4, the view without translation);
  bit 1 is ignored without bit 0. State blocks: RS 0x103529b0 (NORMALIZENORMALS 1, SPECULARENABLE 0), TSS 0x103528f0
  (no groups), 0x103529c8 (groups, 3 stages), 0x10352b40 (2 stages), 0x10352c78 (the untextured tail); stage-1 alpha
  SELECTARG1 for mode 0x64 or flag 0x10000000, else MODULATE4X.
- Texture coordinates: d = (n_c, 1) T with n_c the normalised camera-space normal; 2D (u, v) = (d.x, d.y) with no
  scale or bias, so WRAP repeats twice across the hemisphere and CLAMP shows only the d.x, d.y >= 0 quadrant. Default
  orientation d = (-n_c.z, n_c.y, n_c.x): the blob sits where n_c = (-1, 0, 0) (surfaces facing screen-left). Bit 1
  clear: the highlight stays put on screen; set: the camera rotation enters twice and it swims as the camera turns.
- Z: ZFUNC LESSEQUAL, ZWRITE = flag 0x1000, cull none, ZBIAS 15. 2-stage devices (reference): rgb = sat(sat(2 T0 D)
  + a0 S'), no TFACTOR in rgb.
- Data: effect files 1104 op 0x55 in 554 files: 2D direct 126, 2D tinted 433, cube direct 84, cube tinted 461 (no
  sheen); 1009 meshes with groups, 90 without. Zone DATs: 1391 in 83 files (322: 224, 157: 162, 355: 102), 812 of
  them on an MMB (only fog / lighting off). Update ops 0x4a..0x4d only in zone DATs (161: 10 generators).
- Open: the cube's tint copy black on every backend (to confirm on retail footage of 3446 or DAT 109's `cry1`); the
  effect stages' MIPFILTER is inherited; the copy's half-texel shift and 8-bit quantisation; stage 2 inherited by the
  no-groups path *(inferred)*; camera +0xd4 taken as the same rotation as +0xb90; FUN_10075700's texture warp
  (+0x140..+0x148) not covered.

## Emission op 0x46: the parent particle's drift (2026-10-25)

- FUN_1004e8d0 0x1004fc85 (needs a parent element): k = the slot of element-update op 0x02 in the parent's generator
  (FUN_10049330(2)); S[s..s+2] = parent S[k..k+2] x f32 @4, S[s+3] = 1.0: a child (e.g. 3457 mm_k/tam1) drifts on with
  its parent particle (its update op 0x02 integrates it). 290 files carry it (D3m 62, D3a 30, specular 2 by class).
- Ours: the readback gets three words (BACK_WORDS 19, back::VEL) with the slot vector at E_OP2_SLOT; Parent::vel is
  that (at spawn, the element's slot), set only when the parent's generator has update op 0x02.

## Scheduler ops 0x3f, 0x88, 0xb1 / 0xb2 (2026-10-25)

- 0x3f (FUN_10053a00, cur 66848): every running instance of generator A (4cc @8) on the task's pair ends, each of its
  live elements bursting generator B (4cc @0x10) once at its place (FUN_10052930, our Effects::burst with the element
  as the parent): travelling orbs turn into explosions where they are. 43 files.
- 0x3f fully (2026-10-25; more below): an unattached (mode 0 / 0xe / 0xf / 0x14) static A (flags
  0x400, or op 1's life i16 @0x22 == 0; FUN_1005e0b0 / FUN_100539e0) morphs as its template: every instance, whatever
  the actors (661 ops in 55 files, mostly zone event scenery: file 110 `pks1` turns `yaa0` into `idy0`). Else
  FUN_10053a00: no actor1 -> every clone of A; else actor1's clones whose actor2 is none or the task's (ours had the
  exact pair). With no A running, retail runs B once on a fresh clone and deletes it with its elements in the same op
  (FUN_100543a0): nothing to show. Same rule for ops 0x1e / 0x2d (stop_generator) on an unattached static generator
  (FUN_10052a50; "Effect generators"). Tests morph_pair_match, morph_static_world_in_place.
- 0x88 (FUN_1005f320): a guard for dur x speed; when its scheduler task ends first (the guard dies with it, flag still
  set), actor1's model colour goes back to 0x80808080 at once. Effects::color_guards, swept with the live tasks.
- 0xb1 / 0xb2 (FUN_100618a0): actor1 / actor2 dead (status 2 / 3): model colour 0x80808080 at once (Raise and the
  like). Actors::status (the client's placement status).

From the research notes:
- 0x3f record: `3f 07 | wait | dur | 4cc A @8 | cache @0xc | 4cc B @0x10 | cache @0x14 | 0 @0x18` (both kind 5, found in
  scope, handles cached in the op). With A running, B's clone (FUN_100536c0(B, 0, 0, 1)) is linked to the task and given
  the actors when B is an attached kind; FUN_10052930 per element: B +0xcc = 0, a reset, one emission at the element, a
  soft stop, then the element is deleted.
- 0x88: sub-task FUN_1005f320 (0x7c bytes) sets +0x78 = 1; its update FUN_1005f3c0 clears it when the ticks run out; the
  dtor FUN_1005f3f0 resets the colour (vt +0x30) only while it is still set. 0xb2 is FUN_100618a0 on actor2 (0xb1
  actor1).

From the research notes:
- Op 0x3f: case 0x10059e8e..0x1005a03b, A and B resolved in the scheduler's scope (kind 5); the static test at asm
  0x10059f5d..0x10059f8b. The static path calls FUN_100538e0(A, B) on the template A and returns: no actors
  consulted, B the template. Else B is cloned (FUN_100536c0(0, 0, 1)); an attached B is linked to the task with
  (actor1, actor2) (FUN_1005e0f0 / FUN_1005e090) and attached (FUN_10053e60). Ours takes the A instance's actors,
  the same by construction.
- FUN_100538e0(gen, B) [2019 FUN_10052930], unless gen +0x1a bit 1: its +0xac children deleted, a clone's element
  link (+0xf8) unlinked; for each live element (+0xb0 list): B's interval +0xd6 = ftol(frame ticks + 1.0), +0xcc =
  0, restart (FUN_10053370), one emission with the element as parent (FUN_100496f0(B, element)), soft stop
  (FUN_10053890(0)), interval restored, the element deleted. A static A has emitted (+0x9c > 0), so it does not emit
  again until restarted.
- No A: FUN_100496f0(clone, 0), then FUN_100543a0 deletes every element it made (asm 0x1005a010..0x1005a027);
  sound elements start their voice only in the manager pass (FUN_10036230), so nothing is seen or heard
  *(inferred: no element class acts in its constructor)*.
- Data: 3,984 ops 0x3f in 542 files (`kill` 353, `st01` 110, `pstp` 96, `s001` 89, `stop` 87, `efon` 83, ...).
  The static path (661 ops): files 109, 110, 116..123, 134, 135, 150..152, 154, 161, 172, 179, 195, 196, 202, 222,
  238, 243, 249, 255, 260..262, 265, 266, 268, 271, 275, 279, 290..298, 300, 304, 305, 641 (zone = file - 100) and
  51245, 51246, 51402, 70538, 83893, 83894; e.g. file 290 `kill`: `moj2` -> `moj3`, `yaz1` -> `yaz3`, `fut2` ->
  `fut3`, `naz1` -> `naz3`, `mnt2` -> `mnt3`, `fuc2` -> `fuc3`.

## Effects: the ground projection (D3m + 0x200000, emission op 0x43) (2026-10-25)

- FUN_10040e70 / FUN_10054d70: the element's mesh is drawn with its local 3x3 only (no translation), scaled 0.25, seen
  from 2.0 above looking down (up (0, 0, -1)) through the scene's projection (unchanged, so the image is mirrored
  in x and squashed in x by the screen aspect: a retail quirk, kept), into a 256x256 target cleared to 0 (depth 1),
  under the mesh's +0x16c states, colour and alpha written.
- FUN_10182700 then paints that image on the collision faces of the MZB cells around the element (its cell, truncated,
  and the 8 neighbours clamped to the grid; z outer, x inner; each listed run in order, repeats kept, at most 1501
  per run): only geometry word 0 faces whose stored normal through the object matrix (not the normal matrix) has
  y <= 0. UV = (world xz - element xz) x 0.1 + 0.5, CLAMP; diffuse 0xff808080; the stages left over from the image
  draw (0x103524a8: rgb = 2 x sat(2 x d x T) x TF, a = 4 x sat(2 x d.a x T.a) x TF.a, T not alpha-doubled); the
  blend +0x198 set by emission op 0x43 (u16 @4, default 0x48; a no-op on the other element classes); fog black for
  0x48. Drawn at the element's turn in the effect order, depth-tested against the scene.
- Ours: Draw::GroundProj, dk 12, an Rgba8Unorm 256x256 array layer per projection this frame (render/effects.rs
  gp_layers, vs_mesh_rt with a second draw uniform without the gamma output), vs_decal / fs variant 13. The faces are
  gathered on the CPU (Ground::decal_tris) only when the element enters another cell, from the readback position
  (a frame late), not gathered per frame on the GPU. Collision::decal marks the eligible faces.
- Seen offscreen: 3400 (weapon skill 0) ban_/po01, nam0, nam1, mjn0 / mjn1 (the magic circle) paint the floor of
  zone 230. fx-shot's stand-in actors now carry the zone's ground (ground_hit, decal cells).

From the research notes:
- The target: one shared 256x256 texture DAT_1047bb88 (made in FUN_10044270: A8R8G8B8, falling back to A1R5G5B5,
  X8R8G8B8, X1R5G5B5, the back buffer's format) with its 256x256 depth surface; it is also the DistModel scene
  copy (FUN_10042d00). Each 0x200000 element clears it, renders into it and consumes it in its draw; nothing
  carries over between elements or frames.
- The camera FUN_10054d70: eye = the local matrix's row 4 with y - 2.0 (_DAT_10329990), D3DXMatrixLookAtRH
  (FUN_102d8019) with up DAT_1047bc7c = (0, 0, -1), WORLD = S(0.25)·L; no projection is set, so the scene's (or the
  element's depth-bias variant) stays. In column form, with ys = focal / 192 and xs = ys / aspect: q = 0.25 (L3 p),
  the target's view (-q.x, -q.z, -2 - q.y), w = 2 + q.y, u = 0.5 - xs q.x / (2w), v = 0.5 + ys q.z / (2w). The target
  shows |(L3 p).z| <= 8 / ys (4.39 at focal 350) and |x| <= 8 aspect / ys; parts more than 1.9 scaled units above the
  element (local y < -7.6) fall behind the near plane. On the ground Δx = -0.625 xs (L3 p).x, Δz = 0.625 ys (L3 p).z
  (focal 350: Δz = 1.139 z, Δx = -0.854 x at 4:3, -0.641 at 16:9).
- The mesh draw is the ordinary D3m one (FUN_10040220) under +0x16c's states: with mode 'D' (0x44) a TFACTOR alpha
  above 0x7e becomes 0xff; D3D8 blends alpha with the colour factors (0x48: alpha = Σ a·a). FUN_10040e70 returns at
  once without a resource (+0x104); an MMB resource (+0x179) draws through FUN_10040c20.
- Faces skipped: a pair whose object +0xbc == map+0x17c (the loaded sub-area id, 0xffffffff without one) or whose
  geometry +0xe != 0 (see-through / camera-pass meshes; door boxes have +0xe = 1, FUN_10171930); the cell lists' bit
  0x2000 is not tested. Cell = ftol((c.x + 2w) x 0.25), ftol((c.z + 2h) x 0.25); a centre off the grid still draws the
  edge cells. Off the ±5 square CLAMP repeats the border texels over the whole 3x3 area.
- Blend codes for +0x198 (FUN_100467e0, byte table 0x1004725c, jump table 0x10047234): 0x00 ONE / ZERO; 0x03, 0x44
  SRCALPHA / INVSRCALPHA; 0x46, 0x47 ZERO / INVSRCALPHA; 0x48 SRCALPHA / ONE with FOGCOLOR 0; 0x49 SRCALPHA / ONE;
  0x64 SRCALPHA / INVSRCALPHA and 0x68 / 0x8068 SRCALPHA / ONE, both computing a TFACTOR alpha byte; 0x41, 0x43, 0x62,
  0x42 REVSUBTRACT SRCALPHA / ONE (FUN_10046550(1)); others keep the previous element's. The 'I' (0x49) DESTCOLOR rule
  lives in FUN_10040220, not here. That TFACTOR byte never reaches the device on this path: the decal keeps the
  TFACTOR the mesh draw set.
- The decal's colour / alpha ops are left over from the mesh draw (list 0x103524a8 for every mesh in the data);
  FUN_100467e0 only applies 0x10353598 (filters, TCI 0, TTFF 0). *(inf: an MMB resource would leave FUN_10183760's
  lists, an untextured mesh 0x10352348 / 0x10352648.)* LIGHTING follows flag 16 (2 generators); without normals in FVF
  0x142 the lit colour would be the ambient / emissive terms *(inf)*.
- CMoD3aLightmapElem (D3a + 0x200000, FUN_1003ee70) uses the same camera and decal with WORLD = +0xa0 and the
  view-space centre +0xd0; op 0x43 sets its +0x194. No generator of that class exists in the 5564 effect files
  surveyed.
- Data: 551 generators in 306 files, all D3m; each has one op 0x43: 0x48 466, 0x44 66, 0x8068 9, 0x42 6 (subtractive:
  3016 pgur/rin0, 4136 og_a/en00), 0x46 4 (darken: 3923 suzu/po00); the z-write flag is never set; op 0x42 (ground
  snap) in 31 moves only c's height. 22 name the library mesh 'hi17' (files 3019, 3080, 4278, 4305, 86999, 87262,
  87263). Local xz radius median 1, p90 5, max 10 (3423 alex/sdz2). Typically 1..5 projections a frame, a few dozen at
  worst (86840 bst_/gl12 keeps 24 alive). 3400 ban_/po00 (a ±1 quad laid flat, scale 4.1 growing 0.018 a tick)
  outgrows the target window from about 16 ticks and is cut at its border.
- Open: FUN_1003eb30's use of the D3a +0x194; whether 'hi17' is D3m or MMB; whether any MZB list carries bit 0x2000 at
  load (our parser drops such lists); the lit decals' exact colour; the +0x198 ctor default (every generator sets op
  0x43); objects with +0xbc 0xffffffff are skipped while no sub-area is loaded (map+0x17c = -1; ours keeps them; none
  checked).

## Effects: DistMorph (D3b + 0x100000) (2026-10-25)

- CMoDistMorphElem (FUN_10043590): the morph's blended key drawn shifted by (off, off, 0) in model space (off = +0x1c0,
  emission op 0x32 / update op 0x24), each vertex sampling the scene copy (WRAP) at the screen point of its unshifted
  position, plus the UV scroll; no texture; the raw corner colour; TSS 0x10352258: rgb = 2 x sat(2 x copy x
  d) x TF, a = 4 x sat(2 x 0x80 x d.a) x TF.a (no 'D' rule); alpha test GREATER 0x60 with res byte 2 bit 7.
- Its weights never move (element-update ops 0x1e..0x22 are gated on IsType 0xf, the D3b class only), so all 13
  generators show key 0 (FUN_1003f8a0 writes w[0] = 1 on the first draw).
- Ours: Draw::DistMorph, dk 13, vs_distmorph (variants 14 / 15) sharing morph_vertex with vs_morph; the morph data now
  keeps the raw corner colours and vs_morph doubles them (min(2c, 1), the same values as before).
- Seen offscreen: 2860 rej_/dis0 (a lens inside the bubble shifting the wall and floor behind it).
- Also: emission op 0x56 on a VuDist is no longer counted as a gap (its count is read when the draw is chosen).

From the research notes:
- The blend buffer comes from FUN_1003f8a0 (weights from +0x194, previous +0x1a8): when the weights sum below FLT_MIN it
  writes w[argmax(prev)] = 1.0 into the element, so the first draw sets key 0. FUN_1003f440 in distortion mode (last
  argument 1) binds no texture: stage 0 keeps the copy, each corner's uv is its unshifted projection; the UV scroll is
  texture matrix 0. Op 0x6e (not IsType-gated) could write the weights, but no DistMorph generator uses it.
- The 13 generators (e.g. 2860 rej_/dis0: kind 0x1d 'mor1', keys bound by 0x33 / 0x34, updates 0x1e / 0x1f, off 0.15,
  blend 0x44) were clearly authored as morphs; key 0 alone is the literal reading.

## Scheduler op 0x7a: pin actor1 to actor2 (2026-10-25)

- Record: `7a 0c | wait | dur`, offset vec3 @0x10 (w 1.0 @0x1c), point u32 @0x20. Seen: 4117 (1, 1.2, 0) point 2,
  50703 (1.2, 0, 0), 86913 (2, 0, 0), 86973 (1, 0, 0), 61017 (0, 0, 0) point 7; dur 50..212.
- FUN_10061fd0 sub-task for dur x speed (it dies with its scheduler task); FUN_100c63d0 each frame: actor1 at actor2's
  attach point (FUN_1003ba20's special points too) + offset turned by actor2's yaw, facing actor2's yaw + pi for
  ordinary points (< 0x30); the facing ease is skipped.
- Ours: Effects::pins / pinned (computed in step_tasks with who_point), the client's entity loop places a pinned entity
  there with no ease; afterwards it eases back to its slide *(inf: the dtor's +0x5fc = +0x5c4)*. Not done: our
  player as actor1 (retail moves the actor itself, which for the player is the position sent to the server).
  Test pin_holds_actor1.

From the research notes:
- The sub-task (0x78 bytes) writes actor1 +0x7a4 = the point, a reference to actor2 (the field is lost by the
  decompiler; +0x7a8, inferred) and +0x7b4..+0x7c0 = the offset. Its dtor FUN_10061f50: +0x7a4 = -1, the reference
  cleared, +0x5fc = +0x5c4, +0x608 = 1.0. FUN_100c63d0 reads it while +0x7a4 != -1 and actor2 exists and is not actor1;
  special points 0x30..0x3c go through FUN_1003ba20 with actor2's height. The yaw + pi is DAT_1032df98.

## Effect scheduler screen ops 0x0f / 0x72 / 0x0e (2026-10-25)

- FUN_10057000 cases 0x0f, 0x51, 0x72 each keep one global task (DAT_1047bf28 / bf2c / bf30, vtable 0x1032b8bc, type
  +0x48); a new op kills the last of its type first, whose dtor FUN_10060750 sets its target at once, so the new lerp
  starts from the old target (ours: Screen::fade / flash / blur start from the last target; the event 0x0f path too,
  which used to start from the current value). 0x0e has its slot DAT_1047bf20 (vtable 0x1032b8e8) and is tied to
  its scheduler (FUN_10074790(param_1)); every 0x0e start sets DAT_1045692c = 0, restarting the capture.
- Bytes @8 are R, G, B, A (the deltas compare data[8] with the colour's red byte).
- 0x72 (flash): dur x speed - 1 ticks; FUN_100132b0's first block draws a screen quad of cam +0x324 (copied from +0x328
  each frame) when its RGB is not 0: flat diffuse RGB, alpha min(2A, 255), SRCALPHA / ONE, no z.
- 0x0e (feedback blur): dur x speed ticks, RGBA @8 and f32 zoom f @0xc lerped; while A != 0, FUN_100132b0's second
  block: on the first frame after a start the scene is copied into DAT_10456938; each frame that copy is drawn over the
  scene with colour MODULATE2X(texture, RGB), alpha min(2A, 255), SRCALPHA / INVSRCALPHA, CLAMP, UV 1 - f .. f
  *(inf: FUN_1000a5a0's uv order)*, then the composite is copied back: a zoom trail (808080 1e, f 0.99).
- Order into the scene target (FUN_10010d20 / 0x10012471): crossfade (0x10), flash, feedback; the 0x0f multiply comes
  when the target is copied out. Ours: ScreenFx::draw_all in that order over the scene (render/screenfx.rs), from
  event::Screen::flash / blur; the ops reach it through Effects::screen_ops. Our copy is full size (retail's
  DAT_10456938 size not checked). Tests flash_adds, feedback_keeps_last_frame, fx_screen_ops.

From the research notes:
- Camera DAT_104568fc: 0x0e starts from +0x32c (RGBA) / +0x330 (zoom), update FUN_10060330, dtor FUN_10060450 (the
  targets exactly). 0x72 starts from +0x328 with ticks - 1; FUN_100605e0 lerps through FUN_10015050. 0x0f starts from
  +0x320 (FUN_10014f20). Each frame (0x10012e23..0x10012e41) +0x334 -> +0x31c (op 0x51), +0x338 -> +0x320, +0x328 ->
  +0x324. The flash quad also carries the brightness setting when DAT_10350174 > 0x80 (0x10012e47).
- Files: 0x0e 3718..3720, 87334, 87337 (on: 808080 1e, f 0.99; off: 808080 00, f 1.0); 0x72 87281, 87337, 3108, 3119,
  3818, 56775, 56815 (ffffff80, 6464a064, 808080 00); 0x0f 3820, 3821, 56693, 56775.

## Eye blink, scheduler ops 0xb5 and 0x79 / 0x8c / 0xa4 / 0xa5 (2026-10-25)

- FUN_100cdf90 (cur 152461, from the actor update 148501): actor +0x8b8 counts down by the frame's ticks; below 0 it
  becomes rand() % 480 and, unless +0x8aa != 0 or FUN_100d12d0 says no (+0x8a4 set, parts not loaded), motion kind
  0x2b `eye3` from the actor's files plays once in region 3 (FUN_100cd4e0 -> FUN_1001a660, rate 1, count 1).
  Hume M has it in 7072 next to mou4; frame 3 is closed. We had no blink at all: now Actor::blink_wait / blink push
  eye3's tracks over the pose like the mouth motion (actors without eye3 do nothing).
- Op 0xb5 (FUN_10061af0, 87062): actor1 +0x8aa += 1 for dur x speed (its scheduler's life at most), -1 after: no
  blink. Effects::no_blink.
- Ops 0x79 / 0x8c / 0xa4 / 0xa5 (FUN_1005e770 / 740 / 760 / 750): actor1's battle / idle / run / walk names from set
  u32 @8 (motion::MotionNames::apply, as dat/npc.rs does for a model's init); kept per actor (Actor::motion_names)
  until its model changes. Not done: the entity copies (+0x190..+0x1b4) the 0x8c / 0xa4 / 0xa5 setters also write.

## Generator op 0x15: the view gate (2026-10-25)

- FUN_100496f0 case 0x15 (cur c:54220): the box diag(f32 @0xc, @0x10, @0x14) (data `0 0 2 2 2 0`) at the op-1
  position (+ the path offset, FUN_10063b70), times the generator matrix +0xa4 and the view; FUN_1004a870 projects
  its 8 corners (and runs an occlusion query when one is free); not visible: no emission this frame and the stream
  stops, as op 0x0a's distance gate. Used by weapon skill 3400, fireworks 4959 / 4960 `hana/*`, and zone generators
  (torch flames, e.g. 290 `effe/hi/lp14`).
- Ours (fx/emit.rs generator_stream): retail's corner test since 2026-11-15 ("Effect audit fixes 7", which corrects
  this section: word 6 bit 1 is a depth test, the path offset is a dead keyframe handle, and the occlusion query
  never runs for these generators).

## Emission ops 0x4e (batched) and 0x94 (2026-10-25)

- 0x4e / 0x4f on a batched D3a (0x1004ec2c): P+0x14 = the emission count for 0x4f, else -1; at draw each particle adds
  point[(P+0x14 >= 0 ? P+0x14 : rand % c) % c] of the Vtx list, the local generator reseeded with P+0x10 each frame
  (fixed for the element's life). Ours: chosen per particle when the 0x56 records are built. Files 50357 `m_hy/g007`,
  50738 `pr_h/g007`, 4446 `hyak/g007` (list `sann`).
- 0x94 (0x1004fed3, needs a parent): this generator's op 0x4e handle = the parent generator's (86948 `ygd_/ko03`: 0x94
  first, then a 0x4e without a list). Ours: emit::Parent::src, the list resolved in the parent's scope
  and used by this stream's 0x4e / 0x4f (plain and batched).

From the research notes:
- Handler 0x1004eaba: P = +0x194 for IsType 8 / 9 (VuAnm, VuLine), +0x198 for 0xa (VuDist), else a dummy; op 0x56 put
  the list handle in P+0. Op 0x94 has no operands.

## Weapon after-image: scheduler op 0x2c, Afb chunks (2026-10-25)

- Op 0x2c (case at c:66561; 2322 ops in 1477 files, nearly all the PC weapon-skill motion files 33228.. per race, plus
  NPC swings and some mob moves): actor1's Afb (chunk 0x54) by the first three letters of the 4cc in its motion files
  newest first, then the model's; failing those the first Afb of any name in its part files; none: nothing, no log.
  It starts two top-level tasks (the ribbon outlives the scheduler); `ticks` is never read, the ribbon ends when one
  sample is left. Record: colours A / B @0x10 / @0x14 (R G B A), V18 @0x18 (RGB decrement for both, A's alpha
  decrement), V28.w @0x34 (B's alpha), shrink A / B @0x38 / @0x3c, RGB delay @0x40, split @0x44, speed % @0x56;
  vec3 @0x48 and V28.xyz have no reader.
- Afb: u8 N, u8 R (points per 30 units), f32 x3 scale (1/128), u8 start @0x10, u8 length @0x12 (the rate numerator),
  rails A (blade tip) / B (grip) at u32 @0x14 / @0x18 of {i16 x, y, z, u8 0x80, u8 0}, version byte @0x1f = 0. A
  baked trajectory in the actor's frame, placed through skeleton point 0 (the root) x RotY(pi / 2), which
  cancels the root's rest quarter turn.
- FUN_1001bc80 per frame: t += ticks x 2 len / max(dur, 1) x (u56 ? u56 x 0.005 : 0.5); point i is taken once
  T(i + 1) <= t; from the third control point each adds 4 quadratic B-spline samples (u 0.25..1) to an 80-entry ring,
  each followed by an aging (FUN_1001c260: rails close along their line, alpha down, RGB down after the delay); a
  frame with no point ages once; the tail is trimmed by the dead pairs (both edges < 0.005, no alpha or no RGB).
  Draw (0x1001c930, in the effects' depth list): world-space triangle strip, newest first, (A, B) or with split
  (mid, A) / (mid, B), vertex colours only, SRCALPHA / ONE, no z write, no fog.
- Ours: fx/trail.rs (Afb, Trail: the points, spline and counters a retail frame of 2 ticks; the aging as the closed
  form below, for the trim), Effects::trails / draw_items (trails among the elements by the newest tip's depth),
  effects.wgsl vs_trail / fs_trail (group 3: 32-word header + 80 samples a trail; the closed form per vertex;
  retail's NaN rails (a zero-shrink rail meeting an equal sample) drop their triangles). Trail actors are posed while
  points are due. Tests parse_fast_blade, fast_blade_timeline (9 / 13 samples at ticks 28 / 30, done at 92, as the
  literal model below). Seen offscreen (fx-shot --file 33228): the arc from 1.1 up behind the caster over its head
  to the ground 2.8 ahead, the tip half flat grey, the grip half fading, narrowing.
- Open (below): whether retail finds the Afbs that sit only in mob-move effect files (ours does, once op 0x05 has put
  the file on the actor); which callback the actor's removal fires (ours drops the trail with its actor).

From the research notes:
- Op 0x2c record (0x58 bytes, `2c 16`; asm 0x1005a432..0x1005a6b5): @2 0; @4 wait; @6 dur (raw, FUN_1005e200, < 1 ->
  1; 10..210 in the data); @8 the 4cc (byte 3 is `?` in every op, masked off); @0xc a stale pointer, unread; @0x10 /
  @0x14 the colours (rail A's alpha 0x40 in 2176 ops, rail B's 0 in 2312); @0x18 V18; @0x28 V28; @0x38 / @0x3c the
  shrinks (A 0.001 in 2315 ops, B 0..0.05); @0x40 the RGB delay (20 in 1791); @0x44 split (1 in 372); @0x48 unread;
  @0x54 0; @0x56 speed (100 or 0). CYyAfterImage fields: +0x14bc rate, +0x14c8 delay, +0x14cc / +0x14dc colours,
  +0x14ec / +0x14fc V18 / V28, +0x150c / +0x1510 shrinks, +0x151c split, +0x1520 V48 (no reader).
- Lookup FUN_100ce480(actor1, out, 0x54, name & 0xffffff, mask 0xffffff): the motion files (+0x7e4, newest first),
  then vt+0x400 (the model's). Miss: vt+0x1e8 = FUN_100ceb00 walks the part files (+0x674) and the vt+0x1e0 resource
  with name 0, mask -1 (its name argument is never read): the first Afb of any name. None of the install's Afbs sits
  in an equipment file *(inferred, by id ranges)*. Nothing found: next op, no log (the only log, 残像用メモリの確保に失敗しました, is
  an allocation failure).
- Tasks: a 0x1550-byte CYyAfterImage (FUN_1005e800: no parent, vtable 0x1032a308, init FUN_1001b890) and a 0x7c
  watcher (FUN_10060b30: no parent, vtable 0x1032bbc8, a CMoAttachments link on actor1, vtable 0x1032bbac; +0x74 = dur
  x task speed, never read). The watcher's update FUN_10060b80 deletes both once the after-image's done byte +0x14a4
  is set; the after-image's update never ends itself.
- Afb details: bytes 2 / 3 unread *(inferred: exporter data)*; byte 0x11 = start + N - 1 in 4670 of 5054 (unread);
  0x13, 0x1d, 0x1e fill 0xcd; 0x1c the relocated flag; rail A at 0x20, rail B at 0x20 + 8N; a version byte 0x1f != 0
  gives "Afb Version Error(%d)". Data: 5054 Afbs in 1526 files, N 4..91, R 30 in 4856.
- Frame: FUN_100d4a20(actor, 0, M) -> FUN_1002a900 (point 0 of the first skeleton): p_world = p . Ry(pi/2) . (point
  0's Rx Ry Rz T) . Bone_world[point 0's bone]. Point 0 is (bone 0, no rotation, no offset) on every skeleton checked
  and bone 0's rest quaternion is (0, 0.707, 0, -0.707), which Ry(pi/2) cancels. Bone 0 has no keyed track in the 2874
  motions of the Afb files (7 constant non-identity tracks: those frames include it). Fast Blade's grip rail stays
  within 0.01 of Hume M's hand bones 4..6 over the swing.
- Per frame (FUN_1001bc80): T(j) = start + 30 j / R; of the consecutive points with T(j) <= t all but one are taken;
  each goes into a 3-point control buffer; below 3 points an aging runs only when samples exist; at 3, the first push
  writes the raw first point (no aging after it), then 4 spline samples, each followed by an aging (push FUN_1001b990:
  head 79 -> 0, count + 1). N points give 1 + 4 (N - 2) samples; the largest live count in the data is 60, so the
  80-sample ring never wraps (retail has no cap). Spline FUN_1001c8e0: f(u) = 0.5 u^2 p2 + 0.5 (1 - u)^2 p0 + ((1 - u)
  u + 0.5) p1 for u = 0.25, 0.5, 0.75, 1 (u steps by the double DAT_1032a338).
- Aging (FUN_1001c260), newest first: d = A - B, L = |d|, u = d / L; a = L - f38 < 0 ? L : f38, b = L - f3c < 0 ? L :
  f3c; A -= u a; B += u b. Then a neighbour smoothing with factors +0x1514 / +0x1518, always 0: it adds nothing except
  when two neighbours are equal (or one is NaN), where 0 x 1/0 turns that sample and every older one on the rail into
  NaN for good. delay -= frame ticks (once per aging); alpha A -= V18.w, alpha B -= V28.w; once delay <= 0 both
  colours' RGB -= V18.xyz (V18 for both, asm 0x1001c626..0x1001c65d); all clamped 0..255. The agings a frame depend on
  the frame rate: stock 30 fps (2 ticks) is the reference.
- Trim: from the newest, a pair (newer P, older Q) is dead when both edge lengths are < 0.005, or the four alphas sum
  <= 0, or the RGB sums <= 0; count -= dead (a NaN length never counts as short). Done at count <= 1 (the hold +0x14c4
  is only ever written 0). Constants: DAT_10329fd8 30.0, DAT_1032a334 0.005.
- Draw (callback 0x1001c930): WORLD identity; COLOROP / ALPHAOP SELECTARG1 DIFFUSE, stage 1 off, LIGHTING 0, FOGENABLE
  0, ZWRITEENABLE 0, NORMALIZENORMALS 1, ALPHABLENDENABLE 1, ALPHATESTENABLE 0, SRCALPHA / ONE, CULLMODE NONE
  (ZENABLE, ZFUNC, BLENDOP inherited); FVF 0x42 {x, y, z, D3DCOLOR} (op bytes 0x10 R .. 0x13 A, truncated);
  DrawPrimitiveUP TRIANGLESTRIP, 2 count - 2 a strip; then LIGHTING 1, ZWRITEENABLE 1, NORMALIZENORMALS 0,
  ALPHABLENDENABLE 0, ALPHATESTENABLE 1. No per-actor fade, hidden test or effects filter. Key: the clip z of the
  newest A, in DAT_1047bc94 with the effect elements and translucent actors.
- The rate ignores the task speed (FUN_1005e200 reads @6 raw) while op 0x05 motions use dur x speed, so at another
  task speed the ribbon and the swing drift apart (literal).
- The closed form (exact against the literal model in all 89685 frames of the 2283 runs): n = agings since the
  sample's birth, p / q the shrinks, s = p + q, L0 = |a0 - b0|, u0 = (a0 - b0) / L0, positions along u0 from b0: s <=
  0 -> (L0, 0); n1 = floor(L0 / s); n <= n1 -> (L0 - n p, n q); else sa1 = L0 - n1 p, sb1 = n1 q, l1 = sa1 - sb1, x =
  sa1 - min(p, l1), y = sb1 + min(q, l1), (x, y) when n - n1 - 1 is even, else (y, x) (after crossing the rails swap
  every aging). A = b0 + u0 sa, B = b0 + u0 sb. Alpha A = clamp(CA.a - n V18.w), alpha B = clamp(CB.a - n V28.w); with
  G the agings so far and D the first aging whose delay was <= 0, m = G - max(birth, D - 1) once G >= D (else 0) and
  RGB = clamp(C.rgb - m V18.xyz); floor / 255 for drawing. L0 = 0 or l1 = 0 is retail's NaN case: the rails stay.
- NaN rails: a zero-shrink rail (B in 1257 ops; A never) meeting three equal consecutive Afb points on a still actor:
  23 Afbs have them, 10 of the 2283 runs hit it (33286 `032?`, 34054 `032?`, 34174 `112?`, 35631 `sea?`, 35648 `sda?`
  ...). Their triangles are taken as not drawn *(inferred: D3D with NaN positions)*.
- The literal model's Fast Blade (Hume M, file 33228 `main` op 7: colours 8a8a8a40 / 8a8a8a00, V18 = V28 = (0, 0, 0,
  2), shrinks 0.001 / 0.05, delay 20, split, dur 70, n 45: rate 0.643 a tick): 0 samples at tick 24, 9 at 28 (8
  agings), 13 at 30, 12 at 60, 9 at 62, 4 at 80, done at 92. Visible spans over the data: 20..190 ticks, 60..80 in
  1308 runs.
- Open (closed 2026-11-10, next section): (1) the mob-move effect files (50287.., 51130.., 88040.., 4223..) hold their Afb only in the effect file;
  FUN_100ce480 searches only the actor's lists, and neither the file's run callback (LAB_100a7640 in the 2019 build)
  nor op 0x05 (FUN_100cd920 / FUN_100cd4e0 not traced for an append) puts the file there; footage of a trust or NPC
  weapon skill (50288 Swift Blade) would settle it. (2) The watcher's CMoAttachments callbacks: FUN_10060ac0 (+0x10)
  deletes itself and the after-image, FUN_10060af0 (+0x14) only itself (leaving the after-image updating with a dead
  actor handle); which one the actor's removal fires is not traced. (3) ZBIAS during the draw (inherited) and the
  WORLD in force when the key is computed. (4) D3D's handling of NaN vertices.

## Weapon after-image: the four open points (2026-11-10)

Modlog-gaps item 127 ("Weapon after-image: whether retail finds Afbs that sit only in mob-move effect files; which
removal callback fires; ZBIAS and WORLD during the draw; NaN vertices", MODLOG "Weapon after-image: scheduler op 0x2c,
Afb chunks"). Addresses are Steven's FFXiMain.dll; all read in the disassembly.

- Lookup. Op 0x2c (0x1005a432) asks only the actor: FUN_100ce480(actor1, 0x54, name & 0xffffff, mask 0xffffff)
  walks the motion list +0x7e4 newest first (FUN_1002c7c0, then +8), then vtable +0x400 (+0x864, a part resource set
  by FUN_100d0b50) and +0x1dc (+0xb4, the model file). Each starts at the file's root (resource +0x14 is its
  handle) and stops there: roots are their parents (FUN_10072270; the loaded-file list of FUN_100730e0 tests
  exactly that), and only the scoped lookup FUN_100722c0 goes on to DAT 0. Miss: vtable +0x1e8 = FUN_100ceb00,
  kind 0x54 with name 0 / mask -1: actor +0x674 -> skeletons (+0x44) -> meshes (+0x20, resource at +8, added by
  FUN_10029f70), from each mesh's folder (+0x28) up to its file root, then +0xb4 (vtable +0x1e0, no climb).
- There is no lookup in the scheduler's scope, unlike op 0x05, which finds its motion there first (FUN_10072290 /
  FUN_100725c0 on the task's resource, then vtable +0x1e0) and plays that resource directly (FUN_100cd4e0 ->
  FUN_1001a660) without putting the file on the actor.
- The +0x7e4 list has one appender, FUN_100d4410(resource, slot, id, kind), called only from the actor's loaders
  (0x100d14c0..0x100d2d6e: battle, event, the skill files of FUN_100d25e0 kind 6, riding 7 / 8). The action start
  FUN_100a9230 takes FUN_100d25e0 only for categories 3 / 0xe / 0xf on a CXiSkeletonActor (race code < 9); every
  other action loads its file with FUN_100730e0 and the callback 0x100a8fb0 only starts `main` (FUN_10072290 type 7,
  FUN_10056c70). Mob skills: 0xf3c + id, 0xc1ef + id from 0x200, 0xe739 from 0x600, 0x14b07 from 0x800.
- So an Afb that sits only in such a file is never found. Census (fx::trail::tests::afb_census, 37 s): 2371 ops
  0x2c in 1507 files, 5054 Afbs in 1526. Named in their file and on the motion list (skill files): 33228..38074,
  58055..60390, 61451..61740, 88040..97285. Plain effect files whose Afbs retail cannot reach: 4223 `ym2_`, 4316
  `yam_`, 49794 / 57842..57855 / 62148 `mot_`, 50287..50297 (the NPC race skills `chm_` `cef_` `cmt_` `ctr_`
  `cgl_`: Swift Blade 50288 plays `ws00` from its file and names `s0a?` `s0b?` `s0c?`), 50326..50328 `volk`,
  51130 `sui_`, 51153 / 51154 `nana`. 28 more name an Afb and hold none (50329.. `zeid` `c4a?`, 50441 / 50442,
  50684..50688, 5078..5111, 61234, 61501, 67374, 67510, 67566, 87028, 87358). Model files holding Afbs: `caml`
  2099 / 2609 (their ops name them) and `maou` 2089 / 2090 (`at10` `at20` `at00`, no op names them: the
  any-name fallback's only data). No equipment file holds one (confirmed by the census).
- Ours found them because op 0x05's effect files go on the actor's list (actmotion Kind::Effect). find_afb now
  leaves out the files in `owned_motions`, and its any-name pass takes the part files, then the model's files (not
  the motion list). fx-shot `--file N` puts a race skill file (fx::is_skill_file) on the caster's list first, as
  FUN_100d25e0 would. Test afb_lookup_skips_effect_files.
- Removal. The watcher's CMoAttachments (base vtable 0x1032ab08) holds the actor twice: FUN_1003b7b0 links it as
  actor1 (the actor's +0x68 list, FUN_10085d50), FUN_1003b830 as actor2 (+0x6c, FUN_10085d60). FUN_10082b10 (the
  actor destructor FUN_10082b40, the skeleton's FUN_100c5c00, the model release FUN_100c42f0) empties +0x68 first
  through FUN_1003b5e0 -> vtable +0x10 = FUN_10060ac0, which deletes the watcher and the after-image; the watcher's
  destructor (FUN_1003b690) unlinks it from +0x6c, so FUN_10060af0 (+0x14) never runs for it. Ours:
  Effects::forget_actor drops the actor's trails (before, only an actor without a matrix lost them).
- ZBIAS. Every pass that raises it puts it back: the element draw FUN_100467e0 sets DAT_1065c4d0 (15; 2 on ATI) and
  its end FUN_100472f0 sets 0 (both skipped with the projection-bias flag [DAT_10631f24] + 0x39598); the shadow /
  ground passes 0x10183xxx..0x10186xxx set DAT_1065c4d0 / DAT_10631c88 and end on DAT_10621c00 (0) through
  FUN_10177400; scenery uses DAT_10632038 (0); the model renderer keeps its count (FUN_10283fe0(0), FUN_10283f90
  +1 / -1, +2 / -2). The ribbon draws at ZBIAS 0, as ours (vs_trail has no bias).
- Key. FUN_100276f0(out, p) = p x WORLD x VIEW x PROJECTION from the device wrapper's cache (+0x93c / +0x97c /
  +0x9bc, written by FUN_1000bd50), divided by w; the key is out.z x out.w, the clip z. The after-image sets no WORLD
  before it (the actor's key at 0x100c7e40 does: 0x100c7701). Its task sits right after the scheduler that made
  it (FUN_100750b0 inserts after the running task; schedulers go in at priority 9), and the one walk updates and
  draws each task in turn (FUN_10075000: vtable +0x20, then +0x24), so the WORLD is what the last task before it
  left: the identity global 0x104574b8 from an actor's update (FUN_100cbde0, FUN_100c63d0), or a translation by
  skeleton +0x34 when the last actor drew from its cached skin (FUN_1002b6e0 with DAT_10457460 = 0 and skeleton
  +0xb8 = 1: the frames a distant actor's animation skips, 0x100cc9c0..0x100ccab8), or a shadow pass's. The key only
  places the ribbon in the translucent list (FUN_100553c0 clamps it; FUN_1006ca20 refuses only a non-finite one),
  and the draw is additive without z write. Ours keys on the tip's view depth d (the identity case is (d - n) f / (f
  - n)); the stale-WORLD cases are not reproduced.
- NaN vertices: nothing in the DLL decides it (DrawPrimitiveUP, FVF 0x42, through the device); a current
  rasteriser discards a triangle with a NaN position, which is what ours draws *(inferred)*.

## Scheduler op 0xac: the death scheduler pick (2026-10-25)

- FUN_10057fb0 case 0xac (asm 0x1005c1cb..f4; 2019 FUN_10057000): `ac 03 | wait | dur (unread) | u32 @8`, actor1 with
  dolls unwrapped (FUN_10062770), any actor kind; actor vtable +0x130 = FUN_10084ad0 in all 9 vtables: entity +0x130
  bits 5..6 = value & 3. Instant, nothing else.
- The only reader: FUN_1008c6c0 (applied status change) on death runs table 0x1032d5f0[pick] = `dead` / `1ead` /
  `2ead` / `3ead` (unless the `sdep` rule). Reset by another op 0xac or the entity reset FUN_1008a350.
- Uses (all DATs): 50713 Core Meltdown (Ghrah, mob skill 1442) `main` sets 1 at tick 0; the Ghrah model files
  2461..2469 `1ead` set 0 at tick 262. No file has `2ead` / `3ead`. So a self-destructed Ghrah dies by `1ead` (a
  generator kill, no motion) and skips `dsel` / `dea?`.
- Ours: Effects::death_picks, Actor.death_pick, combat::death_scheduler for status_schedulers and die() (a picked
  scheduler without a motion plays none: no `ded` fallback). Tests death_pick_op, death_pick_data, death_schedulers.
  Not seen live (no Ghrah near the test characters).

From the research notes:
- Layout `ac 03 00 00 | i16 wait @4 | i16 dur @6 | u32 value @8` (12 bytes). No CXiSkeletonActor check (unlike ops
  0x40..0x55). Vtable +0x130 = FUN_10084ad0 (2019 FUN_100833e0) in CXiActor 0x1032cfe0, CXiAtelActor 0x1032e3c8,
  CXiControlActor 0x1032dfc8, CXiDancerActor 0x1032f4f0, CXiDollActor 0x1032f938, CXiGeomActor 0x1032e890,
  CXiMannequinActor 0x1032f0d0, CXiSkeletonActor 0x10330f40, CXiSklFurnitureActor 0x1032ecb0; an actor without an
  entity (+0x70 = 0) is left alone.
- The reader (FUN_1008c6c0, asm 0x1008cb06..0x1008cb3f): new status 2 / 3, model kind +0xee not 3..5; the name runs
  through model vtable +0x298(name, model, 0), then model +0x7d8 = '    '. Only reader in either build.
- FUN_1008a350 (`+0x130 &= 0xffff7f00`, bits 0..7) runs from the entity constructors FUN_1008a120 / FUN_1008a140,
  FUN_10099a40 (another slot with the same server id), and the 0x00E handler at asm 0x10099b80 (a new entity in the
  slot) and 0x10099dec *(inferred: the despawn branch, mask @0xa & 0x1f != 0x1f)*.
- 50713 is mob TP move animation 1066 (LSB mob skill 1442, skill list 122). 2461..2469 are models 1161..1169
  (folder `guar`, *inferred: the Ghrah forms*); their `1ead` = op 0x57 `kill` (soft-stops gc00 / gp00 / gp01), wait
  262, op 0xac 0, wait 10; their `dead` = op 0x57 `kill`, wait 6, op 0x57 `dsel` (picks `dea0`..`dea3` by a
  scheduler variable). Core Meltdown's op 0x59 holds the caster's status 254 ticks, so `1ead` runs when that ends.
- Not the event VM's op 0xac (sub 1: the event actor's status +0x174): another opcode space and field.

## Geomancer Indi aura, and an actor's deletion unlinking its effects (2026-10-25)

- Value: s2c 0x00D u8 @0x42 (General mask bit 2) and 0x037 u8 @0x58 (bit 7 the job master flag): element (+8 enemy
  spells) bits 0..3, size 4..5, on bit 6. 0x00E writes only the low nibble, so NPCs never show it. Setter FUN_1009ad20:
  a new element or size while on deletes the shown aura at once (rebuilt next frame).
- Each frame (FUN_1008f740, asm 0x100916ae..0x10091af5): on and allowed by the Effects filter (caster = target = the
  owner, `c | c << 4`) -> a second actor of kind 0x25 + element (FUN_100c59b0) whose model file is 52211 + element (a
  self-contained effect file: its 0x1000 generators clone on, FUN_100d0fc0 plays `init` -> `star` -> `kill`, `eff0`
  at tick 70); the filter saying no deletes it at once; off -> `dead` (-> `stop`: soft stop, sound 7197) and the
  actor goes 90 ticks later. Placement: the owner's ground place (FUN_100c9810); scale info[10 + size] / 100 (0.37 /
  0.75 / 1.12 / 1.51). The luopan is an ordinary pet NPC (files 53145..53151, 53160), already drawn.
- (Corrected 2026-10-30, "An actor's deletion takes its clones and tasks": clones and scheduler tasks are deleted,
  only a generator run as its template runs on.) The actor destructor (FUN_10082b10, every actor) walks its caster
  (+0x68) and target (+0x6c) link lists and unlinks each effect: they run on without the actor, and FUN_1003be10
  gives the identity for a mode whose actor is null
  (asm 0x1003c177 mode 1, 0x1003c1b0 mode 2 -> 0x1003c5f0). Ours: Effects::forget_actor (tasks, instances, pending
  starts on its files dropped), called on despawn and for the aura; attach_matrix returns the identity for a missing
  actor (so op 0x11 pulls such generators to the origin, as retail).
- Ours: client/indi.rs (Indi, Aura, set, step, update; AURA = 0x2000_0000 | owner), Entity.aura / World.my_aura,
  EntityUpdate.indi / SelfStatus.indi, actor_place, hidden with its owner. Tests indi_bits, indi_steps, indi_files.
- Live (Lnxcsfix, `!addeffect colure_active 6 30`): 0x037 turned it on; init / star / kill, eff0 1.4 s later with
  its generators (oya1, fla1, gl01..05, yr01 / yr02, rg02..04, sen2 / sen8 / sen9, pk01 / pk04): the light intro
  burst around the body, then the faint bubble; at expiry dead / stop and the actor gone. Not compared with retail.

From the research notes:
- Handlers, all calling FUN_1009ad20: 0x00D FUN_10099ae0 (PCs, ActIndex 0x400..0x6ff, ours included; asm
  0x1009aa11..0x1009aa37), 0x037 FUN_1009d0f0 (asm 0x1009d8e9..0x1009d904), 0x00E FUN_1009b550 (asm
  0x1009c820..0x1009c855). The 0x00E site stores u8 @0x26 & 0xf as a byte and decodes size and on from that byte,
  so on is always 0 (2019 the same): NPCs, trusts, pets and monsters never show an aura, even with COLURE_ACTIVE.
- Entity fields: +0x130 bits 26..29 element, 30..31 size; +0x134 bit 0 on, bit 17 shown [2019 bit 1]; +0x202 u16
  the dying countdown [2019 +0x1fe]; +0xa8 the aura actor (its +0x88 |= 8). Setter quirk *(from the code, not
  seen)*: off then on with a new element before the entity's next frame keeps the old aura.
- The countdown is whole ticks, at least 1 a frame (ftol(FUN_10014cf0)); ours counts 90 ticks of real time.
  Deletion FUN_10092800 (owner actor +0x76c, +0xa8, +0x202 and shown cleared), also from FUN_10092900 (zone-out,
  despawn, the character-model cap: an aura goes and comes back with its model).
- The filter (FUN_100adee0, config 0x92) is checked every frame: toggling a Config row, or engaging with bit 0 set,
  deletes the aura at once (no `dead`) or rebuilds it (`init` again). Rows that hide one: you (0x11) bit 1, party
  (0x44) bit 11, another PC (0x88) bit 16, a monster-flagged PC (0x22) bit 6. The aura's schedulers start without an
  action, so op 0x02's filter never applies to them.
- FUN_100c59b0 links kinds 0x25..0x34 through slot 1 (+0x76c both ways; the mount uses +0x768); with no owner actor
  it logs and stays unlinked. Kind predicate vt +0x378 = FUN_100828b0 (0x24 < kind < 0x35). File: FUN_100d2f60's
  +0x378 branch, kind + 0xcbce (asm 0x100d36d0), loaded as the mount kinds are (FUN_100730e0, callback
  FUN_100d0d70).
- Files 52211..52226: nibbles 0..7 fire, ice, wind, earth, thunder, water, light, dark for allies (folders gfar gice
  gwin ggro gele gwat glig gdar), 8..15 the same for enemies (gjfa gjic gjwi gjgr gjel gjwa gjli gjda). `star`
  sounds: t70 7195 (allies) / 7196 (enemies), t120 7198 + (n & 7). Each file: an effect rmp `geo_` (19..22
  generators, all attach mode 2, word 0x04100002, life 0; schedulers eff0 / star / kill / stop; sounds 7195..7198),
  a motion rmp `geo_` (sdep spop dead ldam damg chit gurd sway sdam pop0 init corp), skeleton `toum` (2 bones), mesh
  `hf_t` (one tiny triangle, texture `blac`: nothing visible), motions idl0 / btl0, info
  `030000ffffffffffffff254b7097ffff` (size bytes 10..13 = 37, 75, 112, 151).
- `star` (length 120): t0 op 0x03 `kill` (op 0x5f `eff0`, op 0x1e on every generator: the model clones stop, so
  nothing shows for 70 ticks); t70 the sound and op 0x03 `eff0` (length 179..208: op 0x02 starts the generators
  staggered, the loops restart on (aura, aura)). `stop`: six op 0x2d, then sound 7197. `sdep` is `dead`'s twin;
  nothing plays it on an aura.
- Placement (FUN_100c63d0 asm 0x100c7262 -> FUN_100c9810) runs before the saddle code, so a mounted owner's aura
  sits at its ground position; only while the owner's model is loaded and the owner is a plain actor, else the aura
  stays put. Scale FUN_100cf210 (asm 0x100cf624..0x100cf64d): FUN_10022120(info, size) = info[10 + size] x 0.01,
  0xff -> 1.0, size > 3 -> 0.
- LSB (facts): 0x00D Flags5 @0x42 / 0x037 Flags4 @0x58 = GeoIndiElement:4, GeoIndiSize:2, GeoIndiFlag:1; size 1 by
  default, 2 while WIDENED_COMPASS (LSB changes it at once, which restarts the aura; retail keeps the size until a
  recast). Element = indiVisualEffect in the order above, +8 for enemy spells (Indi-Regen 6, Indi-Poison 13). The
  bits go out with the next 0x00D (mask 0x04) / 0x037 after any status effect change.
- The same code's other second-actor kinds: 0x52 range (entity +0x134 bit 20 / 18, actor +0xcc, file 52743), 0x53
  ground target (file 52743).
- *Inferred / open*: whether a hidden owner (+0xb2 bits, GM hide) hides the aura (FUN_100c9810 only places it; ours
  hides it with its owner); `kill`'s op 0x5f `eff0` may stop another PC's `eff0` of the same file (the actor match
  not checked for this case).

## The actor refraction pass: scheduler ops 0x48 / 0x49 (2026-10-25)

- Ops: FUN_10061240 (0x48 actor1, 0x49 actor2, dolls unwrapped, CXiSkeletonActor only): +0x734 |= 2 at once, the
  level +0x744 (0.1 from the skeleton constructors) linearly to f32 @8 over trunc(dur x speed) (update FUN_100612b0);
  the end FUN_100611e0 (also when the scheduler task dies first) snaps to the target, and a target of exactly 0 clears
  bit 1. Drives do not replace each other.
- Bit 1 puts the actor in the depth-sorted translucent list (asm 0x100c7e0a): after the opaque scene, before nearly
  every effect. FUN_100d6d30: TFACTOR = (0x80 - model colour alpha) << 24 | 0x808080. Per actor FUN_10025870 copies the
  whole scene target so far into DAT_10456e6c (scene size, shared); per batch after the base and the shine
  (FUN_1002dc10) FUN_10025330 draws it again: the copy through D3DTS_TEXTURE0 = PROJ x T + (L P11, L P22) on _41 / _42
  (CAMERASPACEPOSITION, COUNT4 | PROJECTED): the pixel's screen uv shifted by (L P11, L P22) / w, right and down;
  colour the copy, alpha sat(4 sat(2 copy.a r) r), SRCALPHA / ONE, z tested not written, fog on, WRAP. An opaque
  model (alpha 0x80) adds nothing; an actor at alpha 0 is not drawn at all (0x100cbf51). (The 2019
  FUN_10024a40, first read as the pass, is the copy; the pass is FUN_10024500, cur FUN_10025330.)
- Uses: 4025 (mob anim 125, a warp-in), 4119 (Terror Touch, Ghost / Bhoot), 50703 (mob anim 1056, a jump), 5022 /
  5030 (abilities 610 / 618).
- Ours: Shine.refract / level (default 0.1), ShineKind::Refract, Effects::refractions; ActorGpu.refract (Refract
  {level, r = Refract::tf_alpha}); ZoneRenderer::render_refraction after the zone render, farthest first: a full-size
  copy per actor, its base batches, its shine, then vs_skinned_refract / fs_actor_refract (copy decoded to the
  shaders' working space, fogged as shade(), encoded again; k the draw alpha). The shine pass now fogs toward the fog
  colour (D3D8 fogs a pass's colour before the add) instead of fading out. flash-shot writes refract_*.png. Tests
  refract_drive, refract_tf_alpha. Offscreen (zone 230 noon): alpha 0x80 identical to the plain frame; 0x40 / 0x3c /
  0x0b glassy with the shifted background added. Not seen live (no Ghost near the test characters).

From the research notes:
- The ops (2019 in brackets): case 0x48 / 0x49 in FUN_10057fb0, asm 0x1005b447..0x1005b4ac [FUN_10057000]; the task
  ctor FUN_10061240 [FUN_10060290], update FUN_100612b0 [FUN_10060300], end FUN_100611e0 [FUN_10060230], countdown
  FUN_10061110, vtable 0x1032bce8. Record: i16 wait @4, i16 dur @6, f32 target @8 (16 bytes). The actor must be a
  CXiSkeletonActor (IsKindOf 0x10330ebc) and the 0x84-byte allocation succeed, else nothing (the stream goes on).
  Task: +0x74 remaining, +0x78 start (+0x744 at construction), +0x7c target, +0x80 total = trunc(dur x speed).
- Dur 0 ends at the first step and writes the target: "0x48 dur 0 -> 0.0" is a reset (5030 uses it). Two drives on one
  actor both write +0x744 every frame, the later-stepped winning *(inf: task-list order)*; each writes its target
  at its end.
- Actor fields: +0x734 bit 1 set by vtable +0x4c(2), cleared by +0x50(2), all bits by +0x54, read by +0x70
  (0x100a49e0); +0x744 written by +0x5c (0x100a4910), default 0.1 (0x3dcccccd in the skeleton ctors). The other +0x744
  writes in the binary are XiModelActor's (a sibling class with its vec3 there).
- The sort (FUN_100c63d0): bit 1, a load fade +0x59c x +0x664 < 1, or a loaded +0x710 texture puts the actor in
  DAT_1047bc94 (FUN_100553c0) with key +0x8c8 = z' x 512 + [+0x8ec] (z' = the clip z / w of +0x5fc, >= 0; +0x8ec 0, or
  4.0 for model flags bit 7 / 8): about 460..510 for actors 1..50 away, above most element keys.
- Draw alpha k = min(1, (f < 0.8 ? 1.25 f : 1) x +0x59c), f = +0x664 = colour alpha / 128 x the near-camera fade; k <
  1e-4 skips the draw. A translucent actor draws into its target (FUN_1001d390 / FUN_1001d240), composited by
  FUN_1001d3b0 (MODULATE2X(TEXTURE, DIFFUSE), SRCALPHA / INVSRCALPHA, alpha test GREATER 0, z off), so the pass adds
  rgb' x α x k.
- The copy (FUN_10025870): the copy as render target, no depth, alpha test and z off, POINT, SELECTARG1 colour and
  alpha, an FVF 0x144 quad (0, 0)..(W, H) at rhw 1 with no half-texel offset. DAT_10456e60 / 54 (the L values) are
  written, never read. The copy texture (FUN_10025260) has the 3D resolution (cfg +0x18 / +0x1a), A8R8G8B8 with the
  usual fallbacks; released on device loss (FUN_10025220), reset on restore (FUN_10025200). It is not the CMoDist
  256x256 targets (DAT_1047b958 / 5c).
- Pass states (FUN_10025330): ALPHAFUNC ALWAYS, ZWRITE 0, SHADEMODE FLAT, WRAP, ALPHABLENDENABLE only when the TF
  alpha != 0x80, SRCALPHA / ONE, TTFF 0x104 (COUNT4 | PROJECTED), TCI 0x20000 (CAMERASPACEPOSITION); stage 0 COLOROP
  SELECTARG1 with the batch's ARG1 (TEXTURE, or DIFFUSE for a mesh's untextured head, asm 0x1002defa), its alpha left
  from the base pass (MODULATE2X(TEXTURE, TFACTOR)); stage 1 MODULATE2X / MODULATE4X with TFACTOR; Z LESSEQUAL, fog
  left on; restored by FUN_100255c0. With ALPHAFUNC ALWAYS hair and cape cut-outs are covered whole.
- The shift at L 0.1, fov 50 degrees, 5 units away: about 2 % of the width, 4 % of the height. Visible α x k with
  copy.a 1: alpha 0x62 0.106, 0x40 0.315, 0x20 0.3125, 0x0b 0.107. *(inf: copy.a is about 1 nearly everywhere, opaque
  scenery writing sat(4 tex.a diffuse.a); the pass colour is fogged like the base's.)*
- The files: 4025 trg0 (mob anim 125) on actor2: t198 0x49 -> 0.22 over 72, t240 -> 0.0 over 40, visible t248..280 as
  the target reappears; 4119 cef0 (Terror Touch, Ghost / Bhoot) on actor1: t37 0x48 -> 0.12, t89 -> 0.0 over 25,
  visible t59..114 during the lunge, α x k peaking about 0.36; 50703 (mob anim 1056, a jump): L 0.1 throughout, bit 1
  left on; 5022 (ability anim 610): 600 ticks -> 0.01, left on; 5030 (ability anim 618): the dur-0 reset at t230, then
  0 -> 0.5 over 330 ticks. Which retail move uses anim 125 is not confirmed (LSB lists penta_thrust, fire_shot,
  stink_bomb).

## Weapon glows, `!in?` / `!kl?`, timed hides (2026-10-25)

- FUN_100cef00 (name, target): vtable +0x1ec = FUN_100ce9b0 looks the scheduler up in every mesh's resource file
  (the part files), then vtable +0x1e0 (the model's files); no motion files, no DAT 0; started on (actor,
  actor). `!in?` (0x3f6e6921) tries `!in1`, `!in2`, `!in3` (DAT_10330f28) and starts the first found.
- Actor +0x840 bits 8..17: `wepN` glow off. FUN_100d6180(N) off: bit clear and N 0 / 1 -> `!w02` / `!w12`, the bit
  set only if found. FUN_100d5fe0(N) on: bit set -> `!w01` / `!w11` unless config 0xbe == 1 (Misc. 3 weapon effect
  Off *(inf: row 2)*); the bit clears when skipped or found. FUN_100d60e0(N, b) hide byte b then off; FUN_100d5f10
  (N, b) show, then on if the applied status (+0x170) is 1 and not InvisFlag, else off.
- Bit 7: `!in?` ran. FUN_100cf060: model +0xb2 != 0 -> FUN_100cf0b0; else once (sets bit 7) `!in?`. FUN_100cf0b0:
  bit 7 set -> cleared, `!kl1`, `!kl2`, `!kl3` each looked up and started.
- Callers: FUN_1008c480 once per model, before `init` (+0x128 bit 31, model kinds 3..5 skipped): FUN_100cf100, for N
  0..9 on when +0xb2 == 0, status 1, vtable +0x320 (model +0x83c, the weapon drawn) and no wepN hide byte, else off;
  after `init` in the default status case (not 0x22) FUN_100cf060. FUN_100973f0 runs every frame for each PC (+0x78
  high byte 0) from the name getter (vtable +0xcc = FUN_10082f20 -> FUN_10097840 -> FUN_100977f0; FUN_100d0510 calls
  the getter even when no plate is drawn) after `init` (bit 29) and not bound (+0x120 bit 7): InvisFlag clear ->
  FUN_100cf060 + FUN_100cf100, set -> FUN_100cf0b0 + FUN_100cf160 (all off). FUN_100977f0's gate: +0x120 bit 9, no
  +0x128 bit 3, +0x120 bits 14 / 15 clear, +0x130 bit 7 clear.
- FUN_100c83c0 (a new status motion, +0x7d8, on the entity's actor, FUN_10085490 == 0): status 0x55 -> hide
  wep0..8; chairs (0x3f..0x53) nothing; else for model kind 0 / 6, kind 2 / 7 or 1 with the monster bit (+0x120 bit
  13), kind 1 bound (+0x120 bit 7 / 8), actor +0x840 bit 22 or entity +0x12c bit 22: show wep0, show wep1, hide wep2.
  FUN_1008b460: state 2 (the frame after "in N") vtable +0x31c(1, 0) (drawn); states 6 / 0x11 (with "out N")
  +0x31c(0, 0) and FUN_100cf160; mounting (state 0 -> 0xe) FUN_100d60c0; the chair state 0x18 FUN_100d5ef0 + hide
  wep2; emote state 0xb hides / shows wep0 / 1 / 4 only for entities with +0x12c bit 22.
- Op 0x75 (case at 0x1005be14): actor1 must exist; i16 @0xe set: only while actor1's status is 1 (FUN_10084390).
  dur x speed == 0.0 (float, before truncation): @8 == 0 show byte 0, else hide. Otherwise a 0x80-byte child task
  FUN_10061960 (hide byte 0 now) counting dur x speed down by frame ticks (FUN_100619d0, ends below 0); its
  destructor FUN_10061920 shows byte 0 when @8 == 0, so a scheduler cut short shows the weapon then. 0xa3: byte 1,
  untimed, ungated.
- Data: `!w01` / `!w02` (`!w00` unused) in 203 part files, `!w11` / `!w12` in 84; `!in1` 391, `!in2` 77, `!in3` 197
  files with matching `!kl1..3`. `!bd0..2` (49 head / body files: eye / glow generators) and `!wsl` / `!wsr` (called by
  `skaz`, op 0x57) are named by no code: data only. `!f00..02` (14 files 39321..): the fishing rod's glow, FUN_100cf180
  on the rod actor (+0x768) from FUN_100cae60 per frame: by status 6 / 0x32 / 0x38 mode 1 after 136 ticks (`!f01`
  while fishing, FUN_100956c0, else `!f02`), 0x27 / 0x3a 102, 0x28 / 0x3b 40, 0x29 / 0x3c 44, 0x2a / 0x3d 68, 0x2b /
  0x3e 0 mode 2 (`!f02`) (table 0x10330ef8); left with fishing, which we do not have.
- Ours: fx/equip.rs keeps +0x840's bits per actor (EquipState) and runs EquipCall::Glow / In / Kill in order at the
  start of each tick (an actor's later calls wait while one of its files loads); op 0x75's timed hides are fx
  WepTimers swept with the live tasks. client/wepfx.rs: the hide bytes (Actor::wep_hide) with their glow calls,
  refresh (FUN_100cf100) before `init`, start_in after it, frame (FUN_100973f0), status_start (FUN_100c83c0, detected
  in actmotion::update when the chosen status motion changes and is in the files; "in N" / "out N" clear it as +0x7d8
  = "    "), Actor::drawn from "in N" to "out N". Live (Lnxtest, Aphelion Knuckles 20514, Hume M main 483 = 8875):
  `!w02` at the equip and each zone-in, `!w01` once the battle files are in, `!w02` at the sheathe, the hands glow. Init's hides are
  seeded on a new actor (Character::init_hidden) instead of dropping the meshes, so a later op shows them. Our
  actor now runs `init` too (retail keeps the player in the entity array; again after each zone-in).
- Not modelled: model kind +0xee beyond "a PC look is kind 0" *(inf)*, +0x120 bits 14 / 15, actor +0x840 bit 22, the
  emote and chair hides (no chair state here; trusts' emotes), the hide bytes reset when a look change rebuilds a
  mesh.

From the research notes:
- A mesh draws while all its hide bytes are 0; FUN_100d60e0's hide goes through FUN_1002c730 -> FUN_1002b430 (mesh
  +0xc + b); FUN_100d6240(N) = the first `wepN` mesh's byte +0xc != 0.
- FUN_1008c6c0 (applied status change): chair statuses hide all; leaving a mount shows all and hides wep2. A fresh
  actor out of battle runs `!w02` / `!w12` and sets the bits; one already engaged runs nothing (its bit is clear).
- A glowing weapon: model ready (not engaged) -> `!w02`; engage -> the battle stand starts, FUN_100c83c0 shows wep0 /
  wep1 while status 1 -> `!w01` (the glow loop); casting engaged (DAT 0 `hwmg`, gate 1) hides them -> `!w02`; the
  next swing's `hwat` shows them -> `!w01`; disengage -> the idle stand -> `!w02`. FUN_100c83c0 shows wep0 / wep1
  again at every status-motion start, so a timed hide can end early when the stand is picked again.
- 8875 `!w01`: t0 op 0x85 `lop0` (stop), op 0x02 `glwc` `glwa` `bld1` `bld4`, op 0x0a SeSep `6191`; t12 `glwd`,
  `glwb`; t20 op 0x73 `lop0` (the looping child: glw0..glw9, bld0, bld3); end t52. 8875 `!w02`: op 0x85 `lop0`, op
  0x02 `bld2` `bld5` `glwe` `glwf`, SeSep `6192`, then op 0x1e stops glw9..glw0, bld3. 66475 `!w11`: op 0x85 `lop1`,
  op 0x73 `lop1`; `!w12`: op 0x85 `lop1`, op 0x2d `dis3` `dis2` `bou3` `bou2`. `!w00` / `!w10` / `!f00` are
  referenced by nothing (leftovers).
- Glow part files: Hume M mains 8870 (model 478), 8875 (483), 8890 (498) and the same ids per race (12046, 15222,
  18398, 21574, 24974, 28150), the second range 63659.., later 72643.. / 81960; Hume M subs 66475, 66483, 66485, ...
  Op 0x75: 3,414 ops in 982 files (`main`, `long`, `hide`, `show`); 0xa3: 1,513 in 312 (`ids0` / `ids1` / `init`:
  model forms).
- Entity model kinds (+0xee): 0 PC (0x00D) / an equipped look with PetFlag, 1 equipped-look NPC, 2 model id, 3 door,
  4 lift, 5 ship, 6 misc (Fomors), 7 automaton-like, 8 chocobo.

## Actor flow: skill files, the +0x80 hold, op 0x2e's end, op 0x7a on us, the battle message queue, the dismount stand (2026-10-25)

- Skill files (FUN_100d25e0, cur tables 0x1035f484..0x1035f550): file A per race for WS < 0x100, WS >= 0x100, dances
  (0xe), runes (0xf); the skirt file B for each when body info byte 9 > 0 (the pair's first when it is 1), the high WS
  / dance / rune pairs included now. Both go on the model list as kind 6 (FUN_100d4410) and stack: nothing drops
  them at the next skill. FUN_100a9500 starts `main` with task +0xac = 0x100a8db0, +0xb0 the caster; the task's
  destructor (FUN_100574a0) calls it: unless another task with that callback still has the caster as actor1,
  FUN_100d44b0(caster, 6) drops every kind-6 file. Ours: fx skill_mains (uid, caster) swept with the live tasks ->
  Effects::skill_files_done; the client's Actor::skill_want stacks the files (no longer the one `pending` slot).
  Live (Lnxtest Combo, Hume M): `[33243, 33755]` added, dropped 2.6 s later as `main` ended.
- FUN_100a9500 (the wait task of the 0x028 starts for categories 3..6 / 0xb / 0xd..0xf): returns 0 until the caster's
  vtable +0x1e4 (FUN_100d12d0: the model and every list entry loaded); no caster actor ends it with no `main`. Then
  every target once: one with no actor or not ready and `main` does not start at all (an earlier reading said
  it waits; it does not). Ours: Actors::ready (character, no pending files, no skill files waiting).
- +0x80 (ops 0x07 / 0x08 / 0x59, ours w.noreact): FUN_100c83c0 returns at once (asm 0x100c844b), so no status
  motion start, no rate change, +0x7d8 kept. Ours: the pose loop keeps the current motion and rate (a counted one on
  its last frame), the under-layer keeps the play's base, a base change does not end the play, and the
  weapon block's status_start waits. Live: a swing's at0 holds its last frame until the op 0x59 hold ends.
- Op 0x2e: a child of its scheduler (FUN_10062310; FUN_10062380 counts dur x speed down, ends below 0); its
  destructor FUN_100622c0 frees the move input and calls FUN_100ca9b0(actor1): +0x7d8 = "    " unless the status
  motion's first three letters are idl 1dl 2dl 3dl btl 1tl 2tl 3tl cor rx1. Ours: fx roots (owner, actor, ticks)
  -> Effects::rooted (our move input off) and status_restarts; the client cuts the play and restarts the status
  motion (Actor::restart) and clears status_motion (the weapon block runs again).
- Op 0x7a with our player as actor1 (FUN_100c63d0 asm 0x100c6f4a..): our position is the pin point (no collision or
  ease) and our facing actor2's + pi; it goes out in 0x015. Ours after the step loop (player_yaw converts the yaw).
- Battle messages (s2c 0x029 LAB_1009e8d0, 0x02D LAB_1009eb10): FUN_100a1a00 blocked -> nothing at all (no line, no
  effect); else FUN_100ad660 -> FUN_100c3300 queues it with +0x50 = the message for 9 / 0xb / 0x32 / 0x2cf / 0x2d (0x02D
  also 0x32b / 0x32d), else the Type byte @0x1a (LSB 0). FUN_100c33d0 steps each entry from the next frame
  (FUN_100c3480): state 0 for +0x50 in {1, 9, 0xb, 0x32, 0x2cf, 0x32b, 0x32d}: target (+0x48) present -> 600 ticks,
  state 1; absent -> 60, state 2; others 0, state 2. State 1: count down (0 -> state 2), then the target gone -> 0, its
  applied status 2 / 3 -> 60. State 2: count down, due at <= 0: kind 9 -> 0x1fe (Monstrosity +0x210: 0x388), 0xb
  0x1fd, 0x32 0x2fe, 0x2cf 0x3a0, 0x2d only in Monstrosity 0x389, 0x32b 0x3f8, 0x32d 0x3f9 (DAT_1035d570); with the
  caster's model the line prints and file 0xaf0 + id `main` runs on it (FUN_100a9700), else the line alone. So a
  kill's level up waits for the mob's death to apply, then 60 ticks; a GM `!givexp` 600 ticks. Ours:
  combat::message_queue (MsgWait). Live: `!givexp 10` -> "attains level 2" and DAT 3310 about 10 s later.
- The dismount stand (FUN_1008b460 state 0xf): our rider with its animal waits until FUN_100d65b0(0) (a `?hi`
  stand motion, the riding idle "chi " on letters 2..3) before `coff`; riding goes on meanwhile. Ours: ride
  Phase::Stopping (applied status, offset and plate lift as riding). Live (Lnxcsfix, Raptor): ran after /dismount
  with status 0 on the riding run `6un`; `coff` 7 ms after `6hi`.
- Left (details below): op 0x6e for actors other than a leaving animal (no data reaches it), `cdam` (only through
  s2c 0x038 on the rider, which ours routes), ops 0x9c / 0x9d (no file), the 0x038 handler's filters.

From the research notes:
- Skill file A (FUN_100d25e0, race code r = FUN_10084420): u16 [0x1035f4bc + 2r] + anim for WS < 0x100, u16
  [0x1035f484 + 2r] + anim - 0x100, dances u16 [0x1035f4f4 + 2r], runes u32 [0x1035f52c + 4r]. FUN_100d4410(res, slot
  1 / 2, id, kind 6) appends to +0x7e4 (entry +0xc kind, +0x10 slot, +0x14 id, +0x1c resource); lookups go newest
  first. The caller FUN_100a9230 (the 0x028 start) makes a wait task (vtable 0x1032e7c0, 0x3c bytes) for a
  CXiSkeletonActor and categories 3 / 0xe / 0xf; no timeout (a caster that goes away kills it).
- 0x100a8db0 walks actor +0x68 (objects holding it as actor1, linked by FUN_10085d50, next at +0x2c) for another
  CMoSchedularTask with that callback. Only kind 6 drops (battle 1, event 2, riding 7 stay); the model dtor's
  FUN_100d44f0 clears the whole list. Children started by `main` carry no +0xac and may outlive the files *(inf:
  their motions are not from the skill file)*.
- +0x80 writers: vtable +0x160 (FUN_100832d0, +1) / +0x164 (FUN_100832e0, -1, floor 0) from the ops 0x07 / 0x08 /
  0x59 sub-tasks' ctor / dtor; knockback (FUN_100aa940 / FUN_100aab70); the engage machine FUN_1008b460 state 0 -> 2
  (one frame while the battle files load). FUN_100c63d0 (asm 0x100c716f) with +0x80 up also skips FUN_100c9810 /
  FUN_100c9c10 / FUN_100ca310 / FUN_100ca730 (linked-actor syncs, not traced) but keeps the per-status placement
  (dead, riding, fishing, chair) and FUN_100ca8c0 (knockback). When it ends, FUN_100c83c0 starts the status motion
  (16-tick blend) if the name differs from +0x7d8 or +0x79c is set.
- Op 0x2e's ctor raises +0xfc (vt+0x30c(1)), the dtor lowers it; the sub-task ends when its counter goes below 0.
  FUN_100ca9b0 takes the name from FUN_100c8bb0(+0x824). It hits `wlk` `run` `?lk` `?un`, riders (`chi` / `?hi`),
  fishing `fh1`, sitting `si1`, chairs `ci1`: a looping last scheduler motion is cut, and the status motion restarts
  from frame 0 even when the same one was playing.
- Op 0x7a: P = actor2's point +0x7a4 (vt+0x1c4) + RotY(actor2's yaw) x the offset +0x7b4; the facing only for points
  < 0x30. Inferred: the actor -> entity copy for c2s 0x015 (2019 FUN_10096c00) is not traced in cur; keys do nothing
  while pinned (FUN_100a5ec0 runs, the pin replaces its delta). End (dtor FUN_10061f50): +0x7a4 = -1, ref cleared,
  +0x5fc = +0x5c4, +0x608 = 1; the player stays where the pin left it *(inf)*.
- Message queue entry (100 bytes, FUN_100c3060): +0x40 text object (due only at its state 2), +0x48 target index,
  +0x4a caster index (each our player's index DAT_10485f7a when FUN_10086fc0 says invalid), +0x50 message, +0x54 state,
  +0x58 i16 counter. 0x02D sets DAT_10482f40 / DAT_104855aa from @0xc / @0xe. Dead = target +0x170 2 / 3. The effect
  needs the caster with +0x120 bit 9; the Monstrosity test is caster +0x210 (u16 from 0x00D @0x3E / 0x037 @0x54,
  FUN_1009acb0). DAT_1035d570's four language columns are equal. 0x388 = file 3704 (the same `main` as 3310), 0x389 =
  3705. LSB: a level down (on our death) waits for our death, + 60; `!takexp` as `!givexp`. Ours drops retail's i16
  truncation (at 300 fps it would count a tick a frame).
- FUN_100d65b0(0): true when one of the 5 motion regions plays a motion matching the model's idle name +0x7c8 under
  mask 0xffffff, or 0xffff00 while riding (FUN_10084370); a rider's +0x7c8 is "chi " (FUN_1008a1a0 sets entity +0x190
  = 0x20696863, FUN_1008a2f0 copies +0x1a4). Argument 1 (dig, chair) also needs the frame past DAT_1032c9a4. No
  timeout; other riders go on at once.
- Op 0x6e: in 102 schedulers, all animals' `coff` / `cdam`: 39275 / 39276 (chocobo), 55295..55432 in pairs (the
  personal-chocobo race files), 102705..102743 and 102768 (mounts); no effect file. `coff`: u16 @6 72, f32 @8 12.0
  (chocobos) / 10.0 (mounts); `cdam`: wait 90, then 120, 8.0. FUN_100aad40: +0x101 = 1, +0x118 ticks, +0x11c speed,
  +0x120 = RotY(yaw) (1, 0, 0) x speed. FUN_100aadf0, from the movement update FUN_100a57f0 (any actor; the local
  player's before its input, FUN_100a5ec0): pos += +0x120 once per whole tick (5x fast at 300 fps; ours continuous).
  +0x101 also makes FUN_100c63d0 take the goal directly and an animal pick its motions itself.
- `cdam`: no code names it (no 4cc 0x6d616463, no string, no op). The only path is s2c 0x038 (LAB_1009dee0, asm
  0x1009dee0..0x1009e088): indices @0x10 / @0x12 valid with ids @4 / @8, both +0x120 bit 9, neither +0x124 bit 29,
  not filtered by (DAT_104808fc | DAT_1047fb40) & 0x800 with DAT_10487e48 or by bit 7 with flag 0x20, `hov1` through
  the 0x92 filter (FUN_100adee0); then actor1's model (entity +0xa0) vt+0x298(4cc, actor2's model, 0). The animal
  (+0xa4) is never addressed: a sent `cdam` plays the rider's (38603: holds 45, `chd?` 6, `bb1?` 36); the animals'
  `cdam` is unreachable. Ours runs every 0x038 without these filters.
- Ops 0x9c / 0x9d: a following doll, then FUN_100ac290(f32 @8): y fixed at that value, x / z follow. No audited file
  uses them.

## Colour drives: op 0x88's lock, op 0xa0, drives with their scheduler (2026-10-25)

- CMoActorColorDriveTask (FUN_1005f6c0, 0x88 bytes): ops 0x29 (actor1) / 0x2a (actor2) / 0xa0 (actor1) channel 0
  (model colour), 0x46 / 0x47 channel 1 (overlay colour); a child of its scheduler task. The constructor walks the
  actor's task list: a CMoLockColorDriveTask (op 0x88, FUN_1005f320) whose scheduler is another sets +0x85 (this drive
  never writes; its first update deletes it); a drive of the same channel is deleted (its destructor runs) first.
  Update FUN_1005f820: rem -= frame ticks, per byte trunc(start + (target - start) k), deleted below 0. Destructor
  FUN_1005f990: +0x86 (param 7, only op 0xa0) writes the target. So a scheduler cut short freezes its fades where
  they are and snaps 0xa0's; a lock made after a drive started does not stop it. Op 0x88's own destructor with time
  left writes 0x80808080.
- Data: no 0x29 (8,085) or 0x2a (1,850) drive runs past its scheduler's end op, so the freeze shows only when a
  scheduler is killed early; 0xa0 has no use in any DAT.
- Ours: Effects::fades is ColorOp (Drive / Freeze / Snap); fx keeps the running channel-0 drives (owner task, ticks,
  target, snap) and the locks; the client steps the fades as before, Freeze clears the fade, Snap sets the colour.
  Tests color_lock, color_drive_ends, blocked_drive_stops_running_fade.

From the research notes:
- Constructor sites (asm `CALL 0x1005f6c0`, arguments from the pushes): 0x29 case 0x1005bd1c (actor1, channel 0),
  0x2a 0x1005bd7a (actor2, 0), 0x46 0x1005b22b (actor1, 1; CXiSkeletonActor only), 0x47 0x1005b2a4 -> 0x1005bda4
  (actor2, 1; CXiSkeletonActor), 0xa0 0x1005b2ee (actor1, 0, snap 1). Channel 0 = the model colour (vt +0x2c /
  +0x30, actor +0x660), 1 = the overlay colour (vt +0x40c / +0x60, +0x74c).
- CMoActorColorDriveTask [2019 FUN_1005e710], vtables 0x1032ba7c / 0x1032ba60: parent (+0x10) = the scheduler task
  (FUN_10074790); +0x84 channel, +0x85 blocked, +0x86 snap; the walk is the actor's task list (+0x68, link +0x2c);
  the lock class is 0x1032b7c8, both classes derive from 0x1032c960 (a lock is never taken for a drive); +0x74 =
  +0x78 = ticks, +0x7c the channel's current colour, +0x80 the target u32 @8; k = rem < 0 ? 1 : 1 - rem / total. A
  blocked drive still deletes the running drive of its channel (that fade stops where it is); a blocked 0xa0 snaps
  to its target at once.
- Op 0x88's task (FUN_1005f320 [2019 FUN_1005e370]): 0x7c bytes, vtables 0x1032b9ec / 0x1032b9d0, class getter
  FUN_10056960; +0x74 ticks, +0x78 flag 1, attached as actor1 and actor2 of the actor; update FUN_1005f3c0 (timed
  out: flag 0, deleted), destructor FUN_1005f3f0.
- Data: 0x29 in 3,062 files (`pop0` 4,620 ops, `main` 555); 0x2a in 756 (`tgt0` / `tgt1` hit tints, DAT 0
  `hit7`..`hi10`); 0x46 980 ops / 286 files; 0x47 574 / 219. Op 0x88: 493 ops in 173 files (`main`, the model files'
  `jh01 jh02 js01 js02 maix`, spells' `cst0`). 3096 `cst0`: 0x88 for 130 ticks at t0, op 0x29 to 0x80000000 over 30
  at t10, back to 0x80808080 over 30 at t82: the caster's colour is locked for the cast, so a monster's hit tint
  (0x2a from the attacker's `tgt?`) does not flash it. Also 2454 `ini2` / `ini3`, 50713 `main`.

## Model hide / show and the part files' generators (2026-10-25)

- FUN_1008e4d0 decides the model's hidden state each frame (bound to the running event: the script hide; else the
  server hide bits, the event's filter of non-participants, /hidetrust): ours event::hidden, now what
  Actors::hidden answers (it had the server bit only).
- Hide, once (FUN_10085a50 [2019 FUN_10084360], model +0xb2 bit 1): vtable +0x48 (FUN_10085570) deletes every
  non-static generator clone on the actor (static: flags 0x400 or op 1's life 0, FUN_100539e0); FUN_10085620: a
  static clone with no live element is soft-stopped, else its first live element gets +0x17a = 1 (FUN_10046070 does not
  draw it; it still updates); FUN_10085820 pauses the actor's scheduler tasks (FUN_10074a30, +0x22, children too;
  the file-root flag +0x1a bit 4 exemption not traced).
- Show (FUN_10085a10 [FUN_10084320]): FUN_100856f0 restarts the static clones with no element (FUN_100531d0) and
  clears +0x17a; FUN_100858f0 resumes the tasks; vtable +0x308 runs FUN_10085060 on the model file and, for a
  skeleton (FUN_100d62c0), every mesh's file: each 0x1000 generator with an attached mode (1, 2, 4, 5, 7..0xc,
  0x10..0x13) has its clones on the actor deleted and a new one started on (actor, none). FUN_10085060 also runs as each
  of those files comes in, so PC part files' looping generators start (14 Hume M files: 7419 eyes, 8372 feet,
  8700 / 8708 / 8926 / 41221 mains `gm01..gm06`, ...); ours never started them.
- Ours: fx model_hide (Effects::hidden_actors) before model_generators: kill / Instance::held (no update while hidden;
  restarted at the show) / ElemCpu::hidden (left out of draw_items) / Task::paused; at the show the actor's
  Owner::Actor instances go and model_generators starts them fresh. Actors::models gives the model files then the
  part files. Not done: the skeleton's `fvib` clone made (not started) at the show; the +0x764 / +0x814 clones.
  Tests model_gens_unhide (model 1526 `g000`), part_file_gens (8700).

From the research notes:
- FUN_1008e4d0: bound to the running event (+0x120 bit 7, DAT_104807f5): hidden iff +0x120 bit 17 (the script hide,
  event ops 0x22 / 0x4e); otherwise hidden iff +0x120 & 0xc000 (bit 14 = 0x00E u32 @0x20 bit 1; bit 15 from
  FUN_100a17f0, not traced).
- The hide's vtable +0x48 on a skeleton (FUN_100d6370) also deletes the +0x764 and +0x814 (`fvib`) clones; the
  show's FUN_100856f0 clones `fvib` (vt +0x1ec lookup) on (actor, actor) for a skeleton without a +0x814 clone, not
  started.
- FUN_10085060 [2019 FUN_10083970] runs only with vt +0x124 (entity +0x130 bit 1) and model +0xb2 bit 1 clear; it
  kills the generator's clones on the actor (FUN_10053a00(gen, actor, 0, 0, 0)), then clones each onto (actor, none)
  and starts it (at most 128). It runs as each file comes in: the model file and each part file (FUN_100cfa50,
  FUN_100d1450, FUN_100c4290, when the resource kind byte is 1).
- Data: 463 NPC model files (1300.., 51795.., 99907.., 101239..) have looping attached generators (e.g. 1526 `g000`,
  mode 1). Hume M part files with them: 7419 (`eye1 grw1 eye2 grw2`, mode 9), 7575 / 7576 / 7577 / 7581 / 7596
  (body), 8372 (feet: `fr00..fr06 dis0 tub0`, mode 1), 8700 / 8708 / 8926 / 41221 (mains: `gm01..gm06`), 63434,
  71567 (`wil0 wir0`), 71593 (`wa00 han0`).

## Lit D3b / D3m effect elements, element-update op 0x6e, the CMoDist fan's ZBIAS (2026-10-25)

- Op-1 flag 16 lights a D3b (FUN_1003f440) or a plain D3m (FUN_10040670): both keep LIGHTING from the common draw
  FUN_100467e0 and carry normals (FVF 0x152). D3a and CMoDist turn it off; specular D3m clears the flag. Light
  matrix B = the element's view (FUN_10045c50, translation dropped); with a parent and generator +0xdf bit 1 clear
  B Ry(3 pi / 2) P^-1 (literal, a quirk); orientation 1 / 2 with bit 0: rot(V_b50) Ry(pi). +0xdf bit 1 is set only
  for the door parts of 83895 / 83896 / 83903 / 83904 (`0b11..0b32`), 83897 `pb41`, 83905..83908 (`0b10..0b22`). With
  bump mapping on (our scenery's mode) one directional light: the eased background light (FUN_10187720) x the
  background light scale, direction through B with the translation added (math +0x50); AMBIENT = FUN_10188e00 mode
  0 = trunc(min(a, 1) x 128) bytes; material from the vertex colour (COLORVERTEX, AMBIENT / DIFFUSE MATERIALSOURCE
  1), NORMALIZENORMALS off: the normal through WORLD's inverse transpose unnormalised (a scaled element lights by
  1 / s). D3b normals: the packed key normals (10 bits each / 512) blended by the weights, not renormalised. Ours:
  EffectsGpu::set_light (the client's and zone-shot's zone Lighting), Params.light, Draw.light_col / ambient, the
  update pass writes the light direction into out words 37..39 of lit D3b / D3m elements, fx_lit in vs_mesh
  (variants 0 / 1) and vs_morph. 599 lit D3b (pigeons, ducks, kites, butterflies, fish, door parts) and 8,360 lit
  D3m generators were unlit. Not modelled: the two-light mode (bump mapping off), the DAT_10456a7c boost, the area
  env by generator +0xc4, MMB stand-ins.
- Element-update op 0x6e (case 0x1004b181, D3b only by IsType 0xf): d = vtable +0x44 = FUN_10045d00 (0 behind the
  camera, else the eye distance); d == 0 nothing; else weight 0 = 0 below a, ramp a..b, 1 b..c, ramp c..e, 0 from e,
  weight 1 = 1 - that. 277 generators in 10 files: the Riverne spatial-displacement warps (files 125 / 129 / 130 /
  131) open into their disc within 11 yalms; ours showed the sliver for good. Offscreen (zone 29 aw01 gr01): disc at
  8, sliver at 16.
- The texture warp (elem +0x140 / +0x144 / +0x148, FUN_10075700) is dead code: nothing writes them, so the amplitude
  is always 0. Closed.
- CMoDist / VuDist pass 2 draws after pass 1's RS 0x103530d0 set ZBIAS 0: ours drew the fan with the effect pass's
  ZBIAS 15 (to_clip_z without it for variant 9).
- Tests lit_cases, ambient_bytes, crossfade_6e (CPU references in fx/elem.rs), gpu_morph_crossfade (DAT 129).

From the research notes:
- CMoD3bElem vtable 0x1032ac90: +0x18 dtor FUN_1003fb50, +0x20 Exec FUN_10045a40, +0x2c common draw FUN_10046070,
  +0x30 IsType FUN_1003fb40 (== 0xf), +0x44 camera distance FUN_10045d00, +0x48 draw FUN_1003fbb0 -> FUN_1003f440
  (weights FUN_1003f8a0), +0x50 screen rect FUN_1003fc30; ctor FUN_1003fb70. The D3b vertex buffer is DAT_1047bbb0
  (FVF 0x152).
- Light matrix: the element's view by op-1 bits 13 / 14 (0 rot(V) = DAT_1047bfa8+0xb90, 1 +0xd10, 2 +0xd50, 3 +0xc10;
  bit 3 identity); the parent is the +0x108 snapshot, else generator (+0x100 or +0xfc) +0xa4; FUN_10045800 inverts
  the whole 4x4. Generator +0xdf bit 0 (file 56885) is a screen-space depth clamp in FUN_10044f10, unrelated.
- Env: the zone env DAT_1065cb04, or the area env keyed by generator +0xc4 when non-zero (FUN_101889c0, falling back
  to the zone; the writer of +0xc4 not traced). Env not ready (the state word at ECX - 0x1c != 1): Diffuse = Ambient
  = 255.0, direction (0, 1, 0). The light's Ambient DAT_1065ca34 has no writer (0). LightEnable(2..7, 0), SPECULAR 0.
- Two-light mode (zone+0x3949c == 0: bump mapping off; zone 0xb6 always): FUN_1018b960 -> FUN_10188b70: L0 = the raw
  sun direction env+0xa4 with env+0xe4 (bg sun colour) x the bg light scale, L1 = the raw moon direction env+0xc4 with
  env+0xf4 (bg moon) x the scale; both through B and both on, so the one below the horizon lights downward faces.
- The boost: FUN_1000bf30 / FUN_1000be50 reject a directional light with a zero direction; with DAT_10456a7c set and
  every channel < 0.8 the colour is multiplied by FUN_10017100's factors and clamped to 1; FUN_10188e00 does the same
  to the ambient.
- Ambient and material are set when flag 25 is clear or flag 16 set. SetMaterial(DAT_1047bc28, built by
  FUN_10046380): diffuse 1, ambient 0.7 (unused: both sources are COLOR1), specular 0, emissive 0, power 50. Device
  init: COLORVERTEX 1, LOCALVIEWER 0, NORMALIZENORMALS 0, SPECULARMATERIALSOURCE 2, EMISSIVEMATERIALSOURCE 0;
  NORMALIZENORMALS goes on only around actor and specular draws (0x1001cf27, 0x1002bfdb, 0x10041972).
- Worked numbers (Cv 0x80 / 255, bg ambient 0x50 -> Ga 40 / 255, light 0xc0 / 255 x scale 1.4, one light, V = I, no
  parent): up-facing at noon 0.60786; scaled 1.5 (N.L 0.66667) 0.43149; facing away 0.07874; parent T(100, 0, 0):
  dir' (-0.99995, 0.0099995, 0), 0.08403 (with +0xdf bit 1: 0.60786); orientation 1 + bit 0 (flags 0x41), dir (1, 0,
  0) -> (-1, 0, 0). Ambient bytes: 0x50 / 255 -> 40 / 255, 1.0 -> 128 / 255, 0.999 -> 127 / 255.
- Survey: lit D3b 599 generators in 83 files (432 in zone DATs 100..399), attach mode 0 for 501, all view selection 0
  (so the orientation override never applies to a lit D3b). D3a (1,301) and CMoDist (104) carry the flag but draw
  unlit; DistModel 2 (no visible change); one ring (83908 d_pi/effe/iccl/gr00: FVF 0x42 has no normal, ambient only,
  inferred).
- Op 0x6e: record `6e 06 | a | b | c | e | 0` (the last word unread). FUN_10045d00 returns 0 when +0x190 > 0 (behind
  the camera), else |+0x188|, written by FUN_10044f10 in the Exec (this frame's or the last one's: not pinned). Users:
  files 125, 129, 130, 131 (`1wps` K 2; (11, 14, 100, 120) and (11, 13, 60, 70)), 168, 83905, 83906 (`kmo1`, (11,
  13, 22, 28)), 230 (`geem`, (12, 16, 50, 60), lit), 52786 / 52787 (`gra0`, `wa70`, (11, 13, 60, 70)). Test values
  (11, 14, 100, 120): d 5 -> (w0, w1) = (0, 1), 12.5 -> (0.5, 0.5), 14 and 50 -> (1, 0), 110 -> (0.5, 0.5), 120 and
  130 -> (0, 1); (11, 13, 22, 28): 12 -> w0 0.5, 20 -> 1, 25 -> 0.5, 30 -> 0.
- The warp FUN_10075700 tests +0x144 (the amplitude, asm 0x10075713); the CMoElem ctor FUN_10044890 zeroes +0x140 /
  +0x144 and nothing else stores to +0x140..+0x148.
- CMoDist pass 1 (RS 0x103530d0) sets ZBIAS 0; pass 2 (RS 0x10353178) does not restore it.
- DistRing (done 2026-11-10, the squeeze pass render/squeeze.wgsl): retail squeezes the viewport into the 256x256 copy (FUN_10042d00) and reads it back, so the
  band shows the scene blurred over about W / 256 px and shifted about (-0.5 - W / 512, -0.5 + H / 512) px (content
  right and up; at 1920x1080 (-4.25, +1.61)). Copy texel (i, j) samples u = (i W / 256 - 0.5) / W, v = (H - 0.5) / H -
  j / 256 (linear, MIRROR); a ring pixel u = (px + 0.5) / W, v = (H - 0.5 - py) / H (inferred from the D3D8
  rasterization rules).

## Self-starting schedulers: end loops, the load-time start, op 0x52 time windows, op 0xa2, update op 0x64 (2026-10-25)

- Scheduler chunk (type 7): @0x10 an unused stream, @0x14 the main stream, @0x18 the end stream, @0x1c the length
  (overwritten at link by FUN_10056ae0 with max(start + dur), op 0 included). An op 0x01 in the end stream (a bare
  flag, 562 schedulers) makes FUN_10057c20 restart the task at its end: FUN_100573e0(res, 0, 0) speed 1.0, the action
  wrapper dropped without its release (the rest of that action never prints), the parent link dropped (a calling
  parent waits for ever), the end callback dropped; the frame after the end op resets it and the next runs the ops,
  so W ticks of waits repeat every W + 1 at 60 Hz. Op 0x73's children restart the same way.
- FUN_10073430 parses every DAT the loader reads; its link pass (FUN_10056a50) starts every scheduler with (an end
  loop or a main-stream op 0x52) and no op 0xa2 (FUN_10056e80), on no actors, speed 1.0, stepped at once: 1041 in
  134 files (127 zone / area scene DATs: water, smoke, crystals, boats, birds, pigeons, butterflies, thunder; 7 event
  files, whose actor-attached generators sit at the world origin). The weather object FUN_1018a7a0 kills every task
  of a `weat` scheduler and starts the chosen folder's; when neither the tag nor `suny` exists under `weat` the
  current build does nothing at all (ours fell back to `weat` itself). Zone / sub-area unload (FUN_100446a0) ends
  every clone of the file's generators and every task of its schedulers, whatever started them.
- Op 0x52 (case 0x100584b0): the task's countdown runs on the Vana'diel clock (+0x140; DAT_1065cb0c, the frame's
  delta in 1/60 Vana'diel seconds); window start @8, end @0xc (equal = all day), period @0x10, tolerance @0x14. Outside
  the window: sleep to the next start; inside: a copy (FUN_10074920, tick clock, not looping, countdown = the op's
  wait x speed, inserted after the running task so it steps this frame) when the phase is within the tolerance of a
  boundary, then sleep to the next boundary. The op stays (return 2): the source never ends. Op 0xa2 has no case; it
  only keeps the scheduler from starting by itself (32 NPC / model file schedulers).
- Update op 0x64 (case 0x1004b249): the element's angle about the slot centre S[k..k+2] against the direction
  (S[k+3], S[k+5]) times the op's factors into rot x / y / z, wrapped (the ducks' heading as they circle).
- Ours: dat::sched::{loops, auto_start, span}; Task::{ends_loop, restart, vana}; Flow::Pause; Effects::start_auto
  (zone, sub-area at each load, the weather folder, every newly registered library), vana_now / vana_dt from the
  frame's day fraction (rounded), leaked (the dropped action contexts, cleared at a zone change); switch_zone and
  drop_sub_area kill by library. Offscreen zone 102: the pigeons at 11:00, none at 11:30. Tests end_stream_and_auto,
  vana_windows, hato_at_eleven, end_loop_period (91), weather_switches_schedulers, clone_inherits_wait.
- Not traced: which emission op fills update op 0x64's slot; whether the weather object comes in the zone parse's
  frame; the sub-area weather; who starts the 32 op-0xa2 schedulers.

From the research notes:
- Units: Vana'diel time in 1/60 Vana'diel second: hour 216000, day 0x4f1a00 = 5184000; 1500 a real second, 25 a 60 Hz
  tick. FUN_1018c2b0 each frame: DAT_1065cb1c the full timestamp (from the server clock when logged in, else
  free-running), DAT_1065cb18 its time of day, DAT_1065cb0c = cb1c - cb10 (last frame's). Ours rounds the day fraction:
  from f32, 11:00 lands on 10:59:59.98 and misses the window.
- Op record (both streams): u8 code, u8 len (low 5 bits, in u32s), u16, i16 wait @4, i16 dur @6, operands @8. Every end
  loop's end stream is 01 01 00 00 00 01 00 00. Over all 304116 schedulers the end stream is op 0 alone in 300447, 69 6a
  00 in 3104, 37 00 in one. Stream @0x10 is op 0 alone in 301009 and 69 6a 00 in 3104; no reader was found (unused,
  inferred). The recomputed length equals the header in 298918.
- Task (CMoSchedularTask, 0x14a bytes, vtable 0x1032b860): +0x18 owner key, +0x1c 'Ms', +0x80 resource, +0x84 parent,
  +0x88 op, +0x90 action wrapper, +0x94 / +0x98 elapsed / countdown, +0x9c speed, +0xa0 early-resume, +0xac / +0xb0 end
  callback, +0x140 Vana'diel clock, +0x141 loop, +0x145 ended. Step FUN_10057e10: an op returning 2 stays on that op.
  FUN_100573e0 with n > 1 sets speed = n / +0x7c (the event op 0x45 family; ours uses the sum of waits).
- The auto-start path: FUN_10056a50 runs once per resource (the relocation test res +0x70 < 0x10000); FUN_10056b80(0, 0)
  takes a reference on the resource and every folder up to the file (the file stays loaded while the task lives), then
  FUN_10056ce0 and FUN_100748c0 step it at once inside the load with the last frame's delta. Loaders FUN_10072fd0
  (cached by file id: a file still loaded is not parsed again), FUN_100731b0, FUN_10072a70. Actor modes 1 / 9 with no
  actor attach to the identity (jump table 0x1003c650); op 0x0a with no actor1 is silent, op 0x60 plays.
- Not auto: the 32 op-0xa2 schedulers sit in 1627 hana/b_ha/han1, 33015 m_ob/effe, 33123 m_wa/san1, 33126 m_wa/win1,
  51503 m_gi/pian, 51555 m_ev/suzu, 62870..62872 m_ev/bels / belb / belw, 62927 m_bt/show, 62933 m_ev/toke (always 01 a2
  52 ...); who starts them with actors is not traced. All 562 end-loop schedulers are auto ones.
- Op 0x52 record (24 bytes): wait @4 becomes the clone's first countdown (0 in most; 29 have one: 5 .. 7430, e.g.
  weat/thdr/kmi1/s000 claps 10, m_ev/bels/s002 80). Handler: s == e means the whole day; n = now - s, len = e - s (each
  + day when negative); n >= len: countdown day - n; else p = n % P, clone when p < tol or (n + tol) % P < tol,
  countdown P - p. A first evaluation in [P - tol, P) spawns early and the boundary spawns again; tol >= P spawns at
  every evaluation; P 0 would divide by zero (none in the data).
- The clone (FUN_10074920, FUN_10057d60, inserted by FUN_100750b0 after the running task): +0x140 / +0x141 /
  +0x143..+0x146 cleared, actors re-linked, the wrapper's count +1, the parent link +0x84 kept (its dtor decrements a
  parent wait count it never raised). A clone that reaches another op 0x52 becomes a spawner and stays parked there (124
  f_ta/effe/ptel: one more parked clone per Vana'diel day; harmless). Ops before op 0x52 run once at the start (341
  t_wi/effe/tobi/s001 starts tob2 / tob1 at load only).
- Windows: 202 f_la/mode/hato 09:00-09:50 P50, 11:00-12:00 P60, 14:00-14:58 P58, 15:00-16:00 P60, 16:00-16:50 P50, tol 3
  min (one flight a window; spline paths line / lin1 / lin2); 103 s_pa weat/fine and suny/kamo 07:00-07:36 and
  16:00-16:36 P36, 12:30-13:24 P27, tol 5 min (ducks); 223 / 224 f_yu weat/suny butterflies (flag-0x1000 generators, so
  op 0x02 soft-stops the weather's running instance first); 83901 f_ma/weat/thdr/sb01 00:00-23:54 P12 tol 6 (lightning,
  spawns on any first evaluation); 62927 m_bt/show/p6on 18:00-18:59 P1 min tol 2.
- By folder (scene DATs): weat/thdr 100, suny 55, fine 49, clod 13, dryw 8, bolt 7 (all windows; 232 in weat); mode/hato
  35, wasi 34, inse 32, bird 28, 'cyo ' 26, tobi 20, kamo 13; effe/dor1..3 168, smok 24, umi0..3 33, the crystal loops
  of 641 (134). Files: zone maps 3..250, the area maps 516 / 541 / 545 and maps 700..743; event files 56783, 56784,
  56787, 56790, 56795, 57670, 67439.
- The schedulers and their 37 op-0x03 children use only ops 00 01 02 03 0a 1e 52 5f 60: no path drives, dolls, motions
  or models. Op 0x5f kills by name (FUN_10056eb0: every task of the resource, clones too). A sub-area left and entered
  again is parsed again, so its auto schedulers start again.
- Update op 0x64 (table 0x1004e03c; 153 zone-DAT generators, none zone-auto: kamo ducks, d_ri/effe/kumo): k = (op word 0
  >> 13) & 0x3f; d = element pos - S[k..k+2]; a = -atan2(S[k+5], S[k+3]); t = atan2(d.x sin a + d.z cos a, d.x cos a -
  d.z sin a); each non-zero factor @4 / @8 / @0xc gives rot x / y / z = wrap_pi(t x factor). The emission op that fills
  the slot is not traced (inferred: the one sharing slot k).
- Open: whether the weather object runs in the zone parse's frame (a weat op-0x52 clone spawned at load would be killed
  with it unless stepped in between); the sub-area weather (their chained environment, inferred the same); retail's file
  slots on event op 0x34 area swaps (ours starts the auto schedulers again there; inferred).

## Effects carried over a zone change (2026-10-26)

- The user: a glowing square floating in the air after zoning (East Sarutabaruta), and a big swirl in the Mog House
  after zoning into the Maze of Shakhrami with three trusts out (a zone change despawns trusts without their `sdep`),
  dying and going home. Only the user's client drew them; mine at the same spot had none.
- Ours: Effects::switch_zone killed only the old zone's, sub-area's and weather instances, but cleared the tasks,
  dolls and model table (`models`), so instances owned by actors (model generators) or tasks survived with nothing
  left to end them. With their actors gone the attach falls back to the identity (0x1003c5f0): the next zone's
  origin, where the Mog House puts the player.
- Now switch_zone kills every instance: the actors are rebuilt and the tasks cleared with the zone anyway; the model
  generators of the actors still there start again (`models` is empty).
- Diagnostics (ours): turning the F12 lines on logs every live element and every non-zone instance (owner, actors,
  attach word, position, element count: Effects::describe_insts); scripts have `act:fxdump`.
- Still open: the user's first report, a glowing square at Nine's left hip while Shantotto II was out (not reproduced:
  in ours her model generators are killed by `efon`'s `efkl` right after the summon). The F12 dump is for that.

## A new scheduler task takes its first step at once (2026-10-27)

- User report: Shantotto II had none of her six coloured orbs (retail: they circle her), and left effects behind in
  fights. Her model file (100017) `ids0` -> op 0x57 `efon`: op 0x03 `efkl` (op 0x1e on all twelve), then op 0x02 g1s1 ..
  t1t1 (the orbs and their trails). Ours queued `efkl` as a new task that ran after `efon` had started the twelve, so it
  killed every orb at once (fxdump: no live element of file 100017).
- Retail: ops 0x03 / 0x73 (FUN_10055c00 / FUN_10055cc0), 0x09, 0x57, 0x3b, 0x3c and the action starts (LAB_100a7640)
  create the task with FUN_10055d30 and then call FUN_10073910: the new task becomes the current one and its vtable
  +0x20 (the step) runs there and then, before the creator's next op.
- Ours: Effects::run_new steps a new task at once (fx/tasks.rs: ops 0x03 / 0x73, 0x09 / 0x57, 0x3b, 0x3c, 0x24 / 0x5d
  and run_pending's starts), then marks it `stepped` so the frame's step passes it by once *(inf: one step a frame,
  which keeps the hit sparks at T+5 ("Effect schedulers"); test fist_hit_sparks)*; `stepping` is a stack of the slots
  being run. Live: Shantotto II summoned in West Ronfaure, 36 live elements of 100017, the orbs circling her.

## Dolls made before the actor's first pose (Shantotto II's summon sparkle, 2026-10-27)

- User report: Shantotto II's summon sparkle shows at a Taru's standing height while she hovers well above it.
  Her model's `spop` (DAT 100017) runs op 0x9a, then op 0x19 0x399: file 0xaf0 + 921 = 3721's main, whose 13
  generators attach in mode 1 at point 0x2b on Doll(1), taken the frame her model came in.
- Ours took the doll's points (0..0x30) at once, before her bones had a pose: the skeleton's rest pose, without the
  hover (live: rest point 0x2b y -0.41, at her first pose y -1.52).
- Ours now: a doll of an actor not yet posed (Actors::posed: no bones yet) keeps no points; who_point reads the live
  ones until the first pose, and step_tasks fills the doll's points then *(inf: retail's model is posed before its
  init schedulers run, so its doll never sees the rest pose)*. Live: the user confirmed the sparkle on Shantotto II.

## Held elements and their linked clones (Mihli's leftover puffs, 2026-10-27)

- User report: effects left behind in fights, first put on Shantotto II, then on Mihli Aliapoh's Protectra; retail
  shows nothing. Live repro (Lnxcsfix WHM 20 with Mihli, a Forest Hare in West Ronfaure): the leftover is file 4628
  (Mihli's job ability at the start of the fight, category 6 arg 0xf5, a second before her Protectra), folder
  `bsho`: pko1 / fro3 elements (flag 0x20000001, no draw, life 80) held at life 0 for good, each driving a linked
  clone (pkb2 / frm4, three teal puffs over her head) that never stopped emitting. Protectra (2927) itself ended clean.
- Retail FUN_10043ca0: life < 1 -> the end stream (FUN_1004d770); unless flag 0x20000000 the element is deleted; held
  ones get life 0 and are deleted once their linked clone (+0x164) has a reference count (+0x18 & 0x7fff) under 2.
  The element holds one reference (AddRef at 0x1004dee2 when emission op 0x44 / 0x53 / 0x6a makes it) and every live
  element holds one on its generator (released in FUN_10043b30), so the held element goes when the clone has no live
  elements. With no linked clone it stays held.
- Update ops 0x33 / 0x46 (FUN_100499d0, case 0x1004a654): the clone follows the element every frame, but runs
  (FUN_10048740) only while the element's life (+0x110) or the clone's life (+0xd0) is not 0; op 0x25 needs the
  element's life. +0xd0 is the clone's life and +0xc8 its elapsed (FUN_10048740's t = 1 - (life - elapsed) / life).
- Ours (fx/mod.rs): Effects::expire deletes a held element whose clone is gone or has no live elements; drive() still
  moves a 0x33 / 0x46 clone with a held element but runs it only while either life is not 0. fx-shot of 4628 in zone
  100: before, 40+ `bsho` elements at 40 s; after, the puffs fade out by 4 s and nothing of 4628 is left.

## Clones belong to their task by uid, not by slot (Shantotto II's frozen orbs, 2026-10-27)

- User report: Shantotto II's six orbs stopped orbiting after 5-10 minutes out, apparently after something she did.
  Her orbs are `efon`'s clones (op 0x02), attached at points 0x1c..0x21 (bones 102..107, which idl1 / btl1 orbit).
- Ours recorded a clone's task as Owner::Task(slot); task slots are reused (the first free one) and the clones of an
  ended task kept the old slot. Ops 0x15 / 0x16 / 0x22 / 0x23 (FUN_100abea0 -> FUN_10062d50: the clones this task
  started, clone +0xf0 == the task, move to the doll) matched by slot, so a later task in efon's old slot that dolled
  her (a spell shot dolls its caster) took her orbs onto the doll's snapshot: frozen for good.
- Ours now: Owner::Task(uid), the task's never-reused uid (sched.rs Task::uid), for op 0x02's clones and the doll /
  undoll moves.

## Effect task slots: copies reuse free slots (the slowdown over time, 2026-10-27)

- User report: 144 fps held, then sank under 100 after a while in Qufim Island; zoning restored it. The census added
  to the log (once a minute, client/mod.rs: live / allocated tasks, generators, elements, the most numerous by name;
  also on F12) on Lnxcsfix running laps of Qufim and fighting (immortal): live tasks stayed 1..10 while the task list
  grew 1 -> 243 -> 437 -> 1441 -> 2327 -> 3966 -> 5678 in nine minutes, the frame's CPU time 1.4 -> 4.8 ms and the rate
  740 -> 198 fps. Zoning clears the list (load_zone), hence the recovery.
- Cause: two ops pushed their task copies on the list instead of taking a free slot: op 0x52 (the Vana'diel time
  window's copy) and ops 0x64 / 0x65 (the conditional block's clone). Every frame walks the whole list (step_tasks,
  posed_actors, the live uids) and every new task scans it for a free slot.
- Fix: Effects::later_slot: the copy takes a free slot past the running task's (the frame's step still reaches it, so
  it runs this frame as a pushed one did), else a new one.
- Also on F12 now: GPU time per frame stage (render/gputime.rs: timestamps between the passes, TIMESTAMP_QUERY and
  TIMESTAMP_QUERY_INSIDE_ENCODERS when the device has them; each line with FFXI_PERF) and the effect counts.

## Generator clones go with their last element (2026-10-28)

User report: casting Tonko: Ni left a looping effect on the caster. File 3154's `main` starts `gu01` and `gu00` with op
0x02 (duration 90 each). They are the same generator but for flag 0x1000 on `gu00` (0x1200 against 0x0200); both have
life 0, element life 90 (op 1 i16 @0x22) and an interval of 100 (rand(@0x64 = 0) + 1 + @0x66 = 99). Op 0x02 gives a
0x1000 clone no duration (asm 0x10058b93: FUN_1005d1e0 on the clone), so it is endless; ours re-emitted it every 100
ticks forever.
- Retail ends it another way. A generator's +0x18 low 15 bits are a reference count (FUN_10070ee0 up, FUN_10070f10
  down, walking +0x28 up to the file root). Each element holds its generator twice (FUN_10047150, and FUN_1004d920 asm
  0x100503c9). The element destructor FUN_10043b30 (current build FUN_10044970) drops them (asm 0x10043b90..0x10043b9a)
  and, when the generator is a clone (+0x1a bit 2, set by FUN_10052710's `|= 5`) and the count is 0, deletes it (asm
  0x10043bea..0x10043c15: FUN_10072b70, FUN_100731d0). So an unheld clone goes with its last live element, whatever its
  life or 0x1000: `gu00` shows one 90-tick element, as long as `gu01`.
- Held clones stay: the footstep dust and `i900` (the actor holds one), and an element's sub-clone while its parent
  element lives (+0x164, released at asm 0x10043b9f). Generators run as their template never go this way: the
  unattached 0x1000 ones started at load, and op 0x02's unattached static path (asm 0x10058a41..0x10058a5f).
- Not the cause: the file's release (FUN_10073110 frees only files with a zero count, from the allocator under
  pressure; FUN_10047050 deletes a freed template's clones, which have no elements by then), the task's destructor
  (FUN_100564f0 never walks clones), the clone's +0x64 task link (read only by FUN_10041100 for damage numbers).
- Ours: fx Instance `clone` (op 0x02 off the template path, model-file generators) and `emptied`. An element that goes
  (expiry, a sound element's end) marks its clone. The end-of-frame sweep kills a marked clone still without elements
  after the generators' emissions *(inf: retail's order of generators and elements within a frame)*. Of the install's
  8216 actor-attached 0x1000 generators, 249 have element life + random below the interval and so end after one
  element, mostly in spell and ability files. Checked offscreen (`fx-shot 235 --file 3154`: nothing from 3154 is left
  once `main` ends; before, `gu00` stayed); the fx tests pass.

## The record loop's jump takes 0x32's wait back (bard songs on every target at once, 2026-10-29)

- User report: a song played its animation and sound on one target after another; retail plays them for everyone
  together. The user's log: a trust's song (file 3185) ran `hit1` on its targets about 3.8 s apart.
- File 3185's `main`: op 0x31, op 0x03 `hit1` (wait 15), op 0x32 (wait 215), end. Retail's op 0x32 (base FUN_10057000
  case 0x32): with a next record it moves actor2 to that record's target, then +0x98 (the countdown) -= this op's
  wait x speed (FUN_1005d5a0) and += the 0x31's (FUN_1005d5c0), and goes back to the 0x31. So only the last record
  waits 0x32's own wait: the targets come one loop body apart (15 ticks for the songs).
- Ours took 0x32's wait on every record. Now the jump takes it back (fx/tasks.rs op 0x32; test record_loop_waits).
  Not seen live. Melee rounds are split per record (combat::on_action), so their timing is unchanged.

## Effect draw order: equal clamped keys draw in insertion order (Port Bastok's harbour, 2026-10-29)

- User report: the water in Port Bastok was far too dark. Arriving by airship at Vana'diel 12:07 it measured (10,
  11, 12), black. On a fresh login it was navy (about (31, 45, 54) at noon), and after another landing a light
  lavender (the night fog colour).
- The harbour is three zone generators on one spot (t_ba/effe/esea): `down` (mesh col1, colour 0x96000000, blend
  0x44, op 0x30 bias 5000), `col1` (mesh col1 untextured, 0x96808080 with R / G / B keyed by rtms / gtms / btms,
  0.099 / 0.157 / 0.2 at noon, blend 0x44, bias 4500) and `1sea` (mesh 1sea, texture sea01, 0x78787878 keyed by
  semt, additive, bias 4000, UV scroll). All three have template flags 0x401000: bit 22 makes the key the bias
  alone, bit 12 writes depth. By y they lie down 9.9, col1 9.87, 1sea 9.84 (y down).
- Retail's ordering table (FUN_10054410, asm 0x100544a5): the key is clamped to [0, 512] for the bucket, and the
  walk compares that clamped key with each node's raw key, so a key at the clamp goes after every node in the
  bucket. All three keys clamp to 512 and draw in insertion order. Elements insert in their update
  (FUN_10044c00 / FUN_10044ca0 -> FUN_10044ab0 -> FUN_10054600), i.e. in task-list order. The default list
  (FUN_10074170) appends a task, or puts one made during another task's update just before that task. So a
  generator's new elements run just before it, in creation order, and generators run in start order.
- Ours tied the three at 512 and fell back to element slot order. With depth writes, the order decides the look:
  col1 / 1sea first hide `down` (navy with the sea texture); 1sea first hides col1 (the fog colour through the
  additive sea); `down` after col1 at a grazing event camera came out black. Now ties go by the generator's start
  serial, then the element's (fx/mod.rs `insert_order`), so the harbour draws col1, 1sea, down every time. Seen
  live after a login and after an airship landing (both navy); offscreen unchanged.
- The navy itself is the data: untextured MMB `rgb = sat(2·D·F)` ("Effect generators") with D = 0x73 and F =
  (0x19, 0x28, 0x32) gives about (23, 36, 46), then fog. Not compared with a retail screenshot.
- mmb-dump prints each model's blending word and vertex colour mean / range.

## Footsteps: the model file's folder, not the 'foot' tone (2026-10-30)

- User: a "telegraph beep" from Heraldic Imps (and Puks, other flyers) from the moment they came near; retail plays
  their wing beats at the same cadence. Heraldic Imp, model 52021: Cib (3, 35, 0) = leg mode 3 (steps also while
  standing), footstep kind 35 'z'. Its `0Nz1` SeSeps (se 147001 in fses, 147002 in fser) and `0az1` (127003 / 127004)
  sit in the model file; Caedarva Mire's zone DAT 179 has no 'z' steps. Live (Lnxcsfix by an Imp, footsteps logged):
  a step every 200..250 ms, about one gap in five under 150 ms.
- FUN_100d2970's sound lookup (section "Footsteps"): a name missing from the actor's folder (+0x800, the zone's fses /
  fser) switches it to the same folder in the actor's model resource (vtable +0x1e0 = actor+0xb4) and searches again;
  that folder stays the actor's (+0x800, its 4cc at +0x804) until the set changes; only a name missing there too
  falls to DAT 0's 'foot' = se 12, a 0.15 s 1047 Hz tone (retail logs "足音リソースの検索に失敗しました。" then).
  Ours searched only the zone's folder and played se 12 for every such step: the beep.
- Ours now (fx/mod.rs footstep, Foot, foot_set): the per-actor folder, the model file's (Character.files[0]) on a miss,
  the dust from that folder; the wading ripple's `i900` and op 0x78's fall thud read it too; cleared with the zone. A
  model file still loading plays no step rather than the tone. Test fx::tasks::tests::flyer_wing_beats.

## An actor's deletion takes its clones and tasks; fx-soak (2026-10-30)

- User report: the frame rate fell to about 40 fps after a while in Garlaige Citadel; F12 showed fx draw at 14.5 of
  17.8 ms, 1,095 live elements. The log's "effects live" line had 12 copies of each of model 52742's (model id 2447)
  generators (2063, 2185, dis0, lit0, lit1, pou0..pou4, ras0/1, sin0/1, tub0/1, uz00): that monster had despawned
  and come back 11 times, each new entity running `init` -> `mse0` -> (sub-animation 1) `ids1` -> `efon`, which
  stops its generators on the actor pair (`efkl`, op 0x1e) and starts them again with op 0x02 (endless 0x1000
  clones). The old sets had lost their actor, so `efkl` no longer matched them, and they ran on.
- Retail deletes them with the actor. CXiSkeletonActor's destructor (vtable 0x10330f40, FUN_100c5540 ->
  FUN_100c5c00) kills its held dust (+0x764) and `fvib` (+0x814) clones with FUN_100543a0, then FUN_10082b10 walks
  the caster (+0x68) and target (+0x6c) links calling each link's vtable +0x10 / +0x14:
  - CMoGeneratorClone (constructor FUN_100536c0, vtable 0x1032b69c, link sub-object +0x30 vtable 0x1032b680):
    FUN_10054380 / FUN_10054390 -> FUN_100543a0 (ADD ECX,-0x30; CALL; MOV AL,1): its elements deleted at once
    (FUN_100538e0(0), no burst), unlinked from both actors, the refcount forced to 0 and the clone freed.
  - CMoSchedularTask (vtable 0x1032b860, link +0x34 vtable 0x1032b844): FUN_10057cf0 / FUN_10057d10 delete the task
    (vtable +0x18(1)).
  - The base generator (CMoGenerator, vtables 0x1032b114 / 0x1032b140: FUN_10049290 / FUN_100492a0) only unlinks and
    returns 0: a generator run as its template runs on, at the identity.
  - Both kinds of clone are linked: model-load clones (FUN_10085060, the actor as caster) and op 0x02's (FUN_10057fb0
    asm 0x10059afc, the task pair); element sub-clones (FUN_1004e8d0) inherit their parent's pair. FUN_100496f0
    never ends an endless clone by itself (it returns 1 only when the duration +0xd0 is set and reached).
  - Nothing else in the despawn path FUN_10092900 runs `efof` / `efkl` / `dead` *(found by a research pass over
    FUN_10092870 / 10092800 / 10092760 / 10092710 / 100926c0)*.
- Ours: Effects::forget_actor deletes the tasks with the actor as actor1 or actor2 and the instances linked to it that
  are clones (op 0x02's, the model file's), footstep dust / prints / the wading ripple (Owner::Step) or an element's
  sub-clones (driven); the others forget it as before. Its wading and footstep-folder entries go too. Test
  fx::tasks::tests::despawn_takes_clones (model 52742 in sub-animation 1, three spawns: none left; without the fix
  16 left after each).
- `vana-client fx-soak --out FILE [--model ID] [--cycles 3] [--ticks 300] [--settle 600]`: every 0x00E model id, on a
  stand-in actor in sub-animations 0 and 1: `init` and its model generators run, the actor despawns, `--cycles`
  times; a row for every model with effects left after a despawn (marked template / endless) or a spawn starting more
  than the one before. Without the fix it flags model 2447 (16, 32, 48 started).
- fx-soak's first full run (with the fix) still flagged 180 of 6314 model runs, all bursts: model 298 (file 1598)
  `st00` runs op 0x3f tm10 -> tm11, tm00 -> tm01, gp00 -> gp01 (B static, op 1 life 0). Retail (FUN_10057fb0):
  - op 0x3f with an attached A (asm 0x10059f98..0x1005a027): C = a new clone of B (FUN_100536c0(B, 0, 0, 1)),
    linked to the task's actor1 / actor2 when B is attached (+0x64 = the task); FUN_10053a00(A, pair, C) runs
    FUN_100538e0(A clone, C) on each A clone on the pair: per live A element C's count is reset (FUN_10053370), one
    emission with the A element as parent (FUN_100496f0), the A element deleted, then C soft-stopped (FUN_10053890).
    With no A clone a static B emits once and C is deleted (FUN_100543a0): nothing. An unattached static A morphs as
    its template into B's (asm 0x10059f66..0x10059f86).
  - end-stream op 1 (FUN_1004e720, asm 0x1004e7e6..0x1004e868) runs the resource itself: a static one's live elements
    are deleted first (FUN_100538e0(G, 0)), then the reset, one emission, the soft stop: one burst element per
    template at most. Emission op 0x3c (asm 0x1004ee0e..0x1004ee36) only zeroes +0xcc: a static one emits once per
    start (it emits only while +0x9c, the count since its start, is 0: asm 0x1004a605..0x1004a623).
  - A static element (max life 0) never ages and is never deleted by its generator handle going; elements have no
    actor links (FUN_10044970).
  Ours had given each burst its instance (an endless element each). Now: op 0x3f as above; bursts run on the
  generator's one template instance (Effects::template_inst), op 1 clearing a static one's elements first; an
  unattached static generator started by op 0x02 restarts its running template (FUN_100531d0, Effects::restart;
  asm 0x100599e5..0x10059a39 links the template to the pair and restarts it) instead of a second instance.
  fx-soak then: 0 of 6314 runs leave anything (growth = a rise on every spawn; random emissions wobble).

## Effect update ops 0x29..0x2b: the sine sway (Buburimu's fish) (2026-11-01)

- FUN_100499d0's table at 0x1004d08c (index op - 1): 0x29 -> 0x1004b627, 0x2a -> 0x1004b683, 0x2b -> 0x1004b6c1. Each
  takes x = (elem +0x114 - +0x110) x f1 x 1/60 (0x1031ffd0) + f2, i.e. the elapsed ticks in seconds, and v = sin(x) x
  amplitude x frame +0xeb0 (dt, FUN_1004d420): 0x29 amplitude S[s], pos x += cos(S[s+3]) v, z += sin(S[s+3]) v; 0x2a
  S[s+1], y += v; 0x2b S[s+2], z += cos(S[s+3]) v, x += sin(S[s+3]) v. Rotation is untouched. Emission ops 0x3d (S[s+3],
  the heading) and 0x3e..0x40 (S[s..s+2]) fill the slots.
- Zone 118 (DAT 218) has 16 self-starting fish generators (gyb1 / gyb2, gyd1..gyd4, gye1..gye4, gyh1, gyl1..gyl3,
  gyz1 / gyz2) in the bay near (441..485, 22, -116..-122): D3b morphs mgy* (textures sak*), zgya the shark. gyl / gyb
  have no velocity (gyl's op 0x02 slot is zero), so the sway is their only motion; ours skipped the three ops and they
  sat still. gyd follows path psa1 (ops 0x54 / 0x34). Now in effects.wgsl and update_ref; test gpu_fish_sway.
- Correction to "D3b morph elements": ops 0x1e..0x22 (case 0x1004bf13) sample at the day fraction (DAT_106175bc,
  Vana'diel seconds of the day / 86400) when the parameter has bit 4, with no repeat; only life t is repeated
  (param >> 5) & 0x1ff times (fmod 1). Ours repeated the day fraction too (gyl's weights take 0x51).

## Scheduler ops 0x8a / 0x8b: slotted sounds (2026-11-01)

- Case 0x8a (all.c 67399) plays the SeSep @8 as op 0x60 does (FUN_100360e0) and keeps its handle in slot u32 @0x20
  (0..7, DAT_10469394); case 0x8b (all.c 67423) stops that slot's sound (FUN_10035d70). 51 / 46 uses, mostly in event
  roots (30734 '6040', stopped 90 ticks in; 30980 'tvon'). Ours sent both to the default arm: those sounds never
  played. Now Sound::slot (a new 0x8a takes the slot from the old sound, as the handle is overwritten). Test
  slotted_sound (the stop is not seen offline: without an audio device a sound that never starts is dropped).

## Footsteps: areas 704..706 give surface 3 surface 2's sound (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch12.md item 72): the alt-name flag is scene +0x1cf.
  FUN_1018b500(area) sets it only for areas 704..706 (area - 0x1bc in 0x104..0x106), and only when the session flag
  word S+0x3c35c has bit 0x100 clear. With it set, a step on surface 3 is named "02.." (surface 2's sound).
- Ours: client/footsteps.rs swaps the name's surface byte 3 -> 2 while the area shown (op 0x34's, else the zone) is
  704..706. The dust and footprints keep surface 3. The session flag isn't known to us *(inf: taken as clear)*.
- Checked against the same note:
  - A failed fses / fser lookup already ran again on the next step (`Effects::foot_set` caches only a hit).
- Open:
  - The culled-pass skip: 2 passes with no step after a culled pass.
  - The note finds no model-scope search in this build, but ours still falls back to the model file's folder and
    then DAT 0's 'foot' (MODLOG "Footsteps"). Left as is until checked live.

## Scheduler ops 0x6f / 0x70: point-light ramps (2026-11-03)

Checked in Steven's unpacked FFXiMain.dll (sha256 8097dbf8..., 2026-11-03); notes in
`docs/re/notes/2026-11-03-modlog-gaps-batch3.md` §5.
- Both are 5 dwords: @4 wait, @6 duration, @8 generator 4cc, @0xc a runtime cache, @0x10 f32 target (753 / 438 uses
  in ROM..ROM9). Asm 0x10059da7: the 4cc resolves to a type-5 generator that must be static (FUN_100539e0) with a
  live CMoPointLightProgElem; a sub-task (FUN_10060990, a child of the scheduler task) lerps 0x6f's intensity
  multiplier (+0x1a4) or 0x70's range multiplier (+0x1a8) from its current value to the target over dur x speed
  ticks; its destructor writes the exact target, also when the scheduler dies first.
- The light frame (FUN_10056400) uses intensity = max(0, +0x1a0) x +0x1a4 x fade and range = +0x1a8 x +0x19c.
- Ours: the template instance's first live point-light element ramps; the start value is the CPU's copy of the
  multiplier (set at emission, and by earlier ramps; a GPU keyframe on it (update op 0x5d) is not seen). A second
  ramp on the same word replaces the first (retail runs both).
  A ramp whose generator has no light out yet (started in the same step: ours emits after the scheduler ops) waits
  for it, its time running from the op.

## Schedulers: op 0x89 turns the head-look off (2026-11-03)

- Retail (FFXiMain.dll, docs/re/notes/2026-11-03-modlog-gaps-batch6.md item 13): op 0x89 (0x1005b14c ->
  FUN_1005f450) does not hold the actor in place, and the op doesn't wait. It starts a child task for actor 1:
  - ticks = dur x speed, truncated;
  - it sets drawobj +0x840 bit 1 and records the actor's x / z;
  - its update FUN_1005f540 counts the ticks down and ends at 0, or when x or z has moved more than 1.0;
  - its end clears the bit.
  While the bit is set, the head-look update FUN_100d5b10 has no target, forced look included, so the head eases
  back to forward.
- Ours: fx/tasks.rs queues (actor, ticks) in Effects::look_holds. client/mod.rs gives the actor a look_hold, which
  counts down by frame ticks and takes its start x / z on the first frame. While it holds, the head-look target is
  None.
- Not built: the hold ending early with its scheduler task (retail destroys it with the parent). Ours runs it to
  its ticks.

## Home point set effect: op 0x2c's target (2026-11-04)

- Setting a home point plays no effect on us. LSB sends nothing for it: the home point event itself (e.g. Port Bastok
  event 0x21fc, `call ->0210`, choice "Yes.") runs op 0x2c `actor_sched self, player, 'bind'`. The crystal (model 51,
  file 1351) has a `bind` scheduler (type 7) and its `bnd0` generator.
- FUN_100b2f80 calls the actor's model vtable +0x298(4cc@9, actor@5's model), so actor@5 is the scheduler's second
  actor. Ours dropped it and ran the scheduler with the crystal as both actors, so the effect stayed on the crystal.
  actmotion::Pending now carries op 0x2c's target (when it is another actor in the zone) and the scheduler's effect
  side runs with it as actor2 (fx `on_scheduler_quiet_on`). Ops 0x5b / 0x66 are unchanged.
- Not yet seen live in game.
- 2026-11-05: still nothing in game (Windurst Woods event 0x21fd). The 'bind' op is the event's last op before
  `event_end`, and ours only queued op 0x2c in the actor's pending slot for the next frame's actmotion update; the
  event ended in the same VM tick and finish() dropped the pending motion, so neither the motion nor its effect side
  ever started. FUN_100b2f80 calls vtable +0x298 at once (op 0x2c plays only from files the actor already has), so
  the Motion handler now starts op 0x2c right away (actmotion::start_pending). The fx task outlives the event end.
- 2026-11-30: FUN_100b2f80 is not op 0x2c's handler in FFXiMain 30261102_0 (the address is inside another
  function there); the handler is FUN_100b4c20 (case 0x2c of the dispatcher FUN_100bc280). What this entry says of it
  holds for FUN_100b4c20. See "Event op 0x2c on a door".

## Effect elements: no t = 0 frame (2026-11-05)

Heavens Tower's waterfalls (sub-area 426, `r_5w/effe/wat0/tpB1` / `tpB2`, mesh `tk00`) flashed at full strength for one
frame every respawn (life 60, a new sheet every ~22 ticks).

- The sheets' alpha key `tk01` is (0, base), (1e-7, 0), (0.49, 0.22), (0.9999999, 0), (1, 1): the first and last points
  are guards that a sample in (0, 1) never reaches. Op 0x2d's base is the element's colour alpha (0x80), so a sample at
  exactly t = 0 shows the sheet at alpha 0x80 instead of ~0.
- Ours spawned the element with LIFE_SET (the CPU's lives ran before the spawn, so the GPU skips its first decrement
  to stay in step); its first update then sampled t = 0. Retail counts the life down before the keys, so a timed
  element's samples run t = dt / life .. (life - 1) / life *(inf: from the guard points; no DLL pass)*.
- Fix: a spawn also sets ctl::BORN; the update pass runs the element's stream as before but leaves it undrawn that
  frame when it has a life and lives on past the next decrement (outs[23] = 0). Elements without a life (t stays 0)
  and one-tick elements (life - dt < 1: their only frame) draw at once. Point lights and op 0x60 flashes are not
  gated (they do not read outs[23]). Test:
  `gpu_born_hidden_one_frame`.

## Dolls go with their actor (2026-11-07)

- User report (Garlaige Citadel): pink glows left on the floor where mobs had stood. The effects dump showed two
  endless clones of `g000` (file 35595, a DRK bot's weapon skill 99) on dolls, their tasks long gone. The file's
  `main` starts `g000` (flags 0x1000, endless) on the pair at t50, dolls actor2 at t60 (op 0x23), and its child
  `st44` (op 0x03, t145) stops `g000` with op 0x1e. Children run on the undolled pair (FUN_10062770 / FUN_100627d0
  unwrap CXiDollActors), and FUN_10053a00 matches a clone by its actor2 handle (FUN_1003b700), which is the doll:
  the stop misses in retail too.
- Retail ends it with the target: the doll's link sub-object at +0xc4 (vtable 0x1032f91c, set in FUN_100abea0, its
  actor1 handle = the owner) is in the owner's +0x68 list. The owner's destructor walk (FUN_10082b10) calls its
  vtable +0x10 / +0x14 = FUN_100abd50 / FUN_100abd70, which delete the doll (ADD ECX,-0xc4; vtable +0x18(1)); the
  doll's destructor (FUN_100abf80 -> FUN_10082b40 -> FUN_10082b10) takes the clones and tasks linked to it. A doll
  also deletes itself once nothing is linked to it (FUN_100ac010 / 070 / 0b0: +0x68, +0x6c, +0x84 all empty).
- FUN_10062d50 (ops 0x15 / 0x16 / 0x22 / 0x23 and back 0x17 / 0x18) moves one handle only: actor1 (list +0x68) for
  0x15 / 0x22 / 0x17, actor2 (list +0x6c) for 0x16 / 0x23 / 0x18. Ours moved every slot equal to the actor, so a
  self-targeted effect lost its caster slot to the doll too.
- Ours: Effects::forget_actor takes the actor's dolls with it (tasks and clones on them go as on the actor);
  move_clones moves the op's slot only. Test fx::tasks::tests::despawn_takes_its_dolls. Left: our dolls are never
  freed (a slot each; nothing is drawn from a dead one).

## Door generators: started, and placed on the door's parts (2026-11-12)

- Reported: Rala Waterways' sluice gates (zone 258, scene DAT 83893, door `_76t` and kin) opened (the walk across
  worked) but looked wrong: no bridge, no gate, open or shut. The whole gate is effect meshes: folder `d_la/door/mon0`,
  generators in attach mode 2 on the door actor: `hasi` bridge halves (`hl0?` x -2.52, `hr0?` x +2.55, the right one
  turned (pi, 0, z)), flat (`?00`) or raised 60 degrees (`?02`), swung by keys `l1rz` / `l3rz` (`?01` / `?03`); the
  `monf` sluice gate, down (`fmn0`) or 23.5 up (`fmn2`), moved by `m1py` / `m3py`; water (`wav?`, `sib0`). `open` ->
  `fopn` (op 0x3f fmn2 -> fmn3, then hr02 -> hr03, hl02 -> hl03, then the flat statics), `clos` -> `fcls`, first sight
  `into` / `intc` -> `fiop` / `ficl`. The placement `idpol` is the door group's only part.
- Cause: scheduler op 0x02 refuses an attached generator on a hidden actor, and ours called every id without a model
  actor hidden, doors included. Retail's test is +0xb2 bit 1 (the hide bits, "Effects on a hidden actor"); an
  XiDoorActor has no model and is not hidden. Now doors and lifts are hidden only by those bits. Every lift generator
  found (files 109, 241, 243, 337) is an unattached sound, so for lifts nothing changes.
- XiDoorActor's points: FUN_100acab0 (vt +0x1c4): point 4 = the actor position (+0x1bc), else door part k's world
  origin (k past the part count: part 0; FUN_100ad2e0 the count, FUN_100ad300 the part matrix). FUN_100acb50 (point
  frame): the part matrix, its rows normalised. Ours: ZoneRenderer::door_frames (base * T * Rx * Ry * Rz at the part
  clock, as vs_main) per door entity each frame, FxActors::point / point_frame from them.
- Scope: 784 attached generators in door folders across about 40 zone files never started before (Eldieme Necropolis
  138, Ru'Aun Gardens 52, the Aht Urhgan instance zones 47 each, Windurst Waters [S] 30, ...); 607 of them attach mode
  0xa (the point frame). Seen live: the Rala gate's close and open (Lnxcsfix, `openDoor` / `closeDoor`), and Windurst
  Waters [S] `_2m0` (a `dammy00` part turned (pi, 0, pi)) showing its `sdor` light panels. Not compared with retail.

## Effect audit fixes 1: bursts, static gates, weather density, actor sizes, 0x2f, 0x33, 0x50..0x52, 0xba (2026-11-15)

From a full pass over retail's generator (FUN_100496f0, FUN_1004e8d0, FUN_1004e720), element update (FUN_1004a980)
and scheduler (FUN_10057fb0) switches against ours:
- Repeated bursts: ours set `stopping` on the template instance after each burst and never cleared it, so while a
  burst's elements lived every later emission-op-0x3c / end-op-1 burst of that generator emitted nothing (20,419 /
  6,758 generators). End op 1 restarts the resource first (FUN_10053370 clears the stop), and a resource running only
  for bursts has no task, so retail never soft-stops it: `burst` now clears the stop before emitting.
- Static generators (flag 0x400 or op 1 life 0) make their one element on the first update whatever the 0x0a / 0x15
  gate says (0x1004a605..0x1004a628); ours waited for the gate (16,965 + 2,164 zone generators popped in late).
- Weather generators (+0xde bit 0) emit ftol(n x density x 0.3) + 1 elements per emission, n = flags & 0x1ff,
  density = FUN_10002d80 (0x1004a750; 0x1032b15c = 0.3); ours n + 1.
- Actor sizes (vtable +0x98 / +0x9c / +0xa0: FUN_100d08e0 / 09b0 / 0a80) are the model scale x skeleton box 0's
  width (b2 - b3) / 1.7, height (b1 - b0) / 1.9, depth (b4 - b5) / 1.9 (0x10331394 = 1 / 1.7, 0x10331398 = 1 / 1.9);
  1.0 for models without a skeleton (FUN_10081ec0). Hume 0.82 / 1.00, Tarutaru 0.47 / 0.55, Galka 1.18 / 1.32.
  Scale A / B (2019 FUN_10052eb0) take the larger of width / height for a uniform source, width for x / z, height for
  y; ours used the bare model scale. Emission op 0x72 (0x10051d23): bias x ((target depth - 1) x f + 1).
- Element op 0x2f (0x1004c48f): S = (|S|, 0, 0) x euler(rot); ours rotated S again each frame (compounding).
- Element op 0x33 (0x1004b604): the clone's matrix is euler(rot) x the element's parent frame rotation, then its
  world position; scale A = the owner's scale A x the element's scale. Ours dropped the parent rotation and scale.
- Emission ops 0x50..0x52 (0x1004e986): S[s] is the keyframe linked from the 4cc @2; word 1 is 0 in every file.
- Scheduler op 0xba (FUN_100d5430, 657 ops: dsh0, tob0, gek0 ...): actor1's drawobj +0x840 bit 23 = u32 @8 != 0;
  FUN_100c83c0 returns at once while it is set, so the status motion (idle / walk / run) is not switched under a
  scheduler's own motion. Ours: Actor::motion_lock, held in actmotion's status switch.

## Effect audit fixes 2: scheduler ops 0x62, 0x6b var 0x3e, 0x96, 0x5c, 0x9b / 0xa7 / 0xa8, 0xbe, 0xbc, 0xb6, 0xc0 / 0xc3 (2026-11-15)

- 0x62 (210 ops in monster files, `jh02` / `js02`): a timer task (FUN_10060f80, dur x speed ticks, FUN_10060fd0
  counting down by the frame ticks) holds actor1's +0x86c; +0x870 = |heading - drawn yaw| (heading = -atan2(dz, dx)
  to actor2, (1, 0) when dx < 0.1 and dz < 0.1 as signed tests; wrapped to -pi..pi), +0x874 = f32 @8 degrees
  (x 0.017453, 0x1032a9f4), negated for a negative turn. FUN_100c6290 steps it once a frame (0x100c66bc..): yaw +=
  rate, remaining -= |rate|, an overshoot backed off, while +0x86c and the remaining turn last. Ours: drive::FaceDrive,
  a frame being 2 ticks.
- 0x6b variable 0x3e (FUN_10062900, 70 reads): actor1's entity +0x12c bit 22 (0x00E @0x28 bit 0, the trust mark).
  0x3d (2 reads) is not done (it also wants FUN_10098340 / FUN_1008e130).
- 0x96 (29 NPC `init` schedulers): vt+0xfc FUN_100848c0 = slot 8, the ranged weapon (dat/npc.rs).
- 0x5c (every monster's `cnt0`): moving and not in status 2 / 7, the counter swing follows the move quarter +0x598
  (FUN_1005e5e0): 2 `cnr0`, 3 `cnb0`, 4 `cnl0`, else `cnf0`; standing `cni0`. Ours knows the quarter for us only.
- 0xa7 / 0xa8 / 0x9b (vt+0x324 FUN_100a4a70): the drawn override +0x83e + slot (u32 @8, above 1 -> 0), on / off;
  0x9b holds it on for dur x speed (FUN_10061e00; emotes em00 / em05). FUN_10029320 (0x1002a177): with either byte
  set, slot 0 decides the main hand (point 127) and slot 1 the off hand (point 126), whatever +0x83c says.
- 0xbe (79 `init`s, all 0): entity +0x13c bit 18; FUN_10083220 in op 0x05 skips the scheduler's scope for `ded?` /
  `cor?` unless it is set, so death and corpse motions come from the actor's files.
- 0xbc (FUN_10061c70 / FUN_100d53f0): actor1's footstep counter +0x8ab held up for dur x speed, which opens the step
  gate (client/footsteps.rs).
- 0xb6 (FUN_1005e7e0): drawobj +0x840 bit 22 = u32 @8 bit 0; FUN_100c83c0 then shows wep0 / wep1 on a new status
  motion (client/wepfx.rs status_start).
- 0xc0 / 0xc3 (`@ini` of the scene files 83923.. / 83926..): the zone's +0x1c8 = u32 @8 (FUN_1018bc40, wrapped to
  360 days) and +0x1cc = i16 @8. FUN_10182c40: while online (DAT_10443fe4 +9) and +0x1c8 >= 0, the lighting's time
  is +0x1c8, not the clock. FUN_10180700: with +0x1cc != 0 both the moon (+0xc4) and the sun (+0xa4) vectors turn
  about x by that many degrees (FUN_10026d50, FUN_100273d0). Both reset with the zone (fx switch_zone).
- The rest of the scheduler audit: 0xb9 in "Effect audit fixes 5"; 0xb8, 0xa6, 0x7e, 0xaf, 0x3d, 0xbd, 0xa1, 0xc1 in
  "Effect audit fixes 9" and "Event VM audit fixes 2"; fast-forward of 0x03 / 0x73 children and 0x85 in "Effect audit
  fixes 4".

## Effect audit fixes 3: generator op 0x04, sub-clones, 0x39, 0x4e / 0x4f, 0x8f, colour keys, 0x2e / 0x48, 0x64 (2026-11-15)

- Generator op 0x04 (0x10049a10, 1,021 generators): it is linked only by the clone ctor (FUN_100536c0), which also
  writes word 4 = float(resource d8 & 0x1ff) as the keyframe's first value (FUN_100544d0 / FUN_100546f0). A resource
  running as itself (zone, sub-area, weather, a burst's template) sets its countdown to 32767 once x > 0 and stops;
  a clone (task, actor model, footstep, element sub-clone) samples with that first value.
- Element sub-clones (emission 0x44 / 0x53 / 0x6a, 0x1004ee4a): attach `&= 0xfffefff0` (mode 0), and +0x64 (the
  damage number) only from a parent that is a clone itself.
- Emission 0x39 (0x10050bc6): the distortion classes' base S[s+2] = their offset +0x194.
- Emission 0x4e / 0x4f (0x1004eb5d): with op byte 0x0c bit 0 and a frame (FUN_100473f0), the point goes through
  M, then (b90 x M)^-1 (D3DX +0x48 / +0x24 / +0x18): the view rotation's inverse.
- Emission 0x8f (0x1004f41a): no source actor (FUN_1003b6d0), no tint; ours used the zone's light (13,369 generators,
  most zone ones without an actor).
- Update ops 0x18..0x1b (explicit test) and 0x3c..0x3e (FUN_1004e220) store 0 for a key below 0; ours wrapped.
- Update ops 0x2e / 0x48 measure |view position| (vtable +0x44; camera-relative elements in view space), 0 behind the
  eye for classes other than meshes and ground projections (FUN_10045d00). The mesh classes' bounding radius term:
  "Effect audit fixes 5".
- Update op 0x64 (0x1004b249) writes this frame's position and step back into S[s..s+2] / S[s+3..s+5], so it turns by
  the change of heading; ours compared against the spawn point and direction.
- The rest of the element / generator audits: kind 1 and the mesh radius in "Effect audit fixes 5"; update 0x44 /
  0x5a / 0x59 / 0x43 in 6; orientation bit 0, the MMB cull and offset, op 0x15, D3a + 0x200000 in 7; emission 0x86 /
  0x98..0x9a / 0x7e / 0x7f / 0x89 / 0x94 / 0x69 / 0x93, update 0x6a / 0x51 in 8; 0x46 in "Event VM audit fixes 2";
  emission 0x9b and end op 1 in 4; DistRing's copy was done 2026-11-10 (render/squeeze.wgsl).

## Effect audit fixes 4: emission 0x9b, end op 1's one emission, fast-forward children (2026-11-15)

- Emission 0x9b (0x1004fff0, 361 generators): the generator takes the parent's actors, and the element starts at the
  parent's world position through this generator's inverse frame, x over scale A's x; ours added the parent's local
  position *(ours does not rebuild the attachment for the new actors until the next frame)*. 0x86 keeps the local add
  (its frame copy is not done).
- End op 1 (0x1004e81d..0x1004e861): +0xd6 = ftol(dt + 1) for the burst's update, then restored, so it emits once
  whatever the frame time.
- Fast-forward (FUN_100575a0): 0x03 / 0x73 children start caught up (0x100579c4 -> 0x10057aa4 -> FUN_10056b20, as
  0x09 / 0x57), and 0x85's kill runs (FUN_10056ef0).

## Effect audit fixes 5: model elements (kind 1), the camera rig (scheduler op 0xb9), the mesh radius (2026-11-15)

- Element kind 1, CMoSkeletonElem (FUN_1004e8d0 kind 1): its resource is a folder holding a skeleton (0x29), meshes
  (0x2a) and motions (0x2b); it owns a CXiSkeletonActor made from them (ours: an actor id from 0xfe000000 up, loaded
  from the folder's byte range by dat::npc::load_folder_model). FUN_10047830: once the model is in, the scheduler
  named like the element's generator plays on it (FUN_100724c0(7, name) -> FUN_10056c70), and while that runs (actor
  +0x84) the element's life is held at frame + 1. FUN_10047590, each frame: the model takes the element's world
  position, rotation (the draw matrix +0x5f8 is the element's whole matrix, the frame's yaw on top) and scale, its
  colour (vt+0x30) and alpha +0x59c = A / 128. It goes with the element. Seen live: Titan's crystals (mob ability 549,
  file 50196; bti_ / tit_ iw00).
- Scheduler op 0xb9 (vt+0x150 FUN_100d6f50): actor 1's +0x8ac bit 1 = u32 @8 != 0. While set, FUN_100cce60 (at the end
  of the actor's pose, FUN_100cbde0) drives the camera: eye = point 0x17, target = point 0x18, both through the
  actor's posed bones; point 0x1c's world matrix gives the roll, _13 x 60 degrees (camera +0xa4 -> +0x5c, FUN_10021900,
  turned in by FUN_10020de0), and the focal length, _22 x 200 (FUN_10015290). The status-motion switch and the heading
  ease stay off for the rig (FUN_100c83c0 is skipped). Its users: the 'cmon' / 'cmof' motions of the rig files 69769..
  (event motion values 3430..3443) in zones 126, 273 and 291. Seen live: zone 273 event 8, the tiger's rig shots
  between 'cmon' and 'cmof', then the event cameras.
- Ops 0x2e / 0x48 on a D3m or ground projection (FUN_10041a40) add |(r, 0, 0) x L| to |view position|: r x |scale x|
  (element word 63; the parent's scale B when it is size-scaled). r is the D3m header's u16 >> 4 (FUN_1003fcd0), or
  an MMB's half box diagonal (its scene node +0xd4, FUN_1016fcd0).
- Event op 0x5b / 0x66 (FUN_100b5210) starts the 4cc through vt+0x298 unless it is 0 or 'xxxx' (the whole u32). The
  thread scripts of zone 273's event 8 pass 0xfefefe00 to only load files: vt+0x298 (FUN_10084c30 / FUN_100cee40) finds
  no scheduler of that name and returns 0, as ours does.

## Effect audit fixes 6: update ops 0x59, 0x5a, 0x44, 0x43 (2026-11-15)

- Update op 0x5a (0x1004af16; 1,775 generators across the game files, mostly zone glows and fog: Inner Horutoto's
  lamp glows `x0..`, fog0): k = last frame's sort key +0x12c - w4; k <= 0 (or unordered): scale = (w1, w2, w3); else
  scale_i = w_i + k x w5, so the sprite grows with depth. Seen: the zone 192 lamp glows keep their size on screen.
- Update op 0x59 (0x1004af85; 380 generators): rot.z = fmod(sort key x w1 + w2, 2 pi) - pi (constants 0x1032b168
  double 2 pi, 0x1032a3b8 pi).
- Update op 0x44 (0x1004bfdf; 14 generators: bst_ reki / pika, DAT 0's gn30..gn33, kon1 / kon2 / smk1 / smk2):
  when S[s] holds a keyframe and S[s+2] the update stream's op 0x2c record (emission op 0x69, 0x10050b27,
  FUN_10049330(0x2c)), the record's word 1 (op 0x2c's drag factor) = key(t), no first-value override. The record is
  shared by the generator's elements, but every generator using it runs 0x44 just before its 0x2c, so each element
  drags by its own key(t): ours keeps the value for the 0x2c that follows.
- Update op 0x43 (0x1004d67b): the sound volume samples the plain day fraction (FUN_1004e310 returns DAT_1065cb14) x
  127 (FUN_1004e5c0), with no 0x3f-style repeat count.
- The GPU / CPU update check (render/effects.rs gpu_update_matches_cpu, now on DAT 332 and 105) also mirrors ops
  0x2e / 0x48's view-space distance (audit 3) and 0x59 / 0x5a; the CPU takes the GPU's last-frame sort key.

## Effect audit fixes 7: orientation bit 0, the MMB cull and zone 237 offset, the 0x15 gate (2026-11-15)

- Orientation modes 1 / 2 with op-1 flag bit 0 (FUN_10045190, asm 0x10045307..0x100457b1; 2,151 generators: D3m and
  D3a mostly). d = pos - last position; for attach modes 3 / 6 with a parent frame P, d = ((pos - old) x A) through P's
  rotation, then back through Pn^-1 (P's rows normalised, vt+0xa4; the non-bit-0 yaw / pitch use this d too). v =
  (0, 0, -1, 1) through, by attach mode: 3 / 6, (b50 x Pn)^-1; 0, 0xe, 0xf, 0x14, c10 (no inverse, translation
  kept); else (b90 x Prot)^-1 (TransformCoord, divided by w). The rows of O: X = |d|, Y = |d x v|, Z = (0, 0, 1) x X as
  coded (neither normalised nor orthogonal to Y), and L = L x O. Normalize (vt+0x9c, FUN_1006d630) has no zero guard:
  a still element gets a NaN matrix *(inferred: not drawn; ours hides it)*. The attach mode rides in GEN_BITS bits
  16..20. Seen: zone 46's `sk01` steam (`moku`) by the pipe.
- MMBs in effects (FUN_10040ba0 -> FUN_10040c20 -> FUN_10183760): the 8 corners of the MMB header box through the
  element's model-view and the projection (FUN_10182490, near 0.2) are outcoded by FUN_10182070 (x / y outside |w|,
  view depth under 0.2; no far bit); the draw is skipped when all corners share a bit. Then in zone 237 (the scene
  zone at the chunk's load, DAT_10631f24 +0x3c = 0xed) the chunks FUN_10176ed0 lists at 0x10376c78 (awan, brac, col1,
  sh-u, suim) carry node +0xe0 = (0, -0.8, 0, 0), added to the world matrix's last row: 0.8 down the view. Ours: the box
  centre and half extents in element words 49..53 (z from the radius), GEN_BITS bits 21 / 22, the test and the offset
  in vs_mesh; the zone is checked at emission *(retail decides at the chunk's load)*. Seen: Metalworks' water wheel,
  the channel's water sheet (suim) 0.8 lower and the blade dipping into it.
- Generator op 0x15 (0x100498bc, FUN_1004a870, FUN_1006ed10): the unit cube (word 1 is 0 in all 22,366 users) as
  diag(w3, w4, w5) at the op-1 position through the generator matrix, the view and the projection. Shown when a corner
  is strictly inside the viewport by x / |w|, y / |w| (|w| = 1 at w = 0), so a box larger than the view with every
  corner off it is hidden and there is no near test; word 6 bit 1 (86 generators) also needs every corner with w != 0
  at a depth in near..far (z / w in 0..1). Word 6 bits 0 and 9 are not read. The occlusion query (FUN_1006c280) runs
  only for an element's clone; no 0x15 generator has one (all bit-1 users are zone auto-starts). The "spline offset"
  +0xa0 is op 0x54's keyframe handle; no 0x15 generator keys it. MODLOG "Generator op 0x15" called bit 1 the corner
  choice: it is the depth test.
- D3a with op-1 flag 0x200000 (CMoD3aLightmapElem, ctor FUN_10052c30, draw FUN_1003ee70: the sprite into a 256 x 256
  target from above, then laid on the ground cells like the D3m ground projection): no D3a generator in the install
  sets the flag (0 of 335,702 op-1 records; the flag is on 1,452 D3m, the ground projection, and two D3b, whose factory
  ignores it), so there is nothing to draw.

## Effect audit fixes 8: the parent record, attach copies, emission 0x86 / 0x98..0x9a / 0x7e / 0x7f / 0x89 / 0x94 (2026-11-15)

Census from every generator in the install (335,703). A generator a scheduler or task runs is updated with no parent
element (FUN_10054220 calls FUN_100496f0(gen, 0)); only element clones, 0x3c bursts and end-op-1 bursts have one.

- The parent record a child reads (fx Effects::take_back) kept the parent's UV and bias at 0 after its first read
  back, so emission ops 0x4a (972 generators: the parent's UV) and 0x9d (69: its bias) read 0. They are read back
  now (back words 20..22).
- FUN_1003c740 (ops 0x45 and 0x86) copies attach bits 0..16 and 24..27 (ours missed the size-scale nibble 24..27), and
  the size-scaled test follows the copy.
- The +0x108 snapshot takes the generator's scales A / B at op 1 (0x100511c6..); op 0x45 then writes the parent's
  scales only into the generator (+0x78 / +0x84), so they show on later elements, not this one. Ours put them on this
  element's snapshot.
- Emission 0x86 (0x1004fac3..0x1004fc80): the attach copy without the actors; under op-1 flag 0x800000 with a parent
  frame the snapshot is identity with the parent frame's translation and the parent's scales A / B (FUN_10047450 /
  90); else an element without a frame borrows the parent's (FUN_10044c20); then pos += the parent's local position.
  Its 6 generators (ROM/318/59 co01..co05, hk01) are only run by schedulers tgt1 / tgt2, so it never runs in the data.
- Emission 0x98 / 0x99 / 0x9a (0x1004f126 / f1ae / f238): with a parent whose life +0x110 is not 0 (ours tested max
  life): its life and max life; then with k the slot of op 0x3e / 0x3f / 0x40 in the parent generator's emission
  stream (FUN_100492f0), S[s + n] = P[k + n] and S[s + 3] = P[k + 3]. The parent exports its first such op in GEN_BITS
  23..31 and the two values in back words 25 / 26. Users: only 0x98 (6 generators); ppp3 (ROM4/0/21) and tb04
  (ROM9/8/8) copy slots their update streams never read.
- Emission 0x7e / 0x7f (0x1004ff54 / ff8c): a point light (IsType 0xb) takes its parent's +0x1a0 intensity / +0x19c
  range. Only ROM2/0/16 p_e4 has a parent (p_e2, by end op 1): it now continues p_e2's keyed light (0x5b 'e2lp')
  instead of restarting at 0x58's 80.
- Emission 0x89 (0x1004ea4d): S[s] = word 1; a non-zero word 1 is a handle whose +0x14 goes into the next 0x4e / 0x4f's
  word 1. Word 1 is 0 or a stale file value, and none of its 7 generators can start (their only references are op 0x65
  records, which nothing runs).
- Emission 0x94 (0x1004fed3): only an op 0x4e on both sides (the parent's 0x4e list for this 0x4e); a 0x4f keeps its
  own list. Its 11 generators' parents have neither, so nothing changes in the data.
- Update 0x6a / emission 0x93 write op 0x65's word 3 (+0xc); the only references to an op-0x65 record are the link
  step (0x10048fbf), the update table's no-op, 0x93 (the only `PUSH 0x65` of the 39 op-finder calls) and 0x6a: nothing
  reads word 3, so both stay no-ops. Update 0x51 (continue in another generator's stream): 0 of 335,703 generators.

## Scheduler ops 0x7c / 0x7d: weather and clock (2026-11-15)

- FUN_10057fb0 case 0x7c (with a weather manager, DAT_1065cb04): FUN_101874f0(manager, 4cc @8, clock value of i16 @6,
  0) (asm 0x1005801e..0x10058067). With the last argument 0 a new tag kills the old weather's effects at once, then
  FUN_1018a7a0 starts the tag's set; i16 @6 is the env's blend in clock units (1500 a second, as op 0xae).
- Case 0x7d: FUN_1018c210(u32 @8): hour (FUN_1018bd00), minute, second and sub-second of the value are written into
  the clock DAT_1065cb1c (FUN_1018bf50 / bf00 / beb0 / be80), its day kept. Units: 60 a second, 3600 a minute,
  216000 an hour. Op 0x77 writes the same clock.
- Ours (fx::EnvOp, client/event.rs env_op): 0x7d sets the event's held clock (minute = value % 5184000 / 3600);
  outside an event it is not applied (ours runs on the server's time). 0x7c sets op 0x77's weather while the event
  holds one, else goes on the weather chain like op 0xae; the effects switch at once.
- Used by the Zilart ending's `sha0` (area 519): 0x7d 0 and 0x7c `fine` (blend 0) at the start, 0x7d 43200
  (00:12) before the camera `sha1`, so the woods go from 619's 0000 env to between its 0010 and 0020 keys (the
  explosion's lit horizon). Also `kon0` (516).

## Effect audit fixes 9: scheduler ops 0x3d, 0x3f, 0xa1, 0xbd, 0xa6, 0x7e, variable 0x3d, the title loop (2026-11-15)

- Op 0x3d (FUN_1006afb0): the picked op runs in the 0x3d's place and its result is the block's. Ours dropped it, so a
  0x3b call-and-wait inside a random block (318 in the game files) did not hold its parent. A wait now suspends the
  task after the 0x3e, and the countdown takes the 0x3e's wait instead of the 0x3d's.
- Op 0x3f: with no A clone on the pair, C is always deleted (FUN_100543a0 at 0x1005a026; a static B runs its one
  emission first, deleted with C). Ours kept a non-static B's clone emitting.
- Op 0xa1 (0x1005b34c): op 0xa0's colour drive (FUN_1005f6c0, landing on its target) on actor 2. One user: file
  61548 `clor`.
- Op 0xbd (vt+0xc8, FUN_100a4b20 on skeleton actors): +0x8a9 = byte @8 (reset 0x80). FUN_1001ee60 at 0x1001f325, for
  the player: when it is not 0x80 the look height is that point's offset from the position (vt+0x1c8), with no 0.6
  factor and no 2.5 cap, ahead of the riding branch. Users: models 2917 / 2957 (files 53212, 53252), point 0x1f.
- Variable 0x3d (FUN_10062900): 1 when actor 1 has an entity whose model (+0xfc) is not 0x92c and that is a pet or
  trust (index above 0x6ff, FUN_1008e130) or a charmed monster (id high byte set, +0x12c bit 13 = 0x00E u8 @0x27 bit
  3). Its reader is file 0's `nrm0` (started by `nerm` from every race's `cate`): 0 plays `nm00`, the casting ground
  circle; 1 plays `nm10`, empty. Ours read 0, so pets, trusts and charmed monsters cast with the circle.
- Op 0xa6 (0x1005ba2b, FUN_10035e30): with a current stream (DAT_1046391c, set by ops 0x60 / 0x8a, forgotten by a
  failed lookup and the zone reset FUN_100361d0), a kind-8 fade task (FUN_10035a00) from 1.0 toward f32 @8 over int
  @0xc ticks (not x speed); a new one lands the running one first. Each tick (FUN_10035940) level = 1 + (to - 1)(1 -
  left / total); FUN_100360f0 sets the stream voice's volume (level x 127 and the config factors) or stops it at <= 0;
  the end applies the target and forgets the stream. One user: event file 30777 `s12k` (to 0 over 30 ticks).
- Op 0x7e (0x10058469): FUN_10072290 type 0x2f by 4cc @8 in scope, then FUN_1018b010 makes it the env. Each frame
  FUN_101874a0 points the env back at a weather object's own data where one exists, so it holds only where the zone
  has no env for the weather *(inferred from FUN_101874a0)*; ours uses it there, and drops it on a 0x7c or zone-in.
  Users: title file 23 `mov1` and event file 30769 `sg01`.
- The title (file 23): `main` spawns `loop` looping; each pass runs one 0x3d block (mov1..mov8), then each 0xaf block
  (ex1a..c, ex2a..e, ex3a..e) whose bit @8 is set in both DAT_10456a28 +0x14 (the account's content) and +0x10 (the
  installed ROMs), one entry at random each (FUN_1006bf60). Ours played one clock-picked mov and never the ex movies;
  it now plays the pass in turn (before login against the installed mask alone, inferred). The movies' op 0x0e
  feedback blur and op 0x7b's per-zone fog (FUN_1018b3a0, the Clipping factor as in the world) apply too.
- Op 0xb8 (vt+0x114, FUN_100849c0): actor +0x88 bit 7 = @8, read only by FUN_100cd920 (0x100cd9ab): set, every motion
  is sought in the slot-9 whole-model resource (+0x864) first. Its 41 users (models 3005..3117, 3645, 3650 `init`) all
  set 1; ours draws those SubKind 5 / 6 models from the whole model alone (MODLOG "0x00E SubKind 5 / 6"), which is the
  set behaviour, so there is nothing to change until the race base exists.

## Effects: a burst's parent belongs to one update; an event area keeps the event's effects (2026-11-15)

- The violet stars: Ru'Avitau's zone sparkles `d_be/effe/z_wa/3i01` (argb a880b2, violet) run as a generator
  resource that a zone element E bursts (emission op 0x3c). Ours kept E as the instance's parent for good
  (Effects::emit_once). Once E died its slot went to an element on Yve'noile, and every later emission's op 0x45 copied
  that element's frame and actors: the zone's sparkles spread around her and over the room. Retail passes the parent
  as an argument of that one update (FUN_100496f0; the per-frame task passes 0, 0x1005425e). Now emit_once puts the
  instance's parent back after the update, for scheduler op 0x3f's morph clone too (test
  morph_static_world_in_place checks the emission and no kept parent).
- Op 0x34 / 0x35: Effects::switch_zone killed every instance and task, as for a zone change. Retail's scene swap
  (FUN_1017b1e0 -> FUN_100446a0) removes the clones of the old scene's generators. Ours (Effects::load_area,
  switch_zone(l, true)) now kills the instances of the old zone's and sub-area's libraries and the Zone / SubArea /
  Weather owners, the old scene's tasks, its weathers, wading and footstep folder; the event's tasks and effects go on.
  *(inf: what a model free (FUN_10091150) does to the effects on that actor is not traced.)*
- Live: Yve'noile's appearance shows green-white sparkles and a white glow, no violet, as in the footage.
- The footage's yellow-green orb in the spring is not the cutscene's: triangulated from 20 frames against kn05's
  camera it is one fixed point (-0.66, -30.54, 63.2), 5 cm residual, 1.2 m above where the player's thread
  (event_ffff at 0a6b: op 0x92, `actor_fade self #0 #1`, `set_pos_dir` (-0.589, -29.324, 63.431)) puts the player,
  faded out. The recording's character wields Excalibur 119 III; its model file (Mithra main 545: 65916) has `!in1`
  starting `60mt/aura` fr00 (flame) and gp00 (sparkles, argb 808038): the orb, drawn on the invisible player.
  Model effects ignore an actor's alpha (ours too); before the area swap above, ours killed the aura at op 0x34.
  Not seen live: the test character cannot wield it (a weapon look set by GM command is undone at the zone-in that
  `!in?` waits for).
- The footage reads neutral grey in Ro'Maeve, ours blue-grey: the test and user configs have `grading` 3 (Settings'
  Cool colour grading, ours: warmth -0.035 in the scaling pass), about -9 red / +9 blue. The lighting itself
  (logged live: fog and clear 0.282 at 4:00 in rain, screen multiply, blur and flash neutral) matches the footage.
- The area swap also clears op 0xc0's zone clock and op 0xc3's yaw (a scene's fields).
- s2c 0x00E's log line now prints the entity position.

## Bursts: a burst-only generator stops again after each burst (2026-11-16)

- Found while chasing a user report (an effect on Nine kept flashing until a relog). Effect audit fixes 1 cleared a
  burst resource's stop before each emission-op-0x3c / end-op-1 burst (retail never soft-stops a resource that runs
  only for bursts). But ours also updates that instance every frame, and retail has no per-frame task for it: it emits
  only when burst (MODLOG "Emission op 0x3c ... run the named generator resource ... once with the new element as
  parent"; the per-frame generator task passes parent 0). Left un-stopped, ours emitted on its own interval between
  bursts, and its elements kept it alive, so it ran until the zone changed.
- Seen: Temper (file 2920) `stri/tog1` / `tog2` elements burst `gp03`; after 600 ticks the pre-audit build and the fix
  have no `gp03` left, the audit build still emits it (81 against 5 elements over the run; 62 with the fix, as every
  burst now emits).
- Now `burst` stops the instance again after the burst's emission when it is the burst-only resource (owned by an
  element), as well as after an end burst or the first one.

## A changed look: the old parts' effects go, `!in?` runs again (2026-11-16)

- User report: Excalibur's aura (main 545, Mithra file 65916: `!in1` -> `auon` -> the `lop0` loop of `gp00` / `fr00`)
  stayed when the sword was taken off and did not come back when it was put on again, until a relog.
- Retail rebuilds an actor whose look changes (FUN_10092900; MODLOG "A changed look without the blink"). The new
  drawobj starts with +0x840 bit 7 clear, so FUN_100973f0's next FUN_100cf060 runs `!in?` again; only FUN_100cf060 sets
  the bit and only FUN_100cf0b0 (`!kl?`) clears it. What the old model's files started on the actor goes with it.
- Ours keeps the actor through a look change (no blink, the user's choice) and never did that part: the old
  weapon's `!in1` loop ran on, and the equip state's `in_on` stayed set, so the new weapon got no `!in?`.
- Now when an actor's model files change (Effects::model_generators), the tasks and instances that the old model's
  files started on it go, and its equip state resets (reset_equip), so `!in?` and the weapon glows run for the new
  model on the next frame. Effects from other files (spells on it) stay. Test fx::equip::tests::look_change_restarts_in.
- Correction (same day): "the old model's files" was every file of the look, the race files too, and a cast's
  schedulers run from those (`shbk` / `ssbk`, Mithra file 23176). A gear swap mid-cast (precast / midcast sets) then
  killed the cast and the spell's `main` stopped before its effects: Fire I..IV showed nothing or only part. Now only
  what the old look's equipment part files started, and what files that left the look started, goes; the race and
  body files' tasks run on *(inferred: retail spells survive gear swaps)*. fx-shot's stand-in actors count as
  ready again, so it can run spells (category 4).

## Title flyover: the movie zone's effects and their sounds (2026-11-16)

- User report: retail's title screen has sound effects (voices, it seemed); ours had none.
- File 23's schedulers hold no sound op (only 0x00 / 0x01 / 0x04 / 0x0e / 0x0f / 0x10 / 0x3b / 0x3d / 0x3e / 0x73 /
  0x7b..0x7e / 0xaf). Op 0x7b is FUN_1018b3a0(zone), the scene loader op 0x34 uses too (FUN_10178df0: file
  zone + 100), so a title movie loads its zone's whole scene: the auto-start generators run, their sound elements
  play (birds, wind, water, crowds). The world's ambient loop is not one of them: it plays only in the world
  (world+0x20 is 0 elsewhere).
- Ours: flyover.rs drew only the geometry. Now FlyoverData loads the zone's effect libraries
  (select::FxLibs::load_zone) and the Flyover runs them as the select and creator scenes do (select::LobbyFx): ticked
  on the movie clock (op 0x7d sets the minute), op 0x7c switching the weather's generators, drawn over the scene under
  the fades and blur, their sounds sent to the sound thread with voice bases TITLE_VOICES / NATION_VOICES (the
  creator's nation step flyovers, files 24..26, load the same way). Voices pause while their screen is not up and
  stop when a movie ends or the world starts.
- Checked: the title run's mov6 (Beaucedine Glacier, zone 111) starts 49 of its 163 generators and plays effect
  voice 0x3000001 (sound 2088); its level follows the camera's distance, as the world's do.

## Effect ZBIAS as Wine's polygon offset (2026-11-15)

- D3DRS_ZBIAS 15 for the effect draw (FUN_10045950; FUN_1017c840 for MMB elements via FUN_101705e0(DAT_10616f78))
  was ours as a fixed -7.5e-5 in NDC depth (to_clip, "as Wine maps it", 2026-10-22). With near 0.1 that is no small
  bias far away: depth 1 - 0.1 / z moves a surface at 600 to look like 414. Wine's d3d8 sets
  WINED3D_LEGACY_DEPTH_BIAS and draws ZBIAS as glPolygonOffset(-bias, -bias): a slope term plus units of the depth
  buffer's resolution. Ours is now the pipelines' depth bias (render/effects.rs ZBIAS: constant -15, slope -15),
  same semantics in Vulkan, on every effect pipeline but the CMoDist fan (vs_dist, which draws after ZBIAS 0).
- Seen in the Zilart ending (zone 163 event 7, area 519, scheduler `sha0`): the cloud domes cld1 / cld2 (MMB
  `suny`, 0x2440004 camera-relative, scale (8, 5, 8) / (7, 5, 7)) were pulled in front of the tree rows (420..780
  away; the dome's cap is about 150 high there), so the trees showed through the clouds. The user's retail
  recording has the trees solid in front of the clouds and the explosion glow; ours does too now (offscreen and
  live). The same dome is every zone's weather cloud layer (e.g. Konschtat `weat/suny/cld1`, (9, 7, 9)).
- The case the old bias was for (zone 101's gate tunnel at night, the `gin1` lamplight MMB over the walls) does not
  z-fight with the polygon offset; the far lamp glows (MMB `ltla`, 40..60 away) now sit partly behind their lamp
  housings, which the old bias pulled them in front of *(not compared with retail)*.

## Face-the-motion elements: any motion counts (2026-11-14)

- FUN_10044350 orientation modes 1 / 2 (flags >> 6 & 7) turn the element by the atan2s of its position less its last
  one, with no minimum length. Stoneskin's spikes (effect 2854, `g000` / `g001`: template flags 0x1242, mode 1) sit
  on a ring (op 0x1f, 6 by count) with a 0.611 rad tilt (op 0x09) and a 1e-6 outward drift (op 0x08) that only gives
  each its heading, so the tilt points out from the centre. Ours skipped the turn below 1e-12 squared, so every
  spike tilted the same way (user: "supposed to all be tilted out from the center"). Now any motion turns it; none
  leaves it as retail's atan2(0, 0) does.

## Distortion reads the scene in place (2026-11-18)

- User report: many effects, fire spells most, looked like they played at a low frame rate.
- They did. The cost was in the frame itself, not in effect timing:
  - Offscreen, Fire's elements change every 0.2-tick step: fx-shot with a fractional step, a temporary
    FFXI_FX_DT not kept.
  - Live, FFXI_PERF on Lnxcsfix (BLM 75, Fire III on a Snipper, frame limit 144): 41.7 fps for the 2 s of the impact,
    GPU 16.96 ms a frame of which fx draw was 13.42 ms (0.3 before), worst gap 62.5 ms.
- Each CMoDist / CMoVuDist element copied the whole colour target before its 256x256 copy pass (section "Distortion
  / heat haze"), and so did the squeeze of the DistModel / DistRing / DistMorph variants. A fire spell's dozens of
  haze elements made dozens of full-size copies a frame. Retail copies only the diamond's screen box.
- The copy pass draws into the 256x256 target and only reads the scene, so it now samples the colour target itself,
  through a view in the copy's format, when the target can be bound. The swapchain image cannot, and still takes the
  copy. What it reads is the same: the scene as drawn up to that element, the earlier distortions included.
- Seen live (same test): 89..92 fps during the impact, fx draw 2.0..2.4 ms, worst gap 31.7 ms. That run's baseline
  was about 105 fps.
- Left: each distortion element still ends the effect pass and opens two (CPU encode up to 3.9 ms a frame in the
  impact). Batching elements whose boxes do not overlap would need their screen boxes on the CPU.

## CMoVuDist repeats in compute (2026-11-18)

- After "Distortion reads the scene in place", a fire spell's impact still split the effect pass about 600 times a
  frame. Fire III (file 2946, `fair/g004`) has up to 20 live CMoVuDist elements at n = 10, each repeat ending the pass,
  running the 256x256 copy pass and opening the pass again. Live: about 4 ms of CPU encode a frame in the impact.
- Ours now runs an element's repeats in compute (render/effects.rs DistIter, effects.wgsl "repeats in compute"):
  - dist_region: the screen region both passes touch (the diamond's box and the shifted fan, 2 pixels wider), the
    copy's texel rect, the shared geometry, and the indirect group counts.
  - dist_load: the region's colour (as stored) and depth, once.
  - Per repeat: dist_copy (vs_dist_copy / fs_dist_copy) and dist_fan (vs_dist + fragment variant 9 + SRCALPHA /
    INVSRCALPHA colour-only blend + LESSEQUAL depth, written by flag 12). They sample by hand as the copy sampler does
    (linear with 8-bit sub-texel weights, MIRROR), cover as the rasteriser does (pixel centres, 1/256 snapping,
    top-left rule), and encode / decode sRGB in linearize mode.
  - vs_dist + fs_dist_put write the region back once, under the fan, with the fan's depth state.
  - So one break of the effect pass per element, not one per repeat; the repeat cap goes from 64 to retail's 512.
  - Used when the scene and its depth can be bound; else the passes as before. The offscreen target (render_pngs_lit)
    can be bound now, so the offscreen tools take the compute path too.
- Checked offscreen against the passes (fx-shot 232, Fire III, every 20 ticks): identical outside the VuDist frames.
  Within them, at most 8 levels on a few dozen pixels and 1..2 on the rest (sampling precision over the 10 repeats).
- Live (Lnxcsfix BLM 75, Fire III on a Snipper, no frame limit, back to back in the same weather): the impact cost
  +2.0 ms a frame with the passes (CPU encode +2.3 ms) and +1.1 ms with the compute repeats (CPU +0.5, GPU +1.0).
- Not modelled: a fan triangle with a point behind the eye is dropped where the rasteriser would clip it. The
  write-back (vs_dist_put) drops the same triangles, so it never writes a pixel dist_load did not read (review). Not
  seen with Fire III: its VuDist elements face the camera, so their five points share one depth.

## Mode-0 generators keep their matrix: Nightmare Scythe's discs (2026-11-17)

- User report: Nightmare Scythe was missing its two spinning discs that slice through the target.
- Mithra file 37131 (37067 + animation 64), its `main`:
  - At t95, op 0x02 starts `g0a0`..`g0a2` (attach 0xc402; elements of life 15; update op 0x33).
  - Each of their elements clones `g0b0`..`g0b2` (emission op 0x53).
  - The `g0b` clones draw D3m 4441, a quad textured with the green crescent blades (texture 4441, 256x128).
  - They run along the Vtx `line` with keyframe `k004` (emission op 0x54, update op 0x34), each disc living 90 ticks.
- FUN_10052eb0 (the per-frame generator attach) returns at once for attach mode 0, so the matrix stays.
- Ours reset a mode-0 instance's matrix to none every frame. That was written for zone generators, before element
  sub-clones existed.
  - An element sub-clone (attach `&= 0xfffefff0`: mode 0) kept the matrix ops 0x53 / 0x6a gave it only while the
    driving element re-placed it every frame (update op 0x33 / 0x46).
  - Once the parent element died, or at once without those ops, the clone's discs were drawn about the world origin.
- Ours now leaves a mode-0 instance's matrix as it is. Test fx::tasks::tests::element_clone_keeps_its_matrix.
- Seen offscreen (`fx-shot 232 --file 37131`): the two discs come in above the target, grow and slice down through it
  (t108..t174), where before nothing was drawn there.

## A freed skill file takes its effects: Nightmare Scythe's red sphere (2026-11-17)

- User report: Nightmare Scythe's red sphere (file 37131 `g000`, endless, flag 0x1000) stays after the weapon skill.
  `st44`'s op 0x1e stop misses it in retail too ("Dolls go with their actor"; checked again):
  - op 0x1e passes the child task's actors (0x10058d5f: FUN_10056c30 / FUN_10056c40), and op 0x03 starts the child
    on the undolled pair;
  - FUN_10052a50 compares the clone's own actor 2 (clone +0x30, FUN_1003a8c0, asm 0x10052b38..51), the doll since
    op 0x23 moved it (FUN_10061da0).
  - That note's conclusion, that retail ends `g000` only with the target, was wrong.
- What ends it is the skill file going:
  - The skill files sit on the caster's model list (+0x7e4) as 0x24-byte entries (FUN_100d4410; class FUN_1001b710,
    vtable 0x1032a2e0) holding the file's resource at +0x1c, referenced when used (FUN_1001b7b0 -> FUN_10071e90).
  - At `main`'s end, FUN_100d44b0(caster, 6) unlinks every kind-6 entry and deletes it (vtable +0x18(1)).
  - The destructor (FUN_1001b760 -> FUN_1001b7d0) releases the resource (FUN_10071ec0) and calls FUN_10073b20, which
    deletes the file's resource tree once its count is 0.
  - A clone references only its template (the +0x28 walk of FUN_10071e90 / FUN_10071ec0 stops at a node whose
    handle is itself), so live clones do not keep the file.
  - So the clones of its generators go with it *(inf: the tree's delete takes the clones of its templates)*.
- Ours: Effects::release_file kills every live instance and task of the file. The client calls it for each dropped
  skill file that no other actor holds (extra list or skill_want). Test fx::tasks::tests::released_skill_file_takes_its_clones.
- Seen live (Lnxcsfix, Mithra DRK 75, Mythril Scythe, a Snipper in Valkurm Dunes): the sphere goes at +5.4 s, when
  "skill files dropped" is logged; before, it sat by the corpse until the despawn about 15 s later.

## Effect sort key: flag 0x8000000 wins over 0x400000 (2026-11-06)

- FUN_100440d0 (asm 100450cf..1004516a) works out the key at +0x12c as before (0x400000: bias; else bias - z, or
  (1 - bias) - z for screen elements with |bias| > 0.03), then flag 0x8000000 overwrites it with bias - z + 400
  whatever 0x400000 says. Ours added the 400 only without 0x400000, so Port San d'Oria's black underwater sheet
  `t_sa/effe/wate/down` (flags 0x08401000, colour 0x80000000, below the surface) drew after the water colour `col1`
  and blacked out the harbour wherever the floor lies below it. It now draws first, as retail.

## Distortion copies: retail's 256x256 target for every distortion draw, the copy's fog (2026-11-09)

Modlog-gaps item 124 ("Distortion: fog under vertex fog is driver-defined; whether device +0x194 is the 3D target in
every mode; the +0x198 target and after-image path; retail's soft 256x256 look as a setting", MODLOG L11700).
Addresses are Steven's FFXiMain.dll.
- Device +0x194 is always the 3D picture: made at the 3D resolution in FUN_10010d20 (FUN_1000a6e0; failing to make
  it fails start-up), set as the render target every frame (FUN_10011a00 -> FUN_1000a800) and put to the window at
  the end (onto +0x1e0 when the UI size differs). No mode draws the world elsewhere.
- Device +0x198 is the 3D LCD Mode (config 0030, DAT_10456abc) eye-1 picture, made only with that mode
  (DAT_104566e8 +0x18). Every eye-1 twin is copied from the eye-0 target by the actor composites (FUN_1001d3b0,
  FUN_10038a80, FUN_10038e10: the translucent-actor target DAT_10456d50 / 54 and the 256x256 DAT_1047b958 / 5c), but
  FUN_10042d00 and FUN_100426f0 copy +0x194 only into the one DAT_1047bb88. The distortion draws then run on both
  eyes (the draw wrappers draw twice), so retail's eye 1 shows eye 0's background through a distortion, 0.6 % of
  the width off. Ours draws the world once for both eyes and crops it, which cannot hold two copies: not modelled.
- The "after-image path" is FUN_10038e10 / FUN_10038a80 (from the actor draw FUN_1002b6e0), which copy actors'
  targets into DAT_1047b958 / 5c, not DAT_1047bb88; none of it touches the distortion copy.
- FOGENABLE during FUN_10042d00's copy is the element's (FUN_10046070 -> FUN_100467e0 sets fog before vt +0x48
  draws: on unless op-1 flag 25, the mode by the device caps +0x92d / +0x92e: table fog LINEAR whenever the device
  has FOGTABLE, which every current device does; mode 0x48's fog colour is black, FUN_10045950). The quad is
  XYZRHW with rhw 1, so table fog (W fog for a pre-transformed vertex) uses depth 1: the copy is mixed toward the fog
  colour by 1 - (end - 1) / (end - start). Under vertex fog (no FOGTABLE cap) a pre-transformed vertex takes its fog
  from the specular alpha, and FVF 0x144 has none: 1.0 (no fog) in D3D's default specular and in DXVK
  (d3d9_fixed_function_vert.vert calculateFog). FUN_100426f0's own passes set FOGENABLE 0 (RS 0x103530d0 /
  0x10353178). Census (fog_span_census, all zone weather keys with retail's end <= start -> start + 1): start is 0 in
  most keys; the copy's fog is at most 8.6 levels in most fog-heavy zones (DAT 319, end 29.7) and the whole fog colour
  in DAT 83925 `suny` (start 0, end 0).
- Ours: `copy_fog` in effects.wgsl for DistModel / DistMorph / DistRing (variants 11, 14 / 15, 12), applied at the
  lookup (fogging a texel before the bilinear lookup is the same), then the element's fog as before.
- DistModel (0x1004348e) and DistMorph (0x10043609) call FUN_10042d00 like DistRing (0x100438ea): all three now
  sample the squeezed 256x256 copy (flipped; vs_distmodel / vs_distmorph uv = (s.x, 1 - s.y) + the UV scroll), WRAP
  for DistModel / DistMorph, MIRROR for DistRing. The 256x256 target is one shared texture (EffectsGpu dist_copy) and
  is never cleared.
- CMoDist / VuDist (FUN_100426f0): the five cross points projected by FUN_1006e7d0 (plain projection, |w|, 0 -> 1;
  X = (x / w + 1) W / 2, Y = (1 - y / w) H / 2); the box over them; k = 255 / extent when the extent is 256.0 or more,
  else 1 (0x1032a344 = 256, 0x10329a20 = 255). Pass 1 draws only the four tips (strip 1, 2, 4, 3) into DAT_1047bb88 at
  (P - min) k with uv P / (W, H) (TSS 0x10353028: SELECTARG1 TEXTURE, alpha TFACTOR 0x80, linear, MIRROR); pass 2's
  fan (FVF XYZ | DIFFUSE | TEX1, the tip 1 repeated to close it) samples (P - min) k x 1/255 (0x10329e94), so the lookup
  runs 256 / 255 of the copy's scale (up to a pixel's drift across the box) and outside the diamond the target holds
  what the last copy left. Ours: vs_dist_copy / fs_dist_copy into dist_copy (half-pixel terms for D3D8's pixel
  centres), vs_dist's uv from dist_box. A diamond up to 255 pixels looks as before; a larger one (the Altepa heat
  haze close by) is squeezed and so softer.
- Seen offscreen: zone-shot 114 --hour 13 --weather heat --effects 240 --eye 60,-30,120 --target 200,-20,120: the haze
  softens the background's edges under the large diamonds (at most 13 levels). fx-shot 230 --category 3 --anim 41
  (fs_i/md00): the DistModel band is softer, same shape. No retail capture compared.

## DistRing: retail's 256x256 squeezed copy (2026-11-09)

Modlog-gaps item 123 ("Distortion: DistRing (retail squeezes the viewport into the 256x256 copy)", MODLOG L13487).
Addresses are Steven's FFXiMain.dll.
- Checked FUN_10042d00 again: the vertex lookup u = (sx + 0.5) / W, v = (H - 0.5 - sy) / H (box -0.5..W - 0.5 and
  H - 0.5..-0.5, 0x10329a08 = 0.5); the copy pass is four XYZRHW vertices (stride 0x1c) at (0, 0), (256, 0),
  (0, 256), (256, 256) (0x43800000 = 256.0) with uv (-0.5 / W, (H - 0.5) / H), ((W - 0.5) / W, (H - 0.5) / H),
  (-0.5 / W, -0.5 / H), ((W - 0.5) / W, -0.5 / H), W and H from FUN_10009e00() +8 / +0xc, into DAT_1047bb88's
  256x256 target, RS 0x1035322c / TSS 0x103531c0 (colour TEXTURE, alpha TFACTOR 0x80, MIRROR). So copy texel
  (i, j), its centre at (i, j) under D3D8's rules, samples u = (i W / 256 - 0.5) / W, v = (H - 0.5) / H - j / 256,
  and a ring pixel (px, py) reads the copy at ((px + 0.5) / W, (H - 0.5 - py) / H): the background blurred over
  about W / 256 px and shifted about (-0.5 - W / 512, -0.5 + H / 512) px, as the earlier entry worked out.
- Ours: DistRing alone now samples a 256x256 copy (EffectsGpu ring_copy) made from the full-size scene copy by
  render/squeeze.wgsl (the copy pass's mapping, linear MIRROR, alpha 0x80); vs_distring flips v for it. The other
  distortion draws keep the full-size copy (retail's soft look for them stays the open item 124).
- Seen offscreen: zone-shot 121 (Sanctuary of Zi'Tah) `--start izc1` from (-100, -2, 78): the ring's band over the
  crystals is softer and slightly shifted (differences up to 44 levels in a 185x110 box); nothing else changes.
  Zone DATs with DistRing generators: 221 `izum` izc1..izc4 (auto-start flag, not up in our runs), 222, 270; plus
  3483 `evw_`.
- Cost: one 256x256 pass per DistRing draw, only while one draws.
- Test squeeze_matches_retail_mapping (GPU: a 320x200 gradient squeezed, texels against a CPU bilinear MIRROR
  reference within 2 levels, alpha 128).

## Camera shake: element order, the busy test, retail frames; the pad rumbles (2026-11-10)

Modlog-gaps item 130 ("Camera shake: retail's element order within a frame; FUN_10087070(0)'s bits; which consumers
read the shaken matrix; the rumble sources and pad flags; above 30 fps retail shakes faster (n = 1); lobby / creator /
title cameras do not shake"), the open points of "Camera shake and rumble: element update op 0x5f". Traced in
Steven's FFXiMain.dll (30261006_0; disassembly and Ghidra).

- Element order, fixed. Every element is a task, and the factory FUN_1004e8d0 ends every kind the same way
  (0x1005119c..0x100511ba): `if FUN_10054410() != 0: FUN_100749b0(elem, FUN_10054410())`. FUN_10054410 returns
  DAT_10353710, 0xb in the image (its setter 0x10054400 has no caller), and FUN_100749b0 -> FUN_10074f80 unlinks the
  task and puts it right after bucket 0xb's sentinel. So the walk (FUN_10074c30, head to tail) runs the elements
  newest first, after every generator, in the frame they are made. Elements made in one frame come in the reverse
  of their generators' order: a generator's proxy task ('Mg', vtable 0x1032b654, +0x24 = FUN_10054220 ->
  FUN_100496f0(0)) is placed by FUN_100531d0 from its attach kind ((+0x36 & 1) << 4 | +0x34 & 0xf): 0, 0xe, 0xf and
  0x14 through FUN_10074a00 -> FUN_10075120 (just before the running task, or at the end of bucket 8 when none
  runs: start order), the actor-attached kinds at the front of bucket 9 (the last started runs first).
  Ours ran op 0x5f in element slot order. FUN_10021ba0 only raises the speed when a kick outruns twice the speed, so
  two elements' kicks leave a different speed by their order (0.03 then 0.01 ends at 0.01 / 8, the other way at
  0.03 / 8). Now `Effects::run_order` (the tick an element was made in, its generator's place, its serial), newest
  first. *(inf: an unattached generator started by a running task goes just before that task.)*
- The busy test, fixed. FUN_100adf70 = !FUN_10087070(0) && bit 17: FUN_10087070(0) is the busy test of "Command
  gate: busy states" (an event, FreezeFlag +0x128 bit 15, CharmFlag +0x12c bit 13, the fishing / digging statuses
  of FUN_100956c0). Ours only knew events, so "Screen shaking" off also took the rod's `vib1` shake and rumble away
  while fishing (and the shake while frozen or charmed). `Effects::busy` = textcmd::busy.
- Frames, fixed. FUN_10021900's n = ftol(min(FUN_10014cf0(), 8)); FUN_10014cf0 = max(1, DAT_104568fc +0x28), and
  +0x28 is the 4-frame average truncated to whole ticks, at least the divisor +0x30 and at most 20 (FUN_10011a00).
  The divisor is 2; only FUN_100883e0 (the PS2-era fishing statuses LSB never sends) sets 4. So n is whole and at
  least 2: n = 1 needs a patched divisor, not a faster PC. Below 30 fps retail kicks once and steps the frame's 3
  to 8 ticks; ours repeated the kicks for every 2 ticks. `camera::retail_frame`: one retail frame of the whole ticks
  gathered once 2 are there *(not the 4-frame average)*. Frame order: the task walk (kicks), the pad poll
  FUN_10005a40 (rumble out), the limiter, then FUN_10015510 (integrator, view).
- The shaken matrix, as built. FUN_10015510 stores cam+4 as the device VIEW (FUN_1000bd50(2)) and through
  FUN_100150d0 -> FUN_10015120 in every view form the client keeps (DAT_104568fc +0x94, +0xd4, +0x114, +0x294).
  The raw eye +0x44 / look +0x50 are read by the camera control (FUN_1001ee60, FUN_10021280), effect attach
  (FUN_1003ba20), the scheduler camera (FUN_10055780), the event ops near 0x100bba11 and op 0x5f. The shake nods the
  direction about the level axis across the look, so view x (the sound pan) and the level heading (compass, ground
  cursor) are the same either way. Ours: `App::camera` (shaken) for drawing and picking, the raw camera for the rest.
- One camera class. FUN_1001e470 allocates a new camera (vtable 0x1032a37c), resets it (FUN_1001e590 ->
  FUN_1001e4f0) and makes it current; its callers include the creator (0x10245bef). FUN_10015510 steps whatever is
  current, so the lobby, creator and title cameras would shake too; no op 0x5f runs there. Nothing to build.
- Rumble, built. The pad (DAT_10455c20) sums +0xdb4 and FUN_10007ae0 reads it once a frame: L = 2 x max(sum, 0),
  under 10 none, at most 256; the three fields cleared; while the hold +0xdb8 is above 0 it loses the frame's ticks
  and, if still above 0, the frame's level is dropped; else +0xdb8 = 5; m = L x 10000 / 256. XInput (+0xc9a, with
  +0xc99 and DAT_10455c39): XInputSetState with both motors min(4 m, 0xffff) (FUN_10008ed0). DirectInput
  (DAT_10455c28): a constant force of m on one axis, sqrt(2 m^2) with direction (m, m) on two (DIEFFECT flags 0x12,
  SetParameters 0x20000140), skipped when it and the last (+0xdc0) are 0.
  Flags: padmode000 fills DAT_10455c34 pad on, c39 force feedback, c36 sliders, c35 hats, c37 background, c38 XInput
  in that order (FUN_10005490); +0xc9a = the XInput library is up (FUN_10008d90, only with c38), +0xc99 = the chosen
  device is an XInput pad (FUN_10008ab0 on its GUID), +0xc9c its user index.
  Sources: (a) op 0x5f's v; (b) the chat call task, 60 a frame while bit 5 of its whole timer is set and its flag
  holds; (c) the creator dancer's foley (FUN_10252ce0: event type 1 sets a level added every frame, type 2 adds 1
  while its value is above 0x7f). All eight races' trigger files (31728..31735) hold type 0 only, so (c) never fires.
  Ours: `gamepad::Rumble` (FUN_10007ae0's XInput branch, tested against the hold), one constant gilrs effect on the
  pad that plays with the level as its gain, off when the pad is off or the game is in the background without the
  background option. Config `gamepad_rumble` (default on; retail's padmode000 [1] turns it off as [0] does the pad),
  the Controller window's "Enable Force Feedback". Checked on an Xbox Series pad on Linux (the effect is taken);
  not felt by a person yet.
- The chat call task, built. FUN_100380f0 keeps one task (DAT_10463938): a call that comes while it lives plays
  nothing. Timer +0x34 = 120 ticks down by the frame's ticks, the voice at +0x38, flag +0x3c. FUN_100381d0: once the
  timer is under 0 and the voice is over (FUN_100367f0), or while DAT_10351710 is 0, it ends; else the rumble above
  (timer 120..96, 63..32, then -1..-32 and on while the sound lasts). The flag (0x10127c8a): 1 for `<call>`;
  `<ncall>` (table value | 0x800000) FUN_10127ab0, true when the line's "(name)" is us or an actor of that name
  within 4 on whole x / z; `<scall>` (| 0x400000) 0. The "blink" of "Chat call sounds" was this rumble. Ours:
  `CallTask`, the call sound under its voice handle.
- The tell tone, fixed. FUN_10127990's 0x30703430 for a received tell carries the 0x400000 flag, taken off before
  the lookup (0x10127cb6): SeSep "0040" (DAT 0, se 40, sound/win/se/se000/se000040.spw), not "0p40". Retail plays
  that short tone through the call task, with no rumble. Ours had played the `<call>` sound 0017 as an interface
  sound; now 40 through the call path (config 0x47, the call level, one at a time).
- Open: equal draw keys. The ordering table (FUN_100553c0) keeps equal clamped keys in insertion order, and the
  elements insert in their update (vtable 0x1032b018 +0x20 FUN_10045a40 -> FUN_100458f0), i.e. newest element
  first. `Effects::insert_order` ("Effect draw order", Port Bastok's harbour) sorts by the generator's start and
  the element's serial, oldest first, from the insert-before-running path (FUN_10075120, 2019's FUN_10074170)
  that only generator proxies take. Not changed here: the harbour's three generators need their start order and
  a retail picture first. Also open: ours runs op 0x5f before the frame's emissions, so a new element's first kick
  comes a frame after retail's.

## Effect draw order: equal keys draw newest element first (2026-11-15)

<!-- dll-build: 30261102_0 -->

Queue row 150, left open by "Camera shake" (2026-11-10). It replaces the tie rule of "Effect draw order: equal
clamped keys draw in insertion order (Port Bastok's harbour, 2026-10-29)": that entry had the table right and the
insertion order wrong. All addresses are build 30261102_0.

**The table.**
- FUN_100555d0 makes it: FUN_10055300(0x200, 0.0, 512.0) and the draw task FUN_10055620 at task priority 0xc
  (FUN_10046380, the walk FUN_10055520, the reset FUN_100554b0). 0x201 sentinels of 0x20 bytes, sentinel i with
  key i x 512 / 0x200, chained from the last down to the first (+4), so the whole table is one list from far to
  near. Scale +0x14 = 0x201 / 512.
- FUN_100553c0(node): keys FUN_1006ca20 refuses (NaN, an infinity, a denormal) are not inserted. A node already in
  this frame (+0x14 != 0) only counts up. Else k = the key clamped to [0, 512], bucket = round(k x scale) capped at
  0x200, and from that sentinel the walk passes every node whose *raw* key is >= k; the node goes after the last
  one passed.
- So: farther first; equal clamped keys in insertion order, which covers every key past 512; and a key below 0
  (k = 0) goes after the nodes at 0 and above but before every node already below 0, so those draw last, the last
  inserted first.
- One table for all: elements (FUN_100458f0 -> FUN_100555b0, node = element +0x34, key +0x12c), the after-image
  (FUN_1001bc80), and the nodes of FUN_100c63d0 (the actor's frame) and FUN_10042020.

**The insertion order.**
- An element inserts in its own update (vtable +0x20 FUN_10045a40 -> FUN_100458f0), so in task-walk order.
- The element factory FUN_1004e8d0 ends every kind with (0x1005119c..0x100511ba) `FUN_100749b0(elem,
  FUN_10054410())`. FUN_10054410 returns DAT_10354710 = 0xb in the image; its setter 0x10054400 has no caller and
  no reference. FUN_100749b0 -> FUN_10074f80 unlinks the task and puts it right after bucket 0xb's sentinel, the
  front. So the elements update, and insert, newest first, whatever generator made them.
- Generators: the loader FUN_10073430 links a file's resources in file order (+8 = the next one: FUN_100711e0 on
  the previous resource's +8) and runs FUN_10073a60 over that list in three passes; the third runs a generator's
  init FUN_10047ce0, which starts an auto-start unattached one (FUN_100531d0). Its proxy task goes in by
  FUN_10074a00 -> FUN_10075120: before the running task, or the end of bucket 8. So a zone's generators run in
  file order, and their first elements are made in that order.
- The after-image's task (ctor FUN_1005e800, from scheduler op 0x2c in FUN_10057fb0) keeps the base placement
  FUN_100750b0, right after the scheduler's task *(inf: no scheduler task sits in bucket 0xb or later, so it
  inserts before every element)*.

**Ours.**
- `Effects::insert_order` sorted ties by the generator's start and then the element's serial, oldest first. It
  took FUN_10075120 (2019's FUN_10074170), the path only generator proxies use, for the elements' own.
- Now `Effects::table_order` (fx/mod.rs) does the table: keys that are no number are left out, nodes are put in
  walk order (after-images, then elements by `run_order`, newest first), then sorted by clamped key, with keys
  below 0 last and reversed. `draw_order` and `draw_items_keyed` both go through it.
- Port Bastok's harbour (DAT 336 t_ba/effe/esea): `col1` (key 4500, y 9.87), `1sea` (4000, y 9.84), `down` (5000, y
  9.9) in file order, all with depth writes, one persistent element each. Retail draws `down`, `1sea`, `col1`: the
  additive sea over the black layer, and `col1` (the time-of-day colour) fails the depth test under `1sea`. Ours
  drew `col1`, `1sea`, `down`. The water is now near black at every hour: (11, 12, 13) at noon from above, where
  it was (33, 47, 58); (9, 7, 6) at 18:00, where it was (71, 73, 64).
- Retail picture: the Port Bastok opening ("FFXI - Immigration Cutscene: Port Bastok", YouTube C2t1Lp1PfRk, a
  dusk sky) at 21 s, 28 s and 33 s shows the harbour water black, about (20, 20, 18) in the video. That is the
  only retail picture checked; none at noon.
- Port San d'Oria (DAT 332 t_sa/effe): `col1` 0.2, `down` 0, `sea2` and `sea1` -100. The two below 0 draw last,
  `sea2` (made first, inserted last) before `sea1`. Same order as before, by the other rule.
- Tests: `table_ties_draw_as_inserted`, `harbour_draws_newest_first` (both harbours, from the game files).

**Not changed.**
- Still open from "Camera shake": ours runs op 0x5f before the frame's emissions, so a new element's first kick
  comes a frame after retail's.
- *(inf)* A scheduler started from an element's update would put its after-image inside bucket 0xb; ours always
  inserts after-images first.

## Camera shake: a new element's first kick comes in the frame it is made (2026-11-16)

<!-- dll-build: 30261102_0 -->

The point "Effect draw order" (2026-11-15) and "Camera shake" (2026-11-10) left open: ours ran op 0x5f before the
frame's emissions, so a new element's first camera kick came a frame after retail's. All addresses are build
30261102_0.

**Retail's frame.**
- The walk FUN_10074c30 runs the task list head to tail and takes each task's next (+0xc) before running it, so a
  task linked in ahead of the running one runs in the same walk. A task's step is FUN_10075000: vtable +0x20, then
  +0x24 when that returns 0.
- A generator's task (vtable 0x1032c654, +0x24 FUN_10054220 -> FUN_100496f0(0)) sits in bucket 8 or 9, or just before
  the task that started it (FUN_10075120). It makes its elements there; the factory FUN_1004e8d0 puts each one at the
  front of bucket 0xb (FUN_100749b0 -> FUN_10074f80), ahead of the walk. So the element's first update is in the frame
  it is made.
- An element's update (+0x20 FUN_10045a40, all element vtables from 0x1032bc90): FUN_10044ae0 counts the life down by
  the frame's ticks (DAT_1047d158 +0xeb0) when +0x114 is not 0 and, under 1, runs the end stream (FUN_1004e720) and
  deletes it; then the update stream FUN_1004a980, op 0x5f included (it starts by setting the visibility +0x138 to 1).
  Unless an op left +0x138 at 0, it goes on to FUN_10044d40 and the ordering table (FUN_10045920 -> FUN_100458f0),
  whose draw task (bucket 0xc) runs later in the same walk: the first update is a whole one, drawn.
- An element made inside an element's update goes to the same front of bucket 0xb, which the walk has passed, so its
  first update is the next frame: the end stream's burst (FUN_1004e720) and an element's clone (update ops 0x25 at
  0x1004b5d0, 0x33 / 0x46 at 0x1004b604 -> FUN_100496f0 with the element).

**Ours.**
- `Effects::tick` ran the lives and op 0x5f before the generators, and a new element's life started counting the next
  frame on both sides (ctl::LIFE_SET). Now an element a generator's task makes after the lives gets its first update
  after the generators (`first_run`, `step_life`): its life counted down once, on the GPU too (neither ctl::LIFE_SET
  nor ctl::BORN, so it is drawn in that frame at that life), and op 0x5f runs after that, so its kick comes in its
  first frame, ahead of the older elements' (`run_order`). `ElemCpu::late` marks one made inside an element's update
  (the lives' end streams, an element's clone): no life step and no kick in the frame it is made, where ours had run
  the kick at t = 0.
- Op 0x5f now also runs after the generators for the old elements, as retail's walk does: their parent frames are
  this frame's.
- Test: `first_kick_in_the_frame_made` (3445 gob_/vib1, from the game files).

**Not changed.**
- Elements made before the lives (scheduler ops, the footstep dust, `on_action`) keep ctl::LIFE_SET while the CPU's
  lives count them down in that frame: the GPU runs a frame behind the CPU for them. *(Not traced: the buckets of
  the scheduler and actor tasks that make them.)*
- Retail does not update a late element in the frame it is made; the GPU still runs its update stream at t = 0 there
  (not drawn).
- The ctl::BORN rule (a new element with a life not drawn in its first frame, *inferred*) stays for the elements
  made before the lives and the late ones.

## Scheduler end and path drive end (2026-11-16)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 160 ("Scheduler end and drive end", found by 137). The 137 reading stopped at the drive's last
write and so saw a ship thrown back to its path's far end as it docks. The step it lacked is in the actor's own
update; no retail footage is needed.

- A drive's end. FUN_1005e9c0, time below 0 and +0xa0 set: the point at u = 1.0 goes to the actor's +0xd4
  (0x1005ea0b, FUN_100a57c0) whatever the direction, the heading toward it to +0xe4, then the drive deletes itself
  and its destructor lets the actor go (FUN_1005f2c0 -> vt +0x17c = FUN_10081fd0 clears +0x88 bit 0).
- The actor's update. The model actor's FUN_100c47f0 starts with the control actor's FUN_100a57f0, and only then
  copies +0xd4 to the drawn position +0x734, and +0x734 back to +0x34 and +0xd4. FUN_100a57f0 reads +0x88 bit 0
  (0x100a5825; 137 found no reader): set, it works from +0xd4 as the drive left it; clear, it first sets the
  heading target +0xe4 from +0x44, and works from +0xc4, which FUN_10086e90 has just set from +0x34 (it always
  answers 0). It ends by writing +0xd4 (FUN_100a57c0) and +0x44 from +0xe4. A ship has none of the moves in between
  (vt +0x304 = FUN_100a4640 is "the player's own actor"; +0x101, the timed move, has one writer, a scheduler op's
  FUN_100aad40).
- So the end's write never shows, in either order of the two in a frame. Drive first: the actor's update of the
  same frame finds bit 0 clear and takes +0x34, the position its update of the frame before drew. Actor first: it
  draws the drive's last running point and stores it in +0x34; the drive then ends; the next update takes +0x34.
  The same holds for the heading target (+0x44 is the target of the last update that ran held). A ship stays where
  the drive's last running frame put it: the path's end for its direction when the time comes out at exactly 0,
  else the point one frame short of it. Only a first facing stays (+0xa3 clear: written to +0x744 / +0x44
  themselves). Ours applied u = 1.0 at the end: file 31010 `seq7` (Port Jeuno, leaving the Kazham berth), whose
  backward `ptv2` ends 60 ticks before the sequence, put the airship back where `ptv2` began for that second.
  `Drive::step` now sets nothing at its end but a first facing.
- A scheduler's end. FUN_10057e10: the end op (type 0) runs like any op and only leaves +0x88 clear (FUN_10062de0
  with no next op). The update after finds +0x88 clear and the countdown 0 and calls FUN_10057c20: an op 0x01 in
  the end stream (resource +0x78; the main stream's leading op 0x01 is not looked at) or +0x141 starts it over
  (FUN_100573e0), else +0x145 is set. The update after that tests +0x145 first and deletes the task. Its destructor
  (FUN_100574a0) is where a parent that waits on it is let go (+0x84, FUN_10074a50), its action's callback runs
  (+0xac) and its children are deleted (drives, holds: FUN_10074890). Ours did all of that in the step that reached
  the end. `Task.ended` / `Task.dying` now carry the two updates: what a scheduler owns lives two frames longer, a
  calling parent goes on two frames later, in the frame its child is deleted (a scheduler is linked before the task
  that started it, FUN_10075120, so the parent's update comes after it; ours steps a parent in an earlier slot
  there and then). A catch-up that runs out inside its skip still deletes at once (FUN_100575a0), as does a clone
  at its block's end.
- With both, a ship sequence whose drive lasts to its end (31011 `seq0`: 2700 ticks) has the drive's last running
  frame in the frame the end op runs, the drive's own end the frame after, the task gone the frame after that.

Traced, not built (new queue row):

- A task runs twice in a frame where it starts a scheduler whose first step makes any task, and this is wider than
  137 noted. The walk FUN_10074c30 keeps its next pointer at +0xd5c. A new scheduler is linked before the running
  task T (FUN_10057270 -> FUN_10074a00 -> FUN_10075120; the unlink FUN_100751b0 puts +0xd5c back) and updated at
  once with itself as the running task (FUN_100748c0, which saves +0xd4c but not +0xd5c). Any task its first step
  makes is linked after it, so before T, and FUN_100750b0 (0x100750ff) sets +0xd5c to it; one that is re-linked
  before the scheduler (a sub-scheduler, FUN_100531d0 / FUN_10053370's tasks) leaves +0xd5c on the scheduler's
  next, which is T or a task before T. When T returns the walk goes on from there and reaches T again: T's update
  runs a second time with the frame's ticks. T is the entity loop (FUN_100106c0 -> FUN_10096640: every actor's
  update twice) for a start from an actor's update, or a scheduler for an op that starts one (its countdown loses
  a second frame). Ours keeps tasks, drives and generators in separate lists with no such order; building it needs
  a model of retail's one list.
- How a server position reaches a model actor after its creation (ships.rs's "seen on the retail client" rule) is
  still not traced: FUN_100a57f0 itself moves an undriven ship nowhere.

Tests: `drive::tests::end_sets_no_position`, `jeuno_leaving_drive_end`, `sequence_dies_two_frames_after_its_end`;
`skill_files_dropped_at_main_end` now sees the skill file go two frames later (frames 72 and 101). Not checked live.

## Effect schedulers: the task walk once a retail frame at any frame rate (2026-11-20)

<!-- dll-build: 30261102_0 -->

- Retail walks the effect tasks once a frame, and each task's countdown takes the frame's ticks: FUN_10057e10 takes
  `DAT_1047d158 +0xeb0` (or the Vana'diel change DAT_1065dcc4 for a clock task) before its ops, carrying the overshoot
  into the next op's wait. FUN_10069f90 sets +0xeb0 each frame to FUN_10014cf0: whole ticks, at least 2 (30 fps),
  at most 20 (FUN_10011a00; MODLOG "Camera shake"). A new task's first step is the same whole update (FUN_100748c0 ->
  vtable +0x20), so it takes the frame's ticks too; so does a task caught up by FUN_10056b20, right after the skip.
- Ours stepped the tasks every frame of ours with that frame's ticks, and a new task's first step took none. At
  300 fps a wait could end up to a retail frame later than at 30 fps (a damage number's digits,
  `damv_life_by_frame_rate`), and at any rate every wait after a task's start was one retail frame longer than
  retail's.
- Now (`Effects::tick`): a retail frame starts at our tick nearest its start (half a tick of ours either way, so
  frame-time jitter at 30 fps never skips a walk); the walk runs then with the frame's whole ticks (at least 2, the
  fraction carried, what is past 20 dropped, as FUN_10014cf0 drops it). Starts asked for (`run_pending`) run once a
  frame too, before the walk, so one asked part way through a retail frame starts with the next, as at 30 fps. Each
  task keeps the serial of the walk it last took a frame's ticks in (`Task::walked`), its first step's included: the
  walk passes a task already stamped (once a frame, whatever its slot), and a paused task is not stamped. What the
  tasks own (holds, roots, pins, light ramps, colour drives) still counts down every tick of ours. A step back of the
  Vana'diel clock counts as no change for op 0x52.
- Tests: the ones that stepped 1-tick frames now step retail frames (2 ticks) and count frames. Without DATs:
  `record_loop_same_frames_at_any_rate` (the same retail frames at 30, 60, 120, 144 and 300 fps),
  `start_part_way_through_a_frame_waits_for_the_next`, `child_in_earlier_slot_before_the_walk_is_passed`,
  `walk_cadence_under_jitter_and_stalls`, `clock_step_back_counts_as_none`. With DATs, the first step's ticks move
  `fist_hit_sparks` (three nested starts, each a frame shorter), `klbt_ends_bntg`, `clone_inherits_wait` (78) and
  Selbina's `pat2` (2 ticks ahead of the clock).

## Effects: a relative drive's first frame, killed tasks, the end op's wait (2026-11-22)

lenonk's review notes on rows 137 and 160, checked in FFXiMain 30261102_0.

- A relative path drive (op 0x26 / 0x27, flags bit 0 clear) moves nothing on its first update and starts its later
  moves from the point that update reached, so the first retail frame's stretch of the path never shows. That frame
  is the walk's ticks (the retail frame the creating op ran in), not ours: at 300 fps the drive used to skip only a
  tenth of it and end further along. `Drive::new` takes the walk's ticks; until the time passes them the actor stays.
  Ships use absolute drives and are not affected.
- Killed tasks go through their destructor (FUN_100574a0): a parent waiting on one runs on (FUN_10074a50) and its
  action ends, as for a task that ran to its end. That covers op 0x85 / 0x5f's kills, a sequence's, a stopped actor
  scheduler, a released file, a departed actor and a look change (`kill_tasks_where`). Before, those only emptied
  the slot, and with ended tasks now living two more updates, a waited child killed then left its parent waiting.
- The end op's wait (op 0, i16 @4, `dat::sched::end_wait`) goes on the countdown before the end, as FUN_10057e10
  adds every op's: the task waits it out with no op left before FUN_10057c20. Only ROM2/14/97 `s009` has one (29
  ticks). The catch-up (fast-forward) and a looping end do not add it.
