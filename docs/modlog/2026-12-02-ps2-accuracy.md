## PS2 Accuracy: the gear shine as the PS2 draws it (ours, 2026-12-02)

<!-- dll-build: 30261102_0 -->

- Enhanced Graphics' PS2 Accuracy (config `ps2_accuracy`, Off by default; a row on the Effects page, left out with
  the rest of Enhanced Graphics on an adapter that can't run it). Not retail: it draws what the PC port changed as the
  PS2 version drew it. This first part is the gear shine (see "Gear shine", 2026-12-02); summon halos, Port Bastok's
  sea, menu button rims and the disintegrate effects are to follow.
- Source for the PS2 side: portfix (voetre, MIT) as carried in xi-on-anything's docs and notes; we have no PS2 data to
  check it against, so these are their measurements, written our own way:
  - The PC stage reads the PS2's material alpha (0x80 = 1.0) on a 0xff scale, so it shows half the PS2's shine.
  - Sphere map: the PS2 maps u = 0.5 + 0.5 n.x, v = 0.5 - 0.5 n.y (the PC's identity matrix reads (n.x, n.y), one
    quadrant, clamped) and adds it at twice the strength.
  - Highlight: no diag(1, -1, -1) flip; the PS2's spot has half the spread (radius 0.6 sin(angle / 2) on the image, 0.5
    its edge); it is white at half strength, taken as TFACTOR = half light 0's diffuse, x 4.
- Ours (zone.wgsl `shine_texgen`, `gear_shine`, `ps2_spot`, `actor_light`; Uniforms.ps2.x): the spot is read from the
  cube's face -Z at the texel the spread gives, black outside it. The shine batches some PC weapon files lost are not
  restored (they need a table made from the PS2 discs).
- Seen: actor-shot with FFXI_EG_PS2_ACCURACY=1: the gold set's plates take a broad soft gleam, the sphere-mapped glove
  its whole image; Off is byte-identical to develop (100 shots).
