## Cloud shadows (ours, 2026-12-04)

- Enhanced Graphics' Cloud Shadows (config `cloud_shadows`: 0 Off, the default, 1 On), on the Sky page (classic:
  Enhanced Sky; modern: Enhanced Graphics > Weather > Sky). It works only with Sky (not Retail) and Shadows on. Weak
  adapters (GL / GLES, software) default both to Retail, as every Enhanced Graphics row; no Graphics Quality preset
  turns it on.
- With it on, the sky's clouds are fixed to the world: the layer is 200 units over the eye and walking passes under it
  (render::clouds::Sky::pan_step adds the eye's ground move at the layer's scale). A camera faster than 100 units a
  second (a warp, a zone line, a cutscene's dolly) is a cut and pans nothing, so the clouds never sweep fast. The
  shadow under a point of ground is the cloud field where the sun's ray from that point meets the layer, so the
  shadows fall under the clouds seen and the wind moves both together. With it off the clouds don't follow the walk
  (as before); turning it on or off never moves them. The high wisps don't pan (they are faint and four layers up).
- Sky on, any setting of this row: the wind, layer and shape offsets now wrap at 10 (a whole tile of every noise
  channel) instead of 1, whose wrap jumped the detail channels; they start in each new zone where the old wrap kept
  them, so a zone's first look is unchanged.
- The shadow dims only the sun's direct term (world shadow pass, zone.wgsl `cloud_lit` through sun_lit, on the
  scenery, grass and actors); the ambient and lamps are untouched. Strength is half the direct term under a full cloud,
  times the Shadows strength. By day only, outdoors only (as the sun's own shadows: none in a fixed light or without a
  sky), not in the retail-sky zones. Overcast decks (rain, squalls, snow, thunder) give an even dimming over the ground,
  clear weather a few drifting patches, none without clouds.
- Soft and slow: the field reads the noise's coarse mips (at least mip 3), and far ground reads coarser mips by the
  size of a pixel there, so the far ground is an even blur, not a shimmer. It eases in and out over 3 s, and in a new
  zone from the frame the zone's first sun map is drawn. While the camera turns faster than 0.8 radians a second the
  patches' edges fade (gone by 1.6, out at 4 a second, back at 0.4 a second so a camera flicking about keeps them
  faded); an overcast deck's even dimming has no edges and stays.
- Flash safety (render/clouds.rs `no_cloud_shadow_flashes`, on the GPU's own frames, 160 x 90, 75 fps for 6 s, the
  shader's own cloud field over a lit ground at the mip a 1080-line screen reads, the sun's term 0.45 of the light (in
  game a full shadow leaves 0.66 to 0.74 of the brightness, the test 0.58, so it is harsher); sunshine, clouds, rain,
  squalls, storms and thunder at Most amount and Fastest speed; standing, walking 8 units a second, turning 0.8, 1.2,
  1.6 and 3 radians a second, flicking 3 radians a second for 0.3 s every 1.2 s, and the weather changing from
  sunshine to thunder and back; WCAG 2.3.1 flashes per pixel, turning counted in blocks of about 10 degrees of view):
  worst 0.33 flashes a second standing and walking, 0.5 turning, 0.75 flicking (storms), 0.42 as the weather changes;
  never more than 2 changes in any one second.
- Cost (zone-shot FFXI_BENCH=1000, La Theine Plateau at 10:00 with Sky Strong and Shadows on, 1600 x 900, RTX 3060
  at its idle clock): GPU about 0.01 ms a frame (median of five runs 0.352 ms Off, 0.365 ms On; clouds 0.354 and
  0.364). With the row Off the zone shader skips the term on a uniform branch; renders of Retail, Shadows alone and
  Sky Strong with Shadows are byte-identical to before.
- zone-shot: `FFXI_CLOUD_SHADOWS=1` with FFXI_SKY_CLOUDS and FFXI_WORLD_SHADOWS.
- Known limits: the shadows follow the sky's one cloud layer, not retail's own cloud models; at Retail Sky there are
  none. Water's reflection does not darken under them.
