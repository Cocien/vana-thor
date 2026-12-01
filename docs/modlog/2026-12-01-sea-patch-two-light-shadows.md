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
- Now `Reflections::draw` copies the depth with the frame copy while the zone has water levels, and
  the march of the effect water reads that copy (reflect.wgsl `before`). The surface's own depth test still reads the
  live depth. Jugner, La Theine, Windurst Waters and Whitegate are pixel-identical.
- A second, softer outline: `umi2` (blended, over `umi1`) covered the lower sheet's reflection by its alpha and drew none
  of its own there (umi1's biased depth lies in front of it, so the shore fade hid it). A blended sheet where the depth
  lies on it and is nearer than before the effects drew now takes the look in the share it covers (reflect.wgsl
  `stacked`): about one whole look for the usual blended sheets. Port San d'Oria's sheets lie apart and stay as they were (0.33% of the
  view's pixels).
- The sheet is 94 to 100% opaque as retail's maths gives it (umna's alpha 119 or 136 of 255, TFACTOR 0x80, vertex alpha
  128: sat(sat(2 Ta Fa) Da 4) of FUN_1017c840), so about one level of the tiles' outline stays. Retail shows it
  too: a screenshot of this spot with 0017 on, contrast raised, has the same outline.
- The sheet's light with 0017 off was too strong (MODLOG "Lit effect elements: the two-light mode" said the light under
  the horizon saturates it). Retail screenshots at 22:51 (0017 on) and 0:13 (off), suny: our sky is within a level, so
  the same weather and time; darkest sea 7 8 18 on and 9 10 28 off; ours 7 8 16 and 18 24 44. The two D3D layers that
  could have drawn them clamp N.L to 0..1 in the fixed function (DXVK 2.6 d3d9_fixed_function.cpp `hitDot` opFClamp;
  wined3d glsl_shader.c `clamp(dot(dir, normal), 0.0, 1.0)`), which max(N.L, 0) lacked. With it ours is 7 9 21 off; the blue is
  still 7 short (2 short with 0017 on), not explained (the windowed light boost is not in an offscreen shot).
  lit_by (both modes, and the lit projection's 4 times longer normal, which had saturated too).
  The shot at 0:13 cannot tell the clamp from a normalised normal (the light is straight below); one at 18:09, 0017
  off, suny, does: the sun lies 2.3 degrees under the horizon, so a normalised normal would take 4% of it. Darkest sea
  (10th percentile, R G B) retail 38 29 31; ours with the clamp 38 30 30, the one-light mode (about what 4% gives) 27 19
  18, unclamped 39 37 52. So the sheet takes each light whole from under it. By day only the moon is,
  and it is dim: at 13:56, 0017 off, fine, retail 23 24 36; ours with the clamp 25 27 34, one light 23 25 30, unclamped
  36 42 63. The sheet is dark by day in both modes.
  Scaled scenery placements under 0017 off (zone.wgsl) are
  not capped either; not changed here.
- Dynamic shadows with 0017 off: retail lights the scenery by the sun and the moon at any height (FUN_10181b50), and the
  map holds only one light's shadows (the moon's until 6:00, faded out near the change). So at 5:50 the sun still under
  the horizon lit the cliffs with no shadow: cliff luma 77.7 against 35.1 with 0017 on, the same with Shadows Retail.
  Ours, with Dynamic shadows on: the ground takes the light under the horizon, over about 3 degrees
  (worldshadow::two_lights, for the zone's and the areas' lights, not a room's data light; a weight after the windowed
  boost, whose 0.8 threshold would make a fading colour jump):
  40.1. By day this takes the moon's light too (zone 116 at noon, cliff 102.3 to 101.3; 0017 on 100.2). At Retail both
  lights stay. The effects' two lights (the sea's) are untouched.
- Just after 6:00 the sun is whole again while the shadows are still fading in (worldshadow::twilight, 45 minutes), in
  both modes.
- GPU cost of the depth copy, zone 116 with Reflections on, 1600x900 on an RTX 3060: +0.06 ms. The same with Water alone; none with both off.
- Tests: fx::elem::lit_tests::two_light_cases and ground_proj_lit (the cap), worldshadow::the_light_under_the_horizon_fades, reflect::gpu_fx_water_marches_the_depth_before_the_effects,
  gpu_fx_water_pipelines (the copy).
