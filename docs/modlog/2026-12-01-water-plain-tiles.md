## Water: the plain tiles past the collision's water (2026-12-01)

<!-- dll-build: 30261102_0 -->

- Ours, with Water or Reflections on; nothing of retail's is traced here. With both off the frame is unchanged.
- A harbour's sea is drawn as untextured flat tiles (40 units square) under its effect sheets. They took the
  reflections only inside the box of the collision's water faces, which ends where nobody can walk or fish. Mhaura's
  box runs x -80..80, z -40..40, its tiles on to z -160 and out to x -400 and 400 through the sea arches: 270 faces of
  1070 reflected, and the reflection ended along the tiles' edges in straight lines across the bay.
- A placed tile at an exact level's height, untextured and no thicker than 0.05, is now water too when it lies side by
  side with a water tile at the same height, or with one that does (render/reflect.rs `spread`). Textured models are
  left out: past the boxes, those flat at a water height are floors (Fei'Yin, the Shrine of Ru'Avitau).
- Of zones 1 to 255 (the 145 with water levels), Mhaura, Selbina (350 to 2646 faces) and Bastok Markets with its past
  (2483 and 2183 to 3083) change.
- Sheets of effects that write depth, one a little under another drawn first (Mhaura's `scol` at 0 under `sea2` at
  -0.1): the depth test's margin let the lower one's look show again near the horizon, with a hard edge in a line across
  the water (about 26 rows under it at eye height 3, 6 levels). Over that margin it now fades out, as it does where
  anything else stands just in front of such a sheet (a one-pixel line where rock meets the water in Buburimu, East
  Sarutabaruta and Valkurm, at most 314 pixels a frame).
- Flashing, 80 frames 0.1 s apart in Mhaura, effects and ripples stepped: no pixel reverses by 8 levels more than once a
  second, Water High or Enhanced; the fastest (0.75 a second) is Retail's own.
- Not checked: the live client.
- Tests: render::reflect::water_spreads_past_its_level.
