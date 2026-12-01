## Water High: the scene mirrored in the nearest water (2026-12-01)

<!-- dll-build: 30261102_0 -->

- Ours, with Water at High only; nothing of retail's is traced here. Water at Retail or Enhanced draws the same frame
  as before (0 pixels differ in Buburimu, Jugner, East Sarutabaruta and Port San d'Oria, Reflections off and on).
- Each frame one exact water level is mirrored (render/reflect.rs `scene_plane`): the nearest under the eye whose box
  lies within 300 across, at least 0.25 below the eye. The last one stays while it is within 16 more across and 0.1
  below, unless another is nearer by 16, so the choice doesn't flip at a limit or a boundary.
- The sky and the zone's scenery (and a shown sub-area's) are drawn again into the first half-size mirrored-character
  layer, through `view_proj * mirror(h)` with the near plane moved onto the water (`oblique`, Lengyel's method; 0.05
  above it, so the water's own faces stay out), from the mirrored eye (fog, detail and the sky's direction). Characters
  standing within 0.75 of that level are drawn over it. GPU culling runs again with the mirror's globals into the same
  culled instances, after the zone pass has drawn from them. Both sides of every face draw: the scenery is open shells,
  and culled back faces showed the sky through the reflection's shores. No grass, furniture, ships, ambient occlusion
  or world shadows in it.
- The water on that plane (within 0.75, tapered from 0.375) takes the layer as its reflection, with the same Fresnel
  weight, hue and ripple bend as the screen-space one, with or without Reflections; other water keeps the screen-space
  march. The mirrored scene fades in and out over 0.5 s (`scene_fade`); a frame after a cut starts at full.
- Flashing: an effect sheet's scrolling texture alpha made Buburimu's sheet join pulse at 1.25 Hz under the brighter
  mirror. Its cover for the mirror is its alpha over 8 x 8 texels (mip 3, through the pass's own sampler, so Mip Mapping
  off keeps it): 0.65 Hz there now. On a sheet other than the sea's it is the sheet's mean alpha (its last mip):
  Jugner's stream sheets scroll even the 8 x 8 alpha fast enough to flash. A mirrored character's term never reads the
  scene's layer. 100 frames 0.1 s apart, effects stepped, 1600x900, 8 levels: Buburimu and East Sarutabaruta stay
  under 1 Hz. Jugner's stream already reverses up to 4.5 Hz in Retail (18,593 px); High has 85 px over 1 Hz that
  Retail does not (up to 1.3 Hz; 291 up to 1.4 Hz with Reflections on, against Retail with Reflections on), Valkurm
  395 (1.35 Hz) against Retail's own 73,483. At 25 levels at most 8 px anywhere.
- GPU time of the water pass and the effects draw, 1600x900 on an RTX 3060, Enhanced against High: Reflections off
  +0.07 to +0.25 ms (Buburimu 1.03 to 1.28, Jugner 0.54 to 0.67, East Sarutabaruta 1.23 to 1.31, La Theine 0.37 to
  0.54); Reflections on, Buburimu 2.72 to 1.34 and La Theine 0.94 to 0.60 (no march on the mirrored plane), Jugner and
  East Sarutabaruta +0.04 and +0.07.
- Not done: East Sarutabaruta's sea lies 2.7 under its collision height, Windurst Waters and Aht Urhgan Whitegate have
  only bed levels, so none of the three is mirrored. A strip of sky about 9 px wide stays at Port San d'Oria's quay foot
  (the 0.05 cut), and Buburimu's sheet join is a little brighter than in Enhanced. Not checked: the fade with a moving
  camera, characters in the mirror, the CPU culling path, the live client.
- Tests: reflect::scene_mirror_lands_on_the_water, scene_plane_nearest_and_kept, scene_fades_never_jump,
  gpu_scene_mirror_on_the_water.
