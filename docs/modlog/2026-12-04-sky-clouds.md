## Sky clouds (ours, 2026-12-04)

- Enhanced Graphics' Sky (config `sky_clouds`: 0 Retail, the default, 1 Subtle, 2 Strong) with Cloud Amount (config
  `sky_cloud_amount`, percent of the weather's own: None 0, Less 50, Weather's 100, More 150, Most 200) and Cloud
  Speed (`sky_cloud_speed`: Still 0, Slow 50, Weather's 100, Fast 200, Fastest 400). Classic: the new Enhanced Sky
  page; modern: Enhanced Graphics > Weather > Sky. Weak adapters (GL / GLES, software) stay retail as for every
  Enhanced Graphics row. Every Graphics Quality preset sets it to Retail (it is experimental).
- One cloud layer on a curved shell over the camera (radius 12 layer heights, so the clouds flatten toward the
  horizon), drawn in the zone pass after the opaque and cut-out scenery as a full-screen triangle at the far plane
  with a less-equal test: only the pixels where retail's dome shows run it. Retail's dome stays under it and its
  colours shade the clouds, so dawn, dusk and night keep the zone's look; the sun, moon, stars and the weather's
  effects draw over it as before.
- The look follows the weather (render::clouds::look_of_tag, both tag tables): a few small heaps in sunshine, bigger
  joined ones in clouds, a grey deck in rain, squalls, snow and blizzards, a pale deck in fog, a dark deck with
  darker cores in thunder, fast broken heaps in wind and gales, thin tan haze in dust and sand, few in hot spells,
  auroras, stellar glare, gloom and darkness. Cover is calibrated from the noise's own spread, so a cover of 0.3
  is 0.3 of the sky.
- Light: the lit side takes the zone's sun colour (the moon's at night) mixed with the horizon ring, capped by how
  bright the sky is (so the night's clouds are moon-lit but dim) and greyed in dark weather; the shade side takes the
  zenith and horizon rings; thick parts are darker beneath. Strong adds a second look toward the sun (the side the
  field falls away toward the sun is lit, the far side shaded) and a silver lining on thin edges toward it. A fine
  detail channel eats into the thin parts so edges break up. Toward the horizon the clouds go into the dome's haze.
- Retail's own cloud layers (camera-held weather models, draw kind 0x0b, op 1 flag 4 or attach mode 0x15, element
  op 0x50, an MMB dome at least 60 wide above the eye: cld1..cld9, clod, cls* / clh*, ~4cl, wcl*; not the stars,
  sun, moon or lightning) are faded by the share our clouds hold, through their weather weight (slot WEATHER), so
  turning the setting on or off crossfades. Zones whose sky is part of the art keep retail (render::clouds::
  RETAIL_SKY_ZONES: Dynamis, Promyvion, Al'Taieu, the Sky zones, Abyssea's and a few more).
- Easing: every field of the look eases across its whole change in 10 s when the weather or Cloud Amount changes; a
  new zone starts at its weather's look; the setting fades in or out over 1.5 s, stepping indoors or out (no dome or a
  fixed light) over 3 s. The wind's direction is the zone's own, veering slowly; the shapes change over minutes.
- Flash safety (render/clouds.rs `no_pixel_flashes`, on the GPU's own frames, 160 x 90, 75 fps for 6 s, sunshine,
  clouds and thunder at Most amount and Fastest speed, by day and by night, standing and turning 1.6 and 3 radians a
  second, counted over the dome's colour): standing, worst 0.5 WCAG 2.3.1 flashes a second per pixel and 3 changes
  in any one second; turning (each block of about 10 degrees of view, as cloud shapes sweep past like any scenery),
  worst 1.0 a second and 4 changes in one second (sunshine by day at 3 radians a second).
- Cost (zone-shot FFXI_BENCH=1000, La Theine Plateau looking up at 10:00, 1600 x 900, RTX 3060 at its idle clock):
  GPU 0.135 ms a frame Retail, 0.236 ms Subtle and Strong. Indoors and at Retail nothing is drawn.
- zone-shot: `FFXI_SKY_CLOUDS=1|2` in FFXI_WEATHER's weather, the wind at FFXI_SKY_CLOCK seconds, the zone's wind
  from FFXI_SKY_ZONE and the amount from FFXI_SKY_AMOUNT; it prints the retail sky layers it fades.
- Known limits (next PR): water reflections and the SSR sky fallback still show the cloudless dome. The high wisps
  and the sun, moon and stars behind the clouds: docs/modlog/2026-12-04-sky-wisps-and-veil.md.
