## Night Shadows: the moon's shadows and lamplight (ours, 2026-12-01)

- Measured with Dynamic shadows High at 22:00 and 2:00, sunny, in Bastok Markets, Windurst Woods, Southern San d'Oria
  and Lower Jeuno: the moon's diffuse there is bytes 83-98, 86-102, 106-129 (x 1.5 / 255: luma 0.53 to 0.61), over the
  0.30 at which worldshadow::strength reaches full, so the moon cast at the noon sun's 0.85. Its shadows cut hard
  edges through the lamps' pools (Windurst Woods 22:00, eye -29.5,-5.4,-17.2: a building's edge through the two door
  lamps). Every lamp in the four towns is a data light (31 / 47 / 39 / 31), so they light at Lighting Retail too.
- Enhanced Graphics' Night Shadows (config `night_shadows`): As Day (0, the default) leaves all as it was. Moonlit (1),
  while the zone's light is the moon (worldshadow::night, 18:00 to 6:00; the strength is 0 at the change, twilight),
  takes MOONLIT_SHARE 0.6 of the strength, and zone.wgsl lamp_fill fades a shadow out as the lamps' light on the
  surface (the per-pixel lights and the per-vertex `point`, as they reach the colour) reaches FILL 0.5 of the term the
  shadow takes: lit_zone (both light modes), fs_bump, and lit_actor (there against the moon's whole colour, which its
  ambient share needs too). Indoors (a fixed light) and areas with their own light are left alone.
- Results (offline zone-shot, 16 night views): Moonlit off is byte-identical to before, and Moonlit by day too. In the
  lamp-lit part of the shadows 19 to 98 % of the pixels keep at most a quarter of the shadow; elsewhere 60 % of it.
  What the fill brings back comes in the lamps' colour (zone.wgsl lamp_fill_rgb: the term's luma in the lamps' hue, the
  per-vertex lamp light's surface colour taken back out), never brighter than the term itself: brought back as the
  moon's own colour, a lamp in a building's shadow lit a pale grey-blue disc (Bastok gate, San d'Oria).
- Flash check: 4 views, 181 effect ticks each, As Day against Moonlit: no pixel moves in Moonlit that is still in As
  Day. The towns' data lights are flat at night; of the 4532 data lights in the zone files, the few that pulse
  outdoors (zones 253, 600 / 724, 737, 732) repeat every 1.7 to 8 s. The fill follows a lamp's light at up to about 2.5
  times its own change in a shadow's lamp-lit edge, so a light pulsing faster than 1 Hz would show more there.
- Known limit: characters beyond the characters' map keep retail's shadow suppressed by the world shadows' cover
  (render/shadow.rs sun_kept), which knows no lamp fill: under a lamp in a building's moon shadow their silhouette is
  fainter than the lit ground around it calls for.
