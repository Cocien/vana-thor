## Sky clouds: high wisps, the sun, moon and stars behind them, darker storms (ours, 2026-12-04)

- High wisps (Strong only; Look::wisp per weather, scaled by Cloud Amount, none at None): a thin second layer on a
  shell four times as high, streaks stretched along their own wind (veered 0.5 rad from the low one, drifting slower),
  in patches, catching the sun's or moon's colour; drawn under the clouds in the same pass (alpha over alpha). Most in
  wind, gales, hot spells and fair weather; few in rain, snow and storms (the deck hides them); none in fog.
- The sun's disc, the moon (disc and halo) and the stars are drawn under the clouds, pixel by pixel. Retail's sky
  elements carry sort keys of 10000 and more (census of La Theine, Ronfaure, Gustaberg, Sarutabaruta and Qufim: stars
  `star` / `sta1` 50000, cloud layers `cld1` / `cld2` 30000 and 40000, `sun0` / `sun1`, `kasa` and `moon` 20000);
  the draw table clamps keys to 512, so they already come first, mixed only with effects farther than 512. With the
  clouds on, render::effects::sky_first puts the sky's first (each group in its order; with them the whole weather
  `star` folder, whose pole star `pole` is keyed by its view depth) and the clouds are the
  effects draw's first break (SKY_BREAK), drawn over the sky and under every other effect (render::ZoneRenderer::
  draw_clouds; clouds_after_sky moves them out of the zone pass). None of these elements writes depth (flag 0x1000),
  so the clouds' far-plane test still passes over them. With the clouds off nothing moves.
- The lens flares (`lf01` / `lf02` at the sun, `kas1` at the moon: draw kind 0x39, attach mode 0x0e / 0x0f, key
  -10000) draw last, over everything, so they are dimmed instead: fx::sky_flare marks them, Effects::set_sky_veil
  sets their slot word VEIL (27, ours; 1 for every other slot) to 1 less the clouds' alpha toward the sun or moon
  (render::clouds::Sky::alpha_toward, the pass's own field on the CPU from the noise's level 0, at most 0.9), and
  render/flare.wgsl scales the flare's visible count by it, which dims the flare and its screen glare. The veil eases
  at most 0.6 a second (VEIL_RATE), so a cloud's edge crossing the sun dims it over a second or more.
- Thunder and lightning storms: a darker deck (dark 0.66 and 0.77) and slightly darker tops on the cores.
- Checks: `render::clouds::tests::no_pixel_flashes` (wisps included, at Strong): standing worst 0.5 WCAG 2.3.1
  flashes a second per pixel, turning 3 rad/s worst 1.0 a second and 4 changes in one second, as before.
  `alpha_toward_matches_the_pass`: the CPU's alpha within 0.05 of the GPU's (27 views, worst seen 0.013).
  `veil_follows_the_clouds_slowly`: never faster than VEIL_RATE, none at None or Retail. `clouds_break_after_the_sky`
  and `fx::tests::sky_flares_are_the_sun_and_moon_flares` (game data) for the order and the flares.
- zone-shot with effects draws the clouds at the sky break too, as the client does.
