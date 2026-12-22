-- Dockable edge bar: Bags, Config, pinned shortcuts, optional scan. Gear opens bar options.

local S = require("modules.dock.style")
local U = require("modules.dock.util")
local SCAN = require("modules.dock.scan")
local bags = require("modules.bags")
local opts = require("modules.dock.opts")

local WIN, CANVAS, GEAR = "mui_dock", "c", "gear"
local PLACE = "mui_dock_place"
local PINS_KEY = "mui_dock_pins"
local LABELS_KEY = "mui_dock_fixed_labels"

local S_FRAME = require("modules.frame")
local RESCAN_SEC = 10

local active
local last_sig, place_sig, last_place
local next_rescan, next_place_check
local entries = {}

local function get_pins()
  local pins = storage.account[PINS_KEY]
  return type(pins) == "table" and pins or {}
end

local function set_pins(pins)
  storage.account[PINS_KEY] = pins
  storage.save()
end

local function fixed_labels()
  local raw = storage.account[LABELS_KEY]
  if type(raw) ~= "table" then raw = {} end
  return {
    bags = (type(raw.bags) == "string" and raw.bags ~= "") and raw.bags or "Bags",
    config = (type(raw.config) == "string" and raw.config ~= "") and raw.config or "Config",
  }
end

local function set_fixed_labels(labels)
  storage.account[LABELS_KEY] = labels
  storage.save()
end

local function open_game_config()
  local ok, line = pcall(chat.line)
  if ok and line and line.open then
    chat.set_line("", false)
  end
  actions.open_menu("config")
end

