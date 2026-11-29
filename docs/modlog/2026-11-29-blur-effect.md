## The blur effect: the trust and avatar glow (2026-11-29)

<!-- dll-build: 30261102_0 -->

- Seen: in retail, Lion II and several other trusts draw with a soft copy of themselves tight round the model. Ours
  drew them plain.
- The data: some model DATs carry a kind 0x5e chunk (112 bytes, inside `all_`). FUN_10071270 case 0x5e copies it
  whole into a 0x74-byte resource (vtable 0x1032d7a4), with the header at +0x20, so the data starts at +0x30.
  - The data: byte 0 is flags, byte 1 is the copy count n, then from byte 0xc n pairs (f32 r, R G B A).
  - Nothing reads bytes 2..0xb or the bytes after the pairs.
  - Of the model ids 0..4600, 68 have the chunk:
    - Trusts: Lion II 3081, Prishe II 3082, Nashmeira II 3083, Lilisette II 3084, Arciela II 3085, Iroha II 3112,
      Selh'teus 3094, and 3148..3152.
    - Avatars: 16..30 and 791..798.
    - Others: Atomos 2325, Ixion / Alicorn 2226 / 2227, Promathia, Zeid's old model 772, and some more.
  - Lion 3011 and Zeid II 3086 have none.
  - Retail captures (2026-11-17, 2026-11-26) show the server sends nothing else for these trusts: 0x00E with the model
    id and @0x28 bit 0 set.
- Lookup: FUN_100d6d30 (the draw set-up) runs vtable +0x1ec (kind 0x5e, any name) once and keeps the handle at
  actor +0x85c and +0x714.
  - FUN_10039410 (the +0x710 object) hands the handle out only while FUN_10194e20(0xc8) is set. That is config 0xc8,
    `/localsettings blureffect`, default 1.
  - FUN_100d6d30 also looks up a kind 10 'ohno' into +0x860 when the chunk is there. Nothing reads it.
- With the handle (config on):
  - FUN_100c63d0 at 0x100c7e15 puts even an opaque actor on the sorted translucent list.
  - FUN_100cb4e0 sets D3DRS_AMBIENT to 0x80707070 in place of FUN_1018cfb0's. It clears the four point lights
    (DAT_10458468) unless byte 0 has bit 1 set: 0x100cb8f6, and again at the end.
  - FUN_1002b6e0 (this = actor +0x674) gives FUN_1001d390 the flag, so FUN_1001d240 draws the actor into the offscreen
    target whatever its alpha.
  - Then FUN_10038a80 (FUN_10038a70 forces DAT_1047cb04 to 0x80808080) draws that target into DAT_1047cb08:
    - DAT_1047cb08 is 256 x 256 and made once by FUN_10038930.
    - The state: one quad, stage 0 LINEAR, colour SELECTARG2 (the texel), alpha MODULATE2X (0x80, texel), z off,
      blending off.
    - The state at that point reads as alpha test on (GREATER 0x60, ALPHATESTENABLE 1 from device set-up), which
      would never clear the texture and leave every old silhouette on screen. Retail footage of Lion II (2026-11-29)
      shows one tight copy and no trail, so ours overwrites the whole copy each time (cleared, no test).
      *(inf: something in the state chain differs from the trace)*
  - Then FUN_10038e10 draws DAT_1047cb08 over the viewport n times.
    - Quad i is shifted by (sin a, cos a) x r_i x 0.0625 pixels.
    - a = ((360 i) / n, integer division, + phase) x 0.017452778, brought once toward +-3.1415 by 6.283.
    - Copies 0..n-2: colour MODULATE2X(TEX, colour_i), alpha MODULATE4X, SRCALPHA / INVSRCALPHA, ALPHAREF 0
      GREATER, z off. The offscreen alpha is 0x80 where the model is (TFACTOR), so ours (1 there) takes 2 x
      colour_i alpha x TEX alpha.
    - The last copy: unshifted, colour and alpha SELECTARG2, ALPHAREF 0x60, blending off.
    - Then phase (+8) += ftol(FUN_10014cf0()).
  - FUN_1001d3b0 then composites the actor as for any faded actor.
- Dead code: the second target in both functions (DAT_1047cb0c into renderer +0x198) needs renderer +0x18. That comes
  from DAT_10457c6c, which is zeroed at start-up (0x100178b5..0x1001799c) and never written again.
- FUN_100cd040 (the near-camera fade) reads +0x85c whatever the config. With the chunk and size (FUN_100aaef0 x 1.2)
  above 0.5, R is size and r is size - 0.4.
- Ours:
  - dat::character::Blur is parsed with the model (the model-id file first).
  - The client sets ActorGpu::blur while game config 0xc8 is on, and drops the floor lights unless bit 1 is set.
  - pose_actor adds area bit 0x20000, which makes lit_actor take ambient bytes 112.
  - render/blurfx.rs: the faded actor path takes blur actors. Between the offscreen pass and the composite it runs
    the copy and the halo with one persistent 256 x 256 texture.
    - The copy writes only the 256 x 256 texels whose samples fall inside the actor's zeroed rect (the rest cleared).
      Ours zeroes the offscreen target only there; everywhere else retail's is 0.
  - The phase adds the frame ticks: fractional above 60 fps, so the turn stays at retail's 60 degrees a second.
  - near_camera_fade takes the chunk's radii.
- Not done: FUN_100d6d30 also sets a sort bias of 4.0 (+0x8ec) for entities with +0x120 bit 7 or 8.
- Tests: dat::npc::tests::blur_chunks, render::blurfx::tests, client::tests::near_camera_fade_cylinder.
