## Water: foam along the shore and the sea to the horizon (2026-12-01)

<!-- dll-build: 30261102_0 -->

- Ours, with Water at Enhanced only; nothing of retail's is traced here. With Water at Retail the frame is unchanged.
- The drawn water carries no depth of its own: an open sea is an effect sheet over a seabed that ends short of it, and
  a river's faces write the depth a shore test would read. The zone's collision knows: its type-9 faces with a water
  height (flags bits 6..25, dat/collision.rs water_of) are the bed under the water, and every other face that crosses a
  water height near that water is a shore.
- render/shore.rs lays it on a grid (cells of 0.5 or more, about 4 million at most): wet with a depth, dry, shore or unknown.
  A two-pass chamfer transform gives each cell its distance to the nearest shore. The shader reads both from one
  Rg8 texture.
- Built when Water is first drawn in a zone, on its own thread: 1 to 178 ms over 50 zones. The load only picks out the
  faces.
- A waterline is not marked where the water is another height's, nor for barriers the camera passes and door boxes. A
  face lying on the height (within 0.05) is shallow water, not land.
- Foam: lace along the waterline, thinner over a deep bed, with waves washing in on a sea. It replaces the test that read
  the drawn depth. It fades out before it is thinner than a pixel.
- The sea: where the water ends with no shore, 20 units or more from one (`OPEN_SEA`), on effect sheets within 3 units of that height (East Sarutabaruta's lie 2.7 under it). In the 50 zones
  looked at, rivers and lakes end within 17 units, the seas 23 or more out (South Gustaberg 23.6, East Sarutabaruta 35.3,
  Buburimu 151). Bastok Markets' and Northern San d'Oria's water counts as one too (no collision shore round it).
  Where the fog hides it, the far sea takes the sky at the horizon, so it meets the sky instead of ending in a band; not
  in thick fog.
- The zone's sea, drawn at its collision's height, takes no shore fade more than 6 units from the collision's shore: the seabed tiles' lip near the surface
  had drawn a line across Buburimu's sea.
- The far sea and the mirror take an effect sheet's still colour: its texture at mip 3 (8x8 texels) through the water
  pass's own sampler. Its fine detail neither scrolls through them nor, with Mip Mapping off, aliases into sparkle far
  off (Buburimu's horizon had flashed 164 pixels' worth with Mip Mapping off).
- On an effect sheet other than the sea's (a stream, a pond), the foam, highlight and rain rings follow the sheet's alpha
  over its whole texture (its last mip, which keeps a cut-out texture's coverage), not its texture's alpha: Jugner's stream sheets scroll that alpha past fast
  enough to flash, and the foam weighted by it flashed with them.
- Flashing, 100 frames 0.1 s apart, Reflections off. From a still camera in Buburimu, East Sarutabaruta and Jugner: no
  pixel reverses by 8 levels more than 0.25 times a second. With the effects stepped as well, pixels reversing by 8
  levels more than once a second that Retail's do not: Jugner 21 (at most 1.15 a second, against Retail's own 18,593 up
  to 4.5), Valkurm 52 (1.35); by 25 levels none. From a moving camera the fastest rate is the same with Water on and
  off: there it is the scenery's own texture passing (up to 11 Hz at 8 levels in Jugner). The foam's lumps even out as
  the camera moves, as the ripples do.
- Not done: waterfall foam and mist. La Theine's lake still shows a short streak of foam where a scenery face lies under
  the sheet. Not checked: the live client.
- GPU time of the water pass and the effects draw, 1600x900 on an RTX 3060, Reflections off, Water Retail against
  Enhanced: Buburimu's shore 0.14 against 0.63 ms, Jugner 0.03 against 0.55, La Theine 0.08 against 0.35, East
  Sarutabaruta 0.14 against 1.15. Water before this change took about the same (0.6 and 0.5 ms in Buburimu and Jugner).
- Tests: render::shore (distance, no false shores, corners on the height, flat beds, heights and barriers, a lake or a
  holed lake is no sea, built once), reflect::gpu_water_surface_without_reflections.
