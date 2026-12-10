# Graphics and the GPU

Backends, gamma, uploads, shadows, graphics options, upscaling, material maps, recording.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Lock-on on engage, walking hitches: GPU mips, budgeted uploads, shared models (2026-10-21)

Decompile: all.c / all.asm (lock-on items traced by a sub-agent; notes in scratchpad lockon/). Inferred items are
marked *(inf)*. Profiling logs and scripts: scratchpad stutter/ (walk.sh, spikes.py, load.sh; q_*.log are the clean runs).

### Lock-on
- The auto lock was firing. "lock off" is only logged when the lock was on: the user's first engage stayed locked
  until the kill; in the second the lock went 5 s in with no target drop, i.e. a player input. Ours let Escape,
  a click on nothing, a click on another actor and Tab clear or switch the target, and any of them unlocked.
- FUN_10151f20 (the target-action runner) does nothing while locked (+0x5c & 3) unless in sub-target mode: Tab,
  Escape (key 0x92: bindings N + 0x10, Esc + 0x80), right-button release (0x8c) and the mouse pick (0x8b) are all
  refused. Now target::picks_allowed. A left click on nothing never clears the target (FUN_10151d20 keeps it and
  runs FUN_101524e0(0), the confirm key on it): ours keeps it and talks to an NPC target *(inf: monsters take no
  action on that click)*.
- Only s2c 0x058 locks (LAB_1009e570, unchanged; LSB sends it from CPlayerController::Engage). FUN_101514a0's
  engaged auto-pick and /attack only target. Callers of FUN_10150da0: key 0x30 and /lockon (cmd 0x59) toggle; the
  rest unlock (status leaving 1 / 3, death, +0x22 = cursor moved off the actor to a ground point, invalid target,
  target change, server-forced position FUN_1008b680 *(inf)*, Mog House layout). FUN_10152770 re-locks after
  sub-target selection.
- Key 0x30 = DAT_103619f0 + 0x30*6 = [0xc037, 0, 0]: Numpad * only (not while typing, no Ctrl / Alt); Key
  Assignment never rebinds 0x30 / 0x44. Compact keyboards (config 0x42 = 1 / 2, default 2): FUN_1011fbc0 turns
  the key of config 0x60 (default DIK 0x23 = H) into pad bit 0x400, the bit key functions 0x30 / 0x44 / 0x7e read
  (pad callback FUN_1011dc20), so H is Numpad * there. Implemented. The physical pad button is the 5th entry of
  the pad list (FUN_10004eb0, local_f0[4] = 10) *(inf)*.
- Facing: nothing turns the player toward the battle target while engaged and unlocked; while locked, FUN_100a6210
  sets the yaw only on movement input or auto-run. Ours keeps facing the target every frame while locked (the
  user's spec; differs from that reading *(inf: retail's schedules may turn the attacker)*).
- Config 7 = 0 by default = auto lock-on; cfgapply maps it as LAB_101a2c60 (+0x51 = (v == 0)). Not flipped.
- Logs now say why: "lock on 0x… (engaged, auto lock-on | Numpad * | /lockon)", "lock off (target changed |
  Numpad * | disengaged | dead | target dropped | no target or an event)", and "0x058 assist …". Unit test
  target::tests::engage_locks_by_default.

### Walking hitches: what they were
FFXI_PERF=1 now logs every frame whose start-to-start gap is over FFXI_PERF_SPIKE ms (25) with its spans and what
was loaded or created in it (client/perf.rs note / timed). Baseline (old code + only this logging, same routes):
- Every new actor in range: texture mip chains box-filtered and BC re-encoded on the UI thread, 1..9 ms per
  texture, 25..40 ms a model.
- Its animations packed on the UI thread, then the whole animation-key buffer re-uploaded: sources were keyed by
  Arc address and every respawn loaded the look again, so it only grew (2 MB to 42 MB within 2 minutes in 230),
  and each new model cost 100..470 ms. The GPU then spent as long again before the next frame.
- Each actor had its copy of a model (no sharing of identical looks); equipped NPCs of one race each carried
  the same ~600k-word motion set.
- The zone swap: 250..300 ms on the UI thread (ZoneRenderer::new: shader compile, geometry, 60 MB of textures).
- Any CPU-to-GPU copy is slow on this machine: gpu-allocator puts CpuToGpu staging in DEVICE_LOCAL | HOST_VISIBLE
  memory (vulkan/mod.rs), i.e. the BAR, and over the eGPU's Thunderbolt link that measures ~240 MB/s (262 KB
  write_texture 1.1 ms, 4 MB 17 ms).

### The fix
- Mips on the GPU (render/mipgen.rs): level 0 is uploaded as the file's DXT1 / DXT3 blocks (BC1 / BC2; DXT3
  alpha doubled at parse) or RGBA; compute passes per level: cover0 (level-0 coverage at 255 x ALPHA_REF and the
  lowest alpha), down (2x2 box in linear light, alpha histogram), solve (the coverage scale: smallest in
  [0.25, 8], 16 steps, as the CPU did), encode (BC1 / BC2 by the same bounding-box inset 1/16 / nearest-entry
  rules, or RGBA), then copy_buffer_to_texture into the levels. Lower levels stay BC, so VRAM is unchanged. Jobs
  run under 4 M level-0 texels a frame. No mip work is left on the CPU (dat/texmip.rs keeps only ALPHA_REF and the
  DXT3 alpha fix; the old chain lives on as the test reference). Unit test render::mipgen::tests::
  gpu_mips_match_cpu_chain: RGBA levels within 1 of the CPU chain, coverage within 1/16, BC1 levels decode within
  12 of the CPU's (one 565 endpoint step) with a mean under 1.5.
- Copies under a time budget (render/upload.rs): 2 ms of copying a frame in the world (8 ms while the zone
  indicator is up) at the measured rate (EMA of bytes / ms per copy), textures in row bands, buffers in pieces.
- Models: loaded looks are shared by key (World.models, cap 96 kept when unused; one load serves every actor
  waiting); the loader thread packs the animations position-independently (dat/animpack.rs: key offsets relative
  to the animation; shader chan(an, c, frame)) with a content hash, and builds the skinned vertices
  (render::SkinMesh). ZoneRenderer uploads each model once (vertices, then textures band by band) and clones it
  per actor; GpuAnim keeps one copy of a hashed animation block, appends only new words (a larger buffer takes
  the old ones by a GPU copy) and uploads them under the budget; a model is drawn once its words, textures and
  mips are all in (not drawn until then; no stand-ins). A motion file whose words are not up yet sits a frame out.
