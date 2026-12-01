## East Sarutabaruta's sea patch with Reflections, and the light under the horizon with Dynamic shadows (2026-12-01)

<!-- dll-build: 30261102_0 -->

- Seen at G-12, about 5:50, Reflections on: a hard-edged darker patch on the sea beside the cliff, in both Bump Mapping
  modes. Its outline is the seabed tiles' (zone 116, corners near x -119, z -802 and x -119, z -718). Without Reflections
  the sheet is even.
- Cause (ours, no retail part): the sea sheet `umi1` (flag 0x1000) writes depth, and the effect water's reflection ran
  after it against that depth, biased nearer (ZBIAS 15). The reflected ray met the sheet itself at once and took the frame
  copy's colour there. The copy is from before the effects drew, so it holds the seabed (dark) or, past the tiles, the
  clear colour (bright). Valkurm's and Buburimu's dark bands on the sea and Selbina's second, upright chain in the water
  were the same.
- Now `Reflections::draw` copies the depth with the frame copy while Reflections is on and the zone has water levels, and
  the march of the effect water reads that copy (reflect.wgsl `before`). The surface's own depth test still reads the
  live depth. Jugner, La Theine, Windurst Waters and Whitegate are pixel-identical.
- The sheet is 94 to 100% opaque as retail's maths gives it (umna's alpha 119 or 136 of 255, TFACTOR 0x80, vertex alpha
  128: sat(sat(2 Ta Fa) Da 4) of FUN_1017c840), so about one level of the tiles' outline stays. Not compared with a
  retail capture.
- Dynamic shadows with 0017 off: retail lights the scenery by the sun and the moon at any height (FUN_10181b50), and the
  map holds only one light's shadows (the moon's until 6:00, faded out near the change). So at 5:50 the sun still under
  the horizon lit the cliffs with no shadow: cliff luma 77.7 against 35.1 with 0017 on, the same with Shadows Retail.
  Ours, with Dynamic shadows on: the ground takes the light under the horizon, over about 3 degrees
  (worldshadow::grounded, in ZoneRenderer::two_lights for the zone's and the areas' lights, not a room's data light):
  40.1. By day this takes the moon's light too (zone 116 at noon, cliff 102.3 to 101.3; 0017 on 100.2). At Retail both
  lights stay. The effects' two lights (the sea's) are untouched.
- Just after 6:00 the sun is whole again while the shadows are still fading in (worldshadow::twilight, 45 minutes), in
  both modes.
- GPU cost of the depth copy, zone 116 with Reflections on, 1600x900 on an RTX 3060: +0.06 ms. None with it off.
- Tests: worldshadow::the_light_under_the_horizon_fades, reflect::gpu_fx_water_marches_the_depth_before_the_effects,
  gpu_fx_water_pipelines (the copy).
