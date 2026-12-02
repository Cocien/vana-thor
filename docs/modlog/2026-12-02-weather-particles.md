## Weather particles: embers, dust, wind, snow, motes and ash (ours, 2026-12-02)

- Enhanced Graphics' Weather Particles (config `weather_particles`: 0 Off, the default, 1 Subtle, 2 Strong) and a
  switch a kind (config `weather_kinds`, bit n render::weatherfx::LOOKS[n], all on): Embers (weathers 4 hot spell,
  5 heat wave), Dust & Sand (8, 9), Wind (10, 11: leaves and faint streaks), Snow (12, 13: blowing in a blizzard),
  Aurora Motes (16 auroras, 17 stellar glare) and Gloom Ash (18 gloom, 19 darkness). Rain and thunder stay retail's;
  nothing shows indoors (no sun or moon in the frame). Classic: the Enhanced Weather page; modern: Enhanced Graphics >
  Weather. Weak adapters (GL / GLES, software) stay retail as for every Enhanced Graphics row.
- The weather is the server's (0x057) or the event's while one runs (event::weather). A kind eases in and out over
  10 s when the weather or a switch changes (a few particles at a time); a new zone starts as its weather has it.
- One instanced draw a kind with no vertex or storage buffer: each particle is placed in the vertex shader from its
  index and the kind's drift and life clock (both kept in f64 on the CPU and wrapped), in a box centred 0.6 of its
  half-side ahead of the eye. Drawn after Light Shafts, tested against the scene's depth, faded in retail's fog.
- Flash safety (render/weatherfx.rs `no_pixel_flashes`, on the GPU's own frames, 160 x 90, 75 fps for 6 s, every kind
  light and heavy at Strong, standing, running 6 units a second, turning 1.6 and 3 radians a second, over dark,
  middling and bright grey): worst 0.83 WCAG 2.3.1 flashes a second per pixel on average and 3 in any one second
  (gales and blizzard standing still). Particles fade in and out over 2 to 3.5 s of their life, are never drawn under
  2.5 px, fade out closer than 1.8 units, and fade while they sweep across the screen faster than 0.5 radians a
  second (the camera's motion as reflect::motion_after eases it, plus their own speed).
- Cost (zone-shot FFXI_BENCH=300, Beaucedine Glacier in a blizzard, 1600 x 900): GPU 0.211 ms a frame off, 0.213 ms
  Subtle, 0.217 ms Strong (9000 flakes at most).
- Known limits: like Wet Ground, a screen-space test, so particles also fall under roofs and overhangs outdoors; wind
  streaks over grass are faint.
