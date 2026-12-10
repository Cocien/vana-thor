## PS2 Accuracy: disintegrate (ours, 2026-12-03)

<!-- dll-build: 30261102_0 -->

- Element update op 0x65 (record `65 07`: a generator name at [1], its handle at [2] *(inf: portfix reads the generator
  there)*, radius f32 at [3], two more floats at [4] / [5]) goes to the update interpreter's no-op case (0x1004b87e,
  shared with 0x47; jump table 0x1004e03c). Update op 0x6a (0x1004c05c): when FUN_10072fb0 accepts the keyframe at S[s]
  and S[s+2] != 0, S[s+2] + 0xc = key(t) (t = op 0x0e's 1 - life / max life; S[s+1] & 0xf picks eased 0x100547a0 or
  linear 0x10054500), 0 with no keyframe. Emission op 0x93 (0x10050b70, in the keyframe binds) puts the update stream's
  op 0x65 record in S[s+2] (FUN_10049330(0x65)), as op 0x69 does with op 0x2c's.
- Users (every ROM DAT scanned): files 5036 (ROM/16/98, the Shadow Lord's change of form: jk00 radius 3.0, jk01 keyed by
  `dss0`), 51230 (ROM/128/76 g000), 51317 (ROM/155/39 g000, g003), 5069..5071 (ROM2/23/93..95 g000, keyed by `brk0`).
  The records name `g000` / `br00` / `br01`: the generators whose first op 0x3c child is the smoke (below).
- On the PS2 (portfix's reading, through xi-on-anything; no PS2 data checked): each frame the sphere sits on the element
  (its world position) on the generator's actor1 (gen +0x3c); body triangles with a corner inside break off as pieces of
  mt00's `disg` element: 40 ticks, rising 0.012 a tick plus a drift of up to 0.003, scaled (0.8, 0.8, 1) shrinking to
  0.02 about the corners summed x 0.333, tumbling up to (0.0314, 0.0332, 0.0332) radians a tick (z, then y, then x), one
  tumble and drift per 30 Hz frame; depth tested, no depth write, no blending. The breaking body draws one depth step
  nearer, so a second form in the same pose shows only through the holes.
- Ours (PS2 Accuracy only; fx `dis_spheres`, render/disint.rs, disint.wgsl, zone.wgsl `vs_dis_piece`): the sphere centre
  is the element's readback position (a frame or two late). An actor with spheres draws from its own copy of its model's
  corners; a compute pass after the GPU posing takes the triangles and collapses their corners in the copy, so every
  pass drops them; the pieces draw from the model's corners and the kept world corners, lit each frame. With no sphere
  for 3 seconds the body comes back (portfix's rule).
- Smoke (ours, PR 2; fx `dis_hits` / `dis_bursts`, disint.wgsl `hits`): the take pass counts each actor's broken
  triangles and keeps the centres of four, read back a frame or two late. Once a 30 Hz frame while triangles break
  off (one emission a frame gone by, at most one a triangle and four at once, one after a pause of over 0.15 s:
  portfix's pacing), the first generator op 0x3c bursts in the creation list of the generator the op 0x65 record names
  is burst with the newest sweeping element as its parent, moved onto a broken triangle for that burst (op 0x45 takes
  the parent's position). That is mt01's purple smoke for the Shadow Lord (g000's), ds00's heat haze for the others
  (br00's). The record's generator itself is not run: g000's own heat haze, which portfix draws by hand, is left out.
  The record generator's point list `sann` is three points round the feet, which is why the smoke goes on the
  triangles instead.
- Flash (fx-shot, patched locally, a hit fed at the sweeping element each tick): the Shadow Lord's smoke wisps (mt01,
  an animated D3a the PC never plays) flicker up to 8 times a second over about 0.9% of a 1600 x 900 frame close up
  (the retail effect round it: 3.5); WCAG 2.3.1's area limit is about 2.8%. Five bursts a second instead of 30 still
  reach 5. The haze of file 5069 adds nothing over the retail effect's 4.
- Seen: flash-shot (patched locally) with a sphere swept up a Hume: the body comes apart from the feet up and the pieces
  rise and shrink away. Off and On without spheres: actor-shot byte-identical to the row branch (100 shots).
