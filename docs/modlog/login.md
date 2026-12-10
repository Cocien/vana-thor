# Login, lobby and character creation

Auth, the lobby and title screen, PlayOnline sign-in, two-factor, the select and creator screens.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Auth (xi_connect, TCP 54231)
- TLS 1.3. LSB's server certs are self-signed X.509 v1 (webpki rejects them): RSA-4096 on the login port, P-256 for
  xi_profile, SHA-384. xiloader before 3.0 checks nothing; 3.0 pins the login port's key and holds the lobby to it
  (see "Lobby"); ours checks them (see "TLS: certificates checked or pinned").
- JSON in, JSON out. `"version"`: LSB checks its major and minor only and refuses another with "Unsupported xiloader
  version a.b.c.\nThis server requires version x.y.x." (src/login/auth_session.cpp, before any credential check):
  [2,2,x] until LSB 9b6df7c7 (2026-11-04), [3,0,x] from it. Login reply: `result` 1, `account_id`,
  `session_hash` as a 16-int array. Verified live (account 1000 created via command 0x20).

## Lobby (xi_connect view TCP 54001, data TCP 54230)
- View packets: `u32 size, "IXFF", u32 command, 16-byte identifier` (= session hash outbound).
- Data socket: send `0xFE + hash@12` first. Server→data messages: 0x01 (5 B, wants 0xA1 account id),
  0x02 (5 B, wants 0xA2 key), 0x03 (0x148 B char list).
- Order verified live: 0x26 version (string @0x74) → 0x05 key; 0x1F → data 0x01/A1/0x03 + view 0x20;
  0x24 → 0x23 world list; 0x22/0x21 create char; 0x07 select → data 0x02/A2 → view 0x0B (map ip/port).
- Map session key = MD5(session_hash) ++ u32(key_counter + 3). key_counter = 0x05.key + 1, +1 per request
  {07,14,1F,21,22,24,28,2B}, +1 per reply {03,0B,20,23}, +1 per error reply to {22,24,28,2B}.
  Verified: zone server decrypts our traffic.
- chr_info_sub2 is 140 bytes; TC_OPERATION_MAKE GrapIDTbl @12, zone_no @28, mjob_level @29, zone_no2 @35.
- (2026-11-09) TLS from LSB 778b7429 (released with 9b6df7c7, the 3.0 version check): data and view sessions run a TLS
  server handshake first (handler_session::start) from the login port's ssl context (handler.h sslContext_), so they
  present its certificate; the messages inside are unchanged. A plain client is dropped unanswered ("wrong version
  number" in the server log). xiloader 3.0 (ec0835b) connects both without CA checks and compares the peer key's
  SHA-256 with the login server's trusted key (checkPeerKey: lobby/data_connection.cpp, client/polrelay.cpp).

## Lobby title screen
- Expansion list = lobby 0x05 reply u32 @0x20 bitmask (LSB generateExpansionBitmask): 0x0001 base,
  0x0002 Zilart, 0x0004 Promathia, 0x0008 Aht Urhgan, 0x0010 Goddess, 0x0020 Crystalline Prophecy,
  0x0040 Moogle Kupo, 0x0080 Shantotto, 0x0100 Visions, 0x0200 Scars, 0x0400 Heroes, 0x0800 Adoulin.
  Driven by LSB settings/login.lua flags. Unknown before login (nothing listed).
- Flow: title + credentials (replaces PlayOnline) -> title menu (Select/Create/Delete/Config/Back) ->
  screens; Back logs out. Drawn from the lobby DATs and game font (client/lobby_ui.rs). Deviations from
  retail, by request: only server-enabled logos are drawn (retail dims unowned ones), and without any the
  logo art (sprite 0 cell 1, x 80..744) shifts +100 design units to centre. The credentials window has no
  retail original; it uses the style-1 window frame and the game font. Select/Create/Delete/Config are
  still egui over the title art.

## Character creator preview: the "dancer" engine (FFXiMain; all 8 races x 8 faces x 2 hairs rendered, checked by eye)
- The creator preview is not the in-game character system. It is Square's sq* middleware ("dancer",
  D:\build0001\FFXi_Win\Main\dancer\St*.cpp; modules sqmd model, sqsh shape, sqsk skeleton, sqin skin,
  sqmo motion, sqsd shader, sqop trigger), with its 11 MB pool (_dancerInit FUN_10247370) and D3D path.
  Scene object DAT_10623bc8; controller [0x10623e6c] (ctor FUN_10246db0, update FUN_10246df0, per-frame
  draw FUN_10246ee0(1) from the main loop @0x10010fcf -> FUN_10243450 update, FUN_10245ab0 draw).
- Files per creator race r (0 HumeM 1 HumeF 2 ElvM 3 ElvF 4 TaruM 5 TaruF 6 Mithra 7 Galka):
  model group 0x1037ce80[r] = 31184 31164 31124 31104 31244 31224 31204 31144 (20 ids): +0/+1 low-poly
  body DMB/DMP ("RT<race>BJ", flag-0x20 path only), +2/+3 body ("RT<race>BS", the starter outfit),
  +4+2f/+5+2f head for face f ("RT<race>HA".."HH"). Motion group 0x1037cea0[r] = 31496 31438 31322
  31264 31670 31612 31554 31380 (58 ids): +0 FOV / +1 camera matrix (camera 0), +2/+3 camera 1, +4..+7
  body FrameChannel loops (back-walk, run, idle, walk), +8 body performance, +9 body idle loop,
  per face f: +0xa+6f..+0xd+6f face loops, +0xe+6f face performance, +0xf+6f face idle loop.
  31728+r "OC:01.00" and 31736+r "SeSep" (rthu rthu rtel rtel rtta rtta rtmi rtga) = trigger and sound
  tracks for the performance (FUN_10242d60 -> FUN_102487f0). Load: FUN_10242a70 (race/face),
  FUN_10242d90 (body channels), FUN_10242e30 (face channels), FUN_10247f00 (DMB id, DMP id + 1).
- DMB (sqmdDMBResolve FUN_1027d8a0): "DMB\0", model header @0x10 (0xAC bytes): counts/capacities
  textures @0x24/0x28, shaders 0x34/0x38, updaters 0x44/0x48, shapes 0x58/0x5c, aux 0x68/0x6c,
  tags 0x7c/0x80, files 0x90/0x94, scene 0xa4. Then, 16-aligned, u32 arrays sized max(count, cap):
  textures+flags, shaders+flags, updaters+updaterFlags, shapes+matrices+shapeFlags, aux+flags,
  tags+tagTypes+tagIndices, files+fileTypes+fileIndices, shaderIndices+shapeIndices, sceneIndices.
  0xEFBEDDBA ("baddbeef") marks a slot filled at load. Then (each 16-aligned) texture records, shader
  records, 0x40 per placeholder matrix, tag strings then file strings (NUL, 4-aligned). Every one of the
  160 creator DMBs ends exactly at the file size.
- Texture record (FUN_1027dfc0): 0x24 head (+0x1c -1 = no image), image head to +0x60: width @0x40,
  height @0x44, bytes/pixel @0x48 (4 RGBA, 3 RGB, 1 index or luminance), data @0x4c (baddbeef = inline
  w*h*bpp follows, 16-aligned; else index of a texture to borrow), CLUT entry size @0x54, count @0x58,
  CLUT @0x5c (-1 none). Bytes are R,G,B(,A) top-down (FUN_10276e00, D3D formats 0x15/0x16/0x33/0x29).
- Tag types: 0 texture, 1 material (shader), 2 skeleton, 3 shape. Shader kinds (FUN_1027e240):
  0xF0001 sqsdGeneric (0x60 words, texture links 0x13..0x19 and 0x2b/0x2c: base 0x13, sphere/"pho"
  map 0x14), 0xF0002 sqsdSampling (0x5b words, base 0x14, "pho" 0x15; 16-entry colour ramp follows;
  faces), 0xF0005 sqsdAniso (0x1b words, links 0x18/0x19; hair). Shape i uses shader shaderIndices[i].
- DMP: blocks of {u32 flags, u32 size, name[16], ...} + 0x40 head, data, 16-aligned. First the shapes
  (flags & 4), then the updaters in order: updaterFlags 0xEDFEEDFE = skeleton, 0xBC00ssss = skin for
  shape ssss (skeleton index in bits 16..), other values = "_sort" updaters with no block (FUN_1027e8e0).
- SQLE object: "SQLE", u32 flags (bit 0 = byte-swap), u32 kind, u32 version, comment[0x50], data @0x60.
  TriStrip 0xA0009 v2 (FUN_1028f520): u32 nverts, u32 nattrs, per attr {u32 id, u32 comps, floats}
  (0 position, 1 normal, 2 uv), u32 ncodes, codes, (v2) u32. Codes (FUN_102a17b0): codes[0] = runs;
  run n > 0 = n/3 listed triangles; n <= 0 = strip of -n indices. Triangle counts match the comments.
- Skeleton 0xB0001 v4 (FUN_10290810): u32 bones @0x60, 0x40 each: t xyz, q xyzw, s xyz, i32 channel
  counts (trans 0/3, rot 0/4, scale 0/3), 2 ints, parent. Local = T * R * S, parent-relative; model
  space y up, front +z. Body roots at Jhip (89 bones HumeM); the head file has its skeleton rooted
  at NJspineC and is posed by its channels (no attachment).
- Skin 0x150001 v2 (FUN_102904c0): u32 clusters @0x60, u32 idMax, per cluster {joint, n, n vertex ids,
  n weights}; weights sum to 1 per vertex. Vertex = sum w * world(joint) * inverse(bind world(joint)) * v.
- Channels (sqmoChannelBuildSQO FUN_1027a930): 0x50001 FrameChannel v4 (FUN_1027aab0): f32 time,
  n, n types, frames, frames*n raw floats. 0x50003 PlaybackChannel v3 (FUN_1027ace0): f32 time, n,
  frames, f32 step, packed; packed: per channel {u32 len, u32 bits, f32 step, f32 initial, len bytes},
  then n types. value(f) = initial + step * sum of deltas 0..f-1 (FUN_102886a0); deltas sign-magnitude:
  2 bits MSB-first, 4-bit high nibble first, 8 bit, 16 bit big-endian (FUN_10288db0, LAB_10288e30/e80/
  eb0). Types: 0 scalar, 1 quaternion (4 floats, slerp), 2 scale (FUN_10272ac0). A skeleton frame is
  read bone by bone using the bone's channel counts (sum = channel width: HumeM body 299, head 488).
  Time in frames at 30/s (2387 frames = 79.53 s for HumeM). All 464 creator channel files parse to EOF.
- Cameras: camera k = FOV channel (1 float, degrees; full angle, used as tan(fov*pi/360) by
  FUN_10279500; taken as vertical) + 16-float camera-to-world matrix channel (row-major, -z forward,
  y up). Camera 0 for HumeM: FOV 37.85, from (9.6, 3.8, -87.5) behind the character to a face close-up at
  (15.3, 14.5, 461) by frame 2200. The performance walks the character ~480 units along +z.
- View modes (scene +0x1c): 0 camera 0 + performance, 1 camera 1 + performance, 2 idle loop (+9 body,
  +0xf face) with an orbit camera; input group 0x3f id 0x10 cycles 0 -> 1 -> 2 -> 0 (FUN_10243450).
  Mode 2: keys 0x3f/0x4f, 0x50 zoom +-8, axes 0x3f/6, 7 orbit (FUN_10243600 -> FUN_10267520); preset
  from 0x1037ced0/cef0/cf10[r] by the race/face scale 0x1037cc80[r*8+f] (==1, >1, <1) into 13 x 9-float
  presets @0x103a5528 (FUN_10267660). Modes 3/4 (stick-walk with the +4..+7 loops at speeds
  0x1037cd80[r*4+k], hume 0.235 0.637 0 0.202) are only on the flag-0x10 path, which nothing sets.
- The creator starts mode 0 (FUN_10247040(0)), area environment 0x85, weather 'suny', hour 11
  (FUN_1022ef00 @0x1022f11f). There is no automatic turntable.
- Menus driving it: race hover FUN_10246fa0(race, face), face hover FUN_10246fe0(face), hair hover
  FUN_10247070(hair) -> FUN_10266130(hair + 1): every shape on material "<x>CHG<n>MT" switches to
  "<x>CHG<hair+1>MT" (hair A/B = other face/hair texture, e.g. face1TX/face2TX). Size and job never
  touch the preview: FUN_102460b0 stores size at scene+0x18 and scales by 0x1037cc80[race*8+face] only.
- BGM per race 0x1037cec0 = 0x85 0xa8 0x84 0x83 0xa7 0x82 0xa6 0xa5 (FUN_10036b40 at load,
  FUN_10036a90 again when the performance wraps, FUN_10245920: performance time < saved +0x4c). A race
  change reloads everything (FUN_10242a70) and sets +0x4c = 100000.0, so the music starts at once; a face
  change (FUN_10242eb0 -> FUN_10242f00) swaps only the face and keeps the dance and music going. File sound/win/music/data/musicNNN.bgw
  (format "%s\music%3.3u.bgw" FUN_1023bed0; id -> NNN inferred). Nation step plays BGM 0x78.
- Lights (FUN_10242a20 / FUN_10245bc0): 5 lights {struct 0x1037cc54[i], node 0x1037cc68[i]}, kind
  0x70002, colour x1.5 on the normal path: 0.6, 0.3, 0.1, 0.3 grey; node quats (0.357 -0.264 0.595 -0.668),
  (0.515 0.239 -0.690 -0.449), (-0.187 0.155 -0.663 -0.706), (-0.002 0.002 0.855 0.517); light 4 = the
  zone environment colour (FUN_1017ff50) / 4, rotation euler (0, pi/2, 1.2566). The dancer clears only
  depth/stencil (Clear flags 6), so whatever the lobby drew stays behind the character.
- In-game GraphSize is unchanged (see Model size): size only matters after creation.

## Dancer shading (creator preview), traced to the pixel (creator-shot renders it; before/after checked by eye)
- Pipeline: D3D8 fixed function, CPU texgen, multipass. A shader's apply function records passes
  (FUN_10297810 -> Generic FUN_10286450, Sampling FUN_1028e980, Aniso FUN_1028eca0); per-vertex texgen
  and lighting run on the CPU in FUN_102808d0; FUN_10279860(+1) raises D3DRS_ZBIAS per extra pass.
  Blending is in gamma space (no sRGB). Stage-0 combine (FUN_102776a0, 0x8c0 set by FUN_10277540):
  0 = colour TEXTURE x DIFFUSE, alpha TEXTURE; 1 = TEXTURE only; address WRAP unless "clamp".
- Blend setups (stage-0 path, FUN_10277fb0..10278a00): Add = ONE/ONE (10277fb0, 102780c0, 10278320);
  Alpha = SRCALPHA/INVSRCALPHA (10278480); DstAlphaAdd = DESTALPHA/ONE (102786b0); ZERO/SRCALPHA
  (102788e0); ZERO/SRCCOLOR (10278a00); REVSUBTRACT ONE/ONE (10278200); off (10278b10). The strength
  arguments (envStrength, phongStrength) are only used by the multi-stage path, which these shaders never
  take, so highlights are added at full strength. COLORWRITEENABLE via FUN_10277db0 (nonzero arg = masked).
- Shader words (field names from the dump FUN_10281e30/FUN_10298ce0). Material (all kinds): colour
  0x0a-0x0c, ambient 0x0d, diffuse 0x0e, specular 0x0f, shininess 0x10, transparency 0x11.
  Generic 0xF0001: textures colour 0x13, env 0x14, bump 0x15, phong 0x16, phongMask 0x17, refract 0x19,
  ambient maps 0x2b/0x2c (count 0x2d); envStrength 0x1b, bumpStrength 0x1c, phongStrength 0x1d,
  refractStrength 0x1e, refractLevel 0x1f, phongSize 0x20, flags 0x21 (bit0 uvPersp, bit1 edgeAA),
  cull 0x22, visible 0x23, decal 0x24, clamp 0x25, useLights 0x26, twoSide 0x27, useAlphaMask 0x28,
  useAlphaTest 0x29, useVertexColors 0x2a. Sampling 0xF0002: cull 0x13, colour 0x14, phong 0x15, back 0x16,
  16 ramp colours RGBA 0x17.. (stride 4), phongSize 0x57, phongStrength 0x58, useAlphaMask 0x59, clamp 0x5a.
  Aniso 0xF0005: cull 0x13, visible 0x14, useAlphaTest 0x15, mode 0x16, colour 0x18, aniso texture 0x19.
- Lighting (FUN_10278d10, FUN_10279d00): material diffuse = kd x colour (alpha 1 - transparency),
  emissive = ka x colour, material ambient 0, specular off. Up to 4 directional lights (bank 0), colour
  0x794+12i, unit vector to the light 0x34c+0x40i = row 2 of the light node matrix (transposed by
  FUN_10274960) = node rotation x z. D3D: rgb = clamp(emissive + sum diffuse x Lc_i x max(N.L_i, 0)).
- Creator light rig: 4 directional lights, intensity 0.9 / 0.45 / 0.15 / 0.45 (struct colour 0.6/0.3/0.1/0.3
  x1.5; light kind 0x70002, +0x30 = 1 directional; light 4 is hidden). The node rotation is
  camera x light (FUN_10268040 stores inverse(camera at attach) x light, FUN_10266820 multiplies by the
  current camera each frame; cameras start as identity, FUN_10266450 -> FUN_102637f0, before FUN_10242a20 attaches), so
  L_i = R_cam R(q_i) z. Node position = target + 3000 x L (FUN_10263ae0).
- Generic passes (FUN_10286450), each on the same triangles:
  1. base (transparency < 0.999): colour texture x lit (useLights; else white), alpha = texture alpha.
     Blend Alpha iff the colour texture has alpha (2/4 bytes per pixel or a 4-byte CLUT) and
     useAlphaMask bit 0, else no blending, so the texture alpha lands in the destination alpha.
  2. env (env texture): texture only, uv = ((r.x + 1)/2, (r.y + 1)/2), r = v - 2(v.n)n,
     v = normalize(P - eye), all in model space (FUN_10291f00). Blend DstAlphaAdd if useAlphaMask bit 2
     else Add.
  3. phong mask (texture 0x17): texture only, mesh uv, blending off, colour writes = alpha only, so
     the destination alpha becomes the mask.
  4. phong (texture 0x16): z-write off; uv = ((q.x k + 1)/2, (q.y k + 1)/2), q = r in light 0's frame
     (matrix 0x248 = world x inverse(light 0)), k = (1 - phongSize) + 0.3; vertex colour and alpha =
     (q.z >= 0 ? 1 : 0) (FUN_10292240). Combine = texture x vertex colour, or texture only after an env or
     mask pass. Blend Add if useAlphaMask bit 1 is clear and there is no mask, else DstAlphaAdd.
- Sampling (faces, FUN_1028e980): ramp lighting FUN_10291640 per vertex: s = 15 / (back + 1.0001);
  for each light x = max(0, s(N.L + back)), i = floor x, f = x - i,
  c += lerp(ramp[i], ramp[i+1], f) x Lc; rgb = clamp(c). Base = colour texture x c (alpha = texture);
  Alpha blend iff texture alpha and useAlphaMask bit 0. Phong pass if the phong texture exists and
  phongStrength > 0.001: same texgen (k from phongSize 0x57), z-write off, DstAlphaAdd if useAlphaMask
  bit 1 else Add.
- Aniso (hair, FUN_1028eca0 + FUN_10291d70): one pass, two stages (FUN_10299060 = stage 1).
  Vertex colour is the diffuse material source (DIFFUSEMATERIALSOURCE = COLOR1 when vertex colours and
  normals are on, FUN_10278d10): vc = (kd x colour, max(N.L0, 0)); lit = clamp(colour x ka + sum vc x Lc_i
  x max(N.L_i, 0)), lit.a = vc.a. Stage 0 = colour texture x lit, alpha texture. Stage 1 MULTIPLYADD:
  rgb += lit.a x aniso(uv1) (ARG1 = DIFFUSE|ALPHAREPLICATE, ARG2 = TEXTURE). uv1 = (uv.u, V.B - L0.B)
  for mode 0/2 (B = dP/dv), (uv.v, V.T - L0.T) for mode 1 (T = dP/du) (FUN_10291d50, 0xe24).
  Tangents: FUN_102a06d0, per-corner sums over the triangles (degenerate |det| < 1e-6 -> 1e-6), then
  Gram-Schmidt against the normal and normalized. Blend Alpha iff the colour texture has alpha; alpha
  test GREATEREQUAL 0x5f/255 iff useAlphaTest (FUN_10277ce0).
- Cut-out and blend rules, traced: no generic or sampling material is alpha-tested (useAlphaTest 0x29 is
  stored but no consumer was found in the apply path); only Aniso uses the alpha test. CULLMODE from cull
  bits 2 (CCW) and 4 (CW), else none; cull 1 (every creator material) means frustum test only, no face
  culling. "_sort" updaters (updaterFlags >> 8 = shape) mark eyelashes and hair; the prototype draws
  those triangles back to front (the sort updater FUN_10290c90 is not traced).
- 1-byte textures without a CLUT are P8 with the grey palette (i, i, i, i) (FUN_10276e00), so alpha =
  luminance; that is what makes the "phmk" phong masks work. Where P8 is unsupported the code uses L8
  (alpha 1) and the masks stop working (_dancerInit: 0x2d0 = 1 on ATI 0x1002 or no palette support).
