## Hotbars loads without the ui.native grant (ours, 2026-12-03)

- Issue #152: with ui.native not granted, Hotbars stopped at load ("this needs the ui.native
  permission"). The first `refresh()` calls `apply_stock_palette()`, which called `ui.native.hide("palette", ...)`
  unguarded (`stock_hidden` starts nil, so it runs even with Hotbars off), and `need()` raises.
- Hotbars 1.16.3 makes the call through `pcall` and keeps `stock_hidden` only when it went through, so the mod starts,
  the host's "asks for ui.native" notice names the permission, and the 0.25 s timer hides the palette once granted.
- Test: hotbar/tests/init_without_native.lua (the client's own `ui.native.hide`, not a stub: loads and ticks without
  the grant, hides after `TEST.grant("ui.native")`). init_loads.lua stubbed the call, which hid this.
