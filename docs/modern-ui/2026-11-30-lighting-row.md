- Enhanced Graphics' Lighting row (ours, 2026-11-30): Retail / Enhanced, first on Lighting & Shadows (modern) and
  Enhanced World (classic). Enhanced gives the zones' lamps real light (client/lamps.rs) and lights the scenery's point
  lights per pixel with a soft edge; Retail keeps the baked lamplight and retail's per-vertex lights. It replaces Lamp
  Lights and Light Shading, which leave the Graphics pages; their keys (`lamp_lights`, `smooth_lights`) are read only
  by the one-time move to `lighting`. Lamp Lights was Real by default, so a config that never turned Light Shading to
  Smooth now starts at Retail. On an adapter that can't run Enhanced Graphics, Lighting draws as Retail.
