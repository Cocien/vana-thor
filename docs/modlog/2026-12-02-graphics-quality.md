## Graphics Quality: one preset row for Enhanced Graphics (ours, 2026-12-02)

- Enhanced Graphics' Graphics Quality row: Retail, Balanced, High, Ultra, and Custom shown (never picked) while the
  rows match no preset. Classic: the first row of the Enhanced World page; Material Maps moved to the Textures page to
  make room (a classic page holds 7 rows), left out there on an adapter without Enhanced Graphics as before.
  Modern: Enhanced Graphics > Lighting & Shadows, under its own Quality heading. Weak adapters (GL / GLES, software)
  never see it, as for every Enhanced Graphics row, and draw retail whatever it was set to.
- Not saved: the row is worked out from the rows each time (client/settings.rs `Settings::quality`), so an existing
  config opens on whatever it matches, a new one on Retail, and nothing in the config changes until a preset is picked.
- A preset sets Lighting, Indirect Light, Shadows, Night Shadows, Ambient Occlusion, Reflections, Water, Bloom, Fog,
  Volumetric Fog, Light Shafts, Wet Ground, Anti-aliasing, Grass, Draw Distance, Model Detail and Weather Particles
  (crate::enhanced::PRESETS). It leaves Depth of Field and Colour Grading (looks, not quality), Material Maps, Upscaling
  and Neural Rendering (they need something installed, or are the player's trade), the grass's size, range and plants
  and the weather kinds as they were; those don't make the row Custom either.
- Retail is Enhanced::RETAIL's values. Balanced: Enhanced lighting, Low shadows (moonlit nights), water reflections,
  Enhanced water, SMAA, Low grass, 1.5x draw distance, Far model detail. High: Medium shadows, ambient occlusion,
  floor reflections, Height fog, Volumetric Fog, Medium grass, 2x, Very far. Ultra: High shadows, High water, High
  grass, 3x, Max. Bloom, Light Shafts, Wet Ground, Weather Particles and Volumetric Fog are never Strong: where a
  preset turns one on it is Subtle, as Strong is a look, not more quality, and stays a choice of its own.
- The modern picker wraps round its ends as every picker there does (Left on Retail is Ultra); the classic slider
  stops at them. Custom can't be stepped back to once left: it is the rows as they were, not a saved set.
