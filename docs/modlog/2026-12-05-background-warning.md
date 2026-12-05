## Background row warns above the window's pixels (ours, 2026-12-05)

- Background (Config 0003 / 0004) sets the size the 3D scene is drawn at before one pass scales it to the window
  (client `frame_targets`, render/scale.rs). Every per-pixel pass after the scene (the Dynamic shadows' receive pass,
  ambient occlusion, sky and cloud shadows, water, fog, bloom, colour grading, tone mapping) sizes itself by the scene
  target, so its cost grows with the Background's pixel count: 4096 x 4096 on a 1920 x 1080 window is 8.1 times the
  pixels.
- Settings: the Background row's warning (the yes / no window's sprite in the classic page, U+26A0 in the modern
  window) now shows while the Background draws more pixels than the window, on every adapter, instead of while
  Dynamic shadows were on. Its help starts "Performance will drop: the 3D world is drawn at WxH, N times the window's
  pixels." ("slightly more than" when N rounds to 1). It adds "Every Enhanced Graphics effect that is on is drawn at
  that size too." while an Enhanced Graphics row whose cost grows with the pixels is on (Draw Distance and Model
  Detail are not counted), then advises "Use Window, or 3840x2160 (4K) at most." above 4K's pixels on a window under
  4K, else "Use Window for speed.".
- No warning at Window, the window's size or fewer pixels, nor while an upscaler or Neural Rendering runs (Background is
  not used then; with 3D LCD Mode on neither runs, so it still warns). Open: DLSS refusing a window size or quality
  (dlss::usable) draws at Background with no warning.
- The row's own help says the world and its effects, Enhanced Graphics' included, are drawn at the Background size
  and shrunk to the window, so twice the width and height is four times the work.
- Settings UI only: nothing drawn changes. Test client::settings::background_warns_above_the_window.
