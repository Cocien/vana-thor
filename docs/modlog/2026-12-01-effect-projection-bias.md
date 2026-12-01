## The effects' and shadows' depth bias is the projection's, not ZBIAS (2026-12-01)

<!-- dll-build: 30261102_0 -->

- Retail (FFXiMain.dll). The scene object's constructor FUN_10177d00 sets a projection-bias flag at +0x39598 to 1 and
  the floats at +0x39590 and +0x39594 to 0.0003 (0x399d4952). No other code writes the flag *(inf: from a search of
  the code for the offset; not read at run time)*.
- With the flag set, the element draw's state setup FUN_100467e0 does not set D3DRS_ZBIAS (DAT_1065c4d0, 15; 2 on an
  ATI adapter). It keeps the projection at +0x39550 and sets D3DXMatrixPerspectiveFovLH(fovy, aspect, near + 0.0003,
  far + 0.0003) (+0x39594; near 0.1, far 65535); the element's end FUN_100472f0 puts the kept projection back.
- Every element class draws inside that pair: the draw wrapper 0x10046070 (vtable +0x2c) calls FUN_100467e0, the
  class's draw (vtable +0x48) and FUN_100472f0. That covers the CMoDist / VuDist fan (FUN_100426f0; its render states
  0x103530d0 / 0x10353178 leave the projection alone) and the MMB meshes (FUN_10040ba0 -> FUN_10040c20 ->
  FUN_10183760, which with the flag set applies no bias of its own).
- An element with a depth offset (+0x128, wrapper 0x10046194): near - X and far - X, then + 0.0003 each, X = (1 - z /
  32)^3 x 0.03 x offset at view depth z <= 32. The screen-space billboard branch (0x10046283) adds the same 0.0003.
- The shadow passes FUN_10184c90, FUN_10184fe0 and FUN_10185ca0 call FUN_10177420: ZBIAS 0 and the projection with
  near and far + 0.0003 (+0x39590), the kept one back at the end. None of these passes sets a viewport.
- Moving near and far by b takes b (near + far + b - w) / (far - near) off clip z at view depth w: about b / w of
  depth, so a surface comes b / near = 0.3 % of its distance nearer. There is no slope term.
- Ours before: the effect pipelines' depth bias was constant -15, slope -15 ("as Wine's d3d8 maps ZBIAS 15"), and the
  shadows took 15 x 5e-6 x w off clip z. The slope part drew a sea seen at a low angle over what stands in it: Port
  Bastok's sea covered the quay's foot and the pier's posts by 15 rows (median, up to 47, at 900 lines), where retail
  shows them down to the waterline.
- Ours now: no pipeline depth bias on the effects (render/effects.rs PROJ_BIAS); effects.wgsl `to_clip` projects every
  element with near - f + 0.0003 and far - f + 0.0003; shadow.rs `to_clip` takes the same shift in clip space;
  reflect.wgsl's `own` (the depth an effect sheet wrote for itself) is 0.0003 x (1 - z) / near plus two steps of
  Depth32Float. Blended scenery's ZBIAS 8 (FUN_1017c9c0 / FUN_1017de20) is a real ZBIAS and is not touched here.
- Reflections (ours), on top: with no slope part in the bias, a sheet's own depth is known within rounding, so an
  effect sheet under another that an effect drew keeps its look only within 0.004 to 0.012 of height (was 0.04 to
  0.08). Mhaura's `sea1` and `scol` (0.02 and 0.04 under `sea2`) and Port Bastok's `col1` (0.03 under `1sea`) are
  hidden, as retail's depth test hides them. Port Bastok's harbour reflection came from `col1`: with Reflections on,
  the harbour is now as black as Retail's. This replaces the 0.04 to 0.08 rule of "Reflections: stacked sea sheets".