- Zone swap: the geometry is built on the loader thread (render::ZoneGeometry); ZoneRenderer::streamed uploads it
  and the textures over the next frames; the "Downloading data" indicator stays until ready(). Zone, posing and
  mip pipelines are made at start-up on a worker (Gpu::warm, PipeCache) and shared by every ZoneRenderer.
- The placeholder boxes for players without a model are gone (standing rule).
- Test drives end with "/shutdown on" (c2s 0x0E7 Mode 3, Kind 3; LSB ignores Mode 1 with Kind 3).

### Numbers (lnxtest01 / Lnxtest, 2560x1440 window, limit 144, RX 6800 XT eGPU; in-world time, the drive's
### screenshot frames excluded; card0 busy <= 2 % and CPU >= 94 % idle before each run, xi_map ~20..60 % of a core)
| run | route | spikes > 25 ms | > 100 ms | worst frame |
|---|---|---|---|---|
| baseline q_base_a | 230 -> 101 | 110 in 118 s (56/min) | 104 | 468 ms (new model: anim re-upload) |
| baseline q_base_b2 | 101 -> 230 | 59 in 129 s (27/min) | 13 | 316 ms (zone swap) |
| new q_new_a | 230 -> 101 | 4 in 147 s | 1 | 113 ms (wait, 1.3 ms of work) |
| new q_new_a2 | 230 -> 101 | 2 in 149 s | 0 | 27 ms |
| new q_new_b | 101 -> 230 | 3 in 128 s | 0 | 37 ms |
- No new-build frame did more than 25 ms of work, zone swaps included. The few spikes left are waits before the
  redraw starts with ~1 ms of work (compositor / driver *(inf)*). q_new_a3 (311 wait-only spikes, fps dipping to
  57 with 1.2 ms of work a frame) looks disturbed from outside and is not counted. Runs while another application
  loaded the GPU / CPU were discarded.
- Still on the UI thread: the first frame after start-up (UI renderer 210 ms, lobby mips), the drive's PNG encode.

### Open
- The lock-on live check did not complete (no monster in /attack range when the drive looked; stopped so the user
  could test). The unit test covers the 0x058 rule; the input refusals are untested live.
- Right-button release clearing the target (key 0x8c) is not implemented (ours drags the camera with it).

## The world scene blends in gamma space (2026-10-23)

- D3D8 blended the frame buffer as stored (gamma); ours blended in linear space on an sRGB target, which cut faint
  additive effects to about half (Windurst Waters' canal water: effect generators WT01..WT10, t_wi/effe/mizu, mode
  0x48 additive, noon colour (0x0a, 0x28, 0x28) alpha 0x50 keyed by rtms / gtms / btms / mztm; it read almost black).
  Now the world draws offscreen into the scene texture through a plain (not sRGB) view: zone, actors, effects and
  the screen fades write gamma values and blend on them; the scaling blit reads the sRGB view, so opaque pixels are
  unchanged. The effects' scene copy (CMoDist) is read through a plain view too. Offscreen tools render to a plain
  Rgba8Unorm target (the same). Not yet: the title flyover, character select and creator scenes (still sRGB).

## Near plane 0.1; rain and frame rate (2026-10-24)

- The scene projection's near plane is retail's 0.1 (FUN_100146e0, MODLOG "name plates"); ours was 0.5 since the first
  renderer. With the eye kept only 0.17 off the floor below it (FUN_1017a310), a 0.5 near plane cut into the slope
  beside a low camera and the clear colour showed through as a flat grey or white wedge (La Theine at the
  Lnxcsfix login spot, camera tilted level). Depth32Float at 0.1 / 2000 keeps about the precision of retail's 24-bit
  buffer at 0.1 / 65535: zone shots of zones 230 and 102 from street level differ in 7..34 pixels.
- Rain (`!setweather RAIN` in La Theine, 2560 x 1366, frame limit 144, the camera level): 143 fps clear and in rain,
  CPU 1.5..1.8 ms a frame. Not reproduced: the user's drop to about 70 fps in rain. The 0.3..0.4 s perf spikes in
  test runs are the script's screenshots (the capture runs in the encode span).

## Material light factor (2026-10-24)

- Each 0x8010 material record carries a light factor f (f32 at record byte 18; a scan of
  the files: Hume M parts 1.0, faces 1.2 / 1.3 / 1.6). Body path (FUN_1002cdf0, asm 0x1002d2dc..0x1002d3fb):
  every light slot's diffuse r, g, b x f (a copy, then SetLight), the D3DRS_AMBIENT bytes x f clamped to 255 (alpha
  as is). Cloth path (FUN_100216a0, mesh flags & 0x7f == 1): the lights' diffuse x f, the material emissive =
  f - 1.5 per channel when f > 1.5 (0x1031f21c = 1.5), ambient unscaled.
- Ours: Group.light, MeshPart.cloth; SkinVertex.mat and the CPU path's vertex colour carry (f, cloth) in red
  (0x80 = 1.0) and green; lit_actor: lit = clamp(ga + em + 0.5 f (sun ndl + lamps)), ga = min(ambient bytes x f,
  255) / 255 (body) or the bytes (cloth), em = max(f - 1.5, 0) on cloth. flash-shot zone 103 noon: only the face
  changes (up to +77).

## GPU uploads behind a slow link: host memory when it measures faster (ours, 2026-10-27)

- User report: 109-120 fps where 144 had held (cap 144, borderless on a 144 Hz VRR monitor; F12: cpu 5.6 ms, encode
  4.7 ms). The machine: RX 6800 XT in a Thunderbolt enclosure whose bridge trains at 8 GT/s x1 (05:01.0, capable of
  x4), with full ReBAR (heap 1, 16 GB, DEVICE_LOCAL | HOST_VISIBLE).
