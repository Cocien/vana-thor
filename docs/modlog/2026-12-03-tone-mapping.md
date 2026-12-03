## Tone Mapping: an HDR world scene fitted to the screen (ours, 2026-12-03)

- Enhanced Graphics' Tone Mapping (config `tone_mapping`: 0 Off, the default, 1 Neutral, 2 Filmic). Classic: the
  Upscaling page, after Anti-aliasing (left out on an adapter without Enhanced Graphics, as Anti-aliasing and Neural
  Rendering are). Modern: Enhanced Graphics > Effects > Picture, after Colour Grading. Weak adapters (GL / GLES,
  software) stay retail as for every Enhanced Graphics row.
- Retail draws the world into an 8-bit target, so every blend clips at white: stacked additive spells, glows and
  Bloom burn to flat white (orange fire to yellow-white). With the row on the world draws into an `Rgba16Float`
  target holding the same gamma-space values, blended as before; only nothing clips at 1. The scaling pass
  (render/scale.rs) maps it back before Colour Grading and the gamma ramp (render/tonemap.rs):
  - Neutral: a pixel whose brightest channel is under 0.85 is left exactly as it is; above, an extended-Reinhard
    shoulder (slope 1 at the knee) takes the brightest channel to white at 2.5 and scales the other two with it, so
    the hue is kept. Retail's white becomes 0.93.
  - Filmic: the same shoulder per channel on linear values (gamma 2.2), from 0.5 to white at 8: the darks and mid
    tones are retail's, highlights roll off sooner and wash towards white as film does. The ACES curve was tried
    first; its toe made Lower Jeuno at night 44% darker.
- On / off takes effect from the next log-in (client World `tone_mapping`): the zones' and the effects' pipelines are
  made for the world's target. Neutral and Filmic swap at once; turned off in the world, the float scene is only
  clamped.
- What the float target changed besides the format: the effects' subtractive blend (class 4, REVSUBTRACT) can go
  below black, which the 8-bit target clamped, so after a run of subtractive elements a full-view max(scene, 0) pass
  runs before the next element (one per run equals a clamp after each); the distortion iteration's screen region
  (DistIter) is held as halves instead of RGBA8, so its write-back keeps what is above white; the upscaler's scene
  snapshots, the portraits and the world's screen and scene effects are made in the scene's format. The upscalers'
  colour input (FSR 3.1 is its LDR permutation) goes in as `c / (1 + max(c))` and the scaling pass undoes it; the
  scene is read clamped to 0..64 (gamma space), so a half that overflowed under stacked DESTCOLOR layers cannot turn
  into NaN in the filters. DistIter falls back to the render-pass copies when a screen's region buffer would pass
  the device's storage-binding limit (a 4K window at a 2x Background with the halves); the float pipelines are
  compiled at start-up while the row is on.
- Off, the frame is drawn as before: zone-shot of Ru'Lude Gardens at noon, Lower Jeuno at 22:00 with effects and
  Ifrit's Cauldron with effects matched develop pixel for pixel. zone-shot takes FFXI_EG_TONE_MAPPING=1|2.

## Tone Mapping: Exposure and White Point (ours, 2026-12-03)

- Two rows after Tone Mapping, shown (classic Upscaling page, modern Effects > Picture) only while it is on: Exposure
  (config `tone_exposure`, percent of the scene's light, 50..200, default 100) and White Point (`tone_white`, the
  scene level that becomes white in percent of retail's white, 150..400, default 250).
- render/tonemap.rs `Tone::params`: the exposure multiplies the gamma-space scene by e^(1 / 2.2) before the curve;
  Neutral's white is the point itself (2.5 at the default) and Filmic's is 8 x (white / 250)^2.2 on linear values.
  The defaults are exactly the row's own values, so the picture with the sliders untouched is unchanged.
  zone-shot takes FFXI_EG_TONE_EXPOSURE and FFXI_EG_TONE_WHITE.