- Usage across the 72 creator models: Generic with no extra map, with env (useAlphaMask 4/6), with phong
  (2), with phong + mask (1); Sampling always with phong (useAlphaMask 2); Aniso modes 1 and 2. No bump,
  refract or ambient maps.
- Creator foley (31728+r "OC:01.00", sqopSystemBuild FUN_1027f210): u32 1, u32 -1, u32 tracks, u32 cap;
  per track u32 -1, u32 count, u32 cap, then {u32 type, u32 frame, u32 value} events. Track 0 follows the
  body performance frame, track 1 the idle loop, tracks 2+ the walk loops (FUN_102457b0,
  FUN_10248790). Type 0 plays the type-0x3d "SeSep" resource named "%04d" from 31736+r (e.g. "4017" =
  se id 0x5dd1 -> sound/win/se/se024/se024017.spw) at the hip bone position (FUN_10036200, distances 3,
  20, 512, 64); "4056" plays unpositioned (FUN_100360e0). Types 1 and 2 add to a counter at
  DAT_10443718+0xdb0 (type 2 only when the value is > 0x7f); its purpose is unknown.

## Select and creator screens (client; checked live)
- Select (FUN_10238ea0) opens chfwin (Options: Load/Save settings files) and dbnamese (16-slot name list,
  grid sprite 78 + additive highlight 77 in 1024x768 design space, names at slot + (4, 2)); chswin is the
  settings-file slot window, opened only from Load/Save. Help: group 8 0x69 play, 0x6a delete. Delete asks
  with 0xae "The data will be lost forever. Proceed?" (we default the cursor to No). client/select.rs: zone 133
  at 15:30, ring of 16, camera on quadratic curves (eye ends at the slot near point + (0,-1,0)).
  Not done: chfwin, the 149-frame head-point refresh (model point 7), the arc-length camera speed.
  Superseded by "Select Character screen" below: the list is unscaled at (W - 640, H - 480), the camera aims at
  point 7, chfwin and the prompts are drawn.
- Creator: steps chmkrace / chmkface / chmkhair / chmksize / chmkjobs / chmkname / chmktown (512x448 windows at
  32,32; labels are windowps sprites), help 0x6b..0x6f and 0x72; then a confirm. Hover updates the preview
  (race/face reload the dancer, hair switches CHG materials). client/creator.rs: creatorshot's traced passes
  through render::dancer::DancerRenderer over zone 133 lit at 11:00; Tab cycles view 0 -> 1 -> 2 (orbit).
  Superseded by "Creator screen" below: the backdrop camera is the dancer camera and the name help is group 0x1b id 4.
  The confirm is retail's since 2026-10-26 ("Creator: the Register prompt and the name check").

## Creator screen: script text, help line, backdrop camera, shadow, size, nation flyover, CPU (2026-10-21)

Decompile: ~/ffxi/lab/creatorwork/ghidra/all.c / all.asm. Offscreen check: `creator-shot --screen` (whole screen: zone,
dancer, 2D layer; `--step 0..7 --nation --name --help-time --bench N`). Inferred items are marked *(inf)*.

### Handlers and windows (menu registry 0x10366460: {name[32], handler, flags})
- chdummy -> DAT_10623a48 (flags 0x10167); lobyhelp -> DAT_10623ae8 (vtable 0x1032a090, draw FUN_10236b40);
  chmkname -> DAT_10623a34 (vtable 0x10331ab0, draw FUN_1022d9b0); race1..8 -> DAT_10623a20, nation1..3 ->
  DAT_10623a44, both flags 0x23. Flag 0x20 = no window frame (FUN_101144b0 skips FUN_1022a290 for it); such windows
  draw their sprite whole *(inf: all cells)*.
- Layouts name the library "menu    lobbyps2"; FUN_10118090 renames it to lobbywin. Our lookups missed it, so every
  lobbyps2 ref drew nothing: the race titles, nation emblems and the chmkname bar (sprite 74, whose cells 1..7 are
  the hfr1 header lines and the menu2fon "Name" caption). dat/ui.rs lang_lib maps it now.
- Race title: FUN_1022cd80(race) opens "menu    race1".."race8" (e.g. 303,16, anchor right; lobbywin sprite 3 + race:
  name and gender sign in chmkfnt). Closed with -1 on the nation step.

### Script text (FUN_102306d0, drawn by lobyhelp while +0x14 == 1, i.e. race .. name steps)
- Origin FUN_10159920 mode 0 = (x1 * s/2, y1 * s/2) + p with s = [ECX+0x84]; mode 3 is (1 - s/2) x1 - 512 + p and
  gives the known W - 512 offset only with s = 0, so the origin is (0, 0) *(inf from that)*.
- Sprite 11 cells 0..0x13 (STR..CHR labels) at (0x38, 0xd8); race name = group 6 id race at (0x28, 0xb8);
  "Face %c " (group 1 id 5, face + '1') at (0x1e, 0x156), then +10 "Hair %s " (id 6 with id 0xb / 0xc = A / B),
  then +10 "Size %s " (id 7 with ids 8 / 9 / 10 = S / M / L); stats "%4d" of table 0x1037bb10[(race * 6 + job) * 7 + i]
  at (0x54, 0xd8 + 16 i). Checked against retail: Hume F job 0 = 8 7 6 7 5 5 6, Taru M job 1 = 6 7 8 6 7 6 6.
- Glyphs FUN_102308d0 (lobbywin sprites, chmkfnt texture): '0'-'9' -> 12.., 'A'-'Z' -> 22.., 'a'-'z' -> 48..; SJIS
  pairs with second byte 0xBE / C3 / C7 / CE / D5 / C8 -> 0xa0..0xa4, 0xa7; other bytes advance 6; advance = sprite x extent.

### Help line (lobyhelp FUN_10236b40)
- Text = table[+0x2c]: creator steps set +0x2c = step + 0x13 -> group 8 0x6b..0x6f (race..job), group 0x1b id 4
  (name: "Please enter a name (or press the numeric keypad's + key ..."), nation step 0x1a -> group 8 0x72
  (0x1f -> 0x77 when DAT_10623ac0+0x24 != 1, not understood). The old "Enter a name for your character." was invented.
- Drawn at window y + 0xa0 (the help bar text slot). Width <= W - 16: centred. Else the string becomes four SJIS
  0x8140 spaces + text (format 0x1037c038), waits 0x1e frames after a message change, then moves 2 px a frame, drawn at
  -offset and at width - offset, wrapping at its width. Frames counted at 30 per second *(inf: the default frame rate)*.
- XISTRING (file 48 = group 8): the u32 length's high half carries flags (0x10000 on the %-code strings); dat/msg.rs
  masks it *(inf)*. Before, group 8 failed to load ("string out of range").

### Name window (FUN_1022d9b0)
- Name at window + (0x10, 4) via the text input FUN_101bc850, caret on when frame % 30 > 15; FUN_1022dc60 makes the
  first letter upper case and the rest lower. While the window is active, lobbywin sprite 140 (0x230 / 4) at child 2:
  the slant line, chmkfnt "Namingway" and font cells "Press the + Key to / generate a random name." (the PC text).
  The random name: see "Random names" below.

### Backdrop camera = the dancer camera (FUN_102451f0, every dancer update)
- Game view = dancer camera node matrix A (row-major, translation [3] [7] [11]) rebuilt as D3D rows
  [A0 A1 A2 0], [-A4 -A5 -A6 0], [-A8 -A9 -A10 0], [-0.1 p, 1] with p = A^T t (0x1037ca2c = 0.1); projection [0], [5]
  from the dancer's (DAT_10957c70 +0x2ec / +0x300). So dancer (x, y, z) = 10 x zone (x, -y, -z): the dancer origin
  is the zone-133 origin and the character stands on its ground; the zone moves with every performance camera.
  The start camera FUN_1001d930 / 950: eye (0, -5, 40), target (0, 0, 0) (shown before the first dancer loads).

### Ground shadow (FUN_10297e20, from the dancer pass; traced by a sub-agent)
- Planar: shadow group type 4 on light 4 (FUN_10268300(4)); every shape with shapeFlags 0x40 casts (all creator
  shapes). Light 4 is not camera-attached: L = (0.30902, 0.95106, 0) (rotation (0, pi/2, 1.25664)). Shadow matrix
  FUN_1028dc40 with the plane y = 0 (gx+0x12c): p' = (x - y Lx/Ly, 0, z - y Lz/Ly). Untextured, colour 1 - c with
  c = background sun colour / 4, blend ZERO / SRCCOLOR, no Z test, stencil EQUAL 0 / INCR so a pixel darkens once; drawn
  before the model. Ours pins its depth near the far plane with LESS instead of the stencil *(equivalent, inf)*.

### Size and body scale
- FUN_102460b0 stores the size at scene+0x18 and scales the body (item +0x2a) by 0x1037cc80[race * 8 + face]; the
  body channels' translation gets 1 / scale (FUN_10246aa0), so the body scales about its root; the head item is not
  scaled. Hume M faces 3 / 4-6 = 0.96 / 1.04, Hume F 0.96 on faces 0, 3, 7, Elvaan M face 6 0.96, Elvaan F 0.96 on
  faces 0, 1, 3, 4; others 1.0. Size S/M/L never changes the preview (retail too). Sent: 0x21 body byte 57 (LSB
  login_helpers ref<uint8>(buf, 57)); unit test net::lobby::create_tests.

### Nation step (traced by a sub-agent, then implemented)
- FUN_1022ea40 (chdummy, mode 1 on the town step): 10-frame settle after the highlight changes, 'ffot' of file
  33193 (op 0x0f to black over 60 ticks), FUN_1023ade0 / FUN_1023ae20(n + 1) -> file 0x17 + n + 1 = 24 / 25 / 26,
  type-7 "main" (op 0x7b zone 231 / 235 / 239) -> "loop" -> mov1 for ever, then 'ffin' back over 60 ticks. No op
  0x7e: lighting from the zone's weather at the scripted clock. No crossfade between nations; music 0x78 stays.
- Text FUN_1022e7b0, every frame from the cursor: group 8 title 0x1d / 0x28 / 0x33, body 0x1e / 0x29 / 0x34; body block
  centred in (0, 0, W, H) (lines left-aligned, 16 + 4 px), title centred with its top at H/2 - h/2 - 24.
- Client: flyover::FlyoverData::load_file(24 + n, "mov1"), Flyover::unfaded (no fade op in these movies), restart
  when mov1 ends; the black fade is drawn under the 2D layer. Kept behind the confirm (FUN_10233b50).
  Not modelled: op 0x51 screen flashes.