- perf with frame pointers (`dist` + force-frame-pointers): glibc's AVX-512 memcpy was 30% of the main thread, nearly
  all of it copying into wgpu staging buffers (egui-wgpu's update_buffers ~17% for ~185 KB a frame, EffectsGpu::update
  ~8%, upload_poses); CommandEncoder::finish's validation 15%. wgpu-hal maps every MAP_WRITE buffer to gpu-allocator's
  CpuToGpu, which prefers DEVICE_LOCAL | HOST_VISIBLE | HOST_COHERENT: VRAM through the BAR, every store across the
  link.
- gpu-allocator 0.28.0 with our patch ([patch.crates-io]; vendor/gpu-allocator until 2026-11-11, now the fork
  github.com/lenonk/gpu-allocator, branch vana-client, pinned by rev) measures it, as bg3le's memsteer does: at device creation CPU writes
  into the two types the allocator would pick are timed (4 MiB, best of 3 after a warm copy), and CpuToGpu goes to the
  first HOST_VISIBLE | HOST_COHERENT type without DEVICE_LOCAL only when the VRAM type writes under a quarter of host
  speed. Here: host 37-38 GB/s, VRAM 0.25 GB/s, steered; a desktop link stays as it was. FFXI_MEMSTEER=on / off
  skips the measurement. The client creates no MAP_WRITE buffers itself, so only wgpu's staging moves.
- Measured windowed on Lnxcsfix in Qufim Island: cpu 2.5 -> 1.6 ms a frame, encode 1.8 -> 1.0 ms. Windowed FIFO stays
  at ~115-120 there (KWin composites at a fixed 144 Hz; uncapped Mailbox runs at 298 fps, so neither the GPU nor the
  CPU is the limit); under VRR the rate follows the frame time, so the CPU saved is fps.
- F12 and the FFXI_PERF line show "upload N KB/frame": every Queue::write_buffer goes through render::Put (counted in
  render::WRITTEN) plus egui's vertices and indices. About 230 KB a frame in that scene.
- Not the 4x pack: zone 126 renders offscreen in 0.89 ms a frame at 1600 x 900 with and without vana-upscale.

## Actor ground shadows (FUN_10032f80; 2026-10-29)

- The mode gate FUN_100c9da0, light and size FUN_10033080 (2019 build; more at the end), the three
  draws FUN_1017dd50 / FUN_1017e0b0 / FUN_1017ecf0). Config 0x3a: High 2, Normal 0, Off 1.
