-- Mobile UI: XIV-like visuals on top of the client's data and panels — not a reimplementation of the xiv-ui mod.

local party = require("modules.party")
local where = require("modules.where")
local targets = require("modules.targets")
local bags = require("modules.bags")
local notify = require("modules.notify")
local dock = require("modules.dock")
local RemaScan = require("modules.bags.rema_scan")

local function sync()
  local on = settings.get("on")
  if on and settings.get("mod_party") then party.enable() else party.disable() end
  if on and settings.get("mod_where") then where.enable() else where.disable() end
  if on and settings.get("mod_targets") then targets.enable() else targets.disable() end
  if on and settings.get("mod_bags") then bags.enable() else bags.disable() end
  if on and settings.get("mod_notify") then notify.enable() else notify.disable() end
  if on and settings.get("mod_dock") then dock.enable() else dock.disable() end
end

sync()
events.on("settings_changed", sync)

commands.register("mui-rema-scan", function()
  RemaScan.run(true)
end)

-- Computed on demand when touch-controls asks, so idle frames pay zero budget.
mods.provide("touch_regions", function()
  if not settings.get("on") then return {} end
  local out = {}
  for _, m in ipairs({ party, targets, where }) do
    for _, b in ipairs(m.touch_bounds()) do
      if b and b.x and b.y and b.w and b.h then
        out[#out + 1] = { x = b.x, y = b.y, w = b.w, h = b.h }
      end
    end
  end
  for _, pair in ipairs({ { "mui_dock", "c" }, { "mui_bags", "grid" } }) do
    if ui.is_open(pair[1]) then
      local b = ui.bounds(pair[1], pair[2])
      if b then out[#out + 1] = { x = b.x, y = b.y, w = b.w, h = b.h } end
    end
  end
  return out
end)