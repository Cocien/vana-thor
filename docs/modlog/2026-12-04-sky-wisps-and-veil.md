## Sky clouds: high wisps, the sun, moon and stars behind them, darker storms (ours, 2026-12-04)

- High wisps (Strong only; Look::wisp per weather, scaled by Cloud Amount, none at None): a thin second layer on a
  shell four times as high, streaks stretched along their own wind (veered 0.5 rad from the low one, drifting slower),
  in patches, in the sun's or moon's colour, fading out below about 20 degrees; looking along their wind, low down,
  the streaks give way to round patches (parallel streaks seen end-on converge on the horizon like beams). They fade
  out while the camera turns faster than 1.2 rad/s (gone by 2.4, eased at most 1.5 a second; Sky::turn_step), since
  swept that fast they would pass a spot more often than a flash may; drawn under the clouds in the same pass (alpha over alpha). Most in
  wind, gales, hot spells and fair weather; few in rain, snow and storms (the deck hides them); none in fog.
- The clouds stay in the zone pass (under the blended scenery, as before). Retail's sky elements are effects drawn
  later, so they are put under the clouds afterwards by a veil pass: before the effects draw the scene is copied
  (render::clouds::Clouds::snap), the sky's elements are drawn first (render::effects::sky_first), and at the effects
  draw's first break (SKY_BREAK) a full-screen pass blends the copy back over the scene by the clouds' own alpha
  (clouds.wgsl fs_veil): what the sky drew shows only where the clouds let it through, and where it drew nothing the
  two are the same, so no depth test is needed and nothing else changes. The copy and the veil run only on frames
  with a sky element drawn (render::effects::has_sky); with the clouds off nothing moves, no copy is made and the
  copy's texture is freed. Everything else is keyed under the break whatever its key (water_first's infinite keys).
- The sky's elements: weather-owned, with retail's sort keys of 10000 and more (census of La Theine, Ronfaure, Gustaberg, Sarutabaruta and
  Qufim: stars `star` / `sta1` 50000, cloud layers `cld1` / `cld2` 30000 and 40000, the moon `kasa` / `moon` and the
  sun `sun0` / `sun1` 20000) and the weather's `star` folder (its pole star `pole` is keyed by its view depth). The
  draw table clamps keys to 512, so they already come first, mixed only with effects farther than that.
- The sun's disc and glow (`sun0` / `sun1`, a mesh at scale 70 to 80, a wide additive glow) stay over the clouds, as
  it lights them round the sun, and dim as a whole by the cloud on the sun: fx::sky_veil_kind 3, slot word VEIL (27,
  ours; 1 for every other slot) taken as the element's starting fade (render/effects.wgsl). The lens flares (`lf01`,
  `lf02`, `lf03`, `lf31` at the sun, `kas1` at the moon: draw kind 0x39, attach mode 0x0e / 0x0f, key -10000) draw
  last, over everything; render/flare.wgsl scales their visible count by VEIL, which dims the flare and its glare.
  VEIL is 1 less the sun's or moon's veil (render::clouds::Sky::veil): the clouds' alpha toward where the effects put
  them (Effects::sky_dirs, so a voyage turns it too), from the pass's own field on the CPU (Sky::alpha_toward, the
  noise's level 0), at most 0.9, easing at most 0.6 a second (VEIL_RATE), so a cloud's edge crossing the sun dims it
  over a second or more.
- Thunder and lightning storms: a darker, fuller deck (dark 0.78 and 0.86, deck 0.85 and 0.88).
- Checks: `render::clouds::tests::no_pixel_flashes` (wisps included, at Strong): standing worst 0.5 WCAG 2.3.1
  flashes a second per pixel, turning 3 rad/s worst 1.0 a second and 4 changes in one second, as with no wisps.
  `wisps_hush_while_turning`: hushed turning 3 rad/s, back turning slowly, eased both ways.
  `alpha_toward_matches_the_pass`: the CPU's alpha within 0.05 of the GPU's (27 views, worst seen 0.013).
  `veil_hides_what_the_sky_drew`: a star after the snap shows by 1 less the alpha, every other pixel unchanged to the
  byte. `veil_follows_the_clouds_slowly`: never faster than VEIL_RATE, none at None or Retail.
  `clouds_break_after_the_sky` and `fx::tests::sky_veil_kinds_of_la_theine` (game data) for the order and the kinds.
- zone-shot with effects draws the veil and sets the sun's and moon's veils at once, as the client does.
