## Depth buffer: retail's is D24S8; Port Bastok's harbour checked against it (2026-12-01)

<!-- dll-build: 30261102_0 -->

The question: does retail's depth format change which of the harbour's stacked water layers show ("Effect draw
order: equal keys draw newest element first", 2026-11-15)? It does not. No code changed; this records the facts.
All addresses are build 30261102_0, read in the Ghidra decompilation and in Rizin's disassembly.

**The device's formats.**
- FUN_100031f0 (Direct3DCreate8(0xdc), the adapter's mode list) calls FUN_100033c0 with table 0 and then, if that
  fails, table 1. The order turns round only while DAT_10457c30 is 1, and its one writer is the defaults function
  FUN_100178b0 (0x10017948), which stores 0.
- The tables are the two pointers at 0x10350698, rows of {back buffer format, depth format} ended by {0, 0}; a back
  buffer format of 0 stands for the display mode's own format:
  - table 0 at 0x10350650: {22 X8R8G8B8, 75 D24S8}, {21 A8R8G8B8, 75}, {0, 75};
  - table 1 at 0x10350670: {24 X1R5G5B5, 80 D16}, {25 A1R5G5B5, 80}, {23 R5G6B5, 80}, {0, 80}.
- FUN_10003460 tests a row: CheckDeviceFormat(0, HAL, the display format, D3DUSAGE_DEPTHSTENCIL, D3DRTYPE_SURFACE,
  depth) and CheckDepthStencilMatch(0, HAL, the display format, back buffer, depth).
- FUN_100034b0 fills the present parameters at this+0xc (BackBufferFormat +0x14, BackBufferCount 1, SwapEffect
  DISCARD, EnableAutoDepthStencil 1 at +0x2c, AutoDepthStencilFormat +0x30 = the row's depth format) and calls
  CreateDevice with behaviour flags 0x40 or 0x20 (hardware or software vertex processing), by its last argument.
- So the depth buffer is D24S8 wherever the adapter has it, and D16 only with a 16-bit back buffer after every D24S8
  row failed.
- Offscreen depth surfaces follow it: FUN_1000ad70 reads the description of the surface at device object +0x94 and
  passes its Format and MultiSampleType to CreateDepthStencilSurface (device vtable +0x68). *(inf: +0x94 is the
  device's own depth surface, taken at 0x1001624f.)*

**The projection.**
- The camera's defaults (FUN_100153d0): near +0x2dc = 0.1 (the near plane our NEAR cites as FUN_100146e0 is the same
  0.1), far +0x2e0 = 65535.0. FUN_10015490 builds the matrix from them with the D3DX perspective call
  (FUN_102d99f6), so depth is z / w.
- D3DRS_ZENABLE (7) is only ever set to 0 or 1 in the direct SetRenderState calls (48 of them): a z-buffer, never
  the w-buffer (2).

**The harbour.**
- DAT 336 t_ba/effe/esea draws `down` (y 9.9), `1sea` (y 9.84) and `col1` (y 9.87), all writing depth (heights
  rounded; y grows downward, and `col1` lies 0.023 below `1sea`). `col1`, the time-of-day tint, lies under `1sea`
  and fails LESSEQUAL wherever the buffer tells the two heights apart.
- One depth step at view distance z is about z x z x 2^-bits / near (far / (far - near) is about 1). Seen from a
  height H over the water the two layers are 0.023 x z / H apart along a ray. In 24 bits they stay apart to z of
  about 38,600 / H, far past the harbour (some 800 units) from any height a camera reaches: `col1` never shows. In
  16 bits they merge from z of about 150 / H, so the tint shows from some 10 to 40 units on, in stripes where the
  two round apart.
- Ours is Depth32Float with the same planes. A float just under 1.0 steps by 2^-24, the step of a 24-bit buffer, so
  the two agree. Checked by building with a 24-bit buffer (Depth24Plus) and with Depth16Unorm, four harbour views of
  1600 x 900: 24 bits changes 4 to 305 pixels, all on the seam of water and stone, none of them the tint; 16 bits
  turns the water navy with black stripes near the camera.
- So the black water with the additive sea texture is retail's on a D24S8 device, as the opening cutscene's video
  shows it. The navy is what the 16-bit fallback draws, and it is not followed.
- The harbour's animation as drawn (100 frames 0.1 s apart, effects stepped, a still camera): no pixel swings by 25
  levels faster than 0.1 Hz or by 8 levels faster than 0.7 Hz.