- Modes (client/shadows.rs `mode`):
  - 1, the silhouette: ours (our mount's instead while riding; our rod too), and everyone in High;
  - 0, the projected blob (2 past view depth 20): every other PC, NPC and monster;
  - 2, the quad: those standing on a covered face;
  - none: others' riders, rods and Indi auras; feet more than 2 above the eye; zone 33 on surface kinds 8 / 9.
- The entity flags (FUN_1008dfb0, latched on the actor when its model is made):
  - +0x12c bit 10 (0x00D / 0x00E u8 @0x27 bit 1; LSB NPC name_prefix bit 1) or bit 11 (event op 0xa5): no shadow;
  - bit 12 (event op 0xc0): no blob, the silhouette still draws.
- Not ported: the "nothing drawn on the first frame" rule (+0x728 < 2, inferred) and chairs (they have no actor here).
- GPU (render/shadow.rs), per frame:
  - compute `prep`: the dominant light (the strongest point light in range of the floor's four, else the sun's travel
    direction negated), below the horizon (0.45, -0.9, 0), eased 0.04 a tick in a per-caster state slot, held at 40.9
    degrees under 60, S from the box corners seen from the light (5 / 9 for blobs), and the silhouette view-projection;
  - silhouettes: each mode-1 actor skinned flat white into its R8 layer (PerspectiveFovRH pi/16, aspect 1, eye
    pos - 12 S L), the layers at the scene's size as retail's one target, as many as fit in 128 MB (at most 32;
    the nearest get them, the rest blob);
  - one pass over the scene: quads, then per collision cell instanced blob and silhouette draws on the cached faces
    (`Ground::cell_tris`: the decal faces for blobs; for silhouettes geometry word 0 without the normal test, door
    boxes left out), blend ZERO / INVSRCCOLOR, MODULATE2X, depth tested, no depth write, z bias 15, no fog.
- The cell faces are cached per (x, z, kind) and dropped when a sub-area's ground goes in or out.
- Seen live in East Ronfaure: Normal draws our silhouette at our feet (at 512 its edges were stair-stepped, so the
  layers went to the scene size) and small blobs under Croteillard and Rayochindot (S/3 across, as read). High gives
  Croteillard a silhouette lying the same way as ours; Off draws none.
- Not seen: point-light shadows indoors, the quad under cover, riding, ops 0xa5 / 0xc0.

From the research notes:
- Call chain (2019 addresses, current ones in the last bullet): the actor draw -> FUN_100c9da0 (mode, light, size) ->
  the mesh draw FUN_1002a8c0 -> FUN_10032f80 (ECX actor+0x6bc, the shadow object) right after the actor's meshes.
  Nothing for +0xb2 != 0, +0x8c < 0, or a draw alpha min(1, (+0x664 < 0.8 ? +0x664 x 1.25 : 1) x +0x59c) under 0.0001
  (first person fades the player out: no shadow).
- FUN_10032f80: mode >= 3 nothing; 2 the quad unless noblob (u16 actor+0x670); 1 the ground pass when the silhouette was
  drawn this frame (shadow +4, then cleared); 0 unless noblob, the projected blob at view depth < 20, else the quad.
  size_b = S / 3, size_s = 2.4 S.
- The gate in FUN_100c9da0, first match wins: zone 33 on floor surface 8 / 9; actor+0x66c == 0; Off; feet over 2 above
  the eye -> none. High and depth < 40 -> 1, where depth is the global the previous actor left (0 after any mode 1), so
  in High every actor that gets this far gets 1 at any distance (retail's outcome). Then depth = actor+0xbc. Ours:
  riding a chocobo / mount -> none, else 1. Others: +0x728 (primitives of its last mesh draw) < 2 -> none *(inf: its
  first drawn frame; not ported)*; a main actor riding -> none; an extra actor by kind +0xa4: chocobo 1..4 / mount 0x54
  -> 1 when we ride it, else B; rod 5..0x24 / chair 0x3d..0x51 -> 1 when ours, else none; Indi aura 0x25..0x3c, 0x52,
  0x53 -> none; others B. B = the covered flag actor+0x17c ? 2 : 0.
- +0x66c is 0x80 when the model colour's alpha (+0x663) is non-zero, else 0 (ctor default 0x80) *(inf, not traced:
  whether a 'spop' actor's alpha-0 start colour is already set then)*.
- Light: vt+0x404 non-zero -> straight up (0 in every skeleton vtable). Else FUN_100c94a0's pick from the actor's five
  D3DLIGHT8 slots (+0x388 + 0x68 i): the point light in range with the largest 1 / max(d² x Attenuation2, 1e-4), else
  the first directional, else slot 0. Point: L0 = Position - pos; directional: -Direction. FUN_10033080 ends with |L.x|
  and |L.z| < 0.01 -> L.x = 0.01.
- Quad FUN_1017dd50: a strip (±1, -0.001, ±1), diffuse 0x80606060, WORLD = scale(size_b, 1, size_b) x translate(pos):
  flat at the actor's y, never following slopes; POINT, CLAMP.
- Projected blob FUN_1017e0b0: per collision face its object matrix, CULL CCW (CW when mirrored, +0xa4 bit 0); uv =
  (W.xz - pos.xz) / size_b + 0.5, a diameter of S / 3, half the quad's (the switch at depth 20 doubles the blob, as
  read); diffuse c = 0x60 - trunc(48 |W.y - pos.y|) clamped >= 0, ARGB (0x80, c, c, c); a face with all three c negative
  is dropped (a 2-unit fade).
- Silhouette FUN_100329e0 / FUN_10032c50: one A8R8G8B8 target at the scene's size, shared; each mesh draw of a mode-1
  actor (depth < 4) is repeated into it, the first one clearing it to 0. TEXTUREFACTOR 0x80FFFFFF, stage 0 SELECTARG2
  TFACTOR (cutouts fill solid), lighting, fog and z off; alpha test GREATER 0x60 passes; blending off *(inf)*. Its frame
  is 2 x 12 S x tan(pi/32) = 2.364 S wide at the actor; the ground pass uses 2.4 S.
- Ground pass FUN_1017ecf0: hl = |L.xz|, u = dot(W - pos, (L.z, 0, -L.x) / hl) / size_s + 0.5, v = dot(W - pos, (L.x, 0,
  L.z) / hl) / size_s + 0.5 (the head away from the light, not mirrored); c = 0x40 - trunc(32 |dy|); LINEAR, CLAMP.
- kage_tex (file 0x1b8c): maru / kage (DXT3 256 x 256, no mips) / end, a grey cone from 255 at the centre to 0 at radius
  ~124 of 128, alpha 0x88 unused. Peak darkening: blob 0.75, silhouette 0.50.
- ZBIAS is 2 on an ATI adapter (vendor 0x1002), else 15. *(Not traced: whether the overlay passes between the meshes and
  the shadow leave other stage states.)* Overlapping shadows multiply; the actor's alpha is ignored until under 0.0001;
  later actors and translucent effects (harbour water) draw over a shadow.
- 30261006_0: FUN_100c9da0 = FUN_100cbde0, FUN_1002a8c0 = FUN_1002b6e0, FUN_10032f80 = FUN_10033da0, FUN_10033080 =
  FUN_10033ea0, FUN_100328f0 = FUN_10033710, FUN_100329e0 / FUN_10032c50 = FUN_10033800 / FUN_10033a70, FUN_1017dd50 =
  FUN_10184c90, FUN_1017e0b0 = FUN_10184fe0, FUN_1017ecf0 = FUN_10185ca0, FUN_101720a0 (the kage_tex lookup) =
  FUN_10178f90; mode / depth / S / noblob DAT_1045b77a / b80c / b810 / b814, config 0x3a DAT_10456acc, the scene
  DAT_10631f24.

## Correction: the lobby scenes already blend in gamma space (2026-10-29)

- "The world scene blends in gamma space" ended with "Not yet: the title flyover, character select and creator
  scenes (still sRGB)". That was never true of the client: its surface has been Bgra8Unorm (plain) since the first
  commit (egui wants a non-sRGB target), and the scene target takes the surface's format, so every scene, the lobby's
  included, has been written and blended in gamma space. The sRGB target that cut the canal water was zone-shot's.
  The creator's dancer shader writes gamma values for a plain target (render/dancer.rs), which is what it gets.
- flash-shot rendered to Rgba8UnormSrgb, the last 3D tool doing so; now Rgba8Unorm like the client. char-shot's
  single-model shader (render/character.rs) keeps its sRGB target: it draws one opaque model, no blending.

## No BC textures on the GL backend (2026-11-02)

- wgpu 30's GL backend drops a compressed copy from a buffer whose `bytes_per_row` is padded past the tight
  block row: it passes the padded size to `glCompressedTexSubImage2D`, the call fails and the level keeps its
  zeroed contents (black). Verified on Mesa llvmpipe (GLES): a 64-texel BC1 copy with 256-byte rows samples
  black, a 128-texel one (tight row = 256) samples right; the same copies are right on lavapipe (Vulkan).
  The GL backend also cannot copy compressed textures out to a buffer (wgpu-hal logs "Not implemented yet").
- The GPU mip chain (render/mipgen.rs) copies every BC level with 256-byte rows, so on GL the lower levels of BC1 /
  BC2 textures were black (issue #64: `gpu_mips_match_cpu_chain` level 1 worst 182, mean 86). `Gpu::new` now
  leaves `TEXTURE_COMPRESSION_BC` off on GL, so GL takes the RGBA path. Vulkan, DX12 and Metal are unchanged.
- Test `padded_bc_copy_lands` checks the padded BC copy wherever the device has BC; it fails on GL without
  the change.

## Recording: late frames keep time, frames go out in order (ours, 2026-11-03)

- `client.record` sent at most one frame per drawn frame, so drawing slower than the recording's rate gave a video
  shorter than the capture (30 fps asked, 15 drawn: half the length). A frame now fills every interval it covers (at
  most a second's worth after a stall), the same for the "no buffer free, send the last again" case.
- Readback buffers were sent as they mapped, sorted only among those mapped together, so a later frame mapping first
  went out before an earlier one. Each copy now has a number and they are sent strictly in that order (a failed map
  sends the last frame again in its place). Both from the Devin review of the upstream merge (PR #112).
- A late frame goes to the encoder thread as one item with its count, and that thread writes it that many times, so
  a burst of repeats can't overflow the 16-item queue and get dropped. Stopping sends the frames already mapped, in
  order (a copy still mapping counts as the last frame again), instead of dropping them (Devin review of #115).

## Shadow blobs: kage_tex sampled at level 0 only (2026-11-03)

- Normal shadows showed dark patches on the ground around NPCs and other PCs that moved as the camera moved. High
  and Off did not: only Normal draws projected blobs (mode 0, see "Actor ground shadows").
- Cause: the blob is laid over every face of the 3 x 3 collision cells (12 x 12 units) with uv = (W.xz - pos.xz) /
  size_b + 0.5, mostly far outside 0..1, and CLAMP gives those faces kage_tex's edge texel. Level 0's edge is 0
  (the cone ends at radius ~124 of 128), but our upload gives the texture a full mip chain (retail's has none), and
  the small levels' edges are not: for a linear cone the edge texel is 0.008 at level 3 (32 x 32), 0.09 at level 5,
  0.18 at level 6 and 0.25 at levels 7 and 8. Distant and grazing faces pick those levels, so the whole cell block
  darkened by up to 2 x c x 0.25 (about 18% per blob, multiplying where blobs overlap), changing with view distance
  and angle.
- The kage sampler now has lod_max_clamp 0 (POINT at level 0, as retail). The silhouette layers (no mips) and the
  quad (uv inside 0..1) were not affected.

## Graphics options: SMAA, real character shadows, ambient occlusion, colour grading (2026-11-06, ours)

Not retail, all off by default. Settings > Graphics (the classic Settings page; the modern window's Graphics topics):
Character Shadows (config `actor_shadows`: 0 Retail, 1 Real), Shadow Quality (`shadow_map`), Ambient Occlusion
(`ssao`), Colour Grading (`grading`) and Anti-aliasing (`antialias`). With all of them off the frame is drawn as before.

- Anti-aliasing: SMAA 1x (render/smaa.rs), a WGSL port of the reference SMAA.hlsl (Jimenez et al. 2012) at its HIGH
  preset, luma edges, no predication or reprojection: edges (RG8), blend weights (RGBA8, with the precomputed area and
  search tables in render/smaa/, MIT) and neighbourhood blending into a scene-size texture, which the scaling pass
  (render/scale.rs) then reads. Skipped while downscaling (already supersampled) and in 3D LCD Mode; its targets are
  freed while it is off. Checked against the `smaa` crate 0.21 on the same scene: identical pixels.
  Test render::scale::smaa_smooths_edges.
- Colour grading: in the scaling pass after SMAA, on the gamma-space scene before the gamma ramp, so menus and text
  keep their colours. (saturation, contrast about mid grey, warmth faded in over the darkest quarter): Vivid (1.2,
  1.08, 0), Warm (1.05, 1.04, +0.035), Cool (1.0, 1.04, -0.035), Film (0.85, 1.12, +0.015). Test
  render::scale::grading_presets.
- Real character shadows (render/sunshadow.rs): the zone lighting's light (`Lighting::dir` / `diffuse`: the sun by day,
  the moon by night) casts through one depth map of the characters over 32 x 32 world units around the camera's
  target (Shadow Quality: 1024, 2048 the default, 4096 texels: 3.1, 1.6, 0.8 cm a texel, sharp enough for a tail),
  its centre snapped to whole texels; characters beyond it keep retail's shadows; a light under 60
  degrees is held at 40.9, retail's silhouette rule (FUN_10033080), so shadows keep the game's length. The zone pass splits after the opaque and cut-out scenery (mode 4); a full-screen pass rebuilds
  each pixel's position from depth, takes a 3 x 3 PCF (taps 2 texels apart under the moon) and multiplies the frame by
  1 - k, k at most `STRENGTH` (64/255, half of retail's silhouette's MODULATE2X of 0x40) scaled by the light's brightness, faded toward the map's edge (from 0.8 of its
  half side), on surfaces turning away and with the caster's height (full within 3 units below its feet, gone by 7,
  measured straight down). Blended scenery and every actor draw after it, so characters never shadow themselves or
  each other. `sunshadow::twilight` fades them to nothing at 6:00 and 18:00 over 45 Vana'diel minutes either side.
- Retail's shadows meanwhile: while the real ones are under `HANDOFF` (a quarter of full: the twilight fade, a dim
  light) none draw and retail's do. Otherwise an actor whose box lies inside the map and that the depth pass draws
  (`ActorGpu::casts_shadow`: mips in, alpha 0.5 and up, skinned, not refracting, no no-shadow latch +0x12c bits 10 /
  11) takes no retail shadow, caster slot or layer; the others keep retail's. Config 0x3a = 1 (Off) turns both off.
  An invisible character (InvisFlag, a GM's !hide) casts no shadow of any kind.
- Indoors: a fixed-light environment (flags bit 0: Mog Houses, shops; `Lighting::fixed`) casts from its light's data
  direction with no twilight fade; a dark room light (every Mog House's points straight down, black) at
  `INDOOR_STRENGTH` (= STRENGTH), a lit one at its strength, with day's PCF spacing.
- Lamp shadows (render/lampshadow.rs, 2026-11-06 from Steve's #77): only our character (and its mount) casts
  them, from up to 4 of the lights lighting it this frame (its floor's data lights and the lamps offered it, nearest
  first, within 16 yalms), so two lamps give two shadows. Each gets a 512 x 512 perspective depth layer; a receive
  pass after the scenery (as the sun's) darkens by its 3 x 3 PCF at the sun's STRENGTH, only where the light is lit
  (zone.wgsl plights: intensity and colour) and fading out over 60-100% of its live range (at most 16). While one of
  those lamps is lit and our character is within 0.8 of its range, the sun's depth pass leaves it out
  (zone.wgsl vs_skinned_sun_lamped, decided on the GPU from the live lights), so its main shadow turns to the lamp and
  back past its reach; a character a lamp map takes in drops retail's shadow. The zone shader's lamp term is gone
  (it scaled the lamp's light, much lighter than the sun's shadow), and with it group 0's map bindings: the receive
  pass binds the maps alone. RUST_LOG=...,sunshadow=debug logs the real shadows' state on each change.
- Ambient occlusion (render/ssao.rs): at the same split, a scene-size R8 target of 12 cosine-weighted samples within
  1.5 units (normals from depth, interleaved gradient noise, a range check against halos, faded out 40 to 80 units
  from the eye), a depth-aware 4 x 4 blur, the frame multiplied by 1 - 0.55 x AO. Test
  render::ssao::flat_floor_and_sky_untouched.
- Settings: while Character Shadows is Real, Background (Config 0003 / 0004) shows a warning (the yes / no window's
  sprite, menu ptc6yesn child 3; U+26A0 in the modern window) and its help starts "Real shadows affected. Performance
  will be affected.", since the receive pass runs at the Background size. Test
  client::settings::background_warns_with_real_shadows.
- Tests: render::sunshadow::light_matrix_frames_the_target, render::sunshadow::receive_darkens_shadowed_floor,
  render::lampshadow (framing, lamp choice, casts_only_inside_the_map, the receive and zone shaders validate),
  render::faded_tests::zone_renders_with_lamp_shadows (an empty zone: its
  depth pass never runs). Seen live: West Ronfaure's gate lamps (two shadowed), no validation error; the Real shadows
  in Southern San d'Oria by day keep the body, ears and tail, as dark as retail's silhouette beside them.

## Material Maps: normal, roughness and metal maps for the textures (ours, not retail; 2026-11-20)

User request: generate normal, roughness and metal maps for our HD pack and use them. Retail has no such maps; its
only per-pixel relief is config 0017's Bp height maps on some zones' walls ("Config tool 0017").
- Maps: PBRify Remix (Kim2091, CC0 models trained on CC0 ambientCG / Poly Haven materials; SPAN, 1x) makes the
  normal map (DirectX: green along +v, checked against its height model's gradients) and the roughness. Run on our
  pack's images (Upscayl Standard 4x) at half their size (2x stock): at the full 4x the models see only soft
  gradients and the normals come out nearly flat, at stock size they are strongest but coarse. No CC0 model makes
  metal maps (Ubisoft's CHORD does, research-only licence), so metal is a guess for equipment textures (name `tim`)
  only: grey or gold, bright, and smooth by the roughness map; scenery keeps metal 0 (lava and sand read as gold).
  Only the world's and characters' images (names `model`, `ship`, `ship_f`, `tim`, `timws`: 17,060 of the 33,363) get
  maps; effect sprites never go through these shaders.
- `mat-pack --manifest DIR --maps DIR [--hd MODDIR] --out DIR` (texpack.rs): each image's maps once as
  `maps/<2 hex>/<key>.vmat` (BC5 normal x / y renormalised per mip, BC5 roughness / metal, mips down to 4 texels), and
  `index.bin` from Texture::content_key (FNV-1a over the size and the stored DXT blocks, else RGBA, by 64-bit words,
  splitmix finish) of the stock image and of the tex-pack copy to the map key. So the maps follow the stock textures
  and ours; another HD pack's images are not indexed.
- Client (material.rs): config `material_maps`, Settings > Textures > Material Maps (both UIs): Off (default) / Low /
  Medium / High, strength 1 / 2 / 3 (Uniforms modes.w; FFXI_MATERIAL_STRENGTH for the tools). Turning it on takes
  effect at the next zone (the maps are attached as zone and character files load: dat::zone::load_scene,
  dat::character::load_file). The pack is `<data>/materials` (VANA_MATERIALS elsewhere; FFXI_MATERIAL_MAPS=1 for the
  offscreen tools). It follows the setting at the top of every frame (App::frame_updates), before loader tasks start:
  opened first in draw_scene, it came after the login zone's load, so that zone kept no maps at any strength (the
  user's log: zone 243's textures on the GPU at 04:45:37.879, the pack at .881).
- Render: the texture group (group 1) gains bindings 2 / 3 (the two maps; a flat 1 x 1 pair for textures without),
  so every pipeline keeps its layout. zone.wgsl surface(): the normal map in a frame from the screen derivatives of
  the world position and uv (no vertex tangents), taken before any branch on varyings. lit_zone / lit_actor use it
  for the sun / moon (and in two-light mode both) N.L and the point lights, add GGX specular from the roughness (F0
  0.04, the colour for metal; faded out toward roughness 1, the flat default) under the baked vertex light (scenery)
  or the model tint (actors), take half the diffuse for metal (no reflections), and scale the ambient by
  1 + 0.4 (n.y - n'.y) (Y down): FFXI's ambient has no direction, so without it bumps would show only where the sun
  falls. The strength scales the maps' tilt and that ambient term, and shades the baked vertex light (most of the
  scenery's light) by 1 + 0.5 k (n'.L - n.L) against the key light (the sun, or the first of the two), clamped
  0.3..2 (ours: retail's 0017 bump scales only the directional diffuse; FFXI's light is mostly baked, so the maps
  would hardly show). A flat map changes nothing. Type-3 (Bp) meshes take our maps where their texture has them, and keep
  retail's bump (fs_bump) where it has none (0017 on).
- The maps need BC5 (TEXTURE_COMPRESSION_BC): without it (GL / GLES, most mobile Vulkan) the pack stays closed and
  Settings shows Material Maps as Unavailable. Each map goes up once (Material::gpu, shared by every texture and
  actor that uses it), streamed after its image under the upload budget (upload::TexUp / MatUp).
- Generation: 17,060 images (1.9 Gpx at half size) in 12 min on the 7900 XTX (ROCm PyTorch, fp16, 1024 tiles);
  the pack is 17,079 maps, 34,179 indexed textures, 4.8 GB.
- Seen: zone-shot 230 at 15:00 at strengths 1..4: at 1 hardly a change (the ambient carries most of the light),
  2 the walls' stone blocks and mortar lines and the floor's wear stand out, 4 the floor turns to noise.
  flash-shot (zone 101, the Hume in body 8): the wall and the beam carved, the leather and boots a little raised
  and glossy. Not seen live yet.
- Fixes after the user's runs (2026-11-22):
  - Roughness: PBRify rates every image 0.3..0.6 (median 0.42; its glossiest are the dark, flat ones such as `black`),
    so grass and dark ground glinted under the moon like wet stone. Non-metal surfaces now stretch it to 0.6..1, and
    the Fresnel term rises toward max(1 - roughness, F0), not 1, so rough surfaces lose the grazing sheen.
  - Checkerboard on the ground (snow, grass, sand): the maps keep a small average tilt (median 0.03), and ground
    tiles are one model placed at different turns (Beaucedine Glacier [S]'s 40 x 40 `ga_clro_co1_m` at 90 / 270
    degrees), so the tilt pointed each tile a different way in the world and a low sun lit them apart. surface()
    subtracts the map's last mip (4 x 4) before using it. Diffuse terms also use the normal with its lost component
    along the geometric normal put back, so a bumpier map is not darker on average.
  - Metal on actors reflects the zone's sky dome (the room's ambient without one), blurred by roughness, and takes a
    quarter of the diffuse. Few equipment texels are tagged metal (a plate body 16 shows only specks), so armour
    changes little until the metal maps improve.

## Upscaling: FSR 3.1 and the inputs for a temporal upscaler (ours, not retail)

Settings > Graphics > Upscaling (config `upscaler` 0 off / 1 FSR / 2 external, `upscale_quality`,
`upscale_sharpness`, `upscale_debug`), in both UIs; off by default. Code `render/upscale/`, docs/upscaler-engine.md.

- The frame: frame_targets makes the scene target at the render size (FFX's ratios 1.0 / 1.5 / 1.7 / 2.0 / 3.0 of the
  window size, truncated; not of the Background size: a Background above the window would be upscaled only to be
  shrunk again, at FSR's cost per output pixel) in the world only, not in 3D LCD Mode. The frame's bg is the render
  size, as the effects and screen passes take it for the scene target's. `Camera::jitter` adds the Halton(2, 3) offset
  (render pixels, sequence 8 x ratio² as FFX's) to the projection's z column (NDC x += 2 jx / w, y -= 2 jy / h; minus
  in the matrix as clip w = -z). Everything drawn into the scene through `camera.proj` (scenery, actors, effects,
  SSAO, shadows' receive passes) takes it; `Camera::steady` drops it.
- finish_scene, before the scaling pass: the inputs pass (prep.wgsl) makes linear colour (scene^2.2, Rgba16Float),
  camera motion (depth through the jittered inverse, then last and this frame's steady view-projection: previous minus
  current, render pixels, y down), the reactive mask (largest channel change between the snapshot before the effects
  and the end) and the composition mask (the change between the snapshots after modes 0..1 and after mode 3).
  The snapshots are texture copies at the zone pass's existing breaks (mode 2, mode 4) and at draw_effects' start.
- Moving things draw their own motion into an Rgba16Float target over the scene depth (LessEqual, bias -16, no
  writes), taken where alpha is 1:
  - skinned actors (vs_skinned_motion): this frame's pose region against last frame's, from a copy of the pose
    buffer made after the pass (`Skinned::prev_offset`; an actor not posed last frame moves with the camera only);
  - door and lift parts at this and last frame's part clock, a voyage's world through this and last frame's voyage
    matrix (vs_scenery_motion, the zone's modes 0..1 with the cull's draws; every other instance is pushed past the
    far plane). Only while a part moves (`parts_busy`, set by move_part) or the voyage matrix changes.
  - The scenery pass ran clean with the gate forced open; a moving door, lift or voyage not seen live yet.
  - Not covered: ship model actors (move_model_actor), furniture, effects and faded / refracting actors (those have
    the reactive mask instead).
- Reset: a zone change, a render size change, the first frame, a camera move over 8 units or a turn over 30° in a
  frame.
- FSR 3.1 (render/upscale/fsr.rs): AMD's GLSL passes (FidelityFX SDK 1.1.4, vendor/fidelityfx) through glslc,
  spirv-opt and naga into WGSL (vendor/fidelityfx/gen.py), so they run on every wgpu backend. Changes for naga /
  wgpu: image atomics as storage buffer atomics (the reconstructed depth, SPD's counter), SPD's coherent mip 5 mirrored
  in a coherent buffer, SPD without subgroup operations, the samplers' bindings 1000 / 1001 moved to 98 / 99, the
  output image given a format. The host side follows ffx_fsr3upscaler.cpp: the ping-pong halves by frame parity,
  the first-frame and reset clears, the reconstructed depth filled with 1.0 each frame (a compute fill: wgpu clears
  only to zero), the constants (deviceToViewDepth for standard finite depth, the jitter phase count ramp,
  motionVectorScale 1 / render size for pixel vectors). Needs TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES (read-write
  R8 / R16F / RG16F / RGBA8 / RGBA32F storage), FLOAT32_FILTERABLE, MEMORY_DECORATION_COHERENT, CLEAR_TEXTURE and 6
  storage textures per stage; without them the scene draws at full size.
- The external engine (render/upscale/external.rs): a library's `vana_upscale_dispatch` gets the inputs as Vulkan
  handles (wgpu-hal) and a raw command buffer. wgpu 30 panics when raw (`as_hal_mut`) and wgpu recording mix in one
  encoder, so the frame is submitted up to there and the engine's buffer goes in a submit of its own; a settle
  dispatch first leaves the inputs in SHADER_READ_ONLY_OPTIMAL (depth DEPTH_STENCIL_READ_ONLY_OPTIMAL) and the output
  in GENERAL (wgpu-hal's layouts by last use). Seen working with a test engine that blits colour to the output.
- Neural rendering (config `neural`, Settings' Upscaling page, both UIs): the engine library's vana_nr_dispatch runs
  on the render-size colour after the inputs pass and before the upscaler, writing a render-size Rgba16Float image
  the upscaler (or with Upscaling off the scaling pass, render size = output size, no jitter) reads instead; a
  frame it declines keeps the colour. When the library has that export, render/upscale/vkdevice.rs makes the device
  through wgpu-hal's open_with_callback: SHADER_F16, SHADER_I16 and EXPERIMENTAL_COOPERATIVE_MATRIX for what
  wgpu-hal enables itself (shaderFloat16 / shaderInt8 / shaderInt16, 16-bit storage, cooperativeMatrix, the memory
  model with device scope), and on the pNext chain the struct types wgpu-hal never chains (8-bit storage,
  synchronization2, the optional workgroup explicit layout, pipeline robustness, pipeline binaries with
  maintenance5; the binaries' struct by hand, newer than the ash in the tree); then create_device_from_hal. A
  missing required feature keeps the usual device and the row shows Unavailable with the reason. Seen live with the
  DLSSNR-RDNA3 engine on the 7900 XTX: 14.5 ms of GPU a frame at 1920 x 1080.
- /updebug [0..4] (motion, depth, reactive, composition in place of the scene) and /upcapture [frames] [label] (raw
  f32 files and inputs.json under the data folder's captures/).
- Checked: GPU tests (all passes build; a flat frame stays flat through three dispatches; camera vectors against the
  pinhole shift). Live: a captured /wave emote, warping by the vectors leaves a third of the error of no warp, and the
  reversed sign is worse.

## The OpenGL / GLES fallback starts: depth reads, the shadow feet format, adapter limits (2026-11-20)

Not retail (wgpu backend support). The GL backend did not reach a first frame; each of these was a hard failure,
seen on Mesa llvmpipe (GL 4.6) and zink.

- naga's GLSL writer refuses `textureLoad` on a `texture_depth_2d` ("WGSL `textureLoad` from depth textures is not
  supported in GLSL"). The scene-depth reads (classic UI depth test, effects occlusion / soft particles / distortion,
  flares, actor occlusion, SSAO, sun and lamp shadow receive) now bind the Depth32Float view as an unfilterable
  `texture_2d<f32>` and read `.x`: the same texel, so the same picture on every backend. The lamp shadow array's
  comparison sampling is unchanged.
- Mods' post passes (render.shader) keep their header: `depth` stays `texture_depth_2d` except on GL, where it is a
  `texture_2d<f32>` and the mod's `textureLoad(depth, ...)` calls get `.x` added (postfx::gl_source), so a mod
  written for one works on both. Other depth uses (none in the bundled mods) still fail there and skip the pass.
- The sun shadow's feet target was R32Float, which wgpu-GL only renders to when `GL_EXT_color_buffer_float` is
  listed; Mesa's core profiles don't list it, so every Mesa GL driver failed at ZonePipes, shadows on or off. The
  format is now picked from the adapter (R32Float, else R16Float, else no sun / moon shadows and a warning; lamp
  shadows are depth only and still draw).
- The device asked for WebGPU's default limits, which GLES parts don't all meet (a Raspberry Pi's V3D has 15
  inter-stage variables against 16; it failed on its Vulkan driver too). The defaults are now lowered to the
  adapter's own where it has less (`wanted_limits`); a desktop GPU asks for exactly what it did before. Every limit
  is then checked against what the client needs (`NEEDED`: wgpu's downlevel defaults with 4096 textures, 9 storage
  buffers in one stage for the effects update and 13 inter-stage variables for zone.wgsl). Start-up logs the limits;
  when the chosen adapter is short and another one for the window has enough (another backend of the card, a second
  GPU), that one runs; when none has, the game stops, naming the GPU and what it lacks, instead of a pipeline panic
  later. Headless tools log it, and `EffectsGpu::new` gives an error (no effects) on a GPU short of storage buffers.
  `FFXI_LOW_LIMITS` (tests) caps the limits at a GLES 3.1 Mali / V3D class device's (`LOW_LIMITS`) and goes on past
  that check.
- The offscreen scene is scaled down (aspect kept) to the device's texture size (4096 on some GLES parts).
- Not fixed here: NVIDIA's own GL gets a 3.3 context from wgpu-hal (no compute). Vertex-stage storage buffers on
  GLES drivers that offer few were not checked on a device.

## First start on a low-spec GPU: cheaper defaults (2026-11-20)

Not retail (settings defaults). A GPU on the GL / GLES backend, one without BC textures (mobile and SBC GPUs: Raspberry
Pi, Mali, Adreno) or a software rasterizer counts as low-spec (`render::GpuClass`). On a first start (no config file yet, `Config::first_start`)
on one, these take cheaper values than the defaults (`Config::low_spec_defaults`):

- Bump mapping (0017) off: FFXiMain's own default.
- Anisotropic filtering 1 (retail samples without it), Draw Distance Retail. The frame limit stays at its default
  (300); retail's 30 is a setting.
- Background resolution: half the window on a software rasterizer (as before), three quarters on a low-spec GPU
  whose window is over 960 wide. The UI stays at the window's size.
- A window larger than its screen (640x480 / 720x720 handhelds) goes borderless at the screen's size.

Desktop GPUs on Vulkan / DX12 / Metal (all have BC) keep every default. An existing config is never rewritten (an
upgrade, or one run with `WGPU_BACKEND=gl`); the older once-only software-adapter step (`software_gpu_seen`) is gone.
Measured on llvmpipe (zone pass, 1280x720, Bastok Markets / Konschtat): defaults 34.6 / 34.7 ms, bump off 27.3 /
28.2, bump off + anisotropy 1 21.3 / 19.0, background halved 18.6 / 16.1.

## Effects and scenery culling within 8 storage buffers per stage (2026-11-21)

Not retail (ours: wgpu layouts). Mali's GLES drivers (and FFXI_LOW_LIMITS) allow 8 storage buffers per shader stage.
The effects update bound 9, so the game stopped at start-up on those GPUs, and the GPU culling's passes (10 with the
globals' door parts) were built on every device, even GLES, where they can never run.

- The effects update reads the keyframe curves and their keys from one buffer (`effects::key_words`: the curve count,
  each curve's start and count, then the keys): 8 storage buffers. Same values, same lookups.
- The culling's compaction tables (runs, argument bases, each run's argument slots) are one buffer
  (`CullData::tables`): 8 in the compute stage with the door parts.
- The GPU culling's layout and passes are built only where it can run (`cull::on_gpu`: indirect draws from any
  instance and 8 storage buffers); elsewhere the scenery is culled on the CPU (`CpuCull`), as on GLES before.
- Checked: all tests pass on Vulkan and on GLES 3.1 (Mesa llvmpipe), each also with FFXI_LOW_LIMITS, which fails 5
  effects and scenery tests before this change. Output is unchanged.
