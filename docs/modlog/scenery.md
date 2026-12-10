# Zones and scenery

Zone lighting, sky, fog and weather, sub-areas, culling, draw distance, lamp and point lights, zone lines.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Zone lighting, sky and fog (FFXiMain; La Theine by hour, title flyover and creator backdrop rendered)
- Data: in the zone scenery DAT (100 + zone), folder `<zone>/weat/<weather tag>`; each key is a type-0x2f
  chunk named HHMM (Vana'diel time, FUN_100711d0). Tags in La Theine (DAT 202): suny fine clod mist rain
  wind; keys like 0000 0500 0600 1200 1700 1800 2100. A missing weather falls back to 'suny'
  (FUN_10183780). 39831 + zone (0x9b97 + zone) are bump maps (chunk 0x5d), 0x1b8c the shadow texture.
- Interpolation FUN_10183320: previous key at or before now (FUN_10182e10) and the next one
  (FUN_101830d0), day = 5184000 units (24 x 216000); t = (now - prev)/(next - prev); every field lerps
  (FUN_10182470, colours per byte). Time source DAT_106175c0 (W+0x1c8 when cam+9 is set, FUN_10182c40).
- 0x2f payload (0xac bytes at res+0x30, FUN_10183740): u8 flags @0 (bit 0: the 0x10/0x30 fields are signed
  byte light directions, not moon colours); actor group @0x0c; background group @0x2c; clear colour @0x4c
  (FUN_1003cd20 -> cam+0x308); floats @0x50/0x54 (cam+0x318/0x314, unknown); scenery draw distance @0x58
  (FUN_101848d0); bytes @0x5c..0x5e (0x5e = dome segments, dome drawn if > 2); float @0x68 (unknown);
  8 sky ring colours @0x6c (horizon to zenith); 8 ring elevations @0x8c (fraction of 90 degrees).
  Group (0x20 bytes): sun diffuse, moon diffuse, ambient, fog colour (B,G,R bytes / 255, FUN_10181170),
  f32 fog end @0x10, fog start @0x14, light scale @0x18 (1.21..1.61 seen).
- Sun/moon FUN_10180700: a = time / 5184000 x 2 pi; moon = (sin a, cos a, 0), sun = -moon; sun used when
  sun.y >= 0 (06:00-18:00, y down) else moon with the moon colour; optional zone yaw W+0x1cc degrees; eased
  0.1 per frame in game (mode 0x60).
- D3D8 per frame (FUN_10174610): light 0 directional, diffuse = background sun/moon colour x light scale,
  ambient DAT_106174dc, direction W+0x14c; RS AMBIENT = background ambient (FUN_10181de0); FOGCOLOR /
  FOGEND / FOGSTART from the background group (x FUN_10182290, 1.0 by default; end <= start -> start + 1)
  (FUN_10182100). Actors use the actor group (light 1, W+0x84, W+0x94/+0x1c/+0x20). Device defaults
  FUN_10008d60: lighting and COLORVERTEX on, DIFFUSE/AMBIENT material source = COLOR1, emissive from the
  material, table fog LINEAR on view depth; stage 0 COLOROP MODULATE2X, ALPHAOP MODULATE4X.
  Zone material (0x3913c) diffuse 1.0, ambient 0.7 (replaced by the vertex colour).
- WGSL: scenery lit = clamp(vc x (ambient + sun x scale x max(N.(-L), 0))), rgb = clamp(tex x lit x 2),
  alpha = tex.a x vc.a x 4 (our textures already double alpha); fog f = clamp((end - z_view)/(end - start)),
  out = mix(fog, rgb, f). Actors: D3DRS_AMBIENT = ftol(ambient x 128) (FUN_10181de0), material ambient 1, diffuse 0.5 (DAT_10346380, FUN_1002a8c0): lit = clamp(Ga + 0.5 x sun x ndl) (MODLOG "Target flash: the ambient bytes"). Sky: e = asin(-ray.y)/(pi/2), lerp
  ring colours by elevation; clear colour when the dome is off. Dome radius (far - near) x 0.8
  (FUN_1003cd20 / FUN_1003c800).
- Title ops: 0x7e copies the title DAT's 0x2f block (DAT 23: 0620, s101, 1700) into DAT_10617500 as a
  static override (no hour lerp; clear 0x308, fog colour 0x304, end 0x300, start 0x2fc; FUN_10183ff0,
  FUN_101810a0); 0x7c builds a weather object from the zone's weat/<tag> (FUN_101804d0 -> FUN_10183780);
  0x7d sets the clock (FUN_101851f0, hour = value / 216000); 0x0e moves the screen tint cam+0x32c/0x330
  toward RGBA @8 / float @0xc over the duration @6. Op 0x73 'loop' 3: 3 is the op's wait (u16 @4); a
  script restarts at its end when it contains an op 0x01 or has the loop flag (+0x141) (FUN_10056c70), so
  the title cycle repeats. Scheduler header +0x1c = script length (mov1 9900).
- Character select actors are standard PC actors (FUN_100a9cd0, vtable 0x10324320) playing the default
  idle idl? (FUN_100c6b70 / FUN_100c3d20); no idle variation in the lobby code (by absence).

## Title flyover and live lighting (client; checked live)
- File 23 schedulers: "main" spawns "loop"; "loop" runs one random field movie of mov1..mov8 (op 0x3d .. 0x3e),
  then expansion blocks (0xaf with an expansion bit: ex1a.., ex2a.., ex3a..). Movie zones: mov1 102, mov2 103,
  mov3 104, mov4 109, mov5 106, mov6 111, mov7 126, mov8 141. client/flyover.rs plays one random movie behind
  the login screen and title menu: ops run when the previous one's wait (u16 @4) is over; camera paths for
  their duration (u16 @6); 0x0f fades multiply the scene colour toward RGBA @8 (0x80 = 1.0; starts black);
  0x10 crossfades render the outgoing camera offscreen and fade it out over the new shot. Lighting as
  flyover-shot: clock 12:30 until op 0x7d, op 0x7e title 0x2f override, op 0x7c the zone's weather keys.
  When the movie ends another random one loads. Not modelled: op 0x0e screen tint, camera roll, actors.
- In game: 0x00A GameTime @0x3C is Earth seconds since the Vana'diel epoch (LSB 1009810800 = Vana midnight);
  one Vana'diel minute = 2.4 s, minute of day = (GameTime / 2.4) mod 1440. Weather number @0x68, changes in
  0x057 (u16 @8). Number -> tag table FFXiMain 0x1036bab8 (FUN_10184ac0): fine suny clod mist dryw heat rain
  squl dust sand wind stom snow bliz thdr bolt aura ligt fogd dark (LSB xi::Weather order). The zone's
  weat keys are parsed with the zone and lit every frame (retail eases the sun 0.1 per frame; we do not).

## Point lights on scenery (CMoPointLightProgElem -> the light table -> zone.wgsl) (2026-10-22)

From the decompile (more at the end of this entry).
- MZB (FUN_10172530): version byte 3 > 0x11 and u32 @0x18: a light list of 256 records x 0x4c, key at +0; a
  placement record (100 bytes, version >= 0x12) has 4 refs at +0x54..+0x60, 1-based into that list (runtime
  +0xe4..+0xf0). Here Placement.lights holds the keys; ZoneGeometry gives each key a slot of a 256-entry table
  (FUN_101737d0 / FUN_10171830: one entry per key) and each instance its 4 slots + 1 (instance stride 80, attribute
  8). Keys starting with 'c' are skipped (FUN_10175ac0: they light actors and moving parts only).
- Kind 0x47 elements (FUN_10055340): key = the generator's 4cc (a parent element's +0x194 when run by an element:
  not done); FUN_10171720 finds the table entry (none: the element does nothing). Emission op 0x58: +0x19c range
  base, +0x1a0 intensity base, +0x1a8 = op+0xc + 1, +0x1a4 = op+0x10 + 1; binds 0x7c / 0x7d take +0x1a0 / +0x19c as
  base. Update 0x5b / 0x5c (life key, first value S[s+2]) -> +0x1a0 / +0x19c, 0x5d / 0x5e (plain) -> +0x1a4 /
  +0x1a8, 0x49 (day) -> +0x1a0. Each drawn frame (fade >= 0.01), FUN_10055450 / FUN_10171640: position +0x54 raw,
  range +0x1a8 x +0x19c, I = max(0, +0x1a0) x +0x1a4 x fade, colour rgb / 128 (black when I <= 0), Att2 = 1/I; the
  dtor makes it black. Here the effects update pass writes ZoneRenderer.lights (binding 9: two vec4s a light,
  position + range, colour x I); a dropped element sends Write::LightOff.
- Scenery (fixed function, D3D8 POINT): per vertex sum of C x I x max(N.L, 0) / d^2, none past the range, added
  inside lit = clamp01(vc x (ambient + sun N.L + points)). Lights are a frame late (scenery draws before the
  effects), as in retail. zone-shot renders its frame twice for that. Zone 232 at 00:00: the lamps light the wall
  and floor warm around pl01..; at 12:00 (pttm off) nothing.
