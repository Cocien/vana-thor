# Core or mod

vana-client is retail-parity first.

## Core (Rust): retail behaviour

- Game rules, the protocol, events, motions and cameras match retail ([retail parity](retail-parity.md)).
- A retail limit that only existed for 2002 hardware (e.g. the 30 fps cap) becomes a setting.
- Classic UI matches retail wherever possible: its windows are drawn from the game's menu files as the original
  draws them.
- Modern UI follows retail behaviour but accepts quality-of-life changes. Classic stays the default and Modern work
  doesn't change it.
- A Modern UI quality-of-life change never alters what the client sends to the server.

## Beyond retail, cleared by the maintainer first

- Security, performance and graphics modernisation may go beyond retail in core, once the maintainer has cleared
  the change.
- Graphics beyond retail are config settings players change at runtime. The maintainer decides each default; don't
  change an existing one to match retail.

## Mods: features retail doesn't have

- A gameplay or HUD feature beyond retail (timers, DPS, map overlay, skillchain helper and the like), and a
  quality-of-life change the mod API allows, ships as a standard Lua mod, not as core code.
- When the mod API can't do it yet, request the API change in a GitHub issue; the maintainer decides.
- A Lua API change regenerates the stubs
  (`vana-client lua-stubs --out crates/vana-client/assets/mods/library/vana.lua`; the test `committed_stubs_current`
  checks them).

## Settings

- A new config setting gets a row in the README's config table and shows in both UIs' settings.
