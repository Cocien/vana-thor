- Lamp shadows rewritten (ours, 2026-11-30; render/lampshadow.rs): with Shadows above Retail every character casts from
  the point lights around it (the zone's data lights, and with Lighting Enhanced the lamps), onto the scenery, itself and
  others. A shadow takes 85 % off its own light's term only, in the scenery and actor shaders (zone.wgsl `point_lights`,
  `lit_actor`); the pass that darkened the finished scenery, and the main shadow turning to a lamp, are gone.
- Budget: 4 / 8 / 12 maps of 512 x 512 at Low / Medium / High, at most 8 characters in each, so a crowd costs at most
  96 character draws. The lights are ranked by what their casters' shadows show on screen; a held light counts 1.5 times,
  and a map fades in and out over 0.4 s. A map whose view and casters' poses are unchanged is not drawn again. A caster
  counts only for the (at most four) lights its floor takes, so the ranking is linear in the characters.
- A light with a map is worked out per pixel at Lighting Retail too (faded in with the map): a vertex's light has no
  shadow edge to show.
- A character well lit by a lamp with a map takes no retail shadow. Unlit lights take no map (the effects' readback
  gives the data lights' intensity and range).
- `actor-shot --lamp forward,right,up` places lamps, `--group` stands the other cases around the one drawn.
