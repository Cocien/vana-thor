## Reflections: stacked sea sheets in Port Bastok and Selbina (2026-12-01)

Ours, not retail (retail has no reflections). Port Bastok's harbour is three effect sheets that all write their
depth: the black `down` (y 9.8999), `1sea` (9.8398) and `col1` (9.8699), drawn in that order. Selbina's sea is `scol`
(1.0), `sea2` (0.8) and `sea1` (0.9).

**The line.** Each sheet's reflection is drawn right after it and tested against the scene's depth, which holds the
effects' biased depth (ZBIAS -15 constant and slope). The test allowed one slope past that bias. One slope of depth is
a height that grows with the distance, so `col1`, 0.03 under `1sea`, lost its reflection near the eye and kept it
past about 25 units (at 900 lines), with a hard line across the harbour. Selbina's `sea1` (0.1 under `sea2`) showed
the same way far out. Over what an effect drew, the test now takes the bias exactly and measures the gap between the
two sheets as a height: a sheet's reflection fades out over 0.04 to 0.08 of height under the sheet in front. `col1`
keeps its reflection at every distance; `sea1` is hidden, as retail's own depth test hides the sheet. Elsewhere (a
shore or quay edge) the test is as before.

**The pale harbour.** With Reflections or Water on, the reflected sheets draw first among the effects
(`water_first`), and an item counted as under a sheet only from 0.75 below it. `down`, 0.06 under `1sea` and off the
water level, then drew after `1sea`, failed the depth test and the harbour turned pale instead of black. A flat sheet
of the zone's effects now counts as under a sheet from 0.01 below its plane, so retail's order holds; anything else
(an effect on a wading character) still uses 0.75.

Checked offline (zone-shot): no line at 720p to 4K, the harbour as black as Retail's with Reflections off, shore edges
unchanged in nine other zones, Selbina's far sea a little nearer Retail's, and no new flashing (walking camera, WCAG
count: no pixel over 3 Hz, no 32 x 18 block over 1 Hz).