local function btn_width(label)
  local text = label or "?"
  if #text <= 2 then return S.BTN_H end
  local w = math.floor(S.BTN_PAD * 2 + #text * S.CHAR_W)
  return math.max(S.BTN_MIN, math.min(S.BTN_MAX, w))
end

local function layout_entry(e)
  e.w = btn_width(e.label)
  e.round = S.BTN_H / 2
end

local function entry_key(entry)
  return (entry.line or "") .. "\0" .. (entry.label or "") .. "\0" .. (entry.fixed and "1" or "0")
end

local function add_entry(list, seen, entry)
  if not entry or not entry.label then return end
  local k = entry_key(entry)
  if seen[k] then return end
  seen[k] = true
  list[#list + 1] = entry
end

local function normalize_launcher(ret, mod_name)
  local out = {}
  if type(ret) ~= "table" then return out end
  local function one(item)
    if type(item) ~= "table" then return end
    local label = item.label or item.name
    local line = item.line or item.command
    line = line and U.slash_cmd(line) or nil
    if label and line and line ~= "" then
      out[#out + 1] = { label = label, line = line, tip = item.tip or item.help or mod_name }
    end
  end
  if ret.label or ret.line or ret.command then
    one(ret)
  else
    for _, item in ipairs(ret) do one(item) end
  end
  return out
end

local function fixed_entries(seen, list)
  local names = fixed_labels()
  if settings.get("mod_bags") then
    add_entry(list, seen, {
      label = names.bags,
      fixed = true,
      action = function() bags.toggle() end,
      tip = "Mobile UI bags",
    })
  end
  add_entry(list, seen, {
    label = names.config,
    fixed = true,
    action = open_game_config,
    tip = "In-game Config (configwi)",
  })
end

local function pinned_entries(seen, list)
  for _, item in ipairs(get_pins()) do
    if type(item) == "table" and item.label and item.line then
      add_entry(list, seen, {
        label = item.label,
        line = U.slash_cmd(item.line),
        tip = item.tip or "Pinned shortcut",
      })
    end
  end
end

local function provided_entries(seen, list)
  for _, m in ipairs(mods.list()) do
    if m.id == mod.id then goto continue end
    for _, pname in ipairs({ "launcher", "dock" }) do
      local ok, ret = pcall(mods.call, m.id, pname)
      if ok then
        for _, e in ipairs(normalize_launcher(ret, m.name or m.id)) do
          add_entry(list, seen, e)
        end
      end
    end
    ::continue::
  end
end

local function scanned_entries(seen, list)
  if not settings.get("dock_scan") then return end
  for _, info in ipairs(mods.installed()) do
    if not info.loaded or info.id == mod.id then goto next_mod end
    for _, cmd in ipairs(info.commands or {}) do
      local spec = SCAN[cmd:lower()]
      if spec then
        add_entry(list, seen, {
          label = spec.label,
          line = U.slash_cmd(spec.line),
          tip = info.name or info.id,
        })
      end
    end
    ::next_mod::
  end
end

local function collect_entries()
  local list, seen = {}, {}
  fixed_entries(seen, list)
  pinned_entries(seen, list)
  provided_entries(seen, list)
  local addons = {}
  scanned_entries(seen, addons)
  table.sort(addons, function(a, b) return (a.label or ""):lower() < (b.label or ""):lower() end)
  for _, e in ipairs(addons) do
    add_entry(list, seen, e)
  end
  for _, e in ipairs(list) do layout_entry(e) end
  return list
end

local function entries_sig(list)
  local parts = {}
  for _, e in ipairs(list) do
    parts[#parts + 1] = entry_key(e) .. (e.tip or "")
  end
  local fl = fixed_labels()
  local names = table.concat({ fl.bags, fl.config }, "/")
  return table.concat(parts, "|") .. "#" .. tostring(settings.get("dock_scan")) .. "#" .. names
end

local function run_entry(e)
  if e.action then
    e.action()
    return
  end
  if e.line and e.line ~= "" then commands.run(e.line) end
end

local function canvas_w(list)
  if #list == 0 then return 40 end
  local w = 2 * S.PAD
  for i, e in ipairs(list) do
    w = w + (e.w or S.BTN_MIN)
    if i < #list then w = w + S.GAP end
  end
  return w
end

local function canvas_h()
  return 2 * S.PAD + S.BTN_H
end

local function frame_width(button_w)
  return button_w + S.GEAR + S.FLOAT_PAD + S.FRAME_PAD
end

local function draw_gear()
  local g = S.GEAR
  local cx, cy = g / 2, g / 2
  local d = {
    { type = "circle", x = cx, y = cy, r = 7, colour = S.MUTED, line = 1.5 },
    { type = "circle", x = cx, y = cy, r = 2.5, colour = S.INK },
    {
      type = "tip", x = 0, y = 0, w = g, h = g,
      title = "Bar options",
      text = "Pinned shortcuts and bar button names",
    },
  }
  for i = 0, 7 do
    local a = i * math.pi / 4
    d[#d + 1] = {
      type = "line",
      x1 = cx + math.cos(a) * 4.5, y1 = cy + math.sin(a) * 4.5,
      x2 = cx + math.cos(a) * 8.5, y2 = cy + math.sin(a) * 8.5,
      width = 2, colour = S.INK,
    }
  end
  return d
end

local function draw_canvas(list)
  local d = {}
  local x, y = S.PAD, S.PAD
  for _, e in ipairs(list) do
    local bw = e.w or S.BTN_MIN
    local pill = e.round or (S.BTN_H / 2)
    local fill = e.fixed and S.BTN_FIXED or S.BTN
    d[#d + 1] = { type = "rect", x = x, y = y, w = bw, h = S.BTN_H, colour = fill, round = pill }
    d[#d + 1] = { type = "rect", x = x, y = y, w = bw, h = S.BTN_H, line = 1, colour = S.BTN_LINE, round = pill }
    d[#d + 1] = {
      type = "text", x = x + bw / 2, y = y + S.BTN_H / 2 - 4, text = e.label or "?",
      size = S.SIZE, colour = S.INK, align = "center",
    }
    if e.tip then
      d[#d + 1] = { type = "tip", x = x, y = y, w = bw, h = S.BTN_H, title = e.label or "", text = e.tip }
    end
    x = x + bw + S.GAP
  end
  return d
end

local function dock_elements(list)
  local cw, ch = canvas_w(list), canvas_h()
  return {
    { type = "canvas", id = GEAR, w = S.GEAR, h = S.GEAR, float = "right", draw = draw_gear() },
    { type = "canvas", id = CANVAS, w = cw, h = ch, draw = draw_canvas(list) },
  }
end

local function button_at(x, list)
  local cx = S.PAD
  for _, e in ipairs(list) do
    local bw = e.w or S.BTN_MIN
    if x >= cx and x < cx + bw then return e end
    cx = cx + bw + S.GAP
  end
  return nil
end

local function remember_place()
  if not ui.is_open(WIN) then return end
  local b = ui.bounds(WIN, CANVAS)
  if not b then return end
  local ps = ("%d,%d"):format(math.floor(b.x), math.floor(b.y))
  if ps == place_sig then return end
  place_sig = ps
  last_place = { x = math.floor(b.x), y = math.floor(b.y) }
  storage.account[PLACE] = last_place
  storage.save()
end

local function open_window(list)
  local cw = canvas_w(list)
  local was_open = ui.is_open(WIN)
  ui.window(WIN, {
    title = "Dock",
    edge = true,
    resize = true,
    width = frame_width(cw),
    elements = dock_elements(list),
  })
  if not was_open then
    if last_place then ui.open(WIN, last_place) else ui.open(WIN) end
  end
  remember_place()
end

local function refresh_dock()
  last_sig = nil
end

local function tick()
  if not active then return end
  local p = game.player()
  if not p or p.name == "" then return end

  local now = clock()
  if now >= next_rescan then
    next_rescan = now + RESCAN_SEC
    refresh_dock()
  end

  -- Bar layout is unchanged: avoid mods.list / mods.installed / mods.call every frame.
  if last_sig then
    if ui.is_open(WIN) and now >= next_place_check then
      next_place_check = now + S_FRAME.PLACE_SAVE_SEC
      remember_place()
    end
    return
  end

  local list = collect_entries()
  local sig = entries_sig(list)
  last_sig, entries = sig, list
  open_window(list)
end

ui.on(WIN, function(_, e)
  if not active or e.kind ~= "click" or e.button ~= "left" then return end
  if e.id == GEAR then
    opts.open()
    return
  end
  if e.id == CANVAS then
    local hit = button_at(e.x, entries)
    if hit then run_entry(hit) end
  end
end)

opts.setup({
  get_pins = get_pins,
  set_pins = set_pins,
  get_fixed_labels = fixed_labels,
  set_fixed_labels = set_fixed_labels,
  refresh = refresh_dock,
})

local M = {}

function M.enable()
  active = true
  local now = clock()
  last_sig, place_sig = nil, nil
  next_rescan, next_place_check = now + RESCAN_SEC, now
  local place = storage.account[PLACE]
  if place and type(place.x) == "number" then last_place = place end
  tick()
end

function M.disable()
  active = false
  opts.close()
  opts.reset()
  ui.close(WIN)
  last_sig, place_sig, last_place, entries = nil, nil, nil, {}
  next_rescan, next_place_check = nil, nil
end

events.on("frame", tick)
events.on("settings_changed", function(key)
  if key == "dock_scan" or key == "mod_bags" then
    if key == "mod_bags" then opts.reset() end
    refresh_dock()
  end
end)

return M