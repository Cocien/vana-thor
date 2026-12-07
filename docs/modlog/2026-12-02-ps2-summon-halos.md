## PS2 Accuracy: summon halos from the full-size silhouette (ours, 2026-12-02)

<!-- dll-build: 30261102_0 -->

- The blur effect (render/blurfx.rs; FUN_10038a80 / FUN_10038e10): retail PC copies the actor's offscreen pass into a
  256 x 256 texture and draws that over the viewport n times, each copy shifted by (sin a, cos a) x r / 16 pixels, the
  last one unshifted and alpha-tested. One copy texel covers 8 to 16 screen pixels, so the model and its rim come out
  soft and stepped, and the shifts, sized for the PS2's 640-wide screen, barely part the copies from the model.
- With PS2 Accuracy on (ours; portfix's finding, as carried in xi-on-anything): no 256 x 256 copy; every copy reads the
  offscreen target itself, inside the actor's scissor rect (the rest of it holds other actors'), and the shifts are
  scaled by viewport width / 640 (both axes, as portfix scales them). The copies sample at pixel centres with the
  bilinear footprint held inside the rect, and the last (model) copy loads its own pixel, so nothing of another actor
  left in the target outside the rect is read. Colours, blending, the copy count and the turning phase stay retail's.
- Off: Lion II's frames (flash-shot, patched locally to draw model 3081) byte-identical to before (129 of 129).
- Flash: 120 frames of the turning halo at 60 fps, counted as render/scenefx.rs `changes` counts WCAG 2.3.1's general
  flash per pixel: at most 2 flashes in any second on any pixel (none over 3), on about 2,300 pixels of 480,000. Each
  pixel sees the n copies pass once a turn (one degree a tick), whatever their reach.
