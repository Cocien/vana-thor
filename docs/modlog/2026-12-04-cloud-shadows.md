## Cloud shadows (ours, 2026-12-04)

- Enhanced Graphics' Cloud Shadows (config `cloud_shadows`: 0 Off, the default, 1 On), on the Sky page (classic:
  Enhanced Sky; modern: Enhanced Graphics > Weather > Sky). It works only with Sky (not Retail) and Shadows on, so weak
  adapters (GL / GLES, software), which keep both at Retail, never run it. No Graphics Quality preset turns it on.
- The sky's clouds are now fixed to the world: the layer is 200 units over the eye and walking passes under it
  (render::clouds::Sky::pan_step adds the eye's ground move at the layer's scale; a move of more than 40 units in one
  frame, a warp or zone line, does not pan). The shadow under a point of ground is the cloud field where the sun's ray
  from that point meets the layer, so the shadows fall under the clouds seen and the wind moves both together. The
  wind, layer and shape offsets wrap at 10 (a whole tile of every noise channel), so the wrap no longer jumps the
  detail; a new zone starts them where the old wrap at 1 did, so its first look is unchanged.
- The shadow dims only the sun's direct term (world shadow pass, zone.wgsl `cloud_lit`, also on actors and grass); the
  ambient and lamps are untouched. Strength is half the direct term under a full cloud, times the Shadows strength.
  It runs by day only (not at night), outdoors only (no sky dome or a fixed light: none), and not in the retail-sky
  zones. Overcast decks (rain, squalls, snow, thunder) give an even dimming over the ground, clear weather a few
  drifting patches, none when there are no clouds.
- Soft and slow: the field reads the noise's coarse mips (at least mip 3), and far ground reads coarser mips by the
  size of a pixel there, so the far ground is an even blur, not a shimmer. It eases in and out over 3 s. While the
  camera turns faster than 0.8 radians a second the shadows fade (gone by 1.6, out at 4 a second, back at 1 a second),
  so a fast spin never sweeps their edges across the screen.
- Flash safety (render/clouds.rs `no_cloud_shadow_flashes`, on the GPU's own frames, 160 x 90, 75 fps for 6 s, the
  shader's own cloud field over a lit ground with the sun's term 0.45 of the light (in game a full shadow leaves 0.66
  to 0.74 of the brightness, the test 0.58, so it is harsher), sunshine, clouds, rain, squalls, storms and thunder,
  standing, walking 8 units a second and turning 0.8, 1.2, 1.6 and 3 radians a second, and the weather changing from
  sunshine to thunder and back while walking; WCAG 2.3.1 flashes per pixel, turning counted in blocks of about 10
  degrees of view): worst 0.25 flashes a second standing and walking, 0.5 turning, 0.25 as the weather changes; never
  more than 2 changes in any one second.
- Cost (zone-shot FFXI_BENCH=1000, La Theine Plateau at 10:00 with Sky Strong and Shadows on, 1600 x 900, RTX 3060
  at its idle clock): GPU about 0.01 ms a frame (median of five runs 0.352 ms Off, 0.365 ms On; clouds 0.354 and
  0.364). With the row Off, or Sky or Shadows Retail, nothing new runs and the frames are byte-identical to before.
- zone-shot: `FFXI_CLOUD_SHADOWS=1` with FFXI_SKY_CLOUDS and FFXI_WORLD_SHADOWS.
- Known limits: the shadows follow the sky's one cloud layer, not retail's own cloud models; at Retail Sky there are
  none. Water's reflection does not darken under them.
