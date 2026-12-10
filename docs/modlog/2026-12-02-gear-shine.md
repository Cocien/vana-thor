## Gear shine: the light's highlight and the sphere map on materials (2026-12-02)

<!-- dll-build: 30261102_0 -->

- Retail draws a shine on many materials of characters, monsters and NPCs: the part draw FUN_1002dc10 (cloth twin
  FUN_100224d0) gives such a material a second texture stage. Ours drew none of it, so metal gear looked flat. A census
  of every 0x2A mesh in the ROM folders: 79,358 materials, 18,448 with the highlight, 602 with the sphere map.
- The material record (46 bytes; FUN_1002dc10 copies it from +2 to esp+0x34, asm 0x1002e0a9):
  - u16 @16 != 0: the sphere map, when the actor has an image for it;
  - f32 @42 != 0 (fcomp then `test ah, 0x44; jnp`, so NaN counts): the light's highlight;
  - f32 @38: the strength, TFACTOR alpha = ftol(strength x 0.5) shifted to bits 24..31 (asm 0x1002e254 / 0x1002e3ba).
  - Either needs byte gfx +0x921: FUN_100091b0 sets it when +0x870 & 0x800, TextureCaps & D3DPTEXTURECAPS_CUBEMAP
    (D3DCAPS8 at gfx +0x834; +0x8f8 / +0x900 are the vertex / pixel shader versions). Every current card has it.
- The sphere map's image: FUN_100d6d30 looks up vtable +0x1ec (kind 10, `evev`) once per actor into +0x858 (param_1[0x216]) and
  DAT_1045860c; it is the first IMG chunk named `evev` in the part files (for example ROM/163/7, `ev`; ROM/150/3, a
  slime's `slm_ev`). A material asking for the sphere map on an actor without one takes the highlight test.
- The highlight's cube: DAT_104582a4 = FUN_1003af10(`cubemap spec`) (DAT 0's `syst/spec`, 64 x 64 DXT3), made by
  FUN_10039e50 with every face 0x80000000 (rgb 0, alpha 0x80) and the image in face 5 (-Z).
- Stage states (base pass FUN_1002b6e0: stage 0 MODULATE2X(TEXTURE, DIFFUSE), alpha MODULATE2X(TEXTURE, TFACTOR);
  stage 1 sampler LINEAR, MIPFILTER NONE, CLAMP). A shining material sets stage 1 to COLOROP MODULATEALPHA_ADDCOLOR
  (CURRENT, TEXTURE), ALPHAOP ADD(CURRENT, TEXTURE), TTFF COUNT3, and:
  - sphere: TCI 0x10001 (CAMERASPACENORMAL), D3DTS_TEXTURE1 = DAT_104582b8 (identity, _33 0, _43 -1, set in
    FUN_1002b6e0), so (u, v) = (n.x, n.y) of the camera-space normal, clamped: one quadrant of the image;
  - highlight: TCI 0x30001 (CAMERASPACEREFLECTIONVECTOR), DAT_10458348 = diag(1, -1, -1), the cube.
  So rgb = sat(2 T D) + a0 x S with a0 = sat(2 T.a TF.a), and the alpha the test sees is a0 + S.a. The plain path's
  stage 1 (MODULATE2X x TFACTOR, rgb 0x80 = DAT_1045865c | 0x808080) is left out, which changes nothing.
- Ours (render/mod.rs `shine_code`, zone.wgsl `shine_texgen` / `gear_shine`, fs_skin): dat::character::Shine per
  group, Character::env, the code in SkinVertex.mat.y (bit 0 cloth, bits 1..2 the pass, 3..10 TF alpha); the coordinates
  per vertex as fixed function makes them; the actor's `evev` view and the cube (ZoneRenderer::set_spec_cube, from the
  effects' DAT 0) in group 3 of the skinned passes. Uniforms carry the view matrix. Only the skinned path: the select
  screen's CPU-posed characters draw without it.
- Seen: actor-shot `hume-gold` (Gold Armet / Cuirass 25, Ridill 259), 8 highlight groups. Not compared with a retail
  screenshot yet.