- The device asks for 16 storage buffers per stage (the effects update pass binds 9; wgpu's default is 8).
- Actors (FUN_100c94a0, later the same day): collision object +0xac..+0xaf (version >= 0x1a) are 1-based MZB list
  refs (Object.lights, as keys; keys with bytes 1..3 'lgb' skipped by FUN_1017aba0); the table holds every MZB list
  key (ZoneScene.light_keys). Each frame the floor under an actor gives its four slots (Ground::lights, packed in
  pose header word 4.w); vs_skinned picks the strongest w = 1 / max(d^2 Att2, 1e-4) within range at the actor's
  position (an unlit lamp competes too) and adds C x w x max(N.L, 0) as a directional light from the lamp inside
  the actor lighting. The light buffer's second vec4 is now (rgb / 128 or 0 when unlit, I). Not checked on screen
  (no lamp near the test character); retail copies the lights at the ground probe (every 121 updates), here every
  frame; the per-material light factor f (FUN_100216a0) is not applied.
- Moving parts (2026-10-25): FUN_10173ee0 walks the door-group objects FUN_10173a50 builds (placements with ids
  '_' / '@', at most 4 parts) and draws each part through FUN_1017ce60, which enables every light ref, 'c' keys too.
  Ours: a door part's instance takes every key (ZoneGeometry::build_keyed). In this install no door part has a 'c'
  ref (a scan of zones 0..299: only Port Jeuno's ent_iri1 x 4, ids ent4..ent7, carry c37 / c41 / c45 / c49, and
  'e' ids are neither scenery nor door groups), so nothing changes on screen today. zone-shot --start pads short
  names (c37).
- Not done: the bump-map vertex-shader path (config 0017),
  the slot leak for refs to 'c' / unknown keys, the windowed-mode gamma boost (FUN_1000b290), the two-area-light
  scenery mode, unnormalised normals of scaled placements.

From the research notes:
- Light table DAT_105ecae8: 256 x 0x70 {+0 key, +4 u16 refcount, +6 u16 index, +8 a D3DLIGHT8: Type +8, Diffuse +0xc,
  Specular +0x1c, Ambient +0x2c, Position +0x3c, Direction +0x48, Range +0x54, Falloff +0x58, Att0 / Att1 / Att2
  +0x5c / +0x60 / +0x64, Theta +0x68, Phi +0x6c}. FUN_101715f0 clears every entry to Type 3 (directional), Diffuse 0,
  Direction (0, 1, 0): an entry whose effect never ran is a black directional light with Type != 0. FUN_10171830
  finds or allocates by key (refcount + 1); DAT_10616f80 maps list index -> entry index (byte).
- Element: ctor FUN_10055340, vtable 0x103205c8, size 0x1b4; +0x198 owner (gen+0xc4), +0x1ac light slot (-1), +0x1b0
  registered, +0x1b1 the 'c' flag (never read). FUN_10171720 sets Diffuse a 0.5 and Theta = I; FUN_10171640 Diffuse a
  0. Zone 232 pl01: op 0x16 (0xb2, 0x80, 0x30), op 0x58 (4, 8, 0, 0), key pttm on update 0x49: I 3.5 from 18:00 to
  05:12, off 06:24..16:36; pl27..pl31 are constant (op 0x58 (4, 3, 0, 0)).
- Runtime placement (0x16c bytes, holder +0x28, count +0x24): file +0x54..+0x60 -> +0xe4..+0xf0 (confirmed); +0x40
  world, +0x80 inverse world, +0xc8..+0xd0 squared LOD distances, +0xd4 mirrored, +0xdc area id, +0xe
  NORMALIZENORMALS (set only for es_anmo near one point in zone 0xd5).
- Collision objects: at load FUN_10161130 / FUN_10160dc0 remap each non-zero light byte to b = DAT_10616f80[b - 1] +
  1 and set +0xa4 bit 28 + k. A floor hit copies them to coll+0x3415c..; FUN_10162120 hands them out as ground info
  +0x20..+0x23; FUN_1017aba0 makes pointers at +0x24..+0x30. Zone 232: 151 of 562 collision objects carry them.
- 'c' keys: DATs 114, 133, 136, 288, 331 (zone 231: c1f1..c2f4, c_s1..c_s8, cys1..3, c_1f, c_b1), 333, 337,
  342..346; named by placements (dead on the main path) and collision objects (they light characters standing
  there). No 'lgb' key in DATs 100..400 (newer ranges not scanned). FUN_1017d580 enables the entry keyed 'l_01' when
  DAT_1061dc74.
- D3D light slots (FUN_101710b0): one area light (zone+0x394a4 == 0): sun 0, points 1..4 (zone+0x394b0..); two: sun
  0, second 1, points 2..5. +0x394a4 = 1 unless +0x3949c is 1 or 2: with bump mapping on scenery has one area light
  (FUN_10184980), without it two (FUN_10181b50: the bg sun and bg moon colours, directions env+0xa4 / env+0xc4; the
  moon light at the light scale for all hours, inferred).
- The slot leak (FUN_10175ac0): a slot is set only when its ref differs from the cached zone+0x39100 + 4k (reset per
  MZB holder): ref 0 -> disabled; a valid entry with Type != 0 and no 'c' -> SetLight and enabled; anything else ->
  nothing, so the slot keeps the previous placement's light.
- FUN_1000b370 refuses a POINT with Range < 0 or Att2 < 0 and a DIRECTIONAL with direction 0. FUN_1000b290, only in
  windowed mode (DAT_10444164 = config 0034 != 0) and when all three diffuse parts are < 0.8, multiplies them by 2.3 x
  gammaRamp[i] / 65535 (FUN_10016350; 3.5096e-5 at 0x1031ecfc), clamped to 1.
- Fixed function: RS_AMBIENT bytes = trunc(ambient x 128) (FUN_10181de0), about x 0.502. With NORMALIZENORMALS off,
  a scaled placement's N.L scales with its normal length.
- Draw mode per LOD mesh +0x1c (table 0x10176f0c): 0 / 1 FVF 0x152; 2 the declaration zone+0x39454 (FUN_101723a0,
  position frames); 3 a bump mesh: the shaders when zone+0x3949c == 1, else FVF 0x152 with pixel shader 0. FUN_10168eb0
  makes a type-1 mesh type 3 when zone+0x39498 (shader support) and every piece's texture is in the zone bump DAT
  (39831 + zone); the piece keeps the bump texture at +0xbc and a 0x30-stride vertex buffer at +0xb4.
  zone+0x3949c == 2 (FUN_10176f20) is unreachable: nothing writes 2. Zone 0xb6 forces 0.
- The bump path (FUN_10171360): config 0017 (DAT_104442d8) and VS / PS 1.1 caps (device +0x909 / +0x90a).
  Declaration: v0 position, v3 normal, v5 colour, v7 uv, v15 tangent (48 bytes). Shader text assembled at run time
  (FUN_10170270 / FUN_10170420): vertex shaders for 0..4 lights (line tables 0x1036af98, 0x1036afe8, 0x1036b070,
  0x1036b108, 0x1036b1b0; handles zone+0x39480 + 4n), pixel shader 0x1036b264 (zone+0x39494).
  - VS: B = N x T; the sun vector in tangent space packed 0.5 v + 0.5 into oD1; oT2 = sun x vc; oT3 = vc x (ambient
    x 0.5 + sum_k C_k I_k max(N.(P_k - V), 0) / d^3, 0 where d^2 > R^2), N the vertex normal, object space. PS:
    rgb = sat(2 x tex x (sat(Nmap . L) x t2 + t3)), alpha = sat(4 x vc.a x tex.a); texcoord clamps t2 / t3 to 0..1.
  - Constants: c0..c3 transposed world-view-projection (inferred); c4 = -(sun Direction x inverse world); c5 0; c6 sun
    diffuse (after FUN_1000b290); c7 bg ambient x 0.5; c8 0.5; c9 (1 / (fog end - start), 0, fog end, 0); c10 1;
    c11..c14 light positions x inverse world (obj+0x80); c15..c17 Diffuse r / g / b x I per lane (0x105f3af0 /
    b00 / b10); c18 Range^2 (0x105f3b20). Only enabled lights are packed, in slot order; n picks the shader. A
    placement with an area environment (obj+0xe0 != 0) uploads c5..c9 from it.
  - Unlike fixed function: ambient + lamps are clamped before the sun is added; distances are in object space (a
    placement scaled by s sees I s^2 / d^2 and range R s); the sun uses the normal map.
- Actors: FUN_100a3560 snapshots after a sweep / floor hit and every 0x79th update (actor +0x5f0 > 0x78, when the
  floor ray hits), not on a moving platform; vt +0x228 (FUN_100a9540) copies the lights into actor +0x3f0 + 0x68 k, so
  a lamp switching on is seen at the next probe. Slot 0 (+0x388) is the environment's directional light. In
  FUN_100c94a0 directional lights ease toward their source by min(1, frame x 0.4) (snap on the first draw), weight
  0.001; DAT_104778f8 = the strongest light's slot (FUN_10033080's light direction); DAT_104448c0 = the actor ambient,
  or 0x80707070 under an event light override.
- FUN_10029590 enables 2 lights (DAT_104449a0[0..1]); per material FUN_100216a0 / FUN_1002cdf0 set them again with
  Diffuse x the material factor f and emissive max(f - 1.5, 0) (inferred: inside FUN_10029590's window).
- Not traced: c0..c3 and the order of the obj+0x80 inverse (decompile only).

## Sub-areas: building interiors (2026-10-22)

From the current decompile (spec in the session scratchpad, subarea_spec). Zone renderer DAT_10631f24.
- Triggers: zone RID records 'm' / 'M'. u32 @0x0C is a rect class (we had read it as rot.x); only class 0 records are
  hit-tested (builder FUN_10173c10); @0x2C param = the sub-area id (0 = unload). Hit test FUN_101760f0: the point in
  T(-pos) RotY(-yaw) S(1 / |size|) inside [-0.5, 0.5]^3 *(inf: the bounds, from the corner table)*; first match in
  list order. Region::contains now takes |size| (negative sizes failed). Zone 230: 18 ids 326..344 except 334;
  m6eb (class 0, param 335) just outside door _6e1.
- FUN_10014390 each frame: the player's position -> FUN_10181540 -> FUN_10178a20(zr, 1, id): ignored while loading
  (+0x44) or for the loaded id (+0x17c, -1 none); 0 unloads (FUN_10178ac0) and sends 0x0F2(1, 0); another id loads
  only if some m record (any class) names it (FUN_101779b0). No hysteresis: an interior stays until another trigger,
  a param-0 trigger, s2c 0x05B / 0x065 mode 7 about us (FUN_1009ee60) or the zone unloading.
- FUN_101787c0 (async): unload the old, read file_id(id) (zone mapping), run its chunks into zone slot 1, then
  0x0F2(1, id), +0x17c = id, door state, FUN_1017a630, areas, +0x50 = area 'ev10'. FUN_10178900(id, from_event) is the
  synchronous form: event op 0x75 sub 0 (no packet) and zone-in with 0x00A SubMapNumber (+0x60, when nonzero and not
  MapNumber +0x42; sends 0x0F2(1, id)). Op 0x75 sub 2 sends 0x0F2(2, val); FUN_10178780 is the busy check.
- c2s 0x0F2 (FUN_100fc680): u16 State @4, u16 SubMapNumber @6. LSB stores it as loc.boundary and returns it in 0x00A.
- Placements: MZB record +0x50 = the sub-area it stands in for (house_05_in -> 335, a bare stand-in room). Render
  type (FUN_1017a630): 1 = hidden when link == +0x17c. Unloading does not run FUN_1017a630, so stand-ins stay hidden
  until the next load (copied).
- Collision: the sub-area MZB's collision joins the zone grid (FUN_10167be0, cell entries flagged 0x1000, removed by
  FUN_101679a0); objects with +0xbc == +0x17c are skipped by the walks (FUN_10182700). Object light refs remap into the
  zone table (FUN_1017a5e0).
- Interior DATs (e.g. 435) hold MZB + collision, MMBs, textures, schedulers, 'effe' generators and an 'ev10'
  environment; no RID; placements already in the zone's world space.
