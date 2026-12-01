## Water: foam along the shore and the sea to the horizon (2026-12-01)

<!-- dll-build: 30261102_0 -->

- Ours, with Water at Enhanced only; nothing of retail's is traced here. With Water at Retail the frame is unchanged.
- The drawn water carries no depth of its own: an open sea is an effect sheet over a seabed that ends short of it, and
  a river's faces write the depth a shore test would read. The zone's collision knows: its type-9 faces with a water
  height (flags bits 6..25, dat/collision.rs water_of) are the bed under the water, and every other face that crosses a
  water height near that water is a shore.
- render/shore.rs lays it on a grid (cells of 0.5 or more, at most 4 million): wet with a depth, dry, shore or unknown.
  A two-pass chamfer transform gives each cell its distance to the nearest shore. The shader reads both from one
  Rg8 texture.
- Built when Water is first drawn in a zone, on its own thread: 80 ms for the largest zones seen (75 to 156 ms when it
  ran in the zone load). The load only picks out the faces.
- Foam: lace along the waterline, thinner over a deep bed, with waves washing in on a sea. It replaces the test that read
  the drawn depth.
- The sea: where the water ends with no shore, 20 units or more from one (`OPEN_SEA`). In the 60 zones looked at, rivers
  and lakes end within 17 units, the seas 23 or more out (South Gustaberg 23.6, East Sarutabaruta 35.3, Buburimu 151).
  Where the fog hides it, the far sea takes the sky at the horizon, so it meets the sky instead of ending in a band.
- A sea sheet over the seabed's tiles takes no shore fade more than 6 units from the collision's shore: the tiles' lip
  near the surface had drawn a line across Buburimu's sea.
- Flashing: 100 frames over 10 s in Buburimu, East Sarutabaruta and Jugner from a still camera: no pixel reverses by 8
  levels more than 0.25 times a second. The foam's lumps even out as the camera moves, as the ripples do.
- Not done: waterfall foam and mist; the scenery water in La Theine's lake still shows a short streak of foam where its
  face lies under the sheet. Not checked: the live client.
- GPU time of the water pass and the effects draw, 1600x900 on an RTX 3060, Reflections off, Water Retail against
  Enhanced: Buburimu's shore 0.14 against 0.61 ms, Jugner 0.04 against 0.51, La Theine 0.08 against 0.35.
- Tests: render::shore (distance, no false shores, a lake is no sea, built once), reflect::gpu_water_surface_without_reflections.
