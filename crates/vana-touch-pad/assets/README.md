The drawer uses Lucide's [Layout Grid](https://github.com/lucide-icons/lucide/blob/dd1ef7222c210af4bde9a894ae5e6546a937b0ed/icons/layout-grid.svg),
[Settings](https://github.com/lucide-icons/lucide/blob/0.468.0/icons/settings.svg),
[Gamepad 2](https://github.com/lucide-icons/lucide/blob/dd1ef7222c210af4bde9a894ae5e6546a937b0ed/icons/gamepad-2.svg)
and [Map](https://github.com/lucide-icons/lucide/blob/dd1ef7222c210af4bde9a894ae5e6546a937b0ed/icons/map.svg).
Each mask is the alpha channel of the SVG rendered at 96 × 96 with a stroke width of 1.85.
Navigator's standalone map button uses the same rendering in cyan.
The Android package includes the [Lucide license](../../../android/app/src/main/assets/licenses/lucide-icons.txt).

## LoTekkie’s Tools

Add new tools to the existing drawer. Each tool owns its settings and reports its availability.
Keep the tab accessible when every tool is off. Reuse the editor's Neon surface, cyan outline
and cyan-to-violet top border in Classic and Modern. The Lua panel uses the same gradient stops
in `panel.png` and `accent.png`. Reserve red for disabling a tool or resetting a setting.