- Ours: client/subarea.rs (state, background load), Collision::merged, ZoneRenderer::set_sub / clear_sub (own
  buffers, texture slots after the zone's, stand-in instances zeroed on the GPU), Effects::load_sub_area
  (Owner::SubArea; its auto-start generators start as a zone's *(inf)*), area lights take the sub-area's
  environments. zone-shot --sub. Checked live: Lnxcsfix (GM 5 for !pos) in m6eb loads 335, 24 generators start, the
  floor and room inside are the interior's.
- Not done: scenery lighting per area. FUN_10183da0 lights each instance by its area object (inst+0xe0, from MZB
  +0x4c: none = the zone's lights, else that area's lights, ambient and fog) and pieces with word +0x22 by 'ev10'
  while +0x50 is set; ours lights all scenery with the zone's. Door collision during a load (FUN_10176dd0) not copied.

## Scenery and actors lit by their area's environment (2026-10-22)

- FUN_10183da0 (scenery draw), per instance: when the model's word piece+0x26 is 0 or no 'ev10' area is set
  (zr+0x50), the instance's area object inst+0xe0 decides: none = the zone's lights (+0x39180), ambient (state 0x8b),
  fog colour / start / end (0x22 / 0x24 / 0x25); else that area's: FUN_10188ca0 lights, FUN_10188e00 ambient,
  FUN_10189120 fog colour and range (all with group 0, the bg keys). Models with the word set while 'ev10' is set
  use 'ev10''s lights, ambient and fog colour but the zone's fog range.
- inst+0xe0 = FUN_101889c0(inst+0xdc), the area object named by the placement's 4cc at MZB record +0x4c
  (FUN_10186cb0); area objects come from the zone's (and a sub-area's) area folders (FUN_10186c60).
- The word: MMB model header u32 +0x10 (FUN_10170150 region, asm 101701d4..10170216): low 28 bits the vertex count,
  bit 31 -> +0x20 (D3DRS_ALPHABLENDENABLE 0x1b in the draw), bit 30 -> +0x22, bit 29 -> +0x24 (compared with the
  texture to pick the cull mode 0x16: set = none), bit 28 -> +0x26 (the 'ev10' flag). Ours keeps the high half as
  Model.blending, so the flag is blending & 0x1000.
- Actors: the actor update (100a5xxx) builds its light with FUN_1018b9a0(lights, mode, vtable+0x188 area) and the
  draw (FUN_100cb...) its ambient / fog with FUN_1018b9e0 / FUN_1018ba20 and the same area: the area the actor
  stands in (its floor's collision object +0xb0). FUN_1018b9xx swap `this` to FUN_101889c0(area) when it is nonzero.
- Areas in use (zone-info prints them): 230 ev01 x182, ev02 x17 (stand-ins); 231 ev01, ev02, ev03 x199, ent4; 232
  ev01, ev02; interiors ev10.
- Ours: Placement.area, Instance.area (slot), GpuVertex.flags bit 0, an area table (render AREAS = 64, AreaGpu: bg
  sun / colour / ambient / fog, actor sun / colour / ambient) written per frame from ZoneWeather.areas (the
  sub-area's first *(inf: lookup order)*), Uniforms.area_info.x = the 'ev10' slot while a sub-area is shown;
  ActorGpu.area from Ground::area, carried in pose header vec4 5 (POSE_HEAD 6). An area with no environment is lit as
  the zone *(inf: FUN_101889c0 finding nothing)*. zone-shot fills the table at --hour; FFXI_NO_AREAS=1 skips it.
- Seen: the 335 interior is dim and warm instead of sunlit; ev01 archways in 230 darker than the open street.
- Open: bit 31 is alpha *blending* in retail; ours alpha-tests those models (the reference viewer's rule).

## Scenery level of detail and the MZB id (2026-10-22)

From the draw-state spec (scratchpad drawstate_spec/SPEC.md). Correction to "Scenery and actors lit by their area's
environment": FUN_10183da0 draws door groups only (its one caller is FUN_1017ade0); the static scenery draw is
FUN_1017c9c0 (from FUN_1017b510 and the MZB tree walk FUN_1017c8b0). FUN_1017c9c0 lights by the instance's area
(inst+0xe0) the same way; the 'ev10' bit-28 path is door groups only, and only door meshes carry bit 28.
- Slots, FUN_1017afe0: a placement name ending in h / m / l (last byte > 0x20, index > 0) looks for siblings by
  exact 16-byte name: high = name+h, else name+m, else itself; medium = name+m, else itself; low = name+l, else name+m,
  else itself (inst+0x18 / +0x14 / +0x10).
- Pick, FUN_1017c9c0: d^2 = |camera - placement translate|^2; d^2 <= r+0x38 ^2 high, <= max(r+0x38, r+0x3c)^2
  medium, else low. No setting scales it. Door groups always take high. Typical (10, 100) in cities, (10..70, 100)
  in La Theine, where every terrain tile and tree has _h / _m / _l meshes.
- MZB record +0x34 is a group id: '_' doors and '@' platforms form groups (FUN_1017a950); placements with any other
  nonzero id are not drawn by the scenery pass (Southern San d'Oria's eml0..emlc with ids ent0..entd).
- Ours: Placement.id / lod / lod_names / drawn, Instance.band (near^2, far^2; far 0 = always); each distinct LOD mesh
  gets the placement's instance with its band and vs_main collapses instances outside it.
- Still to do from the spec: alpha blending for bit-31 models, the 0x60
  alpha cutoff on '_' placements only, back-face culling (mirrored = scale.x * scale.z < 0), draw distance.

## Scenery blending and the alpha cutoff (2026-10-22)

- FUN_1017c9c0 per model: ALPHABLENDENABLE = MMB header bit 31 (SRCALPHA / INVSRCALPHA from the frame's state block),
  ZWRITEENABLE off and ZBIAS 8 (1 on ATI) for those; ALPHATESTENABLE = inst+0xd6 != 0 (placements named '_' or '#'),
  ALPHAFUNC GREATER, ALPHAREF 0x60, alpha = tex.a x vertex.a x 4 (MODULATE4X). Blended models are drawn inline in
  instance order, unsorted.
- Ours: Draw.mode (bit 0 '_' cut out, bit 1 bit-31 blend), drawn opaque, cut out, blended (a blended sub-pass after
  each slot's opaque draws, close to retail's inline order), blend pipelines without depth writes and a constant
  depth bias of -8 *(inf: the D3D8 ZBIAS equivalent)*; the cutoff is keep-if > 96 / 255 (was < 0.3 discarded, and
  bit-31 models were cut out instead of blended). In 230 bit 31 sits on the ground tiles (mid_*, lef_*, rig_*).
- A dark hollow in La Theine near (-10, 35) looked like a pond without water. It is not a blending or LOD issue; the
  zone's spring effects (f_la/effe/izum: izu1 / izu2 water meshes, colour 0x30, alpha ~0x30) sit elsewhere ((13, 104),
  (-59, 136)). Whether retail shows water in that hollow is not checked (open).

## Scenery back-face culling (2026-10-22)

- FUN_1017c9c0: D3DRS_CULLMODE CCW for instances with inst+0xd4 = 0, CW for mirrored ones (inst+0xd4 set when the
  placement's scale.x * scale.z < 0); models with MMB header bit 29 draw with CULL_NONE (record +0x24 compared with the
  cached state; the earlier "vs the texture +0x40 / +0x44" reading was a decompiler artefact).
- Ours: front faces clockwise (as the character pipeline), each mesh's instances split into a normal and a mirrored
  range (Draw.instances / mirrored), cull back / front / none by Draw.cull (bit 29 clear); scenery pipelines are a 4 x 3
  table (opaque, cut out, blend, blend + cut out) x (none, back, front). 230 has 136 mirrored placements (e.g. the
  left leaf of every double door); the 335 interior's upper wall ornaments, hidden behind a back face before, show.

## Weather changes blend the zone lighting (2026-10-23)

- s2c 0x057 (GP_SERV_COMMAND_WEATHER: StartTime @4, WeatherNumber @8, WeatherOffsetTime @0x0a Vana minutes; LSB
  zone.cpp 785 sends 4..28 at random, about 10..67 s) crossfades the weather objects in retail (FUN_101804d0 /
  FUN_10183780; the effect generators already blended by it). Ours switched the zone lighting (fog, sun, ambient,
  area lights) in one frame, so fog vanished at once about a minute after login when the server's change came.
  Now the environment of the old weather blends into the new one over the change's time (Env::lerp; the linear
  weight is confirmed and the objects chain, section "Time-of-day lighting"; StartTime not used: the blend starts on
  arrival). Live, East Ronfaure by the gate: !setweather
  3 (mist) then 1: still foggy 1 s after, partly clear at 15 s, clear with a blue sky after the 31 s.

## Time-of-day lighting: the eased sun / moon light, retail's key blend, the weather chain (2026-10-25)

The user saw the lighting change abruptly at dawn and dusk. Retail eases only the directional light; everything else
interpolates between the hour keys in both clients.
- Hour keys, FUN_1018a340 [2019 FUN_10183320], every frame: previous key FUN_10189e30 = the latest at or before now,
  the first in file order on equal times (Qufim Island `ligt` has two 1200 keys: the second is never used); next key
  FUN_1018a0f0 = the earliest strictly after now, else the day's first. t linear in clock units. FUN_10189490: bytes
  prev + ftol((next - prev) t) (chopped; ours rounded, which moved byte thresholds such as the sky dome by up to 18
  minutes), floats linear; with flags bit 0 the signed light directions (bg @0x30, actor @0x10) turn along the great
  circle (FUN_10033360 axis prev x next, angle acos(prev . next) t; FUN_10032fe0 / FUN_10028200), x 127, chopped
  *(inf: the sense toward next)*. Ours lerped them as unsigned bytes, so a component changing sign flipped the
  light about 180 degrees in a frame (Tavnazian Safehold 02:14 / 05:16, Castle Zvahl Keep [S] mist 09:02, the ev01
  areas of several [S] zones, Hall of the Gods 15:56).
- The light, FUN_10187720 [2019 FUN_10180700], once a frame in game (mode 0x60): a = T / 5184000 x 6.283 (stored
  constants 6.283 / 3.1415, so the switch falls at 05:59:59.4 and 18:00:00.6); moon (sin a, cos a, 0), sun at
  a + 3.1415 wrapped; the target is the sun while sun.y >= 0, else the moon, with the background or actor group's
  colour. Each frame dir = normalize(dir + 0.1 (target - dir)); |dot(target - old, new)| >= 0.5 -> colour x 0.7, else
  colour += 0.1 (target - colour). The first frame after a zone load (FUN_10187030 clears E+0x148) copies the
  targets; outside the game it always copies. Each environment object (the zone, every area) has its state;
  flags-bit-0 environments keep their data direction. FUN_10188ca0: diffuse = eased colour x the env's light scale
  (not eased). Result at stock 30 fps: dusk fades in about 0.5 s (x 0.7 a frame), dawn stays dark about 2 s while the
  direction swings over the zenith, then fades in by +3.5 s. Ours switched direction and colour in one frame: 1,328
  of 1,472 zone switches (zones 0..299) jumped by more than 0.25.
- The weather crossfade (FUN_101874f0, FUN_1018a7a0, thunk_FUN_1018ade0): a new object only for a new weather
  number (a repeat does nothing; ours restarted or cut the blend); 0 minutes deletes the chain; each object blends its
  child chain's output into its env by (total - left) / total (the linear weight MODLOG had inferred), and a
  finished one drops the chain before it, so a change mid-blend starts from the mixed state.
- The clock DAT_1065cb18 (1/60 Vana seconds, rebuilt each frame by FUN_1018c2b0; its seconds field only reaches :39,
  invisible in the lighting); ours is continuous.
- Ours: dat/weather.rs sun_moon, EasedLight, LightEase, Lighting::from_env_eased, Env::lerp (chop, turn_dir),
  ZoneWeather::at (ties, next key); client: World::light_ease / area_ease (by sub-area or zone, 4cc) stepped once a
  2-tick retail frame (light_acc) and reset at zone, area and sub-area loads; World::weather_chain. Debug log target
  `light` (bg direction and colour per step). Tests eased_light_steps, sun_moon_switch, dawn_dusk_ease,
  env_lerp_retail, duplicate_keys.
- Not traced: the light yaw world+0x1cc (a scheduler op at 0x100580a4), DAT_1047bf18's override of @0x50 / @0x54 /
  @0x5c / @0x5d, the eased light positions' consumers, the D3D light's ambient DAT_1065ca34.

From the research notes:
- Per frame FUN_101874a0 walks the env objects (E+4: the zone object DAT_1065cb04, then its areas; FUN_101889c0 finds
  an area's by the 4cc at E+8): FUN_10187600 (no weather object E+0x10 and flags bit 0 clear: the light is a plain
  copy of the sun, no ease; else FUN_10187720(E, DAT_1065cb18)), the weather chain (thunk_FUN_1018ade0 ->
  FUN_1018a340), then FUN_101880c0: E+0x18 = the payload (default DAT_1065ca58), fog to the device, floats @0x50 /
  @0x54, and FUN_10188190 unpacks the colours as floats / 255: E+0x64 / +0x74 / +0x84 / +0x94 actor sun / moon /
  ambient / fog, E+0xe4 / +0xf4 / +0x104 / +0x114 the background's; with flags bit 0 E+0xa4 / +0x24 = the signed
  directions, E+0x74 / +0xf4 = the constants DAT_103779a4 / DAT_103779b4 and E+0x14c.. are set directly. So the ease
  reads last frame's colours (one frame of lag; ours does not copy it).
- Eased state per env object: E+0x148 init, bg E+0x14c dir / +0x15c pos / +0x16c colour, actor E+0x17c / +0x18c /
  +0x19c. Positions: moon_pos = eye - moon x 900 (E+0xd4 / +0x54), sun_pos = eye - sun x 1000 (E+0xb4 / +0x34), eased
  0.1 a frame; no consumer traced. Constants: 6.283 at 0x10329d2c, 3.1415 at 0x10329d30, 0.5 at 0x10329a08; a
  zero-length normalize multiplies by 1e7; the turn test uses the unscaled delta against the new direction (asm
  0x10187f15).
- The light yaw world+0x1cc (i16 degrees x 0.0174528) turns both sun and moon when non-zero (FUN_10027b80, axis not
  traced); written by a scheduler op (u16 @8) at 0x100580a4; the zone-load reset (0x1018b62a) sets world+0x1c8 = -1
  and world+0x1cc = 0. Ours ignores it.
- DAT_1047bf18: while set, FUN_10189980 takes @0x50 / @0x54 / @0x5c / @0x5d from DAT_1065ca54 / ca50 / ca4c / ca48
  instead of the lerp; written by scheduler-op code around 0x10059273 / 0x100604d7 (not traced).
- D3D: FUN_10188ca0 builds a directional light (type 3), Diffuse = the eased colour x FUN_10186fd0 (env +0x44) for the
  background, E+0x19c x FUN_10186f60 (env +0x24) for actors; Ambient = DAT_1065ca34 (source not traced). The
  render-state ambient FUN_10188e00 = E+0x104 / E+0x84, not eased; fog and sky are not eased either.
- The clock in game (FUN_1018c2b0): s = local seconds + the server offset DAT_104e0af8; hour = (s % 3456) / 144, e =
  ms + (s % 144) x 1000, minute = e / 2400, second = ftol((e % 2400) / 60) (0..39), sixtieth 0; hour unit 216000, day
  5184000. Out of game FUN_1018c270 advances it by the frame time.
- Keys: refreshed when now passes next (or a pointer is null); with no key at or before now the last chunk in file
  order (only `thd1` in zones 58 / 59 lacks a 0000 key); t in integer clock units (FILD / FIDIV), 0 for a zero span.
  Only 2 of 988 area x weather envs have flags bit 0 clear.
- Inferred: the slerp's sense (toward next) and FUN_10313820 = acos, from use; mode 0x60 = in game; the step rate of
  30 fps (a retail client at 60 fps would ease twice as fast).

## Collision grids past 512 cells, and the grid scale (2026-10-25)

- Outer Horutoto Ruins (194) had no collision at all: the user walked straight off its walls into the air. Its grid is
  600 x 600 cells, and a cell list's head holds x and y in 9 bits each, so row 512 read back as 0 and our check that
  every list names its cell threw the whole grid away. Retail never checks the heads.
- The grid's size is byte 0x0c x byte 0x0e / 4 by byte 0x0d x byte 0x0f / 4: the zone spans byte 0x0c x byte 0x0e
  units in 4-unit cells. Bytes 0x0e / 0x0f are 40 in most zones (so byte x 10, as we had) and 20 in Horlais Peak (139)
  and Yughott Grotto (142): there the 325 / 500-wide grids end exactly at the MZB's end and every head agrees, while the
  old width made every head disagree (both zones loaded no collision).
- Zones 61, 184 and 246 have lists past x 511 whose head names the next row's cell; a grid is now refused only when
  most heads disagree (a wrong width). Every zone with a collision table loads (the test all_zones_collide); the ships
  and sea routes (1, 3, 46, 47, 58..60, 220..228) have none, as before.

## Zone lines: the per-frame segment test (2026-10-27)

- User report: the Mog House entrance in Ru'Lude Gardens did nothing. The zone has one Mog House line, `zmrmzmrn`
  at (48.99, 17.19, -79.99), 12 x 10 x 10, under the floor of the lift beside the Elevator Button (LSB event 75,
  zone event 0x4b: "Enter the residential area?", then the player walks onto the lift and the script lowers its
  body 0.05 a tick from y 10 to 15 while thread npc02b lowers the lift; fade `fdo2`, op 0x47 sends the spot, end).
  LSB ignores that 0x05C (onEventUpdate does not return 1: a mode 2 reply, the old place).
- FUN_1008b100 (from the per-frame actor pass, 0x10096969) runs every frame with our actor in (+0x120 bit 9), not
  zoning (DAT_10487e48) and no request pending (DAT_1048098e == 0); it does not look at events or input.
  FUN_10181510 -> FUN_10175910(actor +4, model +0x34): each 'z' / 'Z' rect with a second name dword (8-character
  names) maps both points into its unit box; a hit is either point inside or the segment crossing one of its faces
  (FUN_101768a0 over the 6 planes at 0x10376bc0). A hit: FUN_100a6070(0), DAT_10482f1e = 1 (the zone-line fade-out,
  60 ticks in FUN_1008abe0), DAT_1048098e = 1. FUN_1008abe0 sends 0x05E once the fade is done and the zone-in state
  (DAT_104807f0 byte 3) is 0, then DAT_1048098e = 2; FUN_1009ee60 mode 5 about us (a reset) clears it.
- So the event's draw override (the model) sinking into the box while the actor's place stays at the button is
  what zones you in retail. Ours tested only our place, and only while a move key was held.
- Ours: every frame (in the scene, not dead, nothing pending), Region::touches(our place, event::own_pose or our
  place); a hit during an event waits for its end (LSB blocks 0x05E in an event), then 0x05E as before. The 5 s
  resend and the 8 s give-up stay *(not retail: retail sends once and re-arms only on a mode 5 reset)*. Test
  dat::zone::tests::zone_line_segments. Live (Lnxcsfix, 2026-10-27): Elevator Button, Yes, the ride; at the event's
  end `zone line zmrmzmrn`, then the Jeuno Mog House (zone 243 at 0, 0, 0, music 126).

## Scenery culled on the GPU (ours, 2026-10-27)

- Before: every zone draw (one per MMB model, all of its mesh's placements instanced) went in every frame, wherever the
  camera looked; placements outside their LOD band were collapsed in vs_main after their vertices ran. Retail culls on
  the CPU with the MZB's tree (FUN_1017c8b0; the tree below).
- render/cull.rs, zone.wgsl cs_cull_vis / cs_cull_compact: per instance its mesh's box (model space, over every model
  drawn) and the draws' runs (a mesh's normal, mirrored or both placements: instance range, where the visible copies
  go, the draws' indirect argument slots). Each frame, from the uniforms render() writes: pass 1 marks each instance
  (the LOD band as vs_main tests it to the origin, then the box through the model, door part and voyage matrices
  against the six frustum planes, clip z 0..w); pass 2, a workgroup a run, copies the visible instances in order
  (an inclusive scan of 64 flags at a time) into a second instance buffer and writes the run's draws'
  DrawIndexedIndirect arguments. The zone's draws then go in as draw_indexed_indirect from that buffer.
- Empty indirect draws cost the GPU about as much as full ones (its command processor fetches each draw's arguments),
  so the CPU also leaves out the runs that cannot show: each run's world box over its placements' geometry and the
  box over their origins with the union of their bands, built at load; a run goes in when its box (2 % + 0.5 larger)
  meets the frustum and its origins can be within its bands. Runs with door parts or a voyage's world always go in.
- Needs INDIRECT_FIRST_INSTANCE (requested when the adapter has it); without it, or with FFXI_NO_CULL, the draws go
  in as before. A sub-area's scenery is culled the same way with its buffers (2026-10-28; San d'Oria's 335
  pixel-identical to unculled, inside and out). Mog House furniture draws as before: a few dozen pieces that layout
  mode moves, whose run boxes would go stale.
- Checked: six views in zones 126, 230 and 102 pixel-identical to the unculled render; the GPU time of render()
  (FFXI_BENCH=N on the offscreen tools, now timed by GPU timestamps too) 0.83 -> 0.32 ms looking along the ground in
  Qufim Island, 1.51 -> 0.81 ms in a Southern San d'Oria street, 0.80 -> 0.49 ms in La Theine, unchanged top-down
  (everything in view).

From the research notes:
- Names: scene S = DAT_10631f24 (this of FUN_1017b510), env E = DAT_1065cb04 (0x1dc bytes, ctor FUN_1018b170), camera
  C = DAT_104568fc. An instance (a placement at run time) is 0x16c bytes, an array per scene slot at slot +0x28 (slots
  at S+0x60 + 0x78 k, k = 0, 1).
- FUN_1017b510 each frame: view V -> S+0x38d9c, render projection C+0x154 -> S+0x38ddc; D (FUN_1018b8f0(E, 0)) ->
  S+0x39420, D^2 -> S+0x39424, K (FUN_101892b0(E, 0)) -> S+0x39428; cull projection Pc = FUN_10182490(S+0x38e5c, w, h,
  focal, 0.2, D), M = V x Pc -> S+0x38fdc (a voyage slot: (Vvoy x V) x Pc -> S+0x38edc, Vvoy = S+0x38e1c); the eye
  C+0x50 -> +0x44 -> S+0x390f0. Then per slot: the candidates (a camera list, else the tree, else every instance),
  each tested and drawn, the slot's deferred list, then the door groups (FUN_1017ade0 -> FUN_10183da0).
- MZB header (FUN_10179430; offsets from the MZB start): 0x03 version (0x1b in every current zone), 0x04 record count
  (low 24 bits), 0x08 collision table, 0x10 tree root (version >= 0x15; 0 = no tree; below 0x15 the camera-list
  count), 0x14 camera-list pool (below 0x15 the first list), 0x18 light list (version > 0x11). File order in 230:
  header, records (0x64 each), the list pool at 0x20 + 0x64 x count, tree nodes, leaf index lists, lights, collision.
- Tree node, 0x80 bytes (walk FUN_1017c8b0, relocation FUN_1017c820): +0x00..+0x5f 8 world corners (f32 x, y, z;
  axis-aligned boxes in practice); +0x60 the offset of u32 idx[count] (0-based record indices; nonzero = a leaf, its
  children ignored); +0x64 count; +0x68..+0x77 4 child offsets (0 none, filled from the first); +0x78..+0x7f zero. On
  230, 193 and 102 every leaf is at depth 6 and every placement in exactly one leaf; an interior box is the union of
  its children's, a leaf's the union of its placements' world boxes from the record's named MMB (not the _h sibling)
  *(inferred: a quadtree over x / z built offline)*. 230: 990 nodes / 549 leaves; 102: 2331 / 1547; 193: 545 / 199.
- The walk starts at the root's 4 children (the root box is never tested); a culled node skips its subtree; no
  distance test on nodes and no fully-inside shortcut. A leaf's instances with state > 1 go to FUN_1017c9c0 (render
  mode S+0x3949c == 2: FUN_1017de20, the same tests) or to the deferred list. Child boxes lie inside their parents'
  and the test is per plane, so the tree drops only what the per-instance tests drop: the GPU pass stands in for it.
- Records carry no bounds: the instance box (inst +0xf4..+0x153, 8 world corners) is built at load (FUN_1017a710) from
  the high LOD model's (inst +0x18) MMB box (payload +0x24..+0x3b: x0, x1, y0, y1, z0, z1) through the instance matrix
  (inst +0x40). No model: no box, nothing drawn. Ours boxes each LOD mesh itself (a tiny difference).
- Record fields culling reads: +0x10 translate -> inst +0x1c (the distance origin); +0x34 group id -> +0xc0 (nonzero:
  state 0, not drawn by this pass; '_' / '@' groups go as door groups); +0x38 / +0x3c -> +0xc8 = r38^2, +0xcc =
  max(r38, r3c)^2 (the LOD bands); +0x40 -> +0xd0 = r40^2 (the own distance, used when +0x46 bit 0 -> inst +0xb);
  +0x46 bit 2 -> inst +0xf (drawn deferred, after the slot's other placements: list S+0x37540, 12-byte entries, at
  most 0x200, extras dropped; its counter S+0x38d40 is zeroed once a frame, not per slot, so slot 1 redraws slot 0's
  deferred entries, as read; one record in Whitegate has the bit; not modelled); +0x50 == the loaded sub-area S+0x17c
  -> state 1 (hidden). State inst +8 (FUN_1017a630): only state > 1 draws.
- Frustum test FUN_10181bb0(M, 8 points): clip = (p, 1) x M, a = |w|; outcode bits 1 x > a, 2 x < -a, 4 y > a, 8 y <
  -a, 0x10 z > a, 0x20 z < -a; culled when the AND of the 8 outcodes is nonzero (corners behind the eye always set
  0x20). Our box-against-planes test gives the same answer for boxes in front.
- Cull projection FUN_10182490(out, w, h, s, n, f): Pc = diag(1, 1, -1, 1) x
  [[2s/w,0,0,0],[0,2s/h,0,0],[0,0,(n+f)/(f-n),1],[0,0,-2nf/(f-n),0]] (the scene is right-handed). n = 0.2 (render near
  0.1); f = D; s = focal C+0x2f4 (350, zoom 242..900); w = 512 / C+0x2f0 (C+0x2f0 = h / (0.75 w) of the aspect entry:
  1.0 at 4:3, 0.75 at 16:9); h = u16 C+0x1a, set once at scene init (FUN_10178f90), the 3D target height (default 512)
  *(inferred: the background resolution's Y)*. It holds the render frustum whenever h >= 384, so it removes nothing on
  screen but by its near (0.2) and far (D) planes.

## Draw distance: retail's, and the Draw Distance setting (2026-10-28)

- Retail (FUN_1017c9c0, FUN_101892b0, FUN_1018b8f0, FUN_10189120; more below):
  - D = max(K x env@0x58, 43) (map 0xc1: @0x58 itself; 100 before an env is up).
  - K = X, halved when @0x58 > 500 and the Clipping flag F is 0.5 (map 0x32: K >= 0.7).
  - X = (config 0x3e + 25) x 0.02, F = 0.5 below X 0.99. At the default Clipping (25), K = 1 and D = @0x58
    (302 in Qufim Island, La Theine and San d'Oria).
  - A placement draws when its origin is within D, or within its distance (record +0x40, used when +0x46 bit 0)
    times sqrt K. A door group's must be within both.
  - The cull frustum's far plane is at view depth D. Fog start and end are scaled by K.
  - Emitters without their range (op 0x0a) show within D. Actors whose skeleton box's farthest corner is deeper
    than D are neither drawn nor targetable.
  - Data (La Theine): grass `_kusa_*` 50, trees 80..170, hit walls 1; the mountains (`pl_moa*`) carry 1000 without
    the flag, so retail drops them past 302.
- Ours: dat/zone.rs Placement::own_dist; dat/weather.rs clipping(), Lighting::draw_dist and the fog x K.
  - render/cull.rs: each instance's rule rides in its bounds' fourth words; area_info.zw = D, K.
  - render/zone.wgsl cs_cull_vis: the distance test before the LOD band, and the depth plane.
  - RunBox::maybe_visible: skips runs whose nearest origin is past their largest reach.
  - client: the actors' far_out set; the effects' Frame::draw_distance.
- Settings > Screen > Draw Distance (not retail; config `draw_distance`, percent of retail's, 0 = no limit):
  - Retail, 1.5x, 2x, 3x, Unlimited; default Unlimited, the look before this change.
  - Retail's limit is a 2002-hardware one (CLAUDE.md: such limits become settings).
  - A scale s multiplies D by s and K by s squared (the own distances by s). The fog stays retail's.
- Checked offscreen (zone-shot applies the Retail distance; FFXI_NO_CLIP turns it off):
  - La Theine from above: GPU 0.876 -> 0.061 ms; the far mountains gone past 302.
  - La Theine along the ground: 0.430 -> 0.348 ms; grass within 50, trees within their distances.
  - Qufim: about 1000 pixels differ; San d'Oria: none.
  - Live in Qufim at Retail: scenery, actors and plates draw.

From the research notes:
- Per placement (FUN_1017c9c0), in order: the origin inst +0x1c (a voyage's through Vvoy), d^2 = |origin - eye|^2;
  inst +0xb clear: drawn when d^2 <= D^2, set: when d^2 <= K x inst +0xd0 (K not squared, so the own distance scales
  by sqrt K; `<=` at asm 0x1017cab4); the frustum (FUN_10181bb0 with M or Mv on inst +0xf4); the LOD: d^2 > +0xcc low
  (+0x10), > +0xc8 medium (+0x14), else high (+0x18), a null model skipped; then only state setup (no per-piece
  bounds, no alpha or fog skip). S+0x39448 counts the drawn placements.
- Door groups (FUN_10183da0): origin distance against min(D^2, K x inst +0xd0) when inst +0xb, else D^2; the frustum
  with M; always the high model. Other users of D: effects without their range (FUN_100496f0 at 0x10049851) and
  door actor visibility (FUN_100ac5a0 at 0x100ac649).
- D's source: the 0x2f environment's f32 @0x58, lerped between hour keys like every field (FUN_10189980); E+0x18 the
  work struct, E+0x1c = work + 0x4c (FUN_101880c0), read by FUN_10187020 (E+0x1c -> +0xc = work @0x58). Units: yalms.
  The FUN_101848d0 of the zone weather entry is an old-build address.
- K = FUN_101892b0(E, p) (p 0 scenery and fog, 1 actors): 1.0 while the env allocation is not live (heap header E-0x1c
  != 1); else r = 1.0, halved when an env is loaded, @0x58 > 500 and F != 1.0, then r x= X; E+0x1d4 > 0 -> max(r,
  E+0x1d4), < 0 -> min(r, -E+0x1d4). D = FUN_1018b8f0(E, p): raw = @0x58 (100 without an env); E+0x1d0 > 0 -> max(K x
  raw, E+0x1d0), else raw (K ignored). E+0x1d0 = 43 and E+0x1d4 = 0 at construction; map 0xc1 sets E+0x1d0 = 0, map
  0x32 E+0x1d4 = 0.7 (FUN_1018b3a0).
- Config 0x3e (apply 0x101aa650 case 0x3e): X -> DAT_10456ab8 and DAT_10456aa8 (scenery and actors, always equal), F
  -> DAT_10456a5c / DAT_10456a6c.
- D is not in the render projection (near 0.1, far C+0x2e0 = 65535, FUN_10015490). Fog (FUN_10189120): FOGEND = fog
  end x K, FOGSTART = fog start x K (start + 1 when end <= start); fog end can pass D (230: up to 450 against 302).
- @0x58 by zone (current DATs): 193 120; 26 130; 149, 191 203; 100, 104 252.5; 102, 115, 126, 230, 231, 241 302; 288
  361; 50 600; 245 1000 (500 on one key). Mostly constant per zone; a few weather keys differ.

## Camera lists (retail's visible sets) in the GPU culling (2026-10-28)

- Retail:
  - MZB +0x14 (version >= 0x15): u32 n, then n lists of { u32 count; u32 placement[count] }.
  - Each collision object's +0xa8 is the MZB offset of one list (0 none). Checked on 230, 100, 193 and 231: every
    nonzero +0xa8 lands on a list start. No file cell list carries flag 0x800 or 0x2000, and none is chained.
  - FUN_10179390 (before the draw) takes coll+0x1807c, set by FUN_101813f0's probe from the camera eye.
    - The first segment runs 0.51 above the eye to 100 below it. If nothing is hit, a second runs 0.51 below the eye
      to 15 above it.
    - FUN_1016a2d0 walks the cells within 1 of the start's. It checks each object's y range against the segment's,
      and skips objects whose +0xbc is the loaded sub-area.
    - The list is the nearest hit's +0xa8, among hits from cell lists without 0x800 (0x800 hits only set the
      surface).
  - FUN_1017b510: while a list is in force, slot 0 draws only its placements, each still distance / frustum / LOD
    tested. Door groups are drawn apart, and the sub-area slot gets no list.
  - Interiors (335, 326) carry no lists. Zones without lists (La Theine, Bastok Markets at the views tried) draw as
    before.
- Ours:
  - zone::camera_lists (ZoneScene::camera_lists, the last MZB's, as collision) and collision::Object::vis. A merged
    sub-area's objects get vis 0 *(inf: retail would hand slot 0 a list from the sub-area's pool; no interior has
    one)*.
  - Ground::camera_list(eye): the same vertical segments as covered(). *(inf: our door boxes name no list)*
  - ZoneRenderer::set_camera_list: a per-instance mask from each instance's record (door parts always pass).
  - Cull::set_mask, a storage buffer: word 0 is the flag, then a bit per instance; cs_cull_vis tests it first. The
    CPU skips runs with no listed instance.
- Only at Settings' Draw Distance = Retail: the lists leave out what peeks over walls, as retail does; at the
  larger distances they would cut the scenery that setting is for.
- Checked offscreen at Retail (zone-shot applies the list under its eye; FFXI_NO_LISTS to compare):
  - Southern San d'Oria gate: GPU 0.96 -> 0.23 ms, 7442 pixels differ (the battlements beyond the inner wall).
  - Street: 0.71 -> 0.41 ms, 1146 pixels (rooftops over the wall). Square: 0.83 -> 0.49 ms, identical.
  - Windurst Waters: 0.31 -> 0.27 ms, 1349 pixels.

From the research notes:
- Below MZB version 0x15 the header's 0x10 is the list count and 0x14 the first list (no pool count). FUN_1017af30
  turns list indices into instance pointers; FUN_10167f50 relocates each collision object's +0xa8. The object count
  equals the record count in every zone checked.
- The probe runs every frame before the draw (FUN_101813f0, then FUN_10179390, from the game update at 0x10013cbb /
  0x100144d9); constants 0x10336788 = 0.51, 0x1033678c = 15. FUN_1016a2d0 resets coll+0x1807c first, skips cell lists
  with head flag 0x2000, and needs the object's y range (+0xb4 / +0xb8) and sub-area (+0xbc) checks. The result goes
  coll+0x1807c -> S+0x3912c; a slot uses it only when it has lists (slot +0x34), with no tree walk, and the list is
  cleared for the second slot.
- Data: 230 44 lists (179 of 1675 placements on average; 666 objects name one); 100 65 (1010 of 8177); 193 32 (24 of
  220); none in 102, 26, 256. A list can leave out placements that are in the frustum and in range *(inferred: an
  offline visible set per floor region)*.

## Lamp Lights: real point lights in place of baked lamplight; soft glows (ours, 2026-10-29)

- Not retail (the parked plans B and C of "Effect fixes from the San d'Oria gate lamps"; the user asked for them
  2026-10-29). Settings > Effects > Lamp Lights: Baked (retail) / Real, default Real (config `lamp_lights`).
- Lamps (client/lamps.rs, Effects::lamp_scan, every second):
  - lamps are the zone's live glow meshes whose group textures start "light" ('ltla', "light   lanp");
  - glows within 1.5 yalms merge into one lamp;
  - a lamp within 4 yalms of a kind-0x47 data light is lit already (San d'Oria's gl01..gl04 by glr / gll);
  - each other lamp takes the nearest data light as its template;
  - its light stands 0.7 yalm out from the nearest wall within 2 yalms (Ground::raycast in 8 level directions), else
    at the glow.
  - Positions come from the elements' readback (back.world); slots are the free ones after the zone's light keys, up
    to 254 (an actor's 8-bit light index).
- The shells: untextured MMB meshes in a glow generator's folder (gin1 'san_') are hidden (element `hidden`: updated,
  not drawn).
- The light table (render/effects.rs lamp pass, after the effects update): each lamp slot takes its template's range,
  colour and intensity at the lamp's position, so dusk, dawn and switching off follow the data.
- Scenery: ZoneRenderer::set_lamps puts lamp slots into the free light slots of every zone instance whose bounding
  sphere is within 16 of the lamp, nearest first. Only the light words are written, after a streamed zone is up, and
  a stand-in coming back keeps them. Actors: lamps::offer fills the floor's free light slots within 16 yalms
  (actor_lamp picks the strongest, as for data lights).
- Soft glows: the effects draw copies the scene depth (depth targets now have COPY_SRC) before its passes, when a
  flag-27 element (glows and light volumes, sort key + 400) draws. It is bound at group 0 binding 7. Such an element's
  alpha is multiplied by sat(scene depth - its depth) in yalms; the scene depth is linearised with the draw's near
  and far.
  - Tried on the glow sprites too (lk01.., glk1.., texture 'light'): their core sits against the lantern model and
    faded to nothing, so only flag 27.
  - The halo blotches on the tunnel walls are in the wall textures themselves (they show in every variant).
- zone-shot runs the lamps after its effect ticks (one extra update so the slots are filled before the next frame):
  FFXI_NO_LAMPS shows the baked look, FFXI_LAMPS_DARK the shells hidden without lamp lights.
- Seen: zone 101's gate tunnel (offscreen at 2:00 and 19:30) lost the shell's light triangles on walls and ceiling
  beams, and gl05..gl11 light the pillars and floor in pools. Live in East Ronfaure: 11 glows, 13 data lights, 1
  shell, 7 lamp lights on 17 instances.
- Not done: sub-area (interior) instances get no lamp slots; lamps without any data light in their zone get no light.

## Lamp Lights: sub-area instances and zones with no data light (2026-10-29)

- Sub-areas: the lamp slots now go into a loaded interior's instances too (its buffer; SubGeometry keeps their
  light slots and spheres; a sub-area loading after the lamps takes the last ones at once). Survey (zone-shot at 20:00,
  every zone and Southern San d'Oria's / Lower Jeuno's interiors): glow meshes only in zones 32, 48, 50, 53, 70, 71,
  100, 248 (and 101's gate), none in any interior tried, so nothing changes there today.
- A lamp in a zone with no kind-0x47 data light (only Sealion's Den, 32: 37 engine glows) had no template and got no
  light. It now takes its glow's colour (the element's readback colour, 0x80 = 1.0) at range 8 and intensity 20, the
  gate tunnel lights' op 0x49 values *(inf: a stand-in)*; the lamp pass writes it (template 0xffff, the colours after
  the n lamps in its buffer). Offscreen: a small warm pool by the airship's engines, nothing else moved.
- The scan log line now also prints when its counts change (glows, data lights, shells), so zone-shot shows zones
  whose glows are all lit already.

## zone-path: doors open or shut (2026-10-30; tool)

- `zone-path ZONE --from x,y,z --to x,z [--open-doors [--closed "x,z;x,z"]]`: --open-doors skips every door's collision
  box (Ground::open_doors_except) but those whose box centre is within 3 of a --closed point, and lists each door by id
  (its 4cc name, "_440" = 0x3034345f) with its box centre (Ground::door_boxes). So which door a route needs: it
  reaches with all open and fails with that one shut.
- Qulun Dome (148), for the LSB walkthrough: arrival A (337.9, 20.1) reaches the Quadav Crest ??? only through _441;
  the Magicite reaches arrival C (2.9, 60.0) only through _440 (from the Magicite out: its raised floor is not entered
  by this walk's 1.2 step); arrival B is a closed pocket (533 cells) even with every door open.

## Draw Distance Unlimited: a placement's distance still holds (Ru'Aun Gardens) (2026-10-31)

- User report, Ru'Aun Gardens (zone 130): a flat lavender band on a floating island's top edge, and a nasty texture
  flicker in the distance while moving.
- MZB placement records with +0x46 bit 0 carry their draw distance (+0x40, scaled by the Clipping factor K,
  FUN_1017c9c0). Ru'Aun has 1,482 placements of own distance 1: the `id_*` meshes (id_ocen_wl_f_a ..., id_rid_fl_lt1
  ...), drawn by retail only within about a unit, i.e. never. id_rid_fl_* have no texture (blank name: slot 0, white)
  and vertex colour 0xff9090ff (RGB 144, 144, 255): the lavender slabs, 60..70 above the gardens by the islands.
  The others sit on the real walls and floors and fight them for depth: the flicker.
- Ours: Settings' Draw Distance at Unlimited set D = K = 0 (scale 0), and both the GPU cull (cs_cull_vis) and the CPU
  pre-test skipped the whole distance test when D was 0, own distances included. Now D 0 lifts only the zone's
  distance; a placement's distance always holds, with K at Unlimited that of the largest finite step (3x: k x 9),
  so own-distance scenery never shows less at Unlimited than at 3x. Seen in zone-shot with FFXI_NO_CLIP (D 0, as
  Unlimited): the lavender slab over the island before, gone after.
- The walkway's flat pale look is not this: it is the same in both and the stock texture is plain sand, smoothed
  further by the installed upscale packs (mods off shows faint grain).

## Ru'Aun's sub-areas: textures found in the zone; variant stand-ins and the camera lists past Retail (2026-11-01)

- User report: Ru'Aun Gardens and Escha - Ru'Aun still flickered while moving after the own-distance fix (MODLOG
  "Draw Distance Unlimited: a placement's distance still holds"), with three screenshots of Escha - Ru'Aun: flat
  white pillars and arches, and fine straight hatching (vertical on walls receding sideways, diagonal checker on
  others). Corrections to that entry: the walkway's flat white was not "plain sand smoothed by the packs", and the
  flicker was mostly not the `id_*` helpers (see below).
- Escha - Ru'Aun is scene 733 (0x00A map number; file 733 + 0x144f7 = 83924), not zone 289 + 100: zone-shot and
  probes must use the scene number, or they render another zone (file 389).
- Sub-area textures: sub-area 533 (Ru'Aun Gardens) has 46 models and 626 (Escha - Ru'Aun) 29 whose texture names
  (`model   tur_f`, `tur_w2`, `tou_t1` ...) are only in the zone's file. Ours resolved a sub-area's names in its
  file only; unresolved is slot 0, white: the white walkway and pillars. Now ZoneGeometry::build_keyed takes the
  zone's texture names, and set_sub maps those to the zone's slots *(inf: retail's texture lookup is by name over
  everything loaded; not traced)*.
- Variant stand-ins: Escha - Ru'Aun places detailed meshes and simpler stand-ins for them at the same spot with the
  same LOD record and both meshes present, e.g. `bri_gate_a_h` (486 vertices) and `m_bri_gate_a` (96), each also
  mirrored; 1,974 same-spot pairs of different meshes in the scene. FUN_1017afe0 / FUN_1017c9c0 draw any placement
  whose slot mesh exists, so the pick between them is the camera list's (FUN_10179390 / FUN_1017b510): the list at
  the camera holds one or the other. Ours applied camera lists only at Draw Distance Retail (100); at 1.5x .. 3x and
  Unlimited both drew and their coincident faces fought for depth (the hatching; zone-shot at the user's spot showed
  it at Unlimited and not with the list).
- Now the list holds at every setting. Past Retail, an unlisted placement also draws beyond retail's D (the env's,
  ZoneRenderer::retail_reach) unless a variant of it is listed, and of a variant group with none listed only the
  simplest mesh (ZoneScene::variant_groups: same transform, different mesh names, mesh boxes IoU > 0.7, fewest
  vertices). The cull mask carries both sets and the reach (render/cull.rs set_mask, zone.wgsl cull_visible). Zones
  without camera lists are unchanged. Test dat::zone::tests::escha_gate_variants. In both Ru'Aun scenes D is 1000,
  so there Unlimited now draws as Retail.
- zone-shot with FFXI_NO_CLIP now renders as Unlimited does (D 0, K x 9, the list with the reach), not without lists.

## Lit MMB stand-ins: East Sarutabaruta's river (2026-11-01)

- The river layers of zone 116 (f_sa/effe/kaw1/kc**, kct8, tkc8; blend 0x48, texture "effect  kaw1") draw MMB
  stand-ins (`kw01` / `kw02` / `kw03` / `kw05` / `kwt1` / `kwt2`, chunk type 0x2e, vertex colour 0x80) with op-1 flag
  16. FUN_10045950 turns LIGHTING on for flag 16 and the MMB draw FUN_1017c840 sets no render state itself (only
  texture stages, textures, the vertex shader, ZBIAS; FVF 0x152 with normals), so retail lights them like a D3m: at
  night the moon and the ambient tint the added colour blue-violet. Ours lit only variants 0 / 1 (D3m): the river
  added an unlit tan (0x948062). Now vs_mesh lights the MMB variants 2 / 3 too, and MMB stand-ins (+0x179) skip the
  parent step of the light matrix (generator-bits bit 1, set at emission).
- Offscreen, 21:00 from (-86.6, -7, 4.4) towards (-116, -2, 4.4), mods off, river pixels: before (65, 60, 62), now
  (55, 48, 59); the user's retail screenshot (55, 51, 65). This closes the MMB stand-ins left in "Lit D3b / D3m effect elements".
- kaw1 itself (64 x 64, alpha levels 0 / 34 / 68, 763 clear specks) is not taken for dither by soften_alpha (test
  speckled_wash_kept). With vana-upscale on, tex-pack's Floyd-Steinberg alpha dither turns the upscaled speck edges
  into fine noise, so the specks wash out (brightest minus darkest: stock (27, 24, 30), pack (21, 19, 23), retail
  (32, 32, 37)).

## Weather: the thunder screen flash, its occlusion test, and a census of every zone's weather (2026-11-03)

- Census (`weather-sweep --out sweep.tsv`): every zone 0..299 with a `weat` folder (265 zones, 1226 weathers),
  each weather started and run 600 ticks with the effect audit on, plus the ops by stream and the draw kinds of
  its generators and schedulers. Before this change the only gaps were emission op 0x88 (8 zones) and four
  resources not found; update ops 0x43 / 0x53 / 0x60 run on the GPU, where the audit does not see them, and
  0x53 / 0x60 had no case there. Rain, snow, blizzard, thunder, sandstorm, aurora and light had no other gap.
- Retail build for the addresses below: the unpacked 30261006 FFXiMain (several older addresses in the notes
  above do not exist in it: update stream FUN_1004a980 here, table 0x1004e03c; generator stream FUN_100496f0).
- Emission op 0x88 (0x1005156d): element +0x160 = word 1, a 4-character tag ('ki03', 'lt01', 'pl_c'); op 0x9c
  (0x1005157b) copies the parent's to a child. Nothing in the effects code reads +0x160: a no-op in ours.
  Weather use: only zone 153's `weat/{fine,suny}/kira/ray1..3`; the other seven zones carry it in zone effects
  (wheels, doors) that ran during the census.
- Update op 0x43 (0x1004d67b): IsType 0xe (sound elements) only, +0x1be = round(key x 127), the volume
  FUN_100364e0 reads. Ours already did this (Sound::vol_key); a no-op on the other classes, as before.
- Update op 0x53 (0x1004afb4, any class): the occlusion test. M = identity scaled by word 1 (the box's half size)
  at the element's view-space position (FUN_10044f10); its 8 corners projected (cube table 0x10353718), a 16 x 16
  grid over the screen rect counted against the scene (FUN_1006c300 / FUN_1006c530 / FUN_1006c8b0). Word 2 = 0:
  FADE = 0 when no point passes (FUN_1004a870); else FADE x= count / 256 (FUN_1004e630) x word 2. Only zone 26
  `t_ta/weat/thdr/wez4/frsh`: [0x353, 8.0, 1.0]. Ours: the update pass reads this frame's scene depth (drawn
  before it), each point tested at the box centre's depth *(inf: the depth tested, and retail's 0x100 margin
  around the screen is not kept)*; without a scene depth (the offscreen shots) the op does nothing.
- Update op 0x60 (0x1004abd3, any class): the screen flash. Skipped unless last frame's sort key +0x12c is in
  0..word 2 and FADE != 0. With v the view-space position, z = max(-v.z, 1) (skipped behind the eye), k = cam
  +0x2f4 / z, r^2 = (k v.x)^2 + (k v.y)^2: f = 1 within word 3, 1 - (r^2 - w3) / (w4 - w3) up to word 4, else
  skipped; then the eye distance d: skipped beyond word 2, f x= 1 - (d - w1) / (w2 - w1) beyond word 1; then the
  player factor FUN_1003c7d0 (flags word 6, f32 word 5; the rule of emission op 0x82). The colour bytes +0xf8..
  +0xfa x f are added to renderer +0x324..+0x326 (FUN_10014f70 / FUN_10014f90, saturating), which FUN_100132b0
  draws as the additive full-screen quad (alpha doubled; default alpha byte 0x80, 0x100149d4) that event op 0x72
  also uses. Users: zone 26 frsh [0x760, 50, 150, 4096, 65536, 0, 1] and zones 29 / 30 / 31
  `d_ba/weat/thdr/limg/nul1` [0x760, 1000, 1000, 4096, 65536, 0, 1].
- Both ops take +0x188 as FUN_10044f10 builds it: camera-relative elements (flags bit 2, the Riverne bolts are
  0x00800005) as view_rot x pos (bit 3 too: pos itself), 0x20000 the parent translation in view space plus pos,
  else view x the world position; op 0x60's eye distance still takes the raw position as a world point
  (FUN_10044c40), as retail does. Retail's op 0x60 reads +0x188 from its last refresh, likely a frame old; ours
  this frame's.
- Checked on the game data: the flash fires in zones 26 (about every 50 to 60 s) and 29 / 30 / 31 for 25 to 31
  ticks, peaking at 128 per channel and fading out; a scene depth of 0 suppresses zone 26's through op 0x53.
- Ours: the GPU update writes each element's flash bytes into its readback record (word 19), summed on the CPU
  (Effects::flash) and added to op 0x72's colour in Screen::flash, so the flash shows a frame or two late. Element
  word 42 keeps last frame's sort key, word 43 the instance's local-player bits for the player factor. The bytes
  are added channel for channel, as op 0x72's colour is.
- Checked and left as they are: the misses of DAT 143 'star' -> 'sta1', DAT 146 / 147 'sta1' -> 'sta2' (only an
  image of that name) and DAT 188 'cld2' -> 'clod' happen in retail too (the lookup FUN_10072290 / FUN_100722c0
  needs the exact type; none of those names exists as Vum, D3m or MMB in the file or DAT 0). Generator update
  op 0x5d (zones 25, 29..31, raw [0x15d]) takes the default arm 0x1004a55d of FUN_100496f0: a no-op. The sun and
  moon tilt (sun / moon object +0x1cc, Rx(degrees) in FUN_10187720) and the fixed sky time (+0x1c8) are set only
  by scheduler ops 0xc3 / 0xc0 (FUN_10057fb0 0x1005809b / 0x10058079), which no zone 0..299 scheduler uses, so
  zone weather never tilts them; ours leaves both out.
- Test: render::effects::tests::gpu_thunder_flash (visible, hidden behind scenery, beyond the far distance).

## Camera lists on a voyage: the world slot is drawn whole (2026-11-14)

- FUN_1017b510 walks the zone's two scene slots and applies the camera list (coll+0x1807c) only to a slot whose flag
  (the dword before the slot's record, piVar6[-1]) is set; the list pointer stays for the next slot when the first
  is not flagged. A slot drawn without the list draws all its placements, each still distance / frustum / LOD
  tested.
- The lists come from the collision MZB, which in a voyage zone is the ship's (the second MZB); the world MZB comes
  first *(inf: the flagged slot is the lists' own MZB)*. Only the Aht Urhgan ships carry lists: zones 46 / 47 (0x695c,
  156 placements on deck), 58 / 59 (0x69b0, 161); the other voyage zones have none.
- Ours applied the ship's list to every placement, so the whole world MZB was masked: no sea, and at Draw Distance
  past Retail only the far land beyond retail's distance drew (the "beyond" rule), as coasts and a city hanging over a
  fog-coloured void, with the sea's ripple effects floating in it. Now ZoneScene::list_base (the lists' MZB's first
  placement) leaves the placements before it out of the mask and out of the "beyond" rule, and the leak replay takes
  them first. Test lists_hold_only_the_ship. Live (Lnxcsfix, zone 46 mid-voyage): the sea draws beside the hull;
  offscreen at t 0.5 every voyage zone (1, 3, 46, 47, 58, 59, 60, 220, 221, 223..228) shows sea or land to the
  horizon at Retail and Unlimited.
- The white streaks in rows up the cliffs of the mid-route islands (zone 46, t about 0.45) are retail: the user's
  retail screenshot on our server shows them the same. They are the surf generators `effe/shir/g000`..`g010`
  (mode 0x14, mesh `usi0`, an MMB ring about 46 across, y -3.5..0.3): emission op 0x09 turns it pi/2 about x and op
  0x0f / 0x12 scale it to about 8.5 x 11.5, so it stands as a wall about 265 tall at sea level and shows where it
  passes in front of the slopes.
- zone-shot diagnostics: FFXI_VOYAGE_FROM=T0 (the voyage effects start at T0's V and V moves to --voyage's T over the
  ticks), FFXI_SWAY_TICKS (the environment animation that many ticks on), FFXI_FX_DESCRIBE (every live element),
  FFXI_FX_GEN=name (a zone generator's attach word and op streams), FFXI_FX_MESH=name (a zone effect mesh's bounds),
  FFXI_FX_OP=code (the zone generators whose stream 0 carries that op).

## The far plane past every Draw Distance (2026-11-14)

- Our projection's far plane was a fixed 2000 (render::FAR). At Draw Distance Unlimited the scenery past 2000 view
  depth was clipped, and since depth runs along the view direction a landmass just past it showed toward the screen
  edges (D x cos of the angle off centre) and vanished when looked at (user, the Al Zahbi ferry's far coast; offscreen
  zone 46 at t 0.56: the coast gone from yaw 105..140, back at 145 at 86% across). Retail's distances never reach it.
- FAR is 20000 now. Depth precision is set by NEAR (dz about z^2 x eps / NEAR once FAR >> NEAR), so the change costs
  none: Southern San d'Oria and West Ronfaure render pixel-identical to before; the coast draws at every angle.

## MMB triangle lists by header byte 4 (2026-11-06)

- An MMB without the `MMB` id is a triangle list when header byte 4 is 0, as byte 4 = 2 (the animated, 48-byte-vertex meshes) already was; every other value stays a strip. Read as a strip, Buburimu Peninsula's open sea
  (effect mesh `umi1` in file 218, byte 3 0x05, byte 4 0, the only byte-4-0 mesh there) joined unrelated vertices
  into long dark wedges and thin black seams over the shore water that flickered with the camera. Read as a list it
  draws as one clean sheet. *(inf: from the data; FUN_10168eb0's own test not read.)*

## Point lights: windowed light boost, unnormalised normals, the slot leak (2026-11-08)

Modlog-gaps item 117 (MODLOG "Point lights on scenery", "Not done"). Addresses are Steven's FFXiMain.dll.
- The two-area-light scenery mode is already built (MODLOG "Config tool 0017", Lighting::two).
- Windowed light boost: every SetLight goes through FUN_1000bf30 (old FUN_1000b370; refuses a POINT with Range or
  Att2 < 0 and a DIRECTIONAL with direction 0, error 0x8876086c). It calls FUN_1000be50 (old FUN_1000b290) on a
  copy: only while DAT_10456a7c (config 0034) != 0, and only when the diffuse r, g and b are all below 0.8
  (0x3f4ccccd), each is multiplied by FUN_10017100's factor of its channel and set to 1.0 where it reaches 1. The
  factors are 2.3 / 65535 (0x381333c6) x the gamma ramp (device +0x1f4 + 4) at red entry 120, green 116, blue 128.
  FUN_100171b0 builds each ramp, ftol(65535 (i x f32(1 / 255))^(1 / max(g + DAT_10456a9c, 0.01))), whether or not
  FUN_10017230 then sets it (full screen only). g per channel from FUN_101aa650: v x 0.01 - 0.5 + 1.5 = 1 + v / 100
  (Gameplay 0x37..0x39); with base 0028 as ours already takes it. At the defaults (g 1.5) the factors are 1.3915 /
  1.3604 / 1.4527 (test render::boost_tests). Ours: render::light_boost, set while 0034 != 0 (ZoneRenderer.light_boost,
  Uniforms.boost); zone.wgsl `boost` on the sun, the two lights, the area lights, the actor light, the floor lamp and
  the scenery point lights (rgb / 128, so a lamp with a channel at 0x67 or more is never boosted). Ours keeps its
  relative gamma in the scaling pass on top *(not retail: windowed retail has no ramp)*.
- Unnormalised normals: FUN_1017c9c0 (old FUN_10175ac0) sets D3DRS_NORMALIZENORMALS (0x8f) from placement +0xe per
  draw (FUN_1017b510 resets it to 0 per holder). The loader FUN_10179430 sets +0xe only when the zone is 0xd5, the name
  starts es_anmo (0x10377888) and the position is within 0.05 (0x3d4ccccd) of (-57.9466, -15.7264, -269.387)
  (0x1033677c / 78 / 74). Census (dat::zone::tests::light_ref_census): exactly one such placement, in zone 213.
  Everything else lights with D3D's normal through the inverse transpose of the world matrix, unnormalised: a
  placement scaled by s sees N.L / s, and the vertex normal's length counts (19.4M of 19.55M MMB normals are unit
  within 0.01, 131k shorter than 0.9). 345,123 of 880,108 drawn scenery placements have a scale other than 1.
  Ours: vs_main transforms the normal by the cofactors / det (the direction was model x n, wrong for unequal
  scales), and every N.L in lit_zone (sun, the two lights, the point lights) takes its length (VertexOut.nscale; 1
  with Placement::normalize, instance area.z).
- The bump vertex shader path ignores NORMALIZENORMALS: its sun vector is c4 = -(sun direction x inverse world) against
  the object-space N, T and B = N x T, so the same 1 / s. vs_main now builds oD1 that way, clamped as the colour
  register is. Its point lights (object space, I s^2 / d^2) belong to item 118.
- Seen: zone-shot 102 at 09:00 before / after, the scaled trees a little darker, no other change.
- Slot leak census (drawn scenery, zones 0..299 and 1000..1299): 172,656 light refs, 470 to 'c' keys (e.g. zone 14
  jillmachine c01 / c01a, zone 33 _water_id01_m cl01..), none to an empty list record or past the list. FUN_1017b510
  disables slots +0x394b0..+0x394bc and zeroes the caches +0x39100..+0x3910c at the start of each holder, then draws
  the camera list (or every placement whose +8 > 1) in order, deferring those with +0xf (file +0x46 bit 2) to a queue
  drawn after; FUN_1017c9c0 returns before the lights when the placement is past its distance, outside the frustum
  (FUN_10181bb0) or has no mesh at that distance. So a 'c' ref keeps the light of the last drawn placement before it
  whose ref in that slot is 0 (off) or a valid key, or off when there is none.
- Ours (render/leak.rs): a geometry with such refs keeps each placement's refs (Off / Set / Keep), its queue flag
  (Placement::deferred) and its instances with their culling bounds. Per frame (App before render, zone-shot too),
  ZoneRenderer::update_leak walks back from each leaker in that order (the camera list in force, else every
  placement) to the last placement drawn under cs_cull_vis's own test (distance, band, the seven planes; a hidden
  stand-in is not drawn) whose ref there is not Keep, and writes the leaker's instances' slots; where that leaves a
  slot off, the Lamp Lights patch keeps it. Test render::leak::tests::keep_takes_last_drawn. In the install only 8 of
  the 470 'c' refs follow a placement with a light in that slot in record order (zones 231, 237, 243, 245, 246), so
  nearly all resolve to off as before; zone-shot 14 / 33 / 243 / 231 / 237 views wrote off. Sub-areas (the second
  holder) are not replayed *(their MZBs were not in the census)*.

## Point lights: the bump shaders' constants, the placement inverse, retail's per-vertex lights (2026-11-09)

Modlog-gaps item 118 (MODLOG "Point lights on scenery": c0..c3 and the order of the obj+0x80 inverse; the bump path's
point lights). Addresses are Steven's FFXiMain.dll.
- The shader text: line tables 0x10376ff8 / 0x10377048 / 0x103770d0 / 0x10377168 / 0x10377210 (vertex shaders for 0..4
  lights, 0x13 / 0x21 / 0x25 / 0x29 / 0x2d lines) and 0x103772c4 (ps.1.1, 9 lines), joined by FUN_10177090 and
  created by FUN_10178250 (zone +0x3946c.. = +0x39480.., +0x39494). Light k: `sub r0, c(11+k), v0`, `dp3 r1(.k), r0,
  r0`, `rsq r2(.k)`, `dp3 r3.k, r0, v3`; then `sge r5, c18, r1`, r3 x r2, r2 x r2, r3 x r2, max with c5 (0), x r5,
  `dp3` (`dp4` with 4 lights) r4.x / y / z with c15 / c16 / c17, x v5, `mad oT3, c7, v5, r4`. So oT3 = vc x (c7 +
  sum_k C_k max(N.(P_k - V), 0) / d^3 x (d^2 <= c18_k)), unclamped in the vertex shader; ps.1.1 `texcoord t3` clamps it
  per pixel. With one light `dp3 r1, r0, r0` fills every lane and r3.y / .z are never written; FUN_1017c9c0 zeroes
  c15..c17 (0x10639048.., all four lanes) before each draw, so unused lanes add 0.
- c0..c3 (FUN_1017c9c0, asm 0x1017d850..0x1017d8b1): D3DXMatrixMultiply(world +0x40, view-projection zone +0x38f5c)
  (0x102d6f29 by the fast table 0x103cc41c, x87 base at 0x103cc4f8 + 4 x 3), then D3DXMatrixTranspose (table index 37,
  base 0x102d7172), SetVertexShaderConstant(0, 4): the transposed world-view-projection, as `m4x4 r1, v0, c0` needs.
- c11..c14 = the light's Position (light +0x34) x placement +0x80 as a row vector (x' = x _11 + y _21 + z _31 + _41),
  in slot order over zone +0x3945c..+0x39468 (the slot leak's pointers), only those set; c15..c17 lane k = boosted
  (FUN_1000be50) Diffuse r / g / b x Theta (I); c18 lane k = Range^2. SetVertexShaderConstant(0xb, n), (0xf, 4).
- Placement +0x80 (FUN_10179430, asm 0x10179f28..0x1017a123): D3DXMatrixTranslation(-p), RotationZ(-z), RotationY(-y),
  RotationX(-x) (0x102d7a66 checked: _22 cos, _23 sin, _32 -sin, _33 cos), Scaling(1 / s, 1 when s is 0), multiplied
  in that order from the identity: T(-p) Rz Ry Rx S^-1, the exact inverse of the world S Rx Ry Rz T (ours,
  Placement::matrix). Census (dat::zone::tests::light_ref_census): 26 drawn placements have a zero scale (zone 41 / 126
  hit_turi, 249 kabe-atariyou, 55 com_id00), where retail's 1 stands in.
- On a voyage (FUN_1017c9c0 with its last argument set: world x V, 0x1017d819..) the inverse it uses for c4 (the sun)
  is D3DXMatrixTranspose(world x V): no 1 / s^2 and no translation. The point lights still take placement +0x80 (the
  placement's inverse, without V).
- Fixed function (FUN_10178530 / FUN_10178610): the table entry's Att0 / Att1 stay 0 (zero-filled), Att2 = 1 / I (1
  when I <= 0, Diffuse 0), so C I max(N.L, 0) / d^2 with the D3D range cut (none past Range), per vertex, the vertex
  colour then clamped.
- Ours: zone.wgsl vs_main computes the scenery's point lights per vertex (VertexOut.point): fixed function in world
  space with the normal as it comes (nscale), vc x the sum clamped; the bumped path in object space (inv_axis: row k
  = axis k / s_k^2, a zero scale the unit axis from the other two; the vertex's raw normal), vc x the sum unclamped
  and t3 clamped in fs_bump. A placement scaled by s now sees I s^2 / d^2 and range R s there. The bumped oD1 on a
  voyage uses the transpose. The old per-pixel lights with the floored distance and the (1 - (d/R)^4)^2 window are
  Settings' Light Shading Smooth (ours, config smooth_lights, default Retail; zone-shot FFXI_SMOOTH_LIGHTS=1).
- Seen: zone-shot 232 at 00:00 by pl01 (-11, -13, 0 towards the stall): Retail lights the wall and floor a little
  further out than Smooth did, no triangles visible there. Not checked against retail footage (still open, with the
  scenery ambient question of the "Scenery ambient may be twice retail's" row).

## Scenery ambient: retail's bytes, about half the env's (2026-11-09)

Modlog-gaps item 121 ("Scenery ambient may be twice retail's", MODLOG L15467). Addresses are Steven's FFXiMain.dll.
- The env's ambient is bytes / 255 (FUN_10188190 at 0x10188190: env+0x104 = key byte 0x34 x 0x10329e94 = 1 / 255;
  the actors' env+0x84 the same). FUN_10188e00 (mode 0 scenery and furniture, mode 1 actors) takes it through the
  windowed boost (DAT_10456a7c with every part below 0.8 (0x10329a34): times FUN_10017100's factors), caps it at 1
  (0x1032961c) and writes the D3DRS_AMBIENT bytes ftol(a x 128.0) (0x1032ae60; 0x10188f4e..0x10188f8c).
- The scenery pass sets them at 0x1017bd24 (SetRenderState 0x8b from FUN_1018b9e0(zone+0x39250, 0, 0)); the
  per-model area switch in FUN_1017c9c0 sets them again (0x1017d7a9). AMBIENTMATERIALSOURCE is COLOR1 from device
  init (0x10009a42) and is never changed, so the scenery's ambient term is the vertex colour x bytes / 255: about
  half the env's. Ours added the env's ambient unhalved (lit_zone), so shadow sides of scenery and furniture were
  about twice retail's.
- The config 0017 vertex-shader path (type-3 bumped meshes) takes its ambient constant from FUN_10188fa0 instead:
  the same boost and cap, then x 0.5 (0x10329a08) as a float, not rounded to bytes (zone+0x394e0, constants at
  0x1017d707..).
- Ours: zone.wgsl ambient_rs (lit_zone; lit_actor now goes through it too, so the actors' ambient also takes the
  windowed boost FUN_10188e00 gives it), fs_bump's t3 min(boost(a), 1) x 0.5. Lit effect elements (D3b / D3m) now
  take the boosted light colour and ambient (render::boosted, FUN_1000bf30 / FUN_10188e00) before ambient_ref.
- Two-light mode: already built for all scenery by "Config tool 0017" (Lighting::two, Uniforms modes.x), and
  furniture draws through the same scenery fragment paths, so FUN_101844c0's two-light mode is covered. The
  point-light falloff half of the item was built by item 118 (akreao/vana-client#321).
- Footage check: bg-wiki's retail Southern San d'Oria auction house shot (dusk, cloudy) has the north wall at about
  RGB 36 and the plaza at 86; zone-shot 230 at 17:30 and 18:30 from the same spot is darker on the shadowed faces
  after the change and closer to that look. The shot's hour and weather are unknown, so it is a sanity check only;
  the DLL settles the factor.
- Test boost_tests::boosted_ambient.

## Sub-areas: door boxes during a load (2026-11-09)

Modlog-gaps item 119 (MODLOG "Sub-areas" and "Doors": door collision during a sub-area load, FUN_10176dd0). Addresses
are Steven's FFXiMain.dll (FUN_10176dd0 kept its address).
- Door group entries (FUN_10173c10, stride 0xf4, list DAT_10621a08): +0x40 id ('_' first), +0xd4 / +0xd8 the box's
  collision objects (stride 0x1f0), +0xf0 a byte set to 1 at build with every box bit 0x2000 cleared (solid).
- FUN_1017ac40(id, open?): always stores +0xf0 = its argument, and flips the boxes' bit 0x2000 (set = skipped by the
  walks) to +0xf0 == 0 only while FUN_10178780 (zone renderer +0x44, a load running) is false.
- FUN_10176dd0(0) clears bit 0x2000 on every '_' entry's boxes (all solid); FUN_10176dd0(1) sets it where +0xf0 == 0.
  Only FUN_10178a20 calls (0), when a trigger's load starts (+0x44 = 1), and only FUN_101787c0 calls (1), when that
  load ends. FUN_10178a20 is called from the player's trigger (FUN_10014390 -> FUN_10181540) and with 0 by
  FUN_1018ba80 (0x065 mode 7: an unload). The asked loads, FUN_10178900 through FUN_1018bac0 (0x00A SubMapNumber) and
  FUN_1018baa0 (event op 0x75 sub 0), are synchronous: no +0x44, no door hold.
- Ours (was: every load closed the current ground's doors, door changes during it hit the boxes at once, and the end
  re-opened doors by their state, so a quiet event-op 0xab state or an 0x2d swing could open a box retail kept solid):
  Doors::solid is +0xf0 (set_solid always records it); SubArea::doors_held is +0x44 for a trigger's load only
  (subarea::Step::Load's third field says asked), during which set_solid leaves the boxes; the load closes the doors
  of the current and the kept zone ground; doors::reapply (end of load, failure, unload, any new ground) sets every
  box from its flag. A zone or event area load starts with fresh doors (FUN_10173c10 builds the groups solid; the doors'
  states are seen anew, so the first-sight path sets each flag again); the zone's doors are kept while an event area
  shows. The event's door commands (+0x174) carry over every switch.

## Weather: a scene whose weather data gives no env is lit by DAT_1065dc10 (2026-11-17)

<!-- dll-build: 30261102_0 -->

The point "Event scenes: data/weat, the first-folder fallback, the default env" (2026-11-15) put the default env in
only when a scene had no weather table at all. `ZoneWeather::parse` returns an empty table (not an error) for a scene
with no `weat` folder, so the live client kept that table and drew the scene unlit; only zone-shot, which checks
`at()`, took the default. All addresses are build 30261102_0.

**Retail.**
- Each frame FUN_10188a70 hands an area its weather object's env (+0x10 -> +0x20) through FUN_10189690, which takes
  DAT_1065dc10 for a null pointer. The weather object (FUN_1018bd70) starts with +0x20 at 0 and FUN_1018b910 sets it
  only from the keys it finds (FUN_1018b400), so a scene with no key for the hour is lit by DAT_1065dc10, whatever
  the reason. A weather with no folder of its own is not such a case: FUN_1018bd70 falls back to `suny`, then to the
  whole `weat` folder (`ZoneWeather::at`). Every zone and event-scene DAT has keys in each weather folder it has
  (checked over all 349 scene files), so "no key" means "no `weat` folder".
- DAT_1065dc10 is the default FUN_1018c740 fills (`Env::retail_default`), until op 0x7e: FUN_1018c5e0 copies the
  scoped 0x2f block over DAT_1065dc10 itself (FUN_1018bd30, 0xac bytes) and points every area at it. So with no env
  from the weather, the static env shows when one was set, else the default; ours put the default ahead of the static
  env for a scene with no table, and nothing for a scene with an empty one.

**Ours.** `Env::scene(weather, static_env)`: the weather's env, else the static env, else `Env::retail_default`;
`world_lighting` takes it for any loaded scene, with or without a table.

**Open question.** Op 0x7c (FUN_10188ac0 in this build) makes a new weather object and leaves DAT_1065dc10 alone, so a
static env set by op 0x7e still shows under a later weather that has no key; event.rs clears `static_env` on op 0x7c.
Not changed here.

Test `scene_without_weather_is_lit`.

## Scenery culling on the CPU where the GPU's can't run (2026-11-21)

Not retail (ours replaces retail's CPU walk of the MZB tree, FUN_1017c8b0, with GPU culling). The GPU culling needs
indirect draws that start past instance 0 (`INDIRECT_FIRST_INSTANCE`), which wgpu never offers on GLES (Raspberry Pi,
Mali / Adreno handhelds, ANGLE) and only on desktop GL 4.2 with `ARB_shader_draw_parameters`. Without it every
instance of every run was submitted (vs_main collapses the out-of-band LOD levels, but they still cost their vertex
work), and the draw distance and camera lists that only the culling applies were lost (a difference from retail on
those GPUs, not only a cost).

- `cull::CpuCull` runs zone.wgsl `cull_visible` on the CPU, the same rules in the same order: camera list, draw
  distance to the origin (D, own times K, a door group's both), LOD band, the mesh box against the frustum and the far
  plane at D. Runs `runs_shown` rejects are skipped whole. Moving instances (door parts, a voyage's world) skip only
  the frustum test; zeroed (hidden link) ones are left out.
- Visible instances are copied span by span from the geometry's instance buffer into `out` on the GPU, so what the
  GPU writes there (the sway step) comes along; the scenery draws them with direct draws (`Culled::Cpu`).
- The CPU keeps the instances' placements in step with the buffer writes (lamp lights, hidden links, the slot leak).
- Checked: with `FFXI_NO_CULL` on Vulkan (forcing this path), Bastok Markets and Konschtat render pixel-identical to
  the GPU culling. GLES 3.1 on llvmpipe, zone pass at 1600x900: Bastok 48.5 -> 44.2 ms, Konschtat 99.7 -> 46.6 ms.
  `FFXI_NO_CPU_CULL` turns it off (the unculled scene, a check).