### CPU (creator race step, live, 1280x800 window on a 144 Hz monitor; main and render threads)
- Before: ~100 % of one core. The pose upload was the cost: 56580 per-corner vertices (2.5 MB) a frame through
  mapped_at_creation buffers took 33 ms (16 ms with queue.write_buffer; this GPU's mapped memory writes at ~250 MB/s),
  plus per-frame skinning, texgen, bind groups and buffers, all at the monitor rate.
- Now: pose (skin, texgen, upload) only when the 30 fps performance frame changes; bind-pose tangents and inverse binds
  cached (SkinPrep); passes per vertex and drawn indexed (11708 vertices, colours 8-bit), one vertex / index / uniform
  buffer through a StagingBelt, texture bind groups cached; the creator screen redraws at 30 fps (WaitUntil in
  about_to_wait) *(inf: 30 fps = the client default)*. After: 12.9 % (race step), ~17 % with the nation flyover.
- Test runs use FFXI_AUDIO_DEVICE=alsa:null: cpal's thread spins at ~100 % on that device; excluded from the numbers.

## Select Character screen: camera, name list, info panel, Options, prompts, zone names (2026-10-21)

Decompile: all.c / all.asm (FFXiMain), constants read from the unpacked DLL. Research notes: facts at
the end of this entry. Inferred items are marked *(inf)*. Offscreen: `select-shot` (now drives client/select.rs:
`--chars N --slot K --hold F --frames F --close --ui list|options|slots|login|delete|reset|settings|ok|rename --delete
--rename K --unusable K --zone Z`). Shots in scratchpad select/ (s*.png offscreen, L*/M*.png live on lnxtest01).

### Frame rate (FUN_100889d0, the frame loop at 0x100124xx)
- The frame loop sleeps until the ticks since the last frame reach DevCtrl +0x30; FUN_100889d0 sets it, always to 2
  (or 4), DAT_10350210 = 2 at load. So retail draws 30 frames a second of 60 Hz ticks, and every "frame" counter in
  menu draw code counts at 30 Hz. This confirms the earlier *(inf: 30 fps)* notes (help scroll, creator).

### Camera (FUN_10238580 setup, FUN_10237a80 move, FUN_10238250 step, FUN_102372c0 refresh)
- Opening: camera slot (+0x14) = cursor = 0 (FUN_102371c0; kept only when DAT_10623ac4 == 1, not modelled), eye =
  slot 0 far + (0,-1,0), target = slot 0 feet + (0,-1,0), both curve parameters 1.0: the full-body shot holds.
- Move to the cursor (force 0 when the cursor moved, returns if it did not; force 1 = refresh, returns when the
  camera's slot is empty or its point was already read). Head = actor vtable +0x1c4 (7, &p) - feet, latched at
  E+0xa8; (0,-1,0) without it. d = new - old, close = |d| in {0, 1, 15}:
  eye mid = close ? (old.far + new.far + oldHead + newHead) / 2 : centre + (0,-2,0);
  eye end = (point valid ? new.near : new.far) + newHead;
  target mid = centre + 0.8 (X - centre), X = close ? (current target + new.feet + newHead) / 2 : feet of slot
  min(old, new) + |d| / 2 (the 0.8 pull applies to both cases);
  target end = new.feet + newHead. Curves P0 = 2 cur - mid, P1 = mid, P2 = 2 end - mid (uniform quadratic B-spline).
- Step: c = L * -1/75 (0x10331e10 is negative), a = L/2 - |P0P1|, b = |P0P1| + 2 a t; t += (sqrt(b^2 - 4ac) - b) / 2a,
  or -c / b when |a| < 0.01; clamp 1. Constant arc speed L/75 a frame over the modelled arc L/2: 38 frames (1.27 s).
- Refresh: +0x28 counts draws; any message to the list zeroes it; past 0x95 the move is retried with force 1 if
  the cursor slot has an actor. Cursor moves call the move only onto a slot with an actor.
- Ring centre dropped onto the ground like the slots. Point 7 = rest bone transform x point offset, facing x size
  scale (as attach_point): Hume M rest (0.165, -1.322, 0) x 0.95..1.05 (unit test select::point7_is_the_chest).
- Client: client/select.rs SelectScene steps whole 30 Hz frames from real time (any frame limit); reset() on every
  opening of Select / Delete (FUN_10238580 rebuilds the scene). Unit test select::glide_is_constant_speed.

### Name list (dbnamese, registry 312 flags 0x1002e: unscaled, frameless)
- FUN_102371c0: window at ((1 - s/2) W - 640, (1 - t/2) H - 480), s = t = 0 *(inf: no writer found)*. Sprite 78 (all
  cells) at the origin; children 1..16 at origin + (304 / 480, 242 + 18 k), sprite 77 each: used 0x80808080, cursor
  0x80805020 at -1 px, empty (state 5) 0x30808080, cursor on empty 0x40402810 at +1 px. Hand anc_s at the cursor
  child *(inf)*. Links from the layout: up / down through 1..16, right / left between columns (links[4] / [5]).
- Names: FUN_102374a0 -> FUN_101c04c0 = the fontshp sprite font (not the game font), fitted to the child width 128:
  pen starts at 8, at the limit the rest becomes an 8 px piece (the ellipsis sprite 0x6c *(inf)*). White
  0x80808080, yellow 0x807f7f00 (E+0x5c must rename), grey 0x80505050 (E+0x60 cannot use).
- The list is filled by FUN_102333b0 from the lobby's character table: status 1 or 2 and a name other than " "
  takes the next entry (empty slots take none), E+0x60 = status 2, E+0x5c = renamef, level 0 shown as 1, area =
  group 4 by zone (zone_no | (zone_no2 & 1) << 8) or "unknown". +0x20 (content IDs purchased) counts every status-1
  slot, named or not; +0x24 (registered) the named status-1 ones. Our List::new does the same from LSB's 0x20
  (world name = LSB main.SERVER_NAME, "Nameless" by default). Unit test select::list_compacts_and_counts.
- Extra draws (FUN_102372c0): lobbywin 143 skipping cell 0 at (0, 0) (the small logo at 32,32); the style frame at
  (0, -16) W x (H + 32), tint 0x20808080 (FUN_1022a290; barely visible, as the 25 % alpha suggests); the info panel
  when the cursor slot is used; the count lines.

### Info panel (FUN_102374f0) and count lines (FUN_102376b0)
- Base y = ftol(-0.8258929 H) negated (H = 800: 660). lobbywin glyph font: name (16, base - 144); labels group 1
  ids 0..4 (World Race Job Level Area) at x 16, values at x 60, rows base - 108 .. - 36 step 18. Values: world name,
  group 6 race - 1, group 3 job, "%d" level, group 4 area.
- Group 4 = file 0xd8aa (55466), loaded by FUN_1014d2b0 for every language: short names ("SSandOria", "Jugner"),
  which suit the glyph font (letters and digits only). Group 5 = 0xd8a9 (55465), the full English names.
- Counts: fontshp at (W - 640 + 400, 35 / 51 / 67), strings in FFXiMain .data 0x1037c1ac / 0x1037c188 / 0x1037c164,
  singular 0x1037c140 when the difference is 1. Other languages draw numbers and a sprite (not done).

### Input and prompts (FUN_102378f0, FUN_102370d0, FUN_10238ea0, ptc6yesn FUN_10231f50, ok FUN_102319a0)
- Enter on a used slot: SE "0002"; then status 2 -> FUN_10233c80(0x74) = FFXI-3116 in the ok window; renamef ->
  ok window with group 8 0xda, then chmkname (help 0x18 = group 0x1b id 4), ptc6yesn type 5 "Register "%s"" +
  0xb0 (No highlighted; No returns to the name), then LSB view 0x28 (char id @28, name @36, reply 0x03; unit test
  net::lobby::rename_lands_where_lsb_reads_it) and the login; names under 3 letters -> FFXI-3110. Otherwise type 0xd
  "Log in with "%s"?" with Yes highlighted. Empty slot: SE "0004". Escape: SE "0003", back to the title.
- Error popups (FUN_10017310): table at 0x10345800, {code, kind, group, id} until 9999; kind 2 shows "Error code:
  FFXI-%04d" (group 7 id 1), a line break and the message (3116 = group 7 0xd, 3117 = group 0x1b 0; lobby codes
  3201..3339 are there too). Codes not in the table: the first line only (FUN_10017380).
- ptc6yesn: centred by FUN_101179a0 ((W - 512) / 2, (H - 448) / 2 added), frame = window + (-256, 0) 512 x 144,
  sprite 95 from cell 1, Yes / No children (sprites 97 / 98, links toggle), warning icon child 3 (hidden for the
  chswin prompts, a5e0 = 1). Text: frame rect clamped 16 px inside the UI area, x0 + 0x30 for all languages but
  Japanese, 28 px off the bottom, laid out by FUN_1011a1a0: a block of 16 px lines centred when it fits, else from
  the corner, wrapped at spaces. Lines by type: 0xd group 10 0x52; 4 group 10 0x29 + group 8 0xae (now also the
  delete prompt, No highlighted); 10 group 0x1b 6; 0xb / 0xc group 8 0xc7 / 0xc9 + 0xec / 0xed (server) or 0xc8 /
  0xca (slot %c), then a blank and the stored file's details (0xee / 0xcb), which need PlayOnline storage and are
  not drawn. menu ok (39542): same centring, frame + (-256, 0) 512 x 208, windowps 104, OK child (142, 182).
- Escape in a prompt answers No *(inf: the result -1 path of FUN_10233cb0 was not traced to a key)*.
- Ctrl / Alt + C (key function 0x3f = DIK_C | 0x10, FUN_102370d0) on a used slot, select only: type 10 "Reset the
  settings file ..." with No highlighted (FUN_10239700 sets +0x14 = 1); Yes -> FUN_101bb470 -> 0xdf / 0xe0. This
  client keeps no settings file, so Yes shows 0xe0 "Unable to delete settings file. File not found." *(inf: the
  file-missing path)*.

### Options (chfwin) and file slots (chswin)
- chfwin (registry 314 flags 0x80002, handler 0x10623af4) opens with the list and stays drawn; flag 0x80000 keeps
  the cursor highlight off while it is not focused (FUN_101144b0). Anchored right: (W - 512 + 368, 84), sprite 216
  ("Options", "+ : Settings Management"), children Load (220) / Save (221); help lobyhelp 0x31 / 0x32 = group 8
  0x102 / 0x103. Opened by message 8 on a used slot (right button inside the list, FUN_102370d0; numpad + per the
  caption and key function 0x11, *(inf)*), SE "0013"; empty slot buzzes. Escape / message 8 close it (SE "0013").
- Enter: chswin (registry 315, sprite 218 "File Slot", children Server, Slot A..D = 222..226) in mode 0 load /
  1 save (FUN_1023a8f0); help = lobyhelp 0x33 + item - 1 + mode * 5 (table 0x10331df0) = group 8 0x104..0x10d.
  Enter -> af0 +0x31 (load) / +0x30 (save) = slot -> the prompt (No highlighted) -> FUN_102398a0 (PlayOnline server
  or the POL HDD files FFXI%d.DAT). Neither exists against LSB / this client: Yes shows retail's not-found results,
  0xef "Unable to save settings file. File not found." / 0xf0 "Unable to load ..." *(inf: the -1 path)*.

### Zone names everywhere
- FUN_101c2090(zone, mode): mode 1 = group 0x14 (language slot 0x10, English file 55465), mode 0 = group 4 with a
  group 0x14 fallback. Map help (helpwind slot 2) uses mode 1; the select Area uses group 4 (short); the zone-in
  "=== Area: %s ===" uses group 5 (55465 too in English).
- topbar-shot --map now looks the name up in 55465 ("Jugner Forest" for 104; t_map_jugner.png) instead of "zone N".
  Missing names log an error: the live map help (once per zone), topbar-shot, the area line (which keeps retail's
  "=== Area: %d ===" string 0x10356a44), and the info panel (retail's "unknown").

### Live (lnxtest01: Tuxedo, Lnxtest, Lnxcsfix; lobby only, never Yes on login or delete)
- L01 opening far shot, L02 the refresh after 150 frames (5 s) gliding onto Tuxedo's chest, L03 / L04 a neighbour
  move, L06 the cursor on an empty right-column slot with the camera left on Lnxcsfix, L07 numpad + Options, L08
  chswin, L09 / L10 the save prompt and its not-found result, L11 Ctrl+C reset prompt, L12 / L13 the login prompt
  and No, M01 right click Options, M03 click on a slot -> prompt, M04 click No, M06 reopening resets to slot 0's far
  shot, M07 / M08 the delete screen and its type-4 prompt with No highlighted.

### Not done / open
- The delete flow's second confirmation (ptc9dele, FUN_10233c00) is not shown.
- FFXI-3117 (five failed user-file operations at login) has no counterpart: our login is one request, and a lobby
  error still returns to the login screen with the status line, as before.
- The rename flow is implemented but untested live (no character with renamef; the DB was not touched).
- chswin's file details line; other languages' count lines; DAT_10623ac4 (keep the cursor on reopening). Since done:
  the creator confirm ("Creator: the Register prompt and the name check").

From the research notes:
- The list object DAT_10623af0 (vtable 0x1032a318, 0xb98 bytes); slot i's entry E(i) = +0x34 + 0xac i: +0x00 area name,
  +0x10 character name, +0x20 world name, +0x30 handle, +0x34 used, +0x40 race (1-based), +0x44 job, +0x54 face, +0x58
  level, +0x5c must rename, +0x60 cannot use, +0x64 look (8 x u16), +0x74 actor, +0x78 feet, +0x88 near eye, +0x98 far
  eye, +0xa8 the head-point latch. Camera state: +0xaf8 / +0xb00 the curve parameters (double), +0xb08 ring centre,
  +0xb18 target, +0xb28 eye, target curve +0xb38 / +0xb48 / +0xb58, eye curve +0xb68 / +0xb78 / +0xb88. The camera
  (DAT_10443fe4 + 0x50): eye +0x44 (FUN_1001d930), target +0x50 (FUN_1001d950; stored only when not on the eye).
- Scene FUN_10238580 (select 1, delete FUN_10230a10 0): zone 133 (FUN_10184380(0x85)), weather "suny" (FUN_101804d0), no
  scheduler or camera file. The ring centre (0, 0, 0) is dropped onto the ground (FUN_1017a390(x, y - 1, z, 100)); slot
  i at angle (i + 1) pi/8 (0x3ec90fda), radius 4, dropped the same way; yaw = -atan2(-z, -x) (facing the centre); near
  eye = feet - rotY(yaw) (-4, 0, 0) x 0.35 (1.4 in front), far eye = feet + 2 (near - feet). Actors (FUN_100a9cd0) at
  the feet, the model from E+0x64 / +0x40 / +0x54 (FUN_100aa1f0), the default idle; no idle variation, orbit or sway.
- Point 7 (rest pose, offset from its bone) by skeleton: Hume M 7072 (0.165, -1.322, 0) bone 50; Elvaan F 16600 (0.145,
  -1.415, 0) bone 55; Taru 19776 (0.129, -0.481, 0) bone 5; Galka 26352 (-0.004, -1.701, 0) bone 38 (point 2, the plate:
  -2.0 / -2.4 / -1.3 / -2.6). It is the upper chest (3 neck, 5 / 6 head). With focal 350 (the camera ctor; the lobby
  does not change it *(inf)*) fov_y is 57.5 degrees, about ±0.77 around the chest: Hume M 0.55..2.09, Galka 0.93..2.47,
  Taru the whole body. Point 7 is in world space, so it carries the actor's size scale (FUN_1002b5c0); there is no other
  per-race code.
- FUN_10238250's 0.05 argument is unused; L = |P0P1| + |P1P2|; constants 1/75 (0x10331e10), 0.5, 4.0.
- Login: Yes -> FUN_100d8e50, tried up to 5 times, then error 0x75 (FFXI-3117); success fades out and returns 1. Escape:
  cursor -1, fade out, return -1.
- Delete (FUN_10230a10): ptc6yesn type 4 (No highlighted), then ptc9dele (FUN_10233c00, cursor default 2), then the
  delete and message 0x83.
- Help: rename step lobyhelp 0x18 = group 0x1b id 4; delete 0x12 = group 8 0x6a. Our "Connecting to the server..." busy
  line has no retail source found *(not traced)*.

## Random names in the creator (2026-10-23; 30261006_0: FUN_10235310, FUN_10238330, trigger FUN_102384d0)

- Num+ (DIK 0x4e, FUN_10124070 press bit) on the name step sends the window message that asks for a name. Two raw
  DAT files of 16-byte NUL-padded lowercase words, grouped by length: 0x7c06 (31750, ROM/68/2.DAT) 1410 adjectives,
  0x7c07 (31751, ROM/68/3.DAT) 981 nouns, read asynchronously (FUN_101c4820, callbacks 0x102374a0 / 0x102374f0 set
  the done flags DAT_10668fdc / fe0; buffers DAT_10668f00 noun, DAT_10668ee8 adjective).
- Noun = record rand() % 981; its length class = the first index where the running sum of weights 0x103873f8 {2, 56,
  149, 171, 173, 169, 127, 81, 34, 17, 2} exceeds it; budget = 10 - class. r = rand() % (2^(budget+1) - 1);
  adjective class = 1 when r == 0, else ftol(ln r x 1/ln 2); adjective = rand() % counts[class] + offsets[class]
  (0x10387424 {21, 74, 153, 220, 264, 317, 190, 99, 51, 12, 9}, 0x10387450 {0, 21, 95, ..., 1401}).
- Name = adjective + noun when shorter than 16 letters (else truncated to 16, then dropped by the < 16 test), then
  FUN_101ba240 (a validity check, not traced; ours skips it) and into the text input, which capitalises it.
- Ours: creator::random_name with getrandom standing in for rand(). Live: "Attentivepond", "Lovelessharrier".

## Title buttons: sounds and the press animation (2026-10-24)

FFXiMain 30261006_0; more detail at the end of this entry.
- loby2win (FUN_102405f0): arrows / mouse onto a button 0001; Enter or click 0002 and the title locks (+0x1c, window
  +0x5d) until the screen changes; a disabled Select / Delete 0004 (Create never refused); Escape moves the cursor to
  Back with 0001 and does not leave. Config gives the title back when lobycwin closes (FUN_102406d0).
- Ours lost the 0002s when the lobby fade moved screen changes out of the UiSnap diff; now explicit. The creator's
  race-step Escape back to the title plays 0003 (FUN_10237730) for the same reason.
- Press animation FUN_10119fb0: window +0x5e = 9 on every Enter (generic handler), counted down by ticks; while > 0 the
  button sits +1, +1 instead of -1, -1; a taken press draws the button gold 0x80805020 and two gold rings, M = 0.625 N,
  D = (N - M) / 2, t = N - c, e = t - D k: scale 1 + 0.3 e / M, alpha 128 (1 - e / M), k = 0 the cell's blend, k = 1
  blend 0x44, centred by the whole scale (retail's off-centre quirk at W != 1024 kept). N = 9 on the title, 20 in
  generic windows (not done yet: the character list rows, Config pages, the login screen).
- The action does not wait: the fade-out starts on the press frame.
- title-shot: FFXI_TITLE_PRESS=c draws Select Character pressed at counter c.

From the research notes:
- Addresses: FFXiMain 30261006_0, 2019 ones in brackets.
- Window events: 1..4 arrows, 5 Enter (and the left click *(inf: the click path in FUN_10125360 not traced to the
  end)*), 6 Escape, 8 right button / Numpad +, 9 the mouse moved the cursor onto another child (FUN_10118db0, only
  when the child changed). The generic handler FUN_10118260 [10114f40] runs first, then the holder's vtable slot 6.
  Every lobby holder clears +0x84 / +0x85 / +0x86 in its open hook and plays the sounds itself: title FUN_1023fe40,
  dbnamese FUN_10241910, the ptc6yesn-type prompts FUN_101646a0 / FUN_10164430 / FUN_10164730 / FUN_10164350, ok
  FUN_10166300.
- loby2win: holder DAT_10669050, registry 0x10375a04, flags 0x1002e (2 Escape does not close, 8 no open / close
  animation, 0x20 frameless); handler FUN_102405f0 [10235ec0]. While pressed (+0x1c) the handler ignores everything,
  and the generic handler drops all but event 6 while +0x5d is set. Delete with DAT_10456a4c bit 0 gives 0004 and
  draws 0x80202020 *(inf: the flag is only ever zeroed in this build)*. Escape: cursor 3 (Back), window cursor child
  4, FUN_10118170, FUN_10124b70 *(inf: puts the pointer on the new child when the mouse is in use)*.
- After the press the title loop FUN_102406d0 returns (FUN_1023e4d0 waits on +0x1c); Select / Create / Delete / Back
  run the fade-out FUN_1023e570 ('sfot' + 'ffot', then FUN_1023e5b0's 34 frames) and close loby2win / loby1win. Create
  also calls FUN_10037a70(0x1e) when DAT_10456aa4 == 0 *(inf: a sound-system command 9 to the music, FUN_1024c080(9,
  -1, 0x1e); not followed)*.
- loby1win (holder DAT_106690a0, FUN_10245230 [1023ab10]) has the same shape with a list of three items (+0x1c + 4 i
  enable flags): 1 / 2 / 9 0001; 5 0002 and lock, or 0004 when disabled; 6 the cursor to item 2 with 0001 *(inf: a
  second button set ours does not show; no caller traced)*.
- Other prompt holders like ptc6yesn: FUN_1023c4f0 and FUN_1023d440 (3 / 4 / 9 0001, 5 0002), FUN_1023d2e0 (a
  countdown prompt: 5 on child 1 checks key function 0xa6 -> 0004 / 0002). dbnamese event 8: chfwin takes the focus
  with 0013 (0004 on an empty row). The hn* windows (hnbackwi, hncansel, hnyesno, hn1exist ...; FUN_1023ec90,
  FUN_1023f700..1023fb50) are other lobby lists; FFXiMain has no login dialog.
- FUN_10119fb0 [10116c90](window, sprite, x, y, sx, sy, N, c), RET 0x1c: with window +0x99 set, sx / sy become
  FUN_101601d0's scaled-window factors *(inf: the 0x100000 registry flag; no lobby window has it)*. The base at (x,
  y), tint 0x80805020, not centred, blend 0 (FUN_1011fc80 [1011c590]). Ring k: alpha = ftol(128 (1 - e / M)), tint
  alpha << 24 | 0x805020, centred: x -= ftol((sx s - 1) |x1 - x0| / 2), y likewise, with the sprite's +0x20 / +0x22 /
  +0x24 / +0x26 *(inf: its bounds)* (0x1011fcec..0x1011fd62). Constants 0.625 @0x1032d444, 0.3 @0x1032b15c, 128.0
  @0x1032ae60.
- Title draw FUN_10240030: sprite 0x103885a4[i] enabled / 0x103885ac[i] disabled (127 / 129 / 131 / 133 / 184 and 128
  / 130 / 132 / 133 / 184), rect FUN_10118900(&r, i + 1, 1, 1), scale (W / 1024, H / 768); not the cursor 0x80808080;
  the cursor 0x80805020 (+1, +1 for the 9 ticks after a refused Enter too); pressed: FUN_10119fb0(N 9, c = +0x5e).
  After the rings the pressed button stays gold at -1, -1 until the fade closes the window.
- Frames at 30 fps (c: button, ring k0, ring k1): 9: +1, s 1.000 a 128, none; 7: +1, s 1.107 a 82, s 1.017 a 120; 5:
  +1, s 1.213 a 36, s 1.123 a 75; 3: +1, none, s 1.230 a 29; 1: +1, none, none; 0: -1, none, none *(inf: whether the
  press frame draws c 9 or already 7 depends on the update / draw order)*.

## Lobby: fade waits, the list press, the prompt, login sounds (2026-10-24)

- Lobby fades: the next screen starts 34 frames after the fade-out began (FUN_1023e5b0; 68 ticks at the lobby's
  30 fps), and the faded-in screen takes no screen change for 8 frames (FUN_1023e550; 16 ticks). Ours had the two
  waits swapped (60 ticks of fade, then 8 of our frames).
- dbnamese press (generic handler +0x5e = 9 on a used row only; FUN_101177d0 -> FUN_10119f80): the row sprite 77 and
  its name sink to +1, +1 for 9 ticks with the tail of the N = 20 rings; the cursor row's name otherwise sits at -1, -1
  with its sprite (FUN_10241a10).
- ptc6yesn (FUN_1023d050, user: copy retail): Left / Right 0001 every time, Up / Down nothing, Enter 0002 for Yes and
  No alike, Escape nothing.
- Our login screen (not retail): the generic window sounds, 0001 on focus moves and Escape (to Exit), 0002 on an
  enabled action, 0004 on a disabled one.

## The gray select screen after a relog: window frame styles (2026-10-25)

- The user's characters with window style 1 (config 0x12, file 14 + k) broke the select screen after a logout: the lobby
  gray (0x808080) with "menu    newtex" over it, the text only. GameUi::set_style puts a style's images into the one
  image table the lobby and the game's windows share (and replaces them in the UI renderer by name); style 1's images
  include names the lobby screens draw (the select frame's newtex, opaque in that style, over the scene). Nothing put
  them back. Retail loads style 0 at startup (FUN_10159a70(.., 0)) and its lobby draws from the lobby's menu files.
- Now set_style keeps the first image it replaces under each name, and App::to_login (every way back from the world)
  calls GameUi::reset_style: those images return, style 0's sprite library is the style again.
- Repro: any character with "0x12": 1 in config.json game.characters; log in, log out, Select Character. Test
  characters Lnxcsfix / Tuxedo had no style set, which is why the drive's runs never showed it.
- The logout destination (lobby Config children 2 / 3, config 0xac; help group 8 0xf6 title screen / 0xf7 character
  selection) is stored only. Retail: the teardown after a logout sets DAT_10623ac4 when 0xac != 0 (FUN_10236150); the
  title loop then returns Select Character at once (FUN_10235fa0) and the select screen keeps its list cursor
  (FUN_102371c0, the flag cleared after). Only the title's Config has the option (no in-game Config page carries 0xac;
  group 14 has only the main menu's Log Out texts). Ours goes back to the login screen after a logout: not retail,
  which returns to the title without the password.

## Remember password on the login screen (2026-10-25)

- Ours (retail's PlayOnline kept the password): a row under the login window's fields, the game font's box (U+25A1,
  filled U+25A0 when on: Shift-JIS 81A0 / 81A1) and "Remember password", focus 4 between the fields and the
  actions (Up / Down / Tab reach it; Enter, Space or a click toggles it; the hand points at it). The window grew to
  162 px and now stands centred between the title logo's foot and the copyright line (y = 0.65 H - 81), which the
  140-px one covered at 600 lines.
- Saved only by a login that worked: config `saved_password` = hex(nonce 12 | ChaCha20-Poly1305 ciphertext and tag)
  over the password, the associated data "server\0account" (a password opens only for the server and account it
  was saved for); the 32-byte key is random, in its file (data dir `secret.key`, or beside an FFXI_CONFIG copy;
  mode 0600 on Unix), so a copied or shared config carries no password. src/secret.rs. Unticking clears it at once;
  the next login screen fills it in with the cursor on Log in. The one-time code is never kept.
- Live (test config): typed, ticked, logged in (the config then held 88 hex digits and no plaintext, the key file
  0600); the next start filled the password and Enter reached the title menu; unticking emptied it.

## Creator: the Register prompt and the name check (2026-10-26)

Retail: FUN_10239720 (the prompt FUN_1023e370 / FUN_1023d050, the lobby op
FUN_1023b550). client/mod.rs (the creator block, `CreatorNext`, Task::NameChecked / Created), net/lobby.rs
(`check_name`, `Refused`, `refusal`), select.rs `register_text`.
- The creator has one yes / no: ptc6yesn type 5 after the nation, `Register "Name"` / `and begin play?` (8 0xaf /
  0xb0, as the select screen's rename), warning icon shown, cursor on No; Left / Right 0001, Enter 0002 for both
  answers, Escape nothing; the mouse as the select prompts. Behind it the nation emblem stays and chmktown (list and
  text) is gone; the help stays 8 0x72. No: chmktown again on the chosen nation.
- Yes: view 0x21 alone (op 3), then menu ok "Player data registered." (8 0x82); OK logs in with the new character.
  Not in the new list: 0x82, then FFXI-3117, then out to the title. Refused: the error popup, the name cleared, the
  race step (0x14b leaves).
- The name check (view 0x22) goes where retail's world step ends (since: "Creator: the world step"): passed -> the
  nation step, refused -> FFXI-3000 + code and the name step. Before it: an empty name buzzes (0004), under 3
  letters FFXI-3110. LSB keeps the checked name in the session for the 0x21 (view_session.cpp case 0x22 / 0x21).
  The invented "Names are 3 to 15 letters." line and "Create this character?" are gone.
- The job step stops with menu ok 8 0xc6 (all 16 content IDs used) or 0xd8 when no status-1 slot is free
  (FUN_1023dbb0 +0x24).
- Escape on chmktown starts over at the race step, the choices kept (ours went back to the name step).
- Lobby refusals are typed now (`Refused(code)`; the text as before) so a caller can tell a refusal from a broken link.
- Live (lnxtest01, 2026-10-26): empty name buzz; "Ab" -> FFXI-3110; "Lnxtest" -> FFXI-3313 "The character name you
  entered is unavailable."; "Lnxconfirm" -> nation step; the prompt on No with the emblem; No -> chmktown on San
  d'Oria; Escape -> the race step; Yes -> "Player data registered." -> OK -> logged in, the San d'Oria opening played
  out. The test character was deleted afterwards (delchar.py).
- Not done: child 3's element state 0x10. Since done: netwait / netbar ("Lobby: netwait and netbar"), chmkserv /
  chmkpass ("Creator: the world step").

From the research notes:
- Addresses (current / 2019; the creator matches call for call): the creator FUN_10239720 / FUN_1022ef00; ptc6yesn
  open + modal FUN_1023e370(type, 0, text, default) / FUN_10233b50, modal wait FUN_1023e4d0 / FUN_10233cb0, draw
  (vtable 0x10335670 +0x10) FUN_1023c750 / FUN_10231f50, handler (+0x18) FUN_1023d050 / FUN_10232850, open callback
  (+4) FUN_10164580 / FUN_1015d900, cursor init (+0x14) FUN_10164610 / FUN_1015d990; line join FUN_1023c040, text
  block FUN_1011d7f0; "menu    ok" FUN_1023e0c0 / FUN_102338a0; the error popup FUN_1023e4a0 / FUN_10233c80; the lobby
  op FUN_1023b550 / FUN_10230d50; chmktown handler / draw FUN_102390d0 / FUN_10238fd0; the nation emblem FUN_10238f50;
  chmkname FUN_10238500; logging in the new character (op 1) FUN_1023fbf0 / FUN_102353d0.
- FUN_1023e370's four callers: 0x1023a8d0 the creator (type 5), 0x10243be2 the select screen's rename loop (type 5),
  0x10243a47 the select screen's login prompt (type 0xd), 0x1023b2e8 the delete prompt (type 4). ptc6yesn texts with
  a5e0 == 0: type 4 = 10 0x29 + 8 0xae, 5 = 8 0xaf + 8 0xb0, 0xa = 0x1b 6, 0xd = 10 0x52, 0..3 / 6..9 fixed lines (8
  0xa4..: debug and virtual-mode prompts), 0xb / 0xc set a5e0 = 1 (the settings files).
- Step variable DAT_10668fe8: 0 race, 1 face, 2 hair, 3 size, 4 jobs, 5 name, 6 world and Gold World Pass, 7 leave the
  step loop; the chmktown loop after it holds the prompt.
- Child 3's element state 0x10 (not done): the open callback FUN_10164580 calls FUN_10118b60(0x10, 3) (->
  FUN_10119970) for every prompt; what the state does was not traced. The same callback hides child 3 only for a5e0 ==
  1 (the chswin prompts) and children 1..3 for a5e0 == 3. Escape acts only with +0xa5e1 set, which FUN_1023e370 clears
  and the callback sets only for a5e0 == 1.
- Yes: FUN_10114b10(1, 0, 0, name), then op 3 = FUN_1023b550(0, 1, 0, 3, 0); the new slot is polled up to 5 times; the
  caller then logs in with FUN_1023fbf0(1) (the slot at PTR_DAT_103601bc + 0x80). A refusal -2 or 0x14b (FFXI-3331)
  leaves the creator; any other clears the name, world and pass and restarts at the race step.
- During the prompt the help keeps +0x2c = 0x1a (8 0x72), or 0x1f (8 0x77) when DAT_10669050 + 0x24 != 1; chdummy
  stays (the flyover runs on); the emblem closes only at the next FUN_10238f50 or the teardown FUN_1023ac60. Escape on
  chmktown: FUN_1023df00(slot) sets the slot's name to " ", FUN_1023dbb0 rebuilds the slot table, FUN_10037a70(0x1e)
  *(inf: a music fade)*.

## Lobby: netwait and netbar (2026-10-26)

client/netwait.rs, net/lobby.rs (`replies`), game_ui.rs (`netwait_window`, `netbar_window`, `bare_window_off`).
- FUN_1023b550 runs a lobby op under "menu    netwait" (the status line) and "menu    netbar" (progress): op 0 connect
  {1}, 1 log in {1, 3}, 2 delete {1, 5, 0x13, 2}, 3 create {1, 4, 0x13, 2}, 4 name check {1, 0x14}, 5 rename {1, 0x16,
  0x13, 2}. One step-function call per 30 fps frame (FUN_100ed7e0 / 100edfb0 / 100ee160 / 100ee690 / 100ee900 /
  100eeb70 / 100ef020 / 100ee0a0), each may set a group 8 status text; p = (finished steps' N + sub) / the op's
  total (N: 1 -> 21, 2 -> 4, 3 -> 22, 4 / 0x14 / 0x16 -> 10, 5 -> 2, 0x13 -> 4); two pump frames before each step; at
  the end p = 1 for 10 frames, then both close. A refusal (0x04) runs subs 6..9 and closes; a broken link closes at
  once. Step 1 on a live link: "Searching for lobby server." -> "Initializing connection." -> sub 21.
- Ours replays those calls from tables and never passes a wait for a view reply the worker has not read (Lobby.replies
  counts view replies); the worker's Task is parked until the run ends (handle_task), so the screen stays blocked as
  retail's caller does. The login task now also asks for the world list (0x24, step 1 sub 17), as retail.
- netwait: centred as the prompts, the text in the frame clamped 16 px inside, 28 off the bottom (ok_window's path).
  netbar: frameless, centred, lobbywin 77 from the track's left edge at (2p, 0.99) while 0.01 < p < 1.1 (FUN_1011fc80's
  centred scale cancels the (0.5 - p) * 128 shift). Both animate open / closed; no sound, no input.
- After a delete retail shows 8 0x83 (FUN_1023b230; the long "unused options on this ID" notice); ours now too.
- The invented "Connecting to the server..." lines are gone (login screen help, select screen).
- Live (lnxtest01): connect "Connecting to lobby server." -> "Acquiring player data." with the bar; the creator's name
  check and "Registering character data onto the lobby server." then "Player data registered."; the delete of the
  test character with 8 0x83; the log-in with "Disconnecting from lobby server." over the faded-in select screen.
- Not done: retail opens hnbackwi (lobbywin 85) for op 1 and ptcbgwin for op 0 behind the run (ours shows the screen
  below); op 5 is one Task with the log-in (retail: op 5, then op 1); the 3600-frame timeout (FFXI-3113); FFXI-3115
  after a failed refresh.

From the research notes:
- Ops (callers; steps; total): 0 FUN_1023e610, the lobby entry, and again at asm 0x102457d5 on a re-entry (0, 1; 21);
  1 FUN_1023fbf0 (1, 3; 43); 2 FUN_1023b230 (1, 5, 0x13, 2; 31); 3 FUN_10239720 Register (1, [0x14], 4, 0x13, 2; 39 /
  49: 0x14 only when the lobby link is not alive, thunk_FUN_100ed7a0() != 0); 4 FUN_10239720 the name check (1, 0x14;
  31); 5 FUN_102435f0 rename (1, 0x16, 0x13, 2; 39), then op 1 as its run; 6 FUN_10244c30 the world transfer (1,
  0x17, 0x13, 2, 3; 53; only with the lobby state +0x98 == 3). N per step (FUN_100dbac0) also 0x17 -> 2, 0x11 -> 4,
  0x12 -> 2, else 1; steps 0x11 / 0x12 have no caller. Every caller passes param_3 = 0, so a leading [0x13] never
  runs.
- Ops 3 / 4 fill a free slot first (FUN_1023df20; none: both windows close, FFXI-3103); FUN_1023df00 frees it after
  step 0x14 and on any error. Op 5 stores the new name in the slot (FUN_100db810) before the run; on failure the
  caller puts the old one back.
- State object PTR_DAT_103601bc (= DAT_1048fe10): +0x88 the current step, +0x8c the step just finished (-1 while one
  runs), +0x90 100 running / 0x65 done, +0xc the sub-step counter (reset by FUN_100db170), +0x80 the step argument
  (the slot). FUN_100db140 above 200 (0xc9..0xcb) is an error. The step function (FUN_10001b50 -> FUN_100daf30 ->
  FUN_100da750) returns 0 go on, 1 done, -1 error (state 0xcb). The text is the last string any step stored
  (DAT_104ca438, FUN_100f0000).
- The timeout (not done): FUN_100edeb0 counts the step-function calls; past 0xe0f (3600) the step fails with code 0x71
  = FFXI-3113 "Protocol time out error.". Step 1 counts only from sub 14, step 3 only while sub < 10, the others every
  call; 3600 calls are 2 minutes at 30 fps *(inf)*.
- Step 1 (FUN_100ed7e0) by sub (group 8 ids 0..7): 0 "Searching for lobby server." (a DNS lookup, skipped when
  connected), 3 "Initializing connection." (a live link jumps to 21 at sub 5), 7 "Resetting connection.", 9
  "Connecting to lobby server.", 11 "Setting up PlayOnline active content." (a PlayOnline wait at 12), 13 "Setting up
  connection." (view 0x26, wait 0x05), 15 "Acquiring player data." (0x1F, wait 0x20), 17 "Acquiring FINAL FANTASY XI
  server data." (0x24, wait 0x23).
- Step 2 (FUN_100edfb0): "Acquiring character list.", 0x1F, wait 0x20. Step 3 (FUN_100ee160): 0xc4 "Notifying lobby
  server of current selections." (0x07, wait 0x0B; error 0x68 when 0x0B +0x144 == 0), 0xc5 "Disconnecting from lobby
  server." (waits for the server to close the view socket), then the map address (FUN_100e1790); subs 10..21 are
  PlayOnline handle steps (8 0xc..0x15). Steps 4 / 0x14 / 0x16 (FUN_100ee690 / FUN_100ee900 / FUN_100eeb70): 8 0x16 /
  0x17 / 0x18, requests 0x21 / 0x22 / 0x28, wait 0x03 (0x04: subs 6..9, then -1). Step 5 (FUN_100ef020): 0x1c
  "Deleting from Lobby Server.", 0x14, wait 0x03. Step 0x17 (FUN_100eede0): 0x19 "Transferring character.", 0x2B. Step
  0x13 (FUN_100ee0a0): 9 "Acquiring PlayOnline character list.", no LSB traffic. Group 8 0xa, 0xb and 0x1a are set
  nowhere.
- Windows: netwait registry handler 0x10669058, flags 0x10006, layer 3; netbar 0x1066905c, flags 0x10026, layer 3;
  both handlers (vtable +0x18 FUN_1012ac60) empty, no children. netwait's draw FUN_102408a0: windowps 99, one line
  (DAT_10669060). netbar (FUN_10240a70) at (128, 224) + c; drawn when 0.01 < p < 1.1 (0x10329a18 / 0x1033cb1c) by
  FUN_1011fc80(x0 - trunc((0.5 - p) x 128), y0, 2p, 0.99, centred): the quad (x0, y0)..(x0 + 256p, y0 + 15.84). The
  track is lobbywin 81 (caps 8 x 16 at -8 and 256).
- Backdrops (not done): op 0 ptcbgwin (lobbywin 85: a dark 640 x 480 backdrop with the small logo; frameless, not
  animated), lobyhelp open with no text, the 2D layer faded in ('sfin', 24 frames). Op 1 (FUN_1023fbf0): the select
  screen fades out ('sfot' / 'ffot', 34 frames), hnbackwi (the same sprite 85) opens and lobyhelp closes, FUN_1023e510
  fades in 'sfin' + 'ffin' (8 frames), the run, 10 more frames; on success the hn* windows close, FUN_1023fde0, a
  fade-out, hnbackwi closes, 2 frames, the world. Op 2: the delete screen stays (help 8 0x6a); op 5: dbnamese stays
  (help 8 0x69).
- Errors: code = thunk_FUN_100ef920: the link's (view 0x04's u32 @0x20, or 0x65 -> 3101 "Transmission error with lobby
  server.", 0x67, 0x68), else +0x136ac, else 0x71 (3113). In step 1, the main step or op 6's final step 3
  (LAB_1023bb06): one popup, -1. In the 0x13 / 2 refresh after the change (LAB_1023ba96; not done): that popup, then
  FFXI-3115 "Connection to the FINAL FANTASY XI server lost. / Returning to the PlayOnline FINAL FANTASY XI top
  page.", -2. Callers: -2 or 0x14b (3331) leave the lobby; op 1 -1 back to the title menu; op 2 -1 stays on the delete
  screen; op 5 remembers a refused name for 0x139 / 0x142; op 0 also 8 0xd9 "Valid Content ID not found." with no
  slot, and 8 0xd7 after an expansion bit check.
- Another user: FUN_10244aa0(handle, text) opens both with a fixed text and p = PlayOnline FUN_10310934(handle) x
  0.01, closing at 100 with no hold: the chfwin / chswin "Server" slot's settings load (FUN_10244990: 8 0xf1, then
  0xf3) and save (FUN_10244b60: 0xf2). It needs PlayOnline storage.
- Unclear: what the PlayOnline calls return under xiloader (step 3 sub 14's flag 0x8000 branch; ours takes 14 -> 15 ->
  22 *(inf)*); the step rate (one call per frame, taken as 30 fps); netbar above netwait and the input block (open
  order and focus, not traced); error 0x68's 0x0B field +0x144 and the 0x6c / negative path of FUN_1023be30; the 0xd7
  expansion bit; which dbnamese key sets +0x2c (op 6) and FUN_1023fde0's role; ptc8lice (the licence before op 0) and
  ptc9dele (the second delete confirm) are not done in ours.

## Creator: the world step (2026-10-26)

client/creator.rs (`WorldStep`, `WorldAct`, draw_ui), game_ui.rs (`WorldView`, `world_step`, `window_bare_frame`,
`name_entry`'s active flag), mod.rs (`creator_world` / `creator_passed` / `creator_refused` / `creator_checking`,
`CreatorNext::World`, Task::NameChecked), net/lobby.rs (`worlds`, `check_name(name, world, pass)`, `check_body`).
- Retail's step 6 (FUN_10239720) sits over our step 5: Enter on a name (0002) opens chmkserv and worldsel. The rows
  are the 0x23 worlds 1..=200 not "unknown", shuffled on every open (FUN_1023d6c0 mode 0); none -> FFXI-3103 and out.
- Windows keep their offsets from chmkname (FUN_10119110 from P = (32, 32)): chmkserv +4 below its layout, worldsel and
  chmkpass +8. chmkname loses its children and the Namingway (FUN_1011a3d0) and its caret; chmkserv shows the cursor
  row's world at (+16, +4); worldsel the names at (+16, 4 + 16 i), the hand on the cursor row; chmkpass the pass or 8
  0x3e "Not specified.", a '|' over the caret's character on frames 16..29 of 30 (two counts a frame while empty).
- Help: 8 0x70 on the list, 0x71 on the pass and through the checks (inf for the checks).
- List: Up / Down (0001; a move past the count is clamped back silently, Up from row 1 wraps to the last row with
  0001, as the layout links), Enter 0002 -> the pass, Escape 0003 -> the name (kept). Mouse: hover moves the cursor
  (0001), a click is Enter (inf). Pass: digits only, at most 10, at the caret; Backspace, Left / Right (no sound);
  Escape 0003 -> the list, same order, row 1; Enter 0002 -> the checks. Tab still turns the view.
- Checks in retail's order: same (name, world, pass) as the last passed -> the nation step, no request; pass of 1..9
  -> FFXI-3111 -> the world step again; name < 3 -> 3110 -> the name step; same (name, world) as the last refused ->
  that code -> the name step; else op 4 with view 0x22 = name @0x20, world @0x40, pass @0x50. Op 4: passed -> nation,
  remembered; 313 / 322 -> the name step, remembered as refused; 331 -> out; else the world step again. A refused op 3
  forgets the passed check. Behind the checks, op 4 and their popups no creator window is drawn.
- 3118 (unknown world) and 3119 (no world, a pass) cannot come up from a list; the local filter FUN_101ba240 (3322) is
  not traced.
- `NewCharacter` lost its unused name (0x21 carries none).
- creator-shot `--world list | pass:DIGITS` (needs `--help-time` for the windows to open); the shot loop now ends each
  frame (GameUi::end_frame), so windows that animate open draw in it.
- Live (lnxtest01, 2026-10-26, nothing created): "Lnxworld" -> list "Nameless" -> pass "Not specified."; "123" ->
  FFXI-3111 -> list; Escape pass -> list -> name; "1234567890" -> netwait "Checking name and Gold World Pass." ->
  FFXI-3339 (LSB: the account has characters) -> list; empty pass -> op 4 -> nation; Escape, the steps again, the same
  triple -> nation at once.

From the research notes:
- Objects: chmkserv (DAT_10668fcc, 0x54, no handler: +0x14 done, +0x18 error (-1 no worlds, 1 full), +0x1c the world
  text, +0x2c the table's spelling, +0x3c result 1 go / -1 back); chmkpass (DAT_10668fd0, 0x3c: +0x18 pass, +0x28
  result, +0x34 caret frames, +0x38 text input FUN_101c5be0(0xb, 10)); worldsel (DAT_1066901c, 0xa5fc, on the list
  base FUN_101f67c0: +0x50 mode, +0x54 count, 200 rows of 0xd4 at +0x5c {id (-1 empty), name, grey flag (always 0)}).
- The shuffle (FUN_1023d6c0 mode 0): for each world in id order DAT_10669020 = (DAT_10669020 + rand() % n) % n (a
  static that persists), then forward to the first empty row; with more than one row, the row of the first existing
  character's world (char list slot u16 @6) moves to row 0 (LSB writes 0 there: never fires). Mode 1 (back from the
  pass) keeps the rows; the cursor row then is inferred row 1.
- Pass input: FUN_101c69c0 class 1 for mode 0xb = isdigit (FUN_101b6d50: 0 alpha, 1 digit, 2 / 3 alnum, 4 >= 0x20, 5
  any), the IME forced off, 10 characters. Right / Left = input ops 5 / 4; no Num+ random name, no Up / Down. Paste
  not traced.
- 0x22 (0x60 bytes): +0x1c the free slot's content id, +0x20 name, +0x30 16-byte key, +0x40 world (chmkserv +0x2c),
  +0x50 pass (DAT_104df770 +0x140e4); the pass is "" unless the world text and the pass are both set; the world id is
  never sent. 0x21 carries neither.
- Popups: 3118 (7 0xe "The world server you specified does not exist..."), 3119 (7 0xf "World name not specified."),
  3111 (7 8), 3110 (7 7). chmkserv +0x18 == 1 (SE 0004, 7 0x34, the population limit) needs a row id < 0: dead in this
  build. Op 4 = FUN_1023b550(0, 1, 0, 4, 0), netwait status 8 0x17; on a failure it has shown the popup itself; -2 or
  331 leaves the creator.
- LSB (facts): 0x22 reads the name @32 and the pass @0x50 and ignores +0x1c / +0x40; 314 creation off, maintenance or
  no free content id, 313 an invalid name; a non-empty pass: 316 (not 10 digits, unknown or used; 7 0x2a), 339 (the
  account has characters; 7 0xb4), 317 (expired; 7 0x2b); the pass is used after 0x21.
- worldsel: 14 rows 16 apart from (16, 4); row ref kind 0 = 170 (an invisible cell), kind 1 = 171 (a translucent bar;
  which row state shows it is not traced); a scroll bar only past 14 worlds; multi-world paging (Left / Right by 14)
  not exercised on LSB.
- Not traced: FUN_101ba240 (the local name filter, 3322), the right click and the mouse on chmkserv / chmkpass,
  whether retail sends 0x24 again later.

## Two-factor sign-in (ours, 2026-10-27)

- User's request: a button on the login screen that enrols TOTP. LSB's auth service (src/login/auth_session.cpp,
  otp_helpers.h) checks the password on each command: 0x31 CreateTotp -> result 0x10 with `TOTP_uri`
  (otpauth://totp/SERVER:USER?secret=...&issuer=SERVER&algorithm=SHA1&digits=6&period=30; a new secret, not validated,
  replaces an unvalidated one; refused while a validated one exists); 0x34 VerifyTotp (otp) -> 0x11 with the
  `recovery_code`, the secret validated (from then on Login needs the otp); 0x32 RemoveTotp (otp or the recovery code,
  case-insensitive) -> 0x12, the trust tokens dropped; 0x33 RegenerateRecovery (otp or recovery code) -> 0x11 with the
  new code. Every refusal is the error text "Failed to validate credentials".
- Ours (client/twofa.rs): the login form's Two-factor button (focus 8, under the labels on the box's row; needs the
  server, account and password). Its window over the form: Turn on (the URI as a QR code, error correction M, from the
  qrcode crate, and the key in groups of 4; a code field; Confirm -> VerifyTotp; then the recovery code to keep), Turn
  off and New recovery code (a code or the recovery code), Close. Errors show in the window in yellow; the help line is
  the window's. Classic: the game font and buttons over an opaque backing; modern: Modern::twofa_window on the same
  rects. Offscreen: topbar-shot --config login2fa[:scan|:code|:done].
- Login: LSB answers a missing or wrong otp with LOGIN_ERROR 0x02, the same as a wrong password (auth_session.cpp), so
  0x02 reads "invalid username, password or one-time code".
- Seen live 2026-10-28 on a throwaway account: Turn on (the QR decodes to the server's otpauth URI), Confirm with the
  app's code (validated on the server, the recovery code shown), a login without the code refused, with it to the
  character list, New recovery code with the app's code (the server's code replaced by the one shown), Turn off with
  the recovery code in lower case (the row gone). The modern window is drawn opaque
  whatever the Opacity setting, so the form under it does not show through.

## PlayOnline sign-in (net/pol) and FFXiMain's -net 3 lobby path (2026-11-01)

The client can sign a PlayOnline member in itself (no Viewer, no Wine) and speaks the lobby dialect of FFXiMain's
`-net 3` path. Addresses and layouts at the end of this entry.

- Builds. The installer's Viewer is 1.18.00n (polcore f5af5837); the patch server installs 1.18.15e (polcore
  73b1864b, app 7ba99828). Only 1.18.15e has the Square Enix ID login (profile 4/7), so the client speaks 1.18.15e. The
  POL DLLs use FFXiMain's POL1 packer (compress_re/unpack_any.py); decompiles in ~/ffxi/lab/pol/gh118n and
  scratch/pol/profile/gh1815e. Kuluu's ffxi-pol was the map; every fact was confirmed in our decompile and by running
  polcore's code (below), with corrections (at the end).
- Chat service (net/pol/chat.rs; ci000.pol.com:51240, IRC dialect, plain TCP): greeting (challenge = third word on,
  less its 4-character trailer; base32: clock, client IPv4 / port, optional redirect), `USER x 8 * :<base64 of the
  client's 255-bit RSA modulus, LE>`, numeric 300 (the 8-byte session key, RSA e = 0xffff, PKCS#1 type 2, key = message
  bytes 7..0), then every line enciphered from the IV (the modulus's first 8 bytes): `NICK U<8 digits>:<MD5(challenge
  ‖ POL password)>:<token>`, routing 300 (region, profile host byte) before 422, then the "profile available" NOTICE.
  Lines carry a 4-character checksum trailer. Token byte 5 is the area code app.dll sets from env.dat ("01", US).
- Cipher (net/pol/cipher.rs): Blowfish-16 whose P and S come from an MD5 expansion of the key (one MD5 context reused
  after its final zeroes it), a non-chaining self-encryption pass, and an output-feedback stream that leaves CR / LF.
  MD5 is hand-written there (md-5 keeps its compression private).
- Profile service (net/pol/polpro.rs; pp%03d.pol.com:51220, one TCP connection per transaction): plain 0x28 handshake
  (bytes 0x0c..0x17 are the previous header's ciphertext) and its token; header MD5(POL ID ‖ POL password ‖ token);
  header / reply header from the IV, bodies continued; dword-sum checksums on fixed replies. List replies (0/9, 1/3)
  stop after the records: polcore's readers go from the last record straight to done and never read what follows
  (0x1001e490's and 0x10022260's state 5 -> 8; the trailer state 7 is unreachable). Sequence (Viewer + FFXiMain):
  member login 4/7 (mode, SE ID, OTP, SHA1(hex(SHA1(hex(SHA1(password)) ‖ "playonline")) ‖ the minute)), polcore's
  ChangeMyStatus (-2,-2,1,-2,-1,-2), LoadMyStatus 4/6, handle list 0/9, character list 1/3, app.dll's ChangeMyStatus
  (handle,-2,1,2,0,-2), FFXiMain's (-2,-1,0,-2,-1,1). That reply's first 16 bytes are K16; the 0x34-byte authCode is
  assembled from it, the greeting's address and clock, the chat key and the host byte with polcore's *5-chain cipher.
  ChangeMyStatus is modelled as polcore builds it (keep / none arguments, the handle's slot search, starting status
  content -1, presence 4, activity 1000). Refusals 0x6e / 0x6f / 0x70 / 0xe2 ... in our words (status_text).
- Lobby (net/lobby.rs): both dialects now use FFXiMain's request layouts (FUN_10116610): sizes (0x1F / 0x24 0x2C, 0x21
  0x90, 0x28 0x44), the key field MD5(K16 ‖ counter) in every key-carrying request (LSB: K16 = MD5(session hash), what
  xi_profile gives polcore), 0x07's @0x44 = 3 and @0x48 MD5(authCode ‖ key ‖ 3 ‖ FFXiMain.dll checksum ‖ content id)
  (FUN_100185a0: 0x43FA0718 for 30261006_0), 0x26's region 5, authCode and installed-content mask, ids from the 0x20
  record (the map char id = rec[+0xB] << 16 | rec u16 +4), the free slot's content id in 0x21 / 0x22. PlayOnline: one
  link to ffxi00.pol.com:54001, no data socket, an MD5 of each packet at header +0x0C both ways, wait for the close
  after 0x0B, then PlayOnline's ChangeMyStatus for the character (matched by content id and world key, linked only).
- Map 0x00A: the ticket @0x40 = MD5(account[15] ‖ Blowfish key), language 1 (English; we sent 2, German), @0x5A
  SYS\info02.bin's 0x0101 (FUN_102532c0).
- The game keeps the chat link (PONG to PING); dropping it sends ChangeMyStatus (-2,-1,-2,-2,-1,-2), then closes.
- Login form: a Server of "PlayOnline" switches to six fields (PlayOnline ID and password, Square Enix ID and
  password, one-time password; config pol_id), Create account and Two-factor off; switching servers clears the
  passwords; Remember password seals both. `vana-client pol-signin --chat --profile --credentials [--lobby]` signs in
  against given test servers only.
- Verification: polcore under Wine (MinGW harnesses, no network) gave the unit vectors the tests use; real polcore
  1.18.15e completed a whole sign-in against scratch/pol/chat/tools/mock.py; our client against the same mock sent
  byte-identical traffic (22 of 22 messages; OTP and wrong-password runs too) except the RSA modulus, the minute digest
  and polcore's stale buffer bytes. A test lobby built to the layouts below checks the -net 3 dialect (net::lobby
  tests). LSB login, lobby and zone-in re-tested live.
- Open *(inf / not verified)*: whether a server checks the token or the stale bytes (addr20 bytes 8..19 enter polcore's
  authCode; ours are zero) and the handshake 0x0c..0x17; characters not yet linked to a handle (FFXiMain attaches them
  and stores 1/10; we stop with a message rather than write the list); the Friend List / POL messages through net/pol
  (ours speak LSB's xi_profile only).

From the research notes:
- Chat service, connection: port 51240 for the Viewer's login (POLCON 0x16 opens with 0x100139a0 / 0x10013ea0;
  addresses 1.18.00n / 1.18.15e); 51241 a flag-0x08 open variant (table 0x84) nothing calls; 51242 the flag-0x80
  variant of the GM service. The greeting may redirect once, port included. No retry across ports or hosts; the local
  port is random (((MD5(CoCreateGuid ‖ counter ‖ GetTickCount)[0] << 8) | [1]) % 30000 + 0x4000, 0x10014370),
  re-picked only on WSAEADDRINUSE. polcore has no connect timeout; the pump (0x10015a20) fails the slot with -250 400
  s after the last queued line or an unanswered keep-alive; the client's `PING a` every 20 s runs only with the
  connection setting POLCON 0x16 takes (0x100984e8). Three chat slots, a mutex "IRC%02x" each.
- The PlayOnline ID: 8 characters of `EFKAOYMJVNGTDSWBQLPCIRHZXU6328401795` (0x100722e4; upper case only); value v =
  the base-36 number; the 64-bit identity v | host index << 41 | region << 48 (routing), kept XORed with the identity
  pad. The password is used verbatim, at most 16 ASCII characters (1.18.15e keeps a 0x11-byte buffer). app.dll hands
  both obfuscated: obf(in, n) gives out[i] = rotl8(in[n-1-i] ^ (i odd ? 0xff : 0), i & 7) (0x10046840 / 0x10047e50,
  inverse 0x10046930); ENCODE_POLID 0x356 = obf(id, 8); ENCODE_PASSWORD 0x358 17 bytes, obf(pw ‖ NUL), [0x10] = len +
  1; ENCODE_HOST 0x364 0x42 bytes, [0x41] = len + 1; POLCON 0x13 decodes them.
- The greeting's challenge: the first line whatever its command, past a `:prefix` and two words, less its last 4
  characters. Its base32 bytes: 0..4 the server clock BE (the time base: clock + elapsed seconds, 0x1004af40 /
  0x1004cca0), 4..8 the client IPv4 BE, 8..0xc a redirect IPv4 (nonzero: reconnect once; slot +0x20b blocks a second),
  0xc..0xe the redirect port (0 = 51240), 0x14..0x16 the client port; 0x10..0x14 and 0x16..0x18 unused. addr20 = {u16
  1, u16 port, u32 IPv4} host order, then 12 bytes of stack residue in polcore (0x100197a0 / 0x10019c30).
- The routing 300 (0x2e base32 characters; 0x100157f0 / 0x10015a00 -> 0x100a60b8 / 0x100a8258): wire 0..2 region (BE),
  2 host index, 3 flags, 4..6 u16 BE (bit 0 refused), 6, 7, 8..0xa u16 BE, 0xa, 0xb, 0x10..0x18 u64 BE; 0xc..0x10 not
  copied. After 422 it is lost (host index 0). The refused bit sets -0x40d (0x10043c1b), but the next state overwrites
  it on a successful lookup: in both builds it never stops the login. A numeric 001 of exactly 0xc0 characters
  base64-decodes to 0x90 bytes at 0x100a60d0 / 0x100a8270 (4 BE dwords and two tables of 8 {u16, u16, u32}; meaning
  open).
- The profile-available NOTICE (from chat state 0xc; handler slot +0x3e4 = 0x1001b1d0 / 0x1001b6f0): 0x60 base64
  characters -> a 0x48-byte header (the sender / receiver ids XOR 0x1c273e4567891133 and the pad); ready when +0x42
  bit 0, type (+0x3e >> 7) & 0x1f == 31, +0x1b != 0, +0x18 == 0xff, +0x1c == 0xff, +0x10 == 1; +0x22 u16 != 0 -> a UDP
  port slot (0x100128f0); +0x21 != 0 sets 0x100a88ec / 0x100aaa8c, which makes 1.18.15e skip the member login. A
  NOTICE before 422 is ignored.
- Codecs: base64 alphabet `TSG8IncW3HFKokOg79qzeCmZs2yBYEQVAUxR5rbwi4P@jMDLtpvad0f_J1hlN6uX` (0x10063de0; a short last
  group sends only the characters with data; a short decode group pads with `T`, below 4 characters NUL maps to 0x40
  OR'd in); base32 `N43OVHBJ1Y2C0WSXED5QFILRZMUTAPGK` (0x1006f460; NUL decodes as 0xff OR'd, so only bytes fully
  covered by characters are good). Trailer: s = the dword sum (0x10061d50 / 0x10063df0), chr(((s >> k) & 0x3f) + 0x3f)
  for k = 26, 20, 14, 8; outbound lines carry four tabs that become it when 6 < len < 0x1fa; enciphered lines shorter
  than 7 or with a bad trailer are dropped silently; plaintext lines keep theirs unchecked.
- Refusals: 433 -> -201; other numerics >= 400 -> -(0x1001 + n); `ERROR … (POL <b32>)`, byte 6: 0xc9 -203, 0xca -202,
  0xcb -205, 0xcc -204, 0xcd -206, above 0xdb -code, else -129; `Kicked by same NICK` -> -0x201 (POLCON_IDLE gives
  -0x40f); KILL -251. The Viewer closes the chat without QUIT; PONG and NOTICE lines are held about 1 s before
  sending.
- What those codes mean (polerr.bin's labels, numbered in decimal): 201 a second sign-in with this ID, 202 the
  password is wrong, 203 the POL ID is wrong, 204 the protocol version is too old, 205 three wrong passwords in a
  row (no sign-in for a few minutes), 206 a POLPRO <-> IRC server error. So 0xca is a wrong PlayOnline password,
  sent after the 300 greeting (seen in a sign-in log, 2026-11-25); the member login (SE ID) comes after the chat
  and is not reached. chat.rs `error_text` words them.
- RSA: two 128-bit primes (16 random bytes, b[0] |= 1, b[15] = (b[15] & 0x0f) | 0x80, the next prime with gcd(c - 1,
  0xffff) = 1), n always 255 bits, e = 0xffff never sent; one pair until the slots go. The unpad zeroes byte 30 (the
  block type, unchecked), then skips nonzero bytes from 29 down to a zero byte.
- The NICK token record (0x18 bytes, 0x10072270 / 0x10074278): 00 00 00 02 01; byte 5 the area code (table 0x51d, the
  decimal value of a 2-character string; app.dll 1.18.15e calls it at 0x1001a1fb with env.dat's POL_UCS_AREA_KBN);
  6..8 0; 8..0x10 MD5(data)[0..8] (table 0x46b); 0x10..0x18 MD5(host record)[0..8], the record a 0x40-byte name (table
  0x423; a NULL argument stores "NOTIMPLEMENTED_YET"), the identity pad, a u32 and 6 bytes (zero). Nothing calls 0x423
  or 0x46b (polcore, app.dll, pol.exe, FFXiMain), so the name stays empty and the digest zero; Kuluu's token assumes
  the NOTIMPLEMENTED_YET name.
- The cipher context (0x68 bytes; init 0x10061e10 / 0x10063eb0): +0 P[18], +0x48 the 0x1000-byte S-box buffer pointer,
  +0x50 the running block, +0x58 IV, +0x60 the byte counter. The schedule's P takes overlapping words (P[i] =
  BE32(buf[i..i+4])), then P[i] ^= BE32(buf[4i..]); S[j] = BE32(buf[4j..]); then the zero block is encrypted into each
  pair, never chained. A block returns lo = xL ^ P[17], hi = xR ^ P[16]. 0x10019ce0 / 0x1001a170 publish it for the
  profile service when flags & 0x88 == 0 (key 0x100a86b8 / 0x100aa858, context 0x100a86c0 / 0x100aa860).
- 1.18.15e differs only in memory: slots 0x103e58a0 + 0x3a00 i; the challenge and password kept in malloc'd buffers
  XORed with a pad from a GetTickCount-dependent offset of 0x10065e34; its NICK is command 0x28 (0x10016ae0); POLCON
  is connected in state 0x1e (0x1c in 1.18.00n). Open: whether a server checks the NICK token; whether greeting offset
  0x14 is the client's port as the server sees it; what numeric 001 carries; the keep-alive setting in a real Viewer;
  who opens 51241.
- Profile service: the function table (GetCommonFunctionTable, IPOLCoreCom vtable slot 7: 0x1006dbe8 / 0x1006fbe8;
  index: 1.18.00n / 1.18.15e): 0xab / 0xac LoadHandleNameList 0/9 (1001de30, 1001de50 / 1001e470, 1001e490); 0xaf /
  0xb0 LoadCharacterList 1/3 (10024a80, 10022980 / 10023440, 10023460); 0xc3 / 0xc4 ChangeMyStatus 4/5 (1001d520,
  1001d8d0 / 1001db60, 1001df10); 0x176 / 0x177 LoadMyStatus 4/6 (1001cdd0, 1001ce60 / 1001d400, 1001d490); 0x3a8 the
  authCode (1001f500 / 10020020); 0x3eb the 16-byte value (1001c240 / 1001c870); 1.18.15e only: 0x5de the SE
  credentials (1001e4b0), 0x5df / 0x5e0 the member login 4/7 (1001e580 / 1001e5d0), 0x5db..0x5dd SHA-1, 0x601 the SE
  login mode; 0x5c8 / 0x3ec / 0x3ed polerr.bin (decrypt, message, label + message). 0x5db..0x5e0 hold unrelated
  functions in 1.18.00n.
- POLCON (0x10043820 / 0x10044a50): 0x13 decode and install the ID and password; 0x14..0x17 resolve and the chat
  login; 0x18 routing (0x100158a0, 0x1001df60); 0x19 / 0x1a the profile host with port 51220 (0x1001dee0 /
  0x1001e930); 1.18.15e 0x1b / 0x1c the member login (a failure ends the connect); 0x28 / 0x29 polcore's
  ChangeMyStatus (-2,-2,1,-2,-1,-2) (mode 3); connected. The profile host's index is the host byte & 0x7f, 0 before
  routing.
- The cached profile address (0x10402b58 / 0x10404ab8): set from the first reply header whose +8 dword is nonzero (an
  LE u32 holding the IPv4 as a host-order integer); later transactions connect straight there; cleared on any
  transaction error and on a POLCON failure. 4 transaction slots of 0x338 bytes (0x10402b70 / 0x10404ad0): +2 host
  index, +4 socket, +0x0b cipher on, +0x0c / +0x10 checksum sums, +0x14 reply length, +0x40 header buffer (0x398),
  +0x50 cipher state, +0xb8 token, +0x328 body buffer (0x800, reused uncleared). A transaction older than 100 s fails
  with -0x104; after a cancel new checks return 0 for 10 s.
- Framing: handshake request 0x28 bytes, plain: [1] 0 (cipher on), @4 u16 1, @6 port, @8 IPv4 (addr20), 0x0c..0x17
  unwritten (zero on a slot's first use, then the previous request header's ciphertext); reply 0x18 plain, [1] status,
  [0x14..0x18] the token. Request header 0x28, enciphered from the IV: 2, category, opcode, 0, u32 body length
  including its checksum, zeros, 0x18..0x27 MD5(the ID's 8 characters ‖ the password up to 15 bytes ‖ token). Reply
  header 0x18 from the IV: [1] status (-> -0x1450 - s), [4] body length, [8] the cached address.
- Member login 4/7 body (0x3c + checksum): 0 mode (1 ID and password, 2 with OTP, 0 nothing set: all zero); 0x01..0x11
  the SE ID (at most 16); 0x12..0x17 the OTP (mode 2); 0x20..0x33 the SHA-1 digest ("%u" at 0x1007542c; now = the
  greeting clock base + seconds since, 0x1004ccf0); no reply body. The setter (table 0x5de) keeps the SE ID NOT-ed and
  reversed at 0x100aaa9c, the secret NOT-ed at 0x100aaaad, the OTP as ~(c + i) at 0x100aaac1; the builder wipes the
  secret and OTP after one use. app.dll builds the secret at 0x1019ab29 (salt at 0x103cb334).
- LoadMyStatus 4/6: request 0x14 zero bytes + checksum; reply 0x80: [0] content index (< 0x40; none when [6] = 0), [1]
  the gate for [2], [2] slot 0..7, [3] == 1 a flag (sent back inverted at ChangeMyStatus 0x13), [4] u16 activity, [6]
  presence + 1, [7] a flag, [8] / [0xc] two u32 *(names inferred)*; status 0x72 reads 0x18 bytes (-0x14c2).
  LoadHandleNameList 0/9 records (0x88): [0] content index, [1] & 0x3f ordinal, [2] & 3, [4..8] u32, [8..0x10] u64
  kept to 44 bits *(inferred: the handle's ID)*, [0x10..0x1f] the handle name, [0x20..0x83] 50 UTF-16 units; content
  table 0x104038a0 / 0x10405800 (64 x 0x28). LoadCharacterList 1/3 records (0x68): [0] index, [1], [4] linked, [5]
  content index, [6] slot, [8] u16, [0xa] / [0xb], [0xc..0x18] three u32, [0x18..0x27] name, [0x28..0x67] comment;
  character table 0x10401120 / 0x10403080 (64 x 0x68).
- ChangeMyStatus 4/5 (setup 0x1001d1a0 / 0x1001d7e0 (content, service, flag, presence, p5, activity[, 1]); -2 keeps):
  presence 3 on a private profile is refused locally (-0x107); it goes out only when something changed (the first
  always). Body (0x24 + checksum): 0x10 content, 0x11 / 0x12 1 / the slot when the service is in that content's slots,
  0x13 flag == 0, 0x14 u16 activity, 0x16 presence + 1 (0 without content), 0x17 p5 != 0, 0x18 1 when every argument
  was kept and one already succeeded, 0x19 1, 0x20..0x23 unwritten (stale). Reply 0x20: value16 = [0..16] (0x100a8900
  / 0x100aaad0) and the authCode built (0x10403850 / 0x104057b0); bytes 0x10..0x1b unread.
- Status labels (polerr.bin, 471 ranges): 0x6e IP block, 0x6f wrong SE ID / password / OTP, 0x70 banned / withdrawn /
  arrears (the same message as 0x6f), 0x71 / 0x72 Xbox binding, 0x7b / 0x7d no such handle, 0x82 / 0x83 version
  mismatch, 0x84 the password changed during the session, 0x85 connections only from a given IP, 0xe2 CIS
  authentication failure, 0xea access suspended, 0xef checksum error (server), 0xf1 / 0xf2 unexpected access; local
  -0x140f checksum error, -0x104 / -0x200 / -0x203 timeout / not logged in. Mapping: s 0xb4, 0xf4 -> -0x104; 0xe4 ->
  -0x105; 0x79 -> -0x106; 0xe6..0xe9 -> -0x200.
- authCode (0x10019e40 / 0x1001a2d0): a 0x28-byte scratch, [0x18..0x28] = MD5(reply16 ‖ clock LE ‖ chat key),
  [4..0x18] = addr20, [0] = [0x25] ^ [0x1b], [1] = the host index; c5 with key cb 83 24 b7 ba 3e 9e 0a (0x10072310 /
  0x10074318) gives 0x30 bytes at out[4..]; out[i] ^= out[i - 1] for i = 5..0x33; out[0] = out[0xe] ^ host, out[1] =
  out[0xc] ^ out[6], out[2] = out[0xa] ^ out[8], out[3] = out[0xd] ^ out[9]. c5 (0x10008170, decrypt 0x100081b0): p0 =
  rotl(k1, 16), p1 = rotl(k0, 8); over those 8 bytes b0 += 0x45, then b[i] = (b[i-1] << 2) ^ (b[i] + b[i-1] - 0x2c) ^
  0x45; W0 = them as a u64, W[i+1] = 5 W[i] (32 words). Per 8-byte block: ck += blk[0] + blk[4]; idx = (pos >> 3) &
  31; v = the two u32 halves swapped, ^ W[idx]; c = pos, then c = (c << 10) | pos three times; v ^= c + 0xa1652347; v
  += W[idx]; each byte y = (x + the sum of W[idx]'s bytes + 0x40) ^ chain (chain from ((pos >> 3) ^ 0x45) & 0xff, then
  y); pos += 8. A partial block is zero-padded, then the tag {u32 length, u32 ck}.
- Kuluu's reading, corrected (all checked by running polcore): 4/7 is absent from 1.18.00n; 4/6 is LoadMyStatus with a
  zero body; 4/5 is ChangeMyStatus, sent only on a change, with 0x18 "all kept" and 0x20..0x23 uninitialised; the
  cached-address dword is LE; the handshake leaks stale bytes at 0x0c..0x17; a counted reply's checksum is a separate
  trailer over the preamble and records. Open: whether a server checks those stale bytes; the meaning of the status
  fields beyond content and character; the minimum before FFXiMain's (-2,-1,0,-2,-1,1) *(inferred: the Viewer's
  (content, -2, 1, 2, 0, -2))*; the chat event behind the skip flag; whether the 4/7 mode comes from a per-account OTP
  setting.
- Lobby (-net 3): DAT_104ca430 is the link's state (0 none, 2 up from FUN_100ed7e0 sub 1, 1 closing after 0x0B), not a
  mode. MD5 is plain (FUN_100d7420 / FUN_100d7450 / FUN_100d7560). Header: u32 size, "IXFF" (FUN_101165f0), u32
  command & 0x7fffffff, MD5 @0x0C over the packet with 0x0C..0x1B zeroed (FUN_10116c90; checked by FUN_10116540, a bad
  one fails the step with 0x65). Requests 0x1C < size < 0xFC1; a received size outside 8..0xB68 or a bad magic drops
  the link (FUN_1026be74).
- Connections: the lobby host through polcore's resolver (0xDD start, 0xDE poll); one TCP link to it on -port
  (FUN_10102340; 0x47DC = 18396 without -port; FFXiMain's developer boot appends "-net 3 -port 54001", the value the
  PlayOnline launch is taken to pass *(inferred)*); UDP to the map server bound locally at 54090 (+0x100 a failed
  bind, about 50 tries); a TCP link per query to the search server (0x0B @0x40 / @0x44). Never 54230 or the data
  messages. -net N (switch at 0x1010249a) -> net config +0xC (default 1) -> lobby state +0x98; only 1..3 make the net
  object (FUN_100f0130): 3 waits for the lobby, 1 goes straight to the map server (-ip / -worldip / -port, -accunt /
  -pass), 2 starts at state 4; -net 0 completes every lobby step at once (FUN_100da750); -POLCON sets lobby state
  +0xa4 (consumer not traced).
- Step 1 (FUN_100ed7e0): subs 0-1 resolve and the link object, 5 the key mode (data +0x134 = 1), 7-10 connect, 0xB-0xC
  ChangeMyStatus (-2,-1,0,-2,-1,1) and its poll ("Setting up PlayOnline active content."), 0xD 0x3A8 (into data
  +0xA24, flag +0xA20) and 0x3EB (K16 into data +0x10), then 0x26; 0xE waits for 0x05; 0xF-0x10 0x1F / 0x20; 0x11-0x12
  0x24 / 0x23. Step 3: 0x07, 0x0B, the server's close, the addresses, the link freed, then the PlayOnline character
  steps (below). Step 6: the map key at world entry (FUN_100ef0e0 / FUN_100ef1a0).
- Request bodies (offsets from the packet start; strings 15 + NUL). The 0x20 record rec (data +0x148 + 0x8C slot): +0
  content id, +4 u16 ffxi_id_world, +6 u16 world id, +8 status, +0xA flags (bit 0 rename), +0xB u8 world table, +0xC
  name, +0x1C world name, +0x2C the make block (0x60). 0x26 (0x98): @0x1C account (first byte 0 with an authCode),
  @0x2C region (3 Japanese, 5 otherwise, FUN_1023e610), @0x30 0, @0x34 authCode[64] (0x34 bytes from polcore, the rest
  FFXiMain's stack), @0x74 version[15] (@0x83 unwritten), @0x84 the installed mask. 0x1F / 0x24 (0x2C): @0x1C key.
  0x07 (0x58): @0x1C content id, @0x20 rec u16 +4, @0x24 name, @0x34 key, @0x44 3, @0x48 MD5(authCode[64] ‖ key ‖ u32
  3 ‖ u32 the FFXiMain.dll checksum ‖ u32 content id). 0x14 (0x34): @0x1C content id, @0x20 rec u16 +4, @0x24 key.
  0x22 (0x60): @0x1C the free slot's content id, @0x20 name, @0x30 key, @0x40 world name, @0x50 Gold World Pass (data
  +0xA08). 0x21 (0x90): @0x1C content id, @0x20 key, @0x30..@0x8F the make block. 0x28 (0x44): @0x1C content id, @0x20
  rec u16 +4, @0x24 new name, @0x34 key. 0x2B (0x44): @0x1C content id, @0x20 the target world (data +0x1A18), @0x24
  name, @0x34 key. A free slot is a record with status 1 and name " ".
- The key counter (data +0x138): 0x05 sets reply @0x1C + 1; +1 after each key request (0x07, 0x14, 0x1F, 0x21, 0x22,
  0x24, 0x28, 0x2B); +1 per reply 0x03, 0x0B, 0x20, 0x23; +1 per 0x04 only while waiting on 0x22, 0x24, 0x28, 0x2B.
  Replies read: 0x05 @0x1C counter seed, @0x20 expansions, @0x24 features; 0x20 @0x1C count, 0x8C records (at most
  16); 0x23 {u32 no, name[16]} records; 0x0B only @0x38 / @0x3C map and @0x40 / @0x44 search (error 0x68 when the last
  0x20 had no characters); 0x03 success; 0x04 @0x20 u32 code (FFXI-(3000 + code)).
- The FFXiMain.dll checksum (FUN_100185a0 over .\FFXiMain.dll, arg 0x13): the sum of (i32)(i8)b << ((4 k) & 31), k =
  0..19 cycling, at DAT_10456a28+0x20; FFXi.dll's (arg 7; 0x25580939 for this build's FFXi.dll) is computed and
  overwritten (FUN_10116480 twice: only (3, checksum) survives at data +0x1A2C / +0x1A30). A missing file gives 0. The
  installed mask (DAT_10456a28+0x10, written only by FFXiMain: 1, then FUN_101c3400): bits 1..4 ROM2..ROM5, 5..7
  ROM6..ROM8 only with bit 1, 8..10 with no ROM when bits 1 and 4 are set, 11..15 ROM9..ROM13; a full install sends
  0x00000FFF. The language (DAT_10456a28+8) comes from FFXi.dll's parameter block (+0x28), mapped from polcore table
  0x1A5: 0 -> 0, 3 -> 3, 4 -> 2, else 1.
- The version (0x26 @0x74): FFXiMain reads 0x120 bytes of patch.ver (FUN_101c4590) and polcore 0x493 (FUN_10048380)
  decrypts them with a key from the registry value Interface\0001 (key names stored shifted by one; 8 summed lanes
  plus the product, FUN_10048330 / FUN_10048200; retried with a zero key): the string at block +0x18, then 4 heap
  bytes after its NUL. Without patch.ver stock FFXiMain sends "Unknown".
- The map key (step 6): a new unconnected link, the saved block restored, the counter advanced twice, MD5(K16 ‖
  counter) strncpy'd (zero after its first 0x00 byte) as the 16-byte Blowfish key (FUN_100f9eb0 -> FUN_100dd520 ->
  FUN_100dc710; send +0x2020, receive +0x30c0). Zone changes (boot states 6 / 7) call no polcore function. 0x00A:
  @0x06 attempt (0, then 2), @0x0C char id, @0x31 account (empty), @0x40 MD5(account[15] ‖ key[16]) (FUN_100dd800),
  @0x54 "WIN", @0x58 language, @0x5A an info file's u16 (FUN_102532c0: slot 0 info00.bin, the progress breadcrumbs,
  replaced by slot 2 info02.bin when loaded: {01, 01} after a normal boot; 0xFFFF without the files).
- Every frame FUN_100daf30 stores POLCON_POLL (0x2C1) at lobby state +0xb8; a negative value goes to DAT_10456900, and
  -0x420 calls FUN_100163e0(1): the PlayOnline connection must stay up *(inferred beyond the stored value)*. Logout
  (steps 0xB / 0xE, FUN_100ef680) runs ChangeMyStatus(-2, -1, -2, -2, -1, -2); 0x10196330 / 0x10196390 send (-2, -2,
  -2, -2, v, -2) when an in-game setting v changes.
- Character select (step 3, FUN_100ee160; from sub 10 only polcore's 100 s limit applies): FUN_100efda0(slot) ->
  FUN_100efdf0(content id, rec u16 +6 | rec[+0xB] << 16, rec[+0xB] << 16 | rec u16 +4) tries POL 0xB1(i) for i = 0..63
  and takes the first entry with +0 bit 0, u16 +2 == 1 (the product, FFXI), u32 +8 == the content id, u32 +0xC == 0
  and u32 +4 == id_world | worldid << 16 | tbl << 24; none -> -1. The entry (0x68, from the 1/3 record): +0 present,
  +2 [8] product, +4 [0xC] the world key, +8 [0x10] content id, +0xC [0x14] 0, +0x10 u64 (bits 0..7 the ordinal [1],
  bit 15 linked [4] & 1, bits 16..21 the content index [5] & 0x3f, bits 22..24 the slot), +0x18 name, +0x28 comment.
- Linked (bit 15): POL 0xC3((entry +0x10 >> 16) & 0x3f, i, 0, -2, -1, 1) and the 0xC4 poll; polcore makes a new
  value16 and authCode that FFXiMain never reads again (0x3A8 and 0x3EB have one call site each, in step 1).
- Not linked (the open item above): sub 0x10: FUN_100efd20 -> POL 0xAD (0x1001C610 / 0x1001CC40) picks the first
  present Content ID with a free slot byte (+0x20..0x27 bit 0 clear), whatever content the character belongs to; POL
  0xB8(i, c) detaches (result ignored; -0x1C06 when not there); POL 0xB7(i, c) attaches (-0x1C03 bad i, -0x1C16 bad c,
  -0x1C04 no content, -0x1C05 no character, -0x1C00 already linked, -0x1C01 no free slot; local only: the character
  dirty in bitmap 0x10401100, i << 1 | 1 into the slot byte, bits 22..24 the slot, 16..21 c, bit 15). Subs 0x10 /
  0x11: 0xB3 / 0xB4 StoreCharacterList 1/10 (no traffic when nothing is dirty; the bitmap cleared on status 0). Subs
  0x12 / 0x13: 0xB5 starts StoreHandleNameList 0/8 but FFXiMain polls it with 0xB4 *(inferred effect: normally no
  traffic)*. Sub 0x14: linked -> as above, else -1.
- StoreCharacterList 1/10 payload (0x244 + checksum, declared 0x248): 0x000 + i the ordinal of every entry; 0x040 + 8
  i: 0 when not dirty, else 1 linked / 2 not (present ones), +1 content, +2 slot, the rest 0 (a dirty absent entry:
  stale); 0x240..0x243 unwritten. Any failure in subs 0xE..0x15 makes the step return -1 (code at obj +0x136ac): one
  popup (negative codes from message group 7; 0 -> 0x71, FFXI-3113) and back to the title, without the map server's
  0x00A.

## Select screen: Escape in the prompts (2026-11-03)

- Checked in Steven's unpacked FFXiMain.dll (sha256 8097dbf8..., 2026-11-03): the lobby's yes / no is its
  window "menu    ptc6yesn" (DAT_10669004, handler FUN_1023d050), not comyn. Escape (0x1023d14c..0x1023d16e)
  answers No only while +0xa5e1 is set; every opener clears it and only FUN_10164580 sets it, when +0xa5e0 == 1,
  which only FUN_10243f10 gives (types 0xb / 0xc, the PlayOnline settings-file prompts). So the log-in (0xd),
  rename (5), delete (4) and creator prompts ignore Escape. hnyesno (FUN_1023f700) gives -1 with SE 0003;
  ptc9dele (FUN_1023d2e0) has no Escape case.
- Ours: select.rs answers No on Escape for `Prompt::Settings` (before, never outside the modern layer).
- "Connecting to the server..." (ours, the status line while connecting) has no retail source: not in the DLL,
  FFXi.dll, FFXiResource.dll, polboot.exe, 39541 or any ROM DAT. The nearest retail line is group 8 id 3
  "Connecting to lobby server." (lobby step 1, FUN_100ed7e0 at 0x100edada). Left as is.

## The account window: Change password (ours, 2026-11-10)

Issue lenonk/vana-client#150 (its other half, the trust token, is "Two-factor sign-in: Trust this computer"). Retail
changed the password in PlayOnline (the Viewer), never in FFXiMain; our login stands in for PlayOnline's.

- LSB's ChangePassword (command 0x30, src/login/auth_session.cpp, since 2020): `username` / `password` checked
  (validatePassword), then with a validated TOTP the `otp` too; a banned account refused; an empty `new_password`
  refused; the bcrypt hash written and every trust token of the account dropped; reply result 0x06. Every refusal is
  result 0x07 (a wrong password, a wrong code, an empty new one, a failed write). A server without the command logs
  "Unhandled auth code" and sends nothing.
- Asked of other servers (2026-11-10, one request each for a made-up account): HorizonXI and CatsEyeXI both ask for
  loader 2.0.x and then answer 0x07 as stock LSB does, so neither removed the command; whether a real account's change
  goes through there is not known (a handler always answering 0x07 would look the same).
- Ours: the login form's Two-factor button is now Account (focus n + 4, help "Change this account's password, or turn
  two-factor sign-in ... on or off"), its window titled Account, the menu Change password, Turn on two-factor, Turn
  off two-factor, New recovery code, Close. Change password: New password and Again (stars, plain ASCII, 32 at most:
  LSB leaves a longer one, or one with other bytes, unanswered; login() checks the same before a login, though the
  form's Password field itself takes up to 64), Code (empty without two-factor sign-in), Change / Cancel; the current
  password is the form's.
  Checked before sending: a new password, and the two the same. 0x07 shows "Not changed: check the password in the
  login form, and the code if two-factor sign-in is on."; 0x06 "The password is changed: log in with the new one.",
  and the old one goes from the form's Password and from Remember password (the form's and the saved login's sealed
  copy), and the kept trust token with it.
- Seen live (lnxtest01, classic): a wrong form password gave the 0x07 line; a change to a new password, then a login
  with it to the world, then a change back and a login with the original.

## Character creator: packed motion channels with no deltas (2026-11-10)

Black creation screen after the quality pass's channel size check (0bc39923 / b0ecd256): every dancer was refused
with `channels 31511: channel size past the file`. Fixed in lenonk/vana-client#197; this entry records the finding.

- PlaybackChannel v3 (kind 0x50003, FUN_1027ace0), packed: each channel is a 16-byte stream header (length, bits,
  step, initial value) and `length` bytes of deltas (FUN_102886a0: value(n) = initial + the sum of deltas 0..n-1).
  A channel whose stream is empty holds its initial value for every frame, so it costs 16 bytes however many frames
  the set has.
- The creator dancers' sets are mostly such constant channels. 31511 (Hume male): 488 channels x 241 frames =
  117,608 values in a 24,474-byte file, 438 of the 488 channels constant. The quality pass's bound (packed: at most
  four values a file byte, as if every value were a 2-bit delta) allowed 97,896 and refused it; all 8 races x 8 faces
  load under the new bound (`real_dancers_load`).
- The bound now: packed, at most one channel per 16 file bytes (its header), and at most 2^24 values in all (64 MB of
  floats); unpacked, a 4-byte float a value as before. *(inf: the 2^24 cap is ours, a safety limit against a corrupt
  frame count, not a retail limit; the creator sets are far below it (31511: 117,608).)*
- A dancer that fails to load is not asked for again every frame; the mark clears when the creator closes or a new
  one opens (ours).

## Two-factor sign-in: Trust this computer (ours, 2026-11-10)

Issue lenonk/vana-client#150. Adds to "Two-factor sign-in".

- LSB's Login (src/login/auth_session.cpp, otp_helpers.h) takes `trust_token` and `trust_this_computer`. For an
  account with a validated TOTP it tries a non-empty token first (SHA-256 of it looked up in accounts_trust_tokens for
  the account, unexpired). A token it turns down with no `otp` to fall back on ends in result 0x13; with an `otp`, the
  code decides. After a login verified either way, `trust_this_computer` gets a new 64-character token in the reply
  (`trust_token`), stored hashed with a 30-day expiry. Tokens are not used up by a login; a password change and
  RemoveTotp drop all of the account's, and a banned account's go at its next login.
- Ours (not retail): "Trust this computer" right of the one-time code on the login form (focus n + 6, Tab after the
  code; Right from the code, Left back, Down to Remember password; not for PlayOnline). The code field narrows to a
  code's width there; its hint reads "trusted" while a token is kept. Ticked, a login sends the kept token, and asks
  for a new one only when a code was typed (so a token runs out 30 days after the code login that got it, not later).
- The token is sealed as the remembered password is (secret.rs, ChaCha20-Poly1305 under secret.key), bound to the
  server and account under a "trust" prefix so a password and a token never open as each other. Config
  `trust_computer` / `trust_token`, and the same on each saved login, so the box and token go with the account (and
  with a forgotten login). The form's pair follows its server and account: when they change (typed, picked,
  forgotten) or the form first shows, they are the saved login's; with none the token goes and the box stays as it
  was; a token this computer's key cannot open (a replaced secret.key) is dropped there and then.
- It is kept as soon as the reply brings it, whatever the lobby step after does. Unticking the box drops it at once;
  so do a 0x13 refusal (its message "the saved trust token was rejected; enter your one-time code" shows, the box
  stays ticked so the next code login gets a new one) and Turn off in the Two-factor window.
- Seen live (lnxtest01 with a TOTP secret set in accounts_totp, removed afterwards): a code login with the box ticked
  got a token (one row, 30 days); the modern form then showed "trusted" and logged in on the password alone; with the
  row deleted the next login gave 0x13 and the kept token went; a code login got a new one; unticking by keys (Down,
  Right, Space from Password) dropped it. After review: the hint went to "only with 2FA" with one letter of the
  account deleted and back to "trusted" when retyped; with secret.key replaced the form dropped the kept token at once.

## Character creator: the name filter (2026-11-11)

<!-- dll-build: 30261102_0 -->

modlog-gaps items 48 and 49: the creator's local name filter and the check on random names. FFXiMain addresses are
30261102_0 (the code comments beside older creator notes keep their 30261006_0 ones, given here in brackets);
polcore is the US viewer's POLCore.DLL as in the Friend List entries (re-notes/builds/polcore). Everything below was
read in Ghidra and checked in Rizin (Ghidra drops the operands of the 64-bit shift helper in the block cipher), and
the port was then run against polcore itself: a small Windows program under Wine loads polcore.dll and calls
FUN_1004a110 / FUN_1004a200 and the four parts directly; over 352,706 names (every word of the dictionary alone,
with letters and skipped characters added, cut and changed, joined in pairs, plus random ASCII, random bytes and
two-byte text) all five answers per name are the same as ours.

**FFXiMain.**

- The filter is the object DAT_10663f70 [DAT_10662db8]. Load FUN_101bb7f0 → FUN_101bba50 [FUN_101ba480] reads
  "entryz.dic" from PlayOnline's file category 0x13 into a buffer tagged "VulgarName" and gives it to polcore
  +0x1154; a read that fails or a 0 from polcore is a failed load (−1). Test FUN_101bb810 → FUN_101bbaf0
  [FUN_101ba240 → FUN_101ba520]: −1 with nothing loaded or no name, else `polcore +0x1158(matcher, name, strlen) == 1`.
- The creator loads it when it opens (FUN_10244c00 [FUN_102435f0]) and unloads it on every way out.
- World step, Enter on the pass (FUN_1023ad30 [FUN_10239720], the call at 0x1023b905 [0x1023a2f5]): after the pass
  length (FFXI-3111) and the name length (under 3: FFXI-3110), any answer but 0 is error 0x142, FFXI-3322, and the
  name step. So a refused name and a dictionary that did not load both refuse. Only a 0 goes on to the comparisons
  with the earlier checks and the request.
- Random names (Num+, FUN_10239940 [FUN_10238330], the call at 0x10239a30 [0x10238420]): the composed name is put in
  the text input only when it is under 16 bytes and the filter answers 0. Otherwise nothing changes, and the next
  Num+ rolls again.
- Events: op 0x71 sub 3 (FUN_100b7e10 case 3) writes `FUN_10094160(text) != 1` to its operand, where FUN_10094160
  loads the filter, tests the input window's 16 bytes and unloads it, and answers "allowed" when the load fails. So
  the operand is 1 for a refused name and 0 otherwise.
- Not built: the name step's window message 0xc (FUN_10239b10 [FUN_10238500] case 0xc) makes a name another way
  (FUN_10239cc0 [FUN_102386b0]) and tests it the same way; nothing of ours sends that message yet.

**The dictionary file (polcore FUN_1004a110).** 8 u32, then four sections: offset (from 0x20) and size of each. The
sizes plus 0x20 must be the file's size. Retail's is 626,608 bytes: sections of 0x9640, 0x73ff8, 0xdca8, 0xdcb0.

- Every section is packed (FUN_10001fd0, sizes a multiple of 8). Key setup FUN_100019b0: 8 bytes from the key's two
  u32 (the second rotated right 16, then the first rotated left 8), byte 0 + 0x45, then for i = 1..7
  `b[i] = (b[i-1] << 2) ^ (b[i] + b[i-1] − 0x2c) ^ 0x45`; that u64 and 31 more, each 5 × the one before. Block n uses
  key n & 0x1f. FUN_10001eb0: each byte xor the packed byte before it (the first xor `(n as u8) ^ 0x45`), then 8
  rounds of `x + 0x78 − key byte` (the table at 0x100c5b7c is x + 0x78). FUN_10001df0: the 8 bytes as a u64, minus
  the key, xor a position word (the byte position repeated at 10-bit steps, + 0xa1652347), xor the key, halves
  swapped. FUN_10001f20: the last block is the result word and a sum, bytes 0 and 4 of every block before it; a wrong
  sum or a negative result word fails the load.
- Section 0, key (0, 0), is the exact-name table (FUN_10049db0): 0x400 u32 buckets (the offset of an entry, −1
  none), an entry being the offset of its name and of the next entry. Lookup FUN_10049e40: characters in a fixed bit
  set (DAT_100f5934: NUL, 0x20..0x2f, 0x3a..0x40, 0x5b..0x5f, 0x7b..0x7e, 0x81, 0x84, 0x87) are dropped and A..Z
  lowered; the bucket is ((first kept as a base-36 digit) << 5 xor (second as one)) + every kept character (as
  signed chars), low 10 bits; the name matches an entry when the kept characters are the entry's, all of them.
- Sections 1..3, key (1, 0), are word engines (FUN_10049100), the same engine the chat's "vulgar2.dic" uses. After
  unpacking: +0x00 the mask mode and +0x04 the mask characters (the name dictionary overwrites these 8 bytes with
  mode 0 and 'X'; only the mask modes read them), +0x10 / +0x30 bit sets of skipped characters (single or first
  byte / second byte), +0x50 / +0x150 the classes of a two-byte character's first / second byte (0: not one),
  +0x250 the two-byte fold table (u16 by first class + second class × 0x30), +0x4930 the single-byte fold table
  (retail's lowers A..Z), +0x4a30 / +0x4a34 the offsets of the word tree and of a tree of allowed words.
- A tree: four offsets (from the tree + 0x48f4) to the child table (u16), the keys (u16, stored negated), the
  strings (bytes, stored negated) and the nodes; +0x10 "fold two-byte characters"; +0x14 the first node by two-byte
  character; +0x46f4 the first node by folded single byte. A node is 8 bytes: kind, key count, child base (u16),
  key or string offset (u32). Kind 1 branches on the next character (binary search of its sorted keys,
  FUN_10049910; the child is `children[base + index]`, and no base or a 0 child ends a word). Kind 2 is a run of
  characters that must follow (then `children[base]`, the same rule). Skipped characters in the text are stepped
  over inside a word (FUN_100495f0).
- Matching FUN_100491e0(engine, text, length, mode): at each position, a skipped character is stepped over; a word of
  the allowed tree is stepped over whole; a word of the word tree answers by mode. 3: yes. 1: yes when only
  skipped characters came before it. 2: yes when only skipped characters follow it. Modes 1 and 2 answer at the
  first word found, so a later word in the right place does not count. (Modes 0 and 4 are the chat mask, FUN_10049960;
  not built.) One oddity kept: after a match the width of "the first character" is read at the end of the match, not
  at its start.
- The test FUN_1004a200, in this order: engine 1 in mode 3 (a word anywhere), the exact names, engine 2 in mode 1 (a
  word at the start), engine 3 in mode 2 (a word at the end). Retail's file holds about 19,500 words and names;
  its allowed tree is what lets a name through that merely contains a short word.

**Ours.**

- `poldic.rs`: `unpack`, `Engine` (`matches` with `Place::Anywhere / Start / End`), `NameDic` (`parse`, `refuses`)
  and `NameFilter` (`load`, `test`, `creator_refuses`, `event_refuses`). The engine is its own type so the chat mask
  (modlog-gaps item 75) can add the mask modes to it.
- The dictionary is the player's own file and is not in the repository. `vana-client install` copies "entryz.dic"
  out of the setup's PlayOnline/PlayOnlineViewer.msi (its one cabinet is the stream "simple.cab" inside the MSI; the
  file's MD5 is checked against MsiFileHash) to `<game folder>/PlayOnlineViewer/data/dic/entryz.dic`, which is
  where a Windows install has it beside "FINAL FANTASY XI". The first-start download does the same.
  `vana-client dictionary SOURCE` does only that, for an install made before (SOURCE: the setup's part 1, an
  extracted copy, or the MSI). ffxi-wrapper installs through `vana-client install`, so it needs no change.
- Creator: FFXI-3322 and the name step after the length checks; a refused random name is dropped. Event op 0x71
  sub 3 answers through `Host::name_refused`.
- The filter loads off the UI thread when the creator opens (the name step waits for it) and is dropped on every way
  out, as retail unloads it.
- The copy takes the "entryz.dic" File row whose component installs and whose directory resolves to
  SquareEnix\PlayOnlineViewer\data\dic under INSTALLDIR, as `install` picks rows (the US viewer has one).
- A node with no keys still compares key 0 (polcore's caller passes count − 1 as the signed upper bound). A run node
  with no characters uses no byte; more of them in a row than the section can hold nodes is a damaged tree, where
  polcore recurses without end, and ours gives no match.
- Deviation: with no dictionary file at all, retail would refuse every name (the load fails). Installs made before
  this change have no file, so there the creator lets the name through, logs a warning that names the `dictionary`
  command, and leaves the check to the server. A file that is there and does not load refuses, as retail.
- `cabx::extract_all` takes entries that share bytes (same folder offset and size, WiX's stored-once copies) as one
  run: the bytes are streamed once, to the first wanted entry of the run, and every other wanted one is copied from
  it, whichever entry comes first (the viewer's cabinet has such runs; before, an unwanted first copy stopped the
  extraction). An entry that overlaps another's bytes without being a copy still fails, wanted or not.

## Character creator: random names by race (2026-11-11)

<!-- dll-build: 30261102_0 -->

Queue row 164, and what "Creator random names" really is: until now Num+ on the name step gave every race an
adjective + noun, which is retail's Galka generator only. Retail has one generator per race. This closes the "Not
built" bullet of the name filter entry (2026-11-11). Addresses are FFXiMain 30261102_0; polcore is the US viewer's.
Read in Ghidra, the FPU and calling details in Rizin, and the port was then run against FFXiMain's own code (below).

**The key and the message.** win_chmkname's per-frame key check (vtable +0x28, FUN_10239ae0) sends the window its
own message 0xc when DIK 0x4e (Num+) is pressed. FUN_10239b10 case 0xc: `rand() % 10 != 7` asks polcore for the
signed-in member's slot (common table +0x2f8, polcore FUN_10018f60) and that slot's 0x28-byte record (+0x2b4,
FUN_10018ff0), and prints the 15-character handle at record + 8 into a hint; one time in ten the hint stays empty.
Then `FUN_10239cc0(race, face, hint, out)` with the race window's and the face window's selections
(DAT_1066a164 + 0x14, DAT_1066a16c + 0x14; both 0..7). A 0 answer with a name under 16 bytes that the name filter
(FUN_101bb810) allows goes into the text input; anything else changes nothing.

**FUN_10239cc0, by race.** Cases 2..6 are tried twice while the name comes out empty.

- 0 / 1, Hume man / woman (FUN_10236a70): one 16-byte record of a name list, `rand() % count` (counts at 0x10388544,
  the files' sizes / 16). Men: file 0x7c01 for face 5, 0x7c03 for face 7, 0x7c05 for the rest. Women: 0x7c00 for
  face 6, 0x7c02 for face 5, 0x7c04 for the rest. The read is asynchronous (FUN_101c5df0, a thiscall on
  DAT_10663f84 with a buffer callback and a done callback); the window's draw (FUN_102397e0 → FUN_10239940) picks
  the name up when the done flag DAT_1066a198 is set, tests it the same way and sets the text.
- 7, Galka (the function Ghidra names after its "Error: Selected adj file not in range" string, 0x10236920): as
  built before. Noun `rand() % 981` of 0x7c07, its length class from the weights at 0x103884c0, an adjective class
  `floor(log2(rand() % (2 ^ (11 − class) − 1)))` (1 for a 0; retail computes ln × 1 / ln 2 through the FPU and
  truncates, which is the whole part of log2 at the CRT's 53-bit precision), adjective `rand() % count + first`
  of 0x7c06 (0x103884ec / 0x10388518). FUN_10239940 joins adjective + noun; 16 letters or more is cut to 16 and then
  fails the length test.
- 2, Elvaan man (FUN_102365d0): syllables from a 67-row, 7-column table (pointers 0x10387d50, rows used per column
  0x103884a4), `rand() % rows[column]` each. `rand() % 102` picks the columns: under 7 (1, 3, 5), 14 (1, 4, 6),
  21 (2, 3, 5), 28 (2, 4, 6), 35 (3, 0, 5), 42 (0, 1, 6), 62 (0, 1, 3, 5), 82 (0, 2, 3, 5), else (0, 2, 4, 6).
- 3, Elvaan woman (FUN_10236310): a 22-row, 6-column table (0x10387b28, rows 0x10387d38). `rand() % 100`: under 10
  (0, 1, 3), 20 (0, 1, 5), 30 (0, 2, 4), 40 (0, 2, 5), 70 (0, 1, 2, 4), else (0, 1, 2, 5).
- 4 / 5, Tarutaru: a 32 × 5 table of syllables, consonant row by vowel column (0x10388560; row 0 is the bare
  vowels), with a weight each (0x103887e0). FUN_102377c0 sums the weights: all, per row, per column.
  - A weighted cell is `r = rand() % total`, then the first cell whose running sum has `r <= sum` (so `<=`, not `<`);
    "mode 2" leaves row 0 out.
  - FUN_10237830, one syllable: the cell, then `rand() % 100` under 4 adds "h", under 8 adds the column's vowel
    again; then `rand() % 100` under 9 closes with "n", 11 "p", 12 "m", 13 "t".
  - FUN_10237af0, a rhyming pair: the first as above; the second's row is weighted within the first's column, and
    when that is the same row again its column is rolled within the row. `rand() % 100` then gives the second its
    "h" or doubled vowel: with a plain first, same cell under 45 "h", under 90 vowel, other cell under 5 / 10; with
    a lengthened first, under 10 (same cell) or 90 (other) nothing, exactly that number the other kind. The second's
    closing letter: with an open first `rand() % 100` (other cell), `% 12` (same cell, same lengthening) or `% 50`,
    under 9 "n", 9 "p", 10 "m", 11 "t"; with a closed first it keeps the first's letter unless a second roll
    (`% 100` from 40 up; same cell and lengthening `% 22`, or `% 6 + 9` after an "n") says otherwise. A second half
    that would repeat the first exactly closes with "l". A doubled vowel is the second's own, or one time in ten the
    first's when both close alike.
  - Man (FUN_102379a0), `rand() % 100`: under 40 FUN_10238070 (pair a b, syllable c: a c b c, b rolled again half
    the time, c's first letter doubled by small chances), under 55 FUN_102381b0 (a c b d c), under 58 FUN_102383b0
    (a b c d c), else FUN_102385f0 (two pairs and a syllable: a d c b e c; under 15 letters a 16-way weighted roll,
    0x10388a60, doubles first letters, never before a vowel). Over 15 letters: FUN_102383b0 again, and still over,
    a bare pair (FUN_10237a60).
  - Woman (FUN_10237410), `rand() % 100`: under 40 x z z, under 80 x y z z, then the same with a first letter
    doubled (85: x Z z z, 90: x Y y z z, 95: x y Z z z, 98: x z Z z, else x y z Z z); z is a "mode 2" syllable.
- 6, Mithra (FUN_10236ae0 on the hint's first 15 bytes): FUN_10236b20 keeps the lower-case letters only and, by
  how many are left, adds 0 to 3 syllables (FUN_10236c00: an unweighted cell with the "h" / vowel chance at 8 / 16
  and the usual closing, put in front, at a random place or at the end, the whole kept to 15). FUN_10236d40 then
  goes over it twice. First, three consonants in a row get a vowel pushed in after the first or the second (80 in
  100), two in a row one time in ten (a, e, i, o, u, or y / h). Second, every letter rolls `rand() % 100`: "a" and
  "i" double, take an "h" or a "y" before or after; "e", "o", "u" the same with other numbers; "c" turns to "k" or
  "ch"; "f" to "ff" or "ph"; any other letter is dropped on a 0, and the last letter of a name over 3 is dropped
  under 12 (doubled on a 10). A name equal to the hint or under 3 letters counts as empty.

**Ours.**

- `client/randname.rs`: `Tables` (parsed from the FFXiMain.dll the client already reads, `dat::ffximain`), the eight
  generators, `generate` (FUN_10239cc0 + FUN_10239940) and `roll` (message 0xc). `creator::roll_name` reads one
  record of a list at a time and puts the first letter in upper case as the text input does.
- Nothing of the tables is in the repository. The on-disk DLL has its data section in the clear; the block
  0x10387b28..0x10388aa0 is found by the Galka noun weights (the three small Galka number tables were already in
  our source, since the first random names) and read at fixed distances from them; the syllable pointers go through
  the PE section table. A DLL without that block (or with it twice) gives no tables: then only a Galka gets a
  name, from the lists and those numbers.
- Both callers (Num+ and the modern creator's random button) go through `creator::random_name`: the race, the face,
  and the name filter's check.
- There is no PlayOnline handle here, so the hint is always empty: what retail does when polcore has no member slot
  or record for it (FUN_10239b10: either lookup below 0 leaves the hint empty). A Mithra's name is then built from
  syllables alone. The account login never stands in for the handle: it is not public, and a Mithra roll keeps most
  of its letters.
- The tables load off the UI thread the first time the creator opens; the name step waits for them.
- Not built: retail's reads are asynchronous, so a list name lands a frame or more after the key; ours is there the
  same frame. Retail's fixed stack buffers (a Tarutaru man's 28 bytes) can overflow on names that only very rare
  rolls make; ours just builds the name and cuts it.

**Checked.** A Windows program under Wine maps FFXiMain.unpacked.dll at 0x10000000, replaces rand() (0x10315fe0) with
the CRT's generator on a known seed, the list read, the name filter and the text input with stubs, sets the FPU
to 53 bits and calls FUN_10239cc0 and FUN_10239940 themselves. 1,105,000 names (5,000 per Hume race and face,
200,000 per Elvaan and Tarutaru generator, 10,000 for each of 22 handles for the Mithra, 5,000 Galka) are the same
as ours letter for letter, and so is the count of rand() calls of every one (test `same_names_as_retail`, run with
`VANA_RANDNAME_RETAIL` set to the harness's output). Not checked live in the creator.

## Lobby netwait: the backdrops, the rename as its own run, the time-out and FFXI-3115 (2026-11-12)

<!-- dll-build: 30261102_0 -->

Queue row 144, the four things "Lobby: netwait and netbar" (2026-10-26) left undone. None was built. All addresses
are build 30261102_0 (the older entry's are 30261006_0; FUN_1023b550 is now FUN_1023cb60).

client/netwait.rs, net/lobby.rs, client/mod.rs, client/game_ui.rs (`backdrop_window`).

**The run (FUN_1023cb60(connect, 1, 0, op, slot)) and how it ends.** Every step goes through FUN_1023d170, which
pumps a frame, starts the step (FUN_100db170), then calls the step function once a frame until it is done. Three
ends:
- Step 1 or the op's own step fails (LAB_1023d116): both windows close, the popup of `thunk_FUN_100efa60()`
  (FUN_1023fab0), return -1.
- The refresh after a change fails, steps 0x13 / 2 of ops 2, 3, 5 and 6 (LAB_1023d0a6): both windows close, that
  popup, then the popup of code 0x73, FFXI-3115 "Connection to the FINAL FANTASY XI server lost. / Returning to the
  PlayOnline FINAL FANTASY XI top page.", return -2.
- Done: p = 1 for 10 frames, both close, 0.

The code (FUN_100efa60): no link object 0x65; the link's error (FUN_100efa30); else the object's +0x136ac; else
**0x71**, FFXI-3113 "Protocol time out error.".

**The time-out (FUN_100edfe0 / FUN_100edff0).** One counter, DAT_104cb7f8. FUN_100edfe0 zeroes it; FUN_100edff0
adds 1 and answers `0xe0f < counter`, so the 3600th counted call fails. Each step function zeroes it on its first
call (sub-step 0) and tests it on later ones:
- Step 1 (FUN_100ed920): only in its waits (cases 2, 6, 8, 10, 0xe, 0x10, 0x12, 0x14), after the poll, and only
  with the sub-step at 0xe or more: the waits for 0x05, 0x20 and 0x23.
- Step 3 (FUN_100ee2a0): while 0 < sub < 10 (not in the PlayOnline handle steps).
- Steps 2, 4, 0x14, 0x16, 5, 0x17 (FUN_100ee0f0, 100ee7d0, 100eea40, 100eecb0, 100ef160, 100eef20) and 0x13
  (FUN_100ef220): every call after the first.
A step that times out returns -1 with no link error set and +0x136ac zeroed at its start, so the code is 0x71. The
link is not touched: FUN_101164f0 still calls it alive (state not 0 and not 6), so the next op's step 1 jumps from
sub 5 to 21 and the next request goes out on the same link, the old one still unanswered.

Ours: each table frame knows whether it is its step's first call and whether it counts (`netwait::counted`); a
reply wait repeats its frame, so the count runs while it waits. Past 3599 the run ends with `End::TimedOut`. The
worker is told through `lobby::Watch::give_up`: the lobby link's reads now wake every 100 ms (they had no time-out
at all), stop with `Abandoned`, and keep the bytes read so far; the worker hands the link back
(`Task::LobbyBack`), request still open, so the lobby goes on as retail's does. At 30 calls a second that is two
minutes per step.

The link keeps what each request written still has to come (`lobby::Owed`): a view reply, or on LSB for 0x1F and
0x07 a data message first (0x01 / 0x02), then after the loader's 0xA1 / 0xA2 the view reply (0xA1 also the data
0x03). A view reply goes to the oldest request owing one, a data message to the oldest waiting for its type; one
that goes to an earlier request than the current one (its wait given up) is read whole and dropped, its key
counter step kept (LSB stepped its counter when it sent it), and the netbar does not count it.

LSB's paths that skip or replace a step's messages (src/login, read 2026-11-13):
- A refused 0xA1 (maintenance and no character to list): view 0x04, no data 0x03.
- 0x1F with no data session: view 0x04 in place of the data 0x01.
- A refused 0xA2 (zone full, character already logged in, maintenance or login limit, no zone row, no map
  address, the session insert failed): view 0x04 in place of the 0x0B, one for one.
- Refusals of view-only requests (0x26 version, 0x14 deletion off, 0x22 name or pass, 0x28 name): one 0x04 for one
  reply.
- Closed sockets (0xA1 or 0xA2 with no account, 0x07 / 0x14 / 0x21 / 0x28 account or name checks, database
  failures): the link is broken, nothing to account.
- No answer at all: 0xA1 whose account id is not the session's, 0x07 with no data session.
A refusal settles what it replaces: a 0x04 ends the data message its request still waited for. While a data
message is awaited, the view link is watched too (a 1 ms look each round, the view link first, since LSB sent a
late refusal there before it took the later requests): a 0x04 for the current request is its result at once, as
for a refused 0xA1 (before this, ours waited for a 0x03 that never came until the time-out). Not covered: the two
no-answer paths leave their request owed for good, so the next replies of the same kind go to it (nothing can tell
an answer that never comes from a late one).

The
time-out and the worker's result race for one state (`Watch::give_up` / `Watch::finish`): a result in before the
3600th call goes on as usual, and a worker that finds the run given up hands the link back instead of its result.
The time-out frees the UI at once (the popup's OK, the login form), since a worker can be held up outside a read
(a PlayOnline transaction, a connect); the late `LobbyBack` then leaves `busy` alone.

**After a failed run, by caller.** Read from each caller; ours now follows them for a time-out, a refusal, and a
failed refresh:
- Entry, op 0 (FUN_1023fc20): any failure returns -2, the lobby is left. Ours: the login screen with the error.
- Log-in, op 1 (FUN_10241200, from FUN_10246c80): -2 or code 0x14b leaves; -1 goes back to the title menu (from
  the creator with the title music started again, FUN_10246b80).
- Delete, op 2 (FUN_1023c840): -2 or 0x14b leaves; -1 stays on the delete screen. Ours also keeps the screen for a
  refused delete now (it left the lobby before).
- Rename, op 5 (FUN_10244c00): the old name goes back; -2 or 0x14b leaves; 0x139 / 0x142 remember the name and the
  code, and typing that name again shows the code without a request (local_100 / local_228); else the select screen.
- Name check, op 4, and create, op 3 (FUN_1023ad30): -2 or 0x14b leaves the lobby (ours went to the title menu for
  0x14b); else the world step again (op 4) or the race step with the names cleared (op 3).

**Op 5 is its own run.** FUN_10244c00 stores the new name in the slot, runs op 5 (steps 1, 0x16, 0x13, 2: the
rename, then the list again) over the select screen with no fade, and returns 1. FUN_10246c80 then calls
FUN_10241200: the select screen fades out and op 1 runs. Ours did the rename and the log-in in one Task behind one
bar, after the fade, never asked for the list, and left the lobby on a refused name. Now `Task::Renamed` (0x28,
then 0x1F) ends the first run over the select screen, and the log-in is the second.

**The backdrops.** "menu    ptcbgwin" and "menu    hnbackwi" are the same window: no handler of their own, one
element 640 x 240 at (0, 0), sprite lobbywin 85, registry flags 0x11002f (8 no open animation, 0x20 no frame,
0x100000 scaled by W / 640 and H / 480). Sprite 85 is three cells: two 640 x 240 halves of "menu    newtex" drawn
additively (source alpha 145 and 97 of 128, the lower one at half colour), and the small logo from titlwin at (32,
32)..(236, 144). So it is a wash over whatever is behind, not an opaque panel.
- Entry (FUN_1023fc20): ptcbgwin and lobyhelp (no text) open, 'sfin' and 8 + 8 + 8 frames (FUN_1023fbe0,
  FUN_1023fb60 twice), the run, then 'sfot' and 34 frames (FUN_1023fc00) and both close. Nothing is behind it: the
  title's scene loads after the entry returns.
- Log-in (FUN_10241200): before it FUN_10246c80 sets the clock to 12:30 (FUN_10247130(0xc, 0x1e)) and starts the
  title's scene again (FUN_10246a90: resource 0x17, 'main'), so the wash lies over the title flyover. hnbackwi opens,
  lobyhelp closes, 'sfin' + 'ffin' and 8 frames (FUN_1023fb20), the run, 10 frames; then the hn* windows close,
  'sfot' + 'ffot' and 34 frames (FUN_1023fb80), hnbackwi closes, 2 frames.
- The delete and the rename keep their screen under the run.

Ours: `GameUi::backdrop_window` draws the sprite scaled. The entry draws it over black, which hides our login form
and title for the run (retail has neither there); the run starts 24 frames in (at once in the modern UI, which
has no backdrop or fade there), and a good entry fades out before the title menu comes up. The log-in is a screen
of its own, `LobbyScreen::Run`: the title's scene, the backdrop, the run after 8 frames (every log-in, scripted
ones too), and the error popup if it fails. A character the held list lacks fails before anything is sent
(`lobby::Unsent`): FFXI-3101 over the backdrop and the title menu, the link kept.

**Test hook.** `FFXI_LOBBY_MUTE=CMD[:N]` (hex, e.g. `07` or `1f:2`) holds back that view request, every time or
only the Nth on the link, so its reply never comes.

**Checked.** 1004 tests pass (new: the 3600-call count, the refresh's own count, the counted sub-steps, the lead
frames, a given-up read that keeps the link and drops the late reply ahead of the next one, the same on LSB's data
link, the race between the time-out and the result, a log-in of an unlisted character that keeps the link, LSB's
refusals of 0xA1, of 0x1F with no data session and of 0xA2, each at once and after a time-out). Live
on the test server, before the late-reply and race changes, classic UI: the
entry backdrop; a log-in through the select screen into the world; `FFXI_LOBBY_MUTE=07`: FFXI-3113 after 120 s
over the backdrop, OK, the title menu, and the select screen works again on the same link; `FFXI_LOBBY_MUTE=1f:2`
on a delete: FFXI-3113, then FFXI-3115, then out of the lobby.

**Not done, not checked.**
- A broken link (a closed socket, a bad reply: retail's 0x65 / 0x67 / 0x68) still sends ours to the login screen
  with its own text. Retail shows the code and stays in the lobby, and step 1 of the next op connects again. New
  gaps row.
- The modern layer keeps its login form at the entry (no backdrop there); the log-in's backdrop is drawn under it.
- What 'ffin' shows at the log-in depends on the title's scene having loaded; ours has it loaded already.
- The rename was not run live (no character with the rename flag on the test server). The create and name-check
  paths were not run live after the change.
- The 30 calls a second is still the earlier entry's reading of the lobby's frame rate.

## Lobby: what the PlayOnline calls return, error 0x68, and the PlayOnline-coded popup (2026-11-12)

<!-- dll-build: 30261102_0 -->

Queue row 145, the three "Unclear" points "Lobby: netwait and netbar" (2026-10-26) left. None was built. FFXiMain
addresses are build 30261102_0 (FUN_1023be30 of the older entry is FUN_1023d440); polcore's are the US viewer's
polcore.dll (the common function table at 0x100c4180, FFXiMain's DAT_10457bdc).

net/lobby.rs, net/pol/mod.rs, net/pol/polpro.rs, client/mod.rs, client/game_ui.rs (`lobby_error_text`),
client/netwait.rs (comment only).

**Step 3 from sub 0xe (FUN_100ee2a0): the calls are polcore's character list and ChangeMyStatus.**
- polcore keeps 0x40 character entries of 0x68 bytes (0x104533e0; table slot 0xb1, FUN_1001d8b0, copies one out):
  +0 bit 0 in use, +2 a u16 product (1 = FINAL FANTASY XI), +4 the world key, +8 / +0xc the content id, +0x10 a
  u32 whose low byte is the entry's index, **bit 0x8000 "linked to a handle"** and bits 16..21 the handle. The
  viewer fills it from LoadCharacterList (1/3, FUN_1001d340).
- FUN_100efee0(slot) -> FUN_100eff30 looks for the entry in use with product 1, the slot's content id, +0xc zero
  and key = u16 +0x13828 | u16 +0x1382a << 16 | u8 +0x1382f << 24 of the lobby's record (the 0x20 record's +4, +6
  and +0xb). None: the state's +0x136ac = -1 and the step fails.
- Sub 0xe (text 8 0x10), flag 0x8000 set: slot 0xc3 = ChangeMyStatus (FUN_10019b90 -> FUN_10019bc0) with (the
  handle, the entry's index, 0, -2, -1, 1); the ticket goes to +0x136a8, a negative one to +0x136ac and the step
  fails. Sub 0xf (text 8 0x11) polls slot 0xc4 (FUN_1001a2f0 -> FUN_10019f70) once a frame: 0 wait, negative to
  +0x136ac and fail, positive the step is done (sub 0x16). So the path is 14 -> 15 -> 22, as ours took it *(inf)*
  before; it is now read.
- Flag 0x8000 clear: sub 0x10 (8 0x12) picks the first handle with a free slot (FUN_100efe60: slot 0xad entries
  with bit 0 and one of 8 slot bytes free), unlinks and links (slots 0xb8 / 0xb7, FUN_1001deb0 / FUN_1001dee0) and
  starts the list's store (0xb3); 0x11 (8 0x13) polls it (0xb4); 0x12 (8 0x14) starts a second store (0xb5); 0x13
  (8 0x15) polls; 0x14 / 0x15 are 0xe / 0xf again, and an entry still not linked there fails with no code (the
  popup then shows 0x71). Not built: ours refuses a character that is not linked yet (queue row 146).
- The poll's own failures (FUN_10017480): -0x203 when polcore is not signed in (DAT_100ffab0), -0x104 once the
  transaction is 100 s old. The 3600-call count of row 144 does not run here (step 3 counts only below sub 10).
  A refused transaction gives -0x1450 - status through FUN_10017cb0's mapping (ours: `polpro::error_code`).

**Under xiloader.** The loader stands in for the viewer, so the returns are what it wrote into polcore:
- It calls FUN_100143f0 (its "INET mutex" pattern), which sets the signed-in flag DAT_100ffab0.
- It finds the list through slot 0xd3 and writes one entry per character of LSB's data message 0x03 (count @1,
  16-byte entries from 0x10: the content id, then u16 character id, u8 world, u8 the id's high byte): +0 = 1, +2 =
  1, +4 the key, +8 the content id, +0x10 = the index, +0x11 = 0x80. So **every entry is linked to handle 0**
  and FFXiMain's lookup is against the data link's list: a character the 0x20 lists and the 0x03 does not (or under
  another key) fails the log-in with -1.
- ChangeMyStatus then really runs. The stock loader resolves pp000.pol.com to 127.0.0.1 and answers on port 51220
  itself: a 24-byte connect reply, a 24-byte header (length 0x20, the address 127.0.0.1) and the request echoed
  with its first 32 bytes zeroed, which polcore takes as a good reply with a zero session value. Steven's fork
  relays the transaction to xi_profile instead. Either way sub 0xf ends positive after a few frames.

Ours: `Lobby` keeps the 0x03's entries (`pol_entries`) and `select` fails with `Failed(-1)` when the picked
character is not among them, after the 0x0B as retail (the lobby has closed the link by then). On the PlayOnline
path `Profile::select` already made the linked entry the active character with the same arguments; its failures now
carry the codes: -1 for no entry, polcore's code for a refused ChangeMyStatus or a bad checksum
(`polpro::local_code`). A socket failure there has no polcore code in ours and still shows as 0x65 (polcore's
socket codes were not read).

**Error 0x68 (FUN_10115ea0 case 5).** The wait for the 0x0B first takes the reply (FUN_10116f30: the map and search
addresses, the key counter), then tests data +0x144, which is the count of the last 0x20 (its u32 @0x1c): zero
fails the wait with the link's code 0x68, FFXI-3104. The link's state is only zeroed, so the link stays up. It is
not in the popup table: the text is "Error code: FFXI-3104" alone. Ours: `select` with no list held sends the 0x07
from an empty record, reads the 0x0B and fails with `Failed(0x68)`. The select screen cannot reach this (no list,
nothing to pick).

**The popup, FUN_1023d440(code, wait) (was FUN_1023be30).**
- A code that is not 0x6c and not negative: FUN_100182e0(3000 + code), the FFXI popup ours had.
- 0x6c or a negative code, with the start switch -POLCON off (the state's +0xa4, FUN_10102490; set only with
  `-net` above 2 and the switch) and the PlayOnline job runner there (DAT_104e0ab8, the normal case):
  FUN_100182e0(code) unchanged. FUN_10018310 then shows 0x6c as the FFXI code 108 ("Error code: FFXI-0108", not in
  the table), and a negative code through FUN_10018180: a PlayOnline job (table 0x103632c8) fetches polerr.bin's
  message for it, and FUN_100181d0 shows group 7 id 0, "Error code: POL-%04d", with the code's magnitude, a line
  break and that message; with no message the first line alone. FUN_1023d440 waits for the job (FUN_10018270).
- Otherwise (the switch on, or no job runner): the same first line, a line break and group 7 id 0x3e ("Unable to
  acquire error messages. / Switching to direct numerical display mode.").

Ours: `GameUi::lobby_error_text`: 0x6c as FFXI code 108, a negative code as "Error code: POL-nnnn" with no second
line (no polerr.bin on a client without the viewer), the rest as before. `failure_code` is signed now.

**A failed log-in shows the popup.** Ours sent every failed log-in (a refusal such as FFXI-3201, a broken reply)
to the login screen with its own text. Retail (FUN_1023cb60 LAB_1023d116, FUN_10241200's -1): the windows close,
the popup, then the title menu; FFXI-3331 leaves the lobby. Now: `Task::SelectFailed` hands the link back when it
is still up (a refusal, the 0x68; `link_kept`), the popup shows over the log-in's backdrop and OK goes to the
title menu. With the link gone (a broken reply, or PlayOnline's part, which runs after the lobby closed it) the
popup shows the same, and the lobby is left on OK: retail connects again in the next run's step 1, which ours does
not have yet (the gaps row of 2026-11-12, "a broken link").

**Checked.** 1009 tests pass. New: the loader list's entries, a character the list lacks (-1, link not kept), the
0x68 with the link kept, the codes of each failure, polcore's code of a refused transaction. Live on the test
server, classic UI: a log-in into Bastok Markets (LSB's 0x03 holds the character under the same content id and
key as its 0x20); a second log-in of the same character while the first is in the world: the run's windows close,
"Error code: FFXI-3201 / Same character is already logged in. ..." over the backdrop, OK, the title menu, and
Select Character works again on the same link.

**Not done, not checked.**
- The PlayOnline-coded popup ("Error code: POL-0001") and the 0x68 were not seen live: LSB gives no way to make
  them.
- polerr.bin's message on the popup's second line.
- ChangeMyStatus's place against LSB with xi_profile: retail asks it in step 3, before the map connection, and a
  failure there fails the log-in; ours sends it at the first zone-in (client/friends.rs) and logs a failure. New
  gaps row.
- Linking a character to a handle (subs 0x10..0x15): queue row 146.
- polcore's codes for a socket failure inside a transaction.

## PlayOnline: registering a character to a handle, and the list reload after a change (2026-11-12)

<!-- dll-build: 30261102_0 -->

Queue row 146, the open points of "PlayOnline sign-in (net/pol)" (2026-11-01): characters not yet linked to a
handle, the handshake's bytes 0x0c..0x17, and the stale address bytes. FFXiMain addresses are build 30261102_0;
polcore's are the polcore.dll installed beside it (file version 1.18.12, the common function table at 0x100c4180;
table slot = FFXiMain's thunk offset / 4). The 2026-11-01 entry's polcore addresses are another build's.

net/pol/polpro.rs (`Tables`), net/pol/mod.rs (`Profile::select`, `register`, `reload_characters`, `unlinked`),
net/lobby.rs (`refresh`, `registers`, `failure_code`), client/netwait.rs (step 3's second path), client/mod.rs.

**A character no handle holds (FUN_100ee2a0 subs 0x10..0x15).** Ours stopped the log-in with "not registered to a
PlayOnline handle yet". Retail registers it on the way in:
- Sub 0xe finds polcore's entry (FUN_100eff30) and reads it (slot 0xb1); +0x10 bit 0x8000 clear sends it to sub
  0x10.
- Sub 0x10 (text 8 0x12): FUN_100efe60 takes the first handle (slot 0xad, FUN_10018ff0: 0x28-byte entries at
  0x1045b520, +0 bit 0 = exists) with a free slot byte among its 8 (+0x20.., bit 0 = taken, bits 1..6 the
  character's index). None: the step fails with code -1. Then polcore's unlink (slot 0xb8, FUN_1001deb0 ->
  FUN_1001dde0; the answer is ignored) and link (slot 0xb7, FUN_1001dee0): the character takes the handle's first
  free slot, its entry gets the handle in bits 16..21 (0x1001e00b), the slot in bits 22..24 (0x1001dfe6) and bit
  0x8000, and its bit in the changed map (0x104533c0, FUN_1001db20). Link answers: -0x1c03 / -0x1c16 an index
  past 0x3f, -0x1c04 no such handle, -0x1c05 no such entry, -0x1c00 linked already, -0x1c01 the handle is full;
  unlink's -0x1c06 when no slot of the handle names the character. A negative answer is the step's code. Then the
  store starts (slot 0xb3, FUN_1001e4e0 -> FUN_1001da90).
- Sub 0x11 (8 0x13) polls it (slot 0xb4, FUN_1001e500 -> FUN_1001db80). **StoreCharacterList is transaction
  1/10**, body 0x248: the 0x244-byte payload and its checksum, the reply a header alone. Payload: bytes 0..0x40
  every entry's order byte (+0x10's low byte, from the list record's byte 1); then 8 bytes an entry: byte 0 is 0
  for an entry that did not change, else 1 linked / 2 not linked, byte 1 the handle, byte 2 the slot, the rest
  zero (0x1001dc65..0x1001dcef). The buffer is the transaction's, not cleared: an unchanged entry's bytes 1 and 2,
  a changed but unused entry's 0..2 and the payload's last 4 bytes are what the last transaction left (ours:
  zeros). FUN_1001da90 first makes the order unique (FUN_1001d9d0: used entries claim their place in index order,
  any entry whose place is taken gets the lowest free one). With no changed entry and no moved place the poll
  ends without a connection (state 1). A good reply clears the changed map (state 6). polcore keeps the link in
  its tables whether or not the store goes through.
- Sub 0x12 (8 0x14) starts the handle list's store (slot 0xb5, FUN_1001a860 -> FUN_100191b0; 0/8, body 0x648),
  but sub 0x13 (8 0x15) polls it through slot 0xb4, **the character list's poll** (0x100ee6a9 calls the same
  thunk as 0x100ee61a; the handle list's own poll is slot 0xb6, FUN_1001a880 -> FUN_10019300). That poll runs
  the character store's states on the handle transaction: nothing changed since the store, so it ends at state
  1. Either poll would end there (a link changes no handle's own fields), so nothing is sent. Ours sends nothing.
- Subs 0x14 / 0x15 are 0xe / 0xf again: the entry is linked now, ChangeMyStatus (handle, index, 0, -2, -1, 1),
  whose body names the slot just taken (+0x11 = 1, +0x12 the slot).

Ours: `polpro::Tables` holds polcore's two tables as far as this needs them (the entries' used bit, product,
three dwords, order, linked bit, handle and slot; the handles' exists bit and slot bytes) with `load_handles`,
`load_characters`, `find`, `free_handle`, `unlink`, `link`, `store_body` and `stored`; `Profile::select` calls
`register` for an unlinked entry (one 1/10 transaction), then ChangeMyStatus. `Lobby::registers` tells the
waiting screen, whose step 3 then runs 14 -> 16 -> 17 -> 18 -> 19 -> 20 -> 21 -> 22 with texts 8 0x10, 0x12,
0x13, 0x14, 0x15, 0x10, 0x11 (`NetWait::login`).

The list reader, re-read for this (FUN_1001d340 states 0, 6, 8): every load first clears each entry's used and
linked bits and each slot's taken bit; a record is [0] index (past 0x3f skipped), [1] order, [4] linked (bit 0
for the entry's flag, any non-zero value for the handle's slot byte), [5] handle, [6] slot, u16 @8 product,
dwords @0xc / @0x10 / @0x14. **The entry's slot bits are set from the handle byte** (`[5] & 7`, 0x1001d641), not
from [6]; the handle's slot byte is right. Kept as retail has it (it only shows in the store's byte 2 of an
entry unlinked without a new link). polcore does not bound [6]; ours skips a slot past 7. `Profile` used to keep
the raw records and take the first match in record order; FFXiMain's lookup is by entry index.

**After a create, delete or rename: step 0x13 is the PlayOnline list reload.** The run's step 0x13 is
FUN_100ee1e0 (not FUN_100ef220, which is step 6): sub 0 (text 8 9) starts polcore's LoadCharacterList (slot
0xaf, FUN_1001e520 -> FUN_1001d2f0), sub 1 polls it (slot 0xb0, FUN_1001e540 -> FUN_1001d340), a negative
answer is the step's code, subs 2 and 3 pass. So a character made in this session gets its PlayOnline entry
before the lobby's list comes again (step 2), unlinked, and its first log-in registers it as above. Ours ran
the four frames and sent nothing, so on a PlayOnline sign-in a new character had no entry and its log-in failed
with -1. Now `Lobby::refresh` (the three change tasks) reloads the list first on a PlayOnline session
(`Profile::reload_characters`, the same 1/3); a failure counts as the refresh's (FFXI-3115 follows). Under
xiloader the loader rewrites polcore's list from the data link's 0x03, as before.

Steps 0x11 (FUN_100eefd0: the handle list's store with its own poll, then the character list's) and 0x12
(FUN_100ef0c0: text 8 0x1b, the handle list's store) have a place in the step switch (FUN_100da750) and in
FUN_100dbac0's counts (4 and 2), but nothing starts them in this build.

**A PlayOnline code attached to a failure was not found.** `Profile::select` attaches polcore's code to the
refusal it came from as a context; `lobby::failure_code` and `link_kept` looked for `Failed` in the error chain,
where a context does not appear as itself, so a refused ChangeMyStatus showed FFXI-3101 instead of its POL code
(the test built the error the other way). Both read the code with `downcast_ref` now.

**The handshake and the address bytes, in this polcore.**
- The connect handshake (FUN_10017c40): byte 0 = 0, byte 1 = 1 when the transaction is not enciphered (never on
  this path) else 0, u16 @4 = 1, the port @6 and address @8 from the 20-byte address global (0x100ffab8), 0x18..
  0x27 zeroed. Bytes 0x0c..0x17 are not written, as the 2026-11-01 entry has it. The request header
  (FUN_10017e90) zeroes its 8..0x17 before the cipher runs, so what the next handshake carries there is the
  keystream's bytes 12..23 from the IV: the same 12 bytes in every handshake after the first on a transaction slot,
  which carries what the buffer held before (zeros in ours). A server cannot require them of the first one.
- The address global is written once, from the chat greeting (FUN_10010570 -> FUN_10014480): {u16 1, u16 port,
  u32 address} at the frame's -0x244 and the next 12 bytes of the frame (-0x23c..-0x231), which the function
  never writes. They are the stack's leftovers, so a server cannot know them; the authCode enciphers all 20
  (FUN_10014be0). Ours sends zeros there.
- Whether a real server checks the handshake token's use or either group of bytes still needs a PlayOnline
  server *(not verified)*.

**Checks.** polcore itself, run under Wine (its table lock, transaction gate, notify and send patched out; the
reader, link, unlink, order pass and the store's body builder called at their states), against `Tables` on
20,000 random lists with leftover order and slot bytes: the entries after the load, 69,877 link / unlink answers
(every code above among them), the slot bytes and the first 0x240 bytes of the body all
equal. One difference found and kept: unlink with a handle index past 0x3f reads the byte after the handle
table before its range test (-0x1c04 where the range's -0x1c16 was meant); FFXiMain never passes one. Unit
tests: the tables, `select` against a profile server in the test (1/10 then 4/5 with the slot; a linked entry
4/5 alone; -1 with no free slot or no entry; a refused store's code, the link kept), the reload then
registration of a new character (1/3, 1/10, 4/5), the waiting screen's calls. 1,014 tests pass. Live on LSB: a
log-in still goes through (lobby 0x07 / 0x0B, zone-in).

**Not done, not checked.**
- None of this was run against PlayOnline: there is no server to run it on, and LSB under the loader never has an
  unlinked entry. A create, delete or rename was not re-run live on LSB (their refresh is unchanged there).
- The server's side of the store: whether it wants the stale bytes any particular way, and what it answers for a
  bad link.
- polcore 1.18.12's ChangeMyStatus sends nothing when no argument changes a value and one has gone through
  before (FUN_10019bc0's flag at the transaction's +0xde, FUN_10019f70 state 1); ours always sends (the logout's
  with no active character, for one). And status 0x72 comes with a 0x20-byte body it keeps (FUN_10019f70 state
  4). New gaps row.
- The handle list's store (0/8, FUN_10019300) is not built: nothing in the game changes a handle.

## Title movie: the camera list under the movie camera (2026-11-16)

Addresses are 30261102's.

- The lobby state `FUN_10013ad0` draws through camera lists as the world state does. Case 0 creates the camera object
  (`FUN_1001e470` sets game `+0x50`). Each frame, case 1 probes the collision under that camera (`FUN_101829c0`: from
  0.51 above the eye, 100 down, else 15 up; constants at `0x103378d0`) and copies the list the hit names into the scene
  (`FUN_1017a960` -> `+0x3912c`, the list `FUN_1017cae0` draws from).
- Ours: the flyover set no list, so it drew every placement. Ru'Aun Gardens (`ex1c`) places a detailed mesh and a
  simpler stand-in at one spot in 113 places (`bri_gate_a_h` / `m_bri_gate_a`, `osid_cen_pb_m` / `m_osid_cen_pa`), and
  both of each pair z-fought. `FlyoverData` now builds the zone's `Ground` on the loader thread, and each frame the
  list under the movie camera goes to `set_camera_list`; the crossfade's capture gets the list under the outgoing
  camera. As in the world, past the Retail Draw Distance the list holds within retail's reach (`far`, from the zone's
  draw distance under the Clipping factor) and the rest draws beyond it, of a variant group only the simplest mesh.

## Title movie crossfade: the outgoing frame captured once (2026-11-16)

- Op 0x10 in a title movie fades out the frame before the cut over the new shot, as the world's crossfade does
  (event.rs `Cross`, `cross_capture`). `Flyover::render` drew the outgoing shot again on every frame of the crossfade,
  in the same command encoder as the new shot. The zone's uniforms go up with `queue.write_buffer`, so both passes
  read the camera written last (the new one), while CPU run culling (`Cull::runs_shown`) for the outgoing pass had used
  the old camera: runs the old camera could not see were skipped and dropped out of the faded image (Pashhow `mov4`,
  the marsh bed around the cut at about 30 s; one terrain draw, `or_la_coi1_m`, a mirrored instance).
- Now the outgoing frame is drawn once, offscreen, from the camera it had, in its own submit, then faded out as a still.
  The zone is drawn once per frame during a crossfade instead of twice.
