- Old shadow code removed (ours, 2026-11-30): the Real character shadows (their sun depth map, feet-height target and
  receive pass over the scenery) are gone, since Enhanced Graphics' Shadows draws the Dynamic ones indoors and out.
  The config keys `actor_shadows`, `shadow_map`, `world_shadows`, `lamp_lights` and `smooth_lights` are no longer
  fields: a new config doesn't write them, and an older config's are still read once by the move to `shadows` and
  `lighting` and saved back as they were. Retail and Dynamic frames are unchanged.
