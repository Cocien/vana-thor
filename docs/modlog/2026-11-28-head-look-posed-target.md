## Head looks aim at the target's drawn head point (2026-11-28)

<!-- dll-build: 30261102_0 -->

- Seen: facing a hovering NPC (a Moogle, an Ambuscade / Legion tome), the player's head looked down at the ground.
- Retail: the head look FUN_100d5b10 takes the target's point 3 through vt+0x1c4 (0x100d5c68), CXiSkeletonActor's
  FUN_100d4560 -> FUN_1002c3e0 -> FUN_1002c400 -> FUN_1002a750: the bone matrices the skeleton was last drawn with
  (model +0x30 bit 4), then the bone-0 drop. Event looks (mode 1, op 0x1e / 0x4a / 0x79) read the same resolver (FUN_10087f00).
- Ours read the rest pose (the "*inf: retail reads the animated one*" left in the head look section). A hovering
  model floats by its idle motion: the Moogle's (model 82) point 3 is 0.35 above its feet at rest and 1.13 in idl0;
  a tome's (2290) is on the ground at rest and 1.02 up. Ordinary models move by a few hundredths (Hume, 300, 2289).
- Now: each frame the actors that heads look at are listed with the points looked at (WorldFrame::look_targets);
  once posed and drawn, those points are read back from the GPU pose (render::points, key 3 << 62 | id << 16 | k),
  relative to the actor root, so they carry the target's own head look and every other pose step the renderer does.
  `look_point` adds the root and the bone-0 drop; until the first read-back (a frame or two, while the look's weight
  ramps in), and while the target is not drawn (our own faded model in first person, a hidden one), it falls back to
  `attach_point`, which now reads the CPU pose when the actor has one, else the rest pose.
  The portrait camera keeps the rest point (steady framing, not a retail path).
- Test: dat::npc::tests::hover_head_point_is_posed.
