## PS2 Accuracy: Port Bastok's sea keeps its tint (ours, 2026-12-02)

<!-- dll-build: 30261102_0 -->

- Port Bastok's harbour is three zone effect layers on one spot (see "Effect draw order", PR #394): `down` (black),
  `1sea` (the scrolling sea texture, added, depth written) and `col1` (the time-of-day tint, 0.03 under `1sea`),
  drawn down, 1sea, col1 by retail's ordering table. The tint's depth test fails under the ripples it lies just below,
  so near the camera the sea is the black layer with faint ripples. Ours matches retail there.
- With PS2 Accuracy on (ours; portfix's finding, as xi-on-anything carries it): the PS2 shows the tint. render/effects.rs
  `ps2_layers`: a zone mesh drawn additive with depth written, directly followed in the order by a zone mesh at the same
  placement and scale whose origin lies at most 0.1 under it, draws after that layer and without its depth write.
- Of 30 zones with water checked with zone-shot (towns, Bibiki Bay, Qufim, the ships, the Aht Urhgan and Tavnazian
  towns), only Port Bastok's `1sea` / `col1` match; a looser first rule (any zone mesh after the ripples) also caught
  Bibiki Bay, Qufim's spray and the ferry, so the placement test stays.
- Off: zone-shot of the harbour byte-identical to before. On: the harbour is navy with the moving sea texture instead of
  black; with Water and Reflections on as well, the reflections sit on the tinted sea (checked by zone-shot). The layer
  under must have a known blend (an unknown one keeps the blend drawn before it, which the swap would change). Flash: 60 frames of the scrolling sea at 60 fps, at most 1 flash in any second on any pixel.
