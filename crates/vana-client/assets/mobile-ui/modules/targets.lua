-- Combat list: every monster fighting us or the party, our attack target on top, with its debuffs as small icons.

local S = require("modules.targets.style")
local F = require("modules.frame")
local hide_native = require("modules.native_hide").track({ "target" }, "targets_hide_native")
local Combat = require("modules.targets.combat")
local Debuffs = require("modules.targets.debuffs")

local WIN, CANVAS = "mui_targets", "c"
local PREFIX = "mui_t_"
local PLACE = "mui_targets_place"

local active
local last_sig, last_place, place_sig, dock_side
local overlay_n = 0
local touch_rect
local next_poll, next_place_check = 0, 0
local rows = {}

local DUMMY = {
  { id = 0, name = "Preview Crab", hpp = 72, claim = "ours", top = true, debuffs = { 2, 13, 134 }, _dummy = true },
  { id = 0, name = "Preview Bee", hpp = 100, claim = "aggro", debuffs = {}, _dummy = true },
  { id = 0, name = "Preview Bat", hpp = 35, claim = "ours", debuffs = { 4 }, _dummy = true },
}

local function debuffs_of(id)
  return Debuffs.ids(id, S.MAX_ICONS)
end

local cached_ours, cached_idx, cached_scope_at = nil, nil, -math.huge

local function party_scope()
  local now = clock()
  if cached_ours and now - cached_scope_at < 1.0 then
    return cached_ours, cached_idx
  end
  local me = game.player()
  local ours = { [me.id] = true }
  local idx = { [me.index] = me.id }
  for _, m in ipairs(game.party()) do
    ours[m.id] = true
    if m.index then idx[m.index] = m.id end
  end
  if me.pet then ours[me.pet] = true end
  for _, e in ipairs(game.entities({ distance = 50 })) do
    if e.master and idx[e.master] then ours[e.id] = true end
  end
  cached_ours, cached_idx, cached_scope_at = ours, idx, now
  return ours, idx
end

-- Same idea as the client's fightable check: our claim, facing us, engaged and unclaimed, or combat-log memory.
local function threat_kind(e, ours, idx)
  if e.claim ~= 0 then
    if ours[e.claim] then return "ours" end
    return nil
  end
  if e.target_index and idx[e.target_index] then return "aggro" end
  if e.target_id and ours[e.target_id] then return "aggro" end
  if e.status == 1 then return "aggro" end
  return nil
end

local function gather()
  local me = game.player()
  if not me or me.name == "" then return {} end
  local ours, idx = party_scope()
  local top_id = me.main_target
  local from_log = Combat.active()
  local list = {}
  for _, e in ipairs(game.entities({ kinds = { "mob" }, distance = 50 })) do
    local alive = e.hpp > 0 and e.status ~= 2 and e.status ~= 3 and not e.hidden
    local claim = threat_kind(e, ours, idx)
    if e.id == top_id and not claim and e.claim ~= 0 and not ours[e.claim] then claim = "other" end
    local fighting = from_log[e.id]
    if alive and (fighting or claim or e.id == top_id) then
      list[#list + 1] = { id = e.id, name = e.name, hpp = e.hpp, claim = claim or "aggro",
        top = e.id == top_id, distance = e.distance, debuffs = debuffs_of(e.id) }
    end
  end
  table.sort(list, function(a, b)
    if a.top ~= b.top then return a.top end
    return a.distance < b.distance
  end)
  while #list > S.MAX_ROWS do table.remove(list) end
  return list
end

local function current_rows()
  local list = gather()
  if #list == 0 and F.layout_mode() then return DUMMY end
  return list
end

local function name_colour(r)
  if r._dummy then return S.MUTED end
  if r.claim == "ours" then return S.CLAIMED end
  if r.claim == "other" then return S.OTHER end
  return S.AGGRO
end

local function sig_of(list)
  local out = {}
  for _, r in ipairs(list) do
    out[#out + 1] = ("%d/%s/%d/%s/%s/%s"):format(r.id, r.name, r.hpp, r.claim, r.top and 1 or 0,
      table.concat(r.debuffs, ","))
  end
  return table.concat(out, "|")
end

-- One row's pieces, in panel units from the panel's top left.
local function row_pieces(r, y)
  local xr = S.FRAME_W - S.PAD - 2
  local bx = S.PAD + S.NAME_X
  local p = {
    name = { x = bx, y = y + S.NAME_DY, text = F.shorten(r.name, S.NAME_MAX), colour = name_colour(r),
      font = r.top and "bold" or nil },
    pct = { x = xr, y = y + S.NAME_DY, text = r.hpp .. "%", colour = S.INK, align = "right" },
    bar = { x = bx, y = y + S.BAR_DY, w = S.BAR_W, h = S.BAR_H, frac = math.max(0, math.min(1, r.hpp / 100)) },
    icons = {},
  }
  if r.top then p.mark = { x = S.PAD + 1, y = y + S.NAME_DY + 7 } end
  local iy = y + S.BAR_DY + S.BAR_H + S.ICON_ROW_GAP
  for i, id in ipairs(r.debuffs) do
    p.icons[i] = { x = bx + (i - 1) * (S.ICON + S.ICON_GAP), y = iy, id = id }
  end
  return p
end

local function frame_h(n)
  return math.max(1, n) * S.ROW_H + 2 * S.PAD
end

local function canvas_draw(list)
  local d = {}
  for i, r in ipairs(list) do
    local y = S.PAD + (i - 1) * S.ROW_H
    local p = row_pieces(r, y)
    if r.top then
      d[#d + 1] = { type = "rect", x = 1, y = y, w = S.FRAME_W - 2, h = S.ROW_H - 2, colour = S.MARK, round = 3 }
      if p.mark then
        local mx, my = p.mark.x, p.mark.y
        d[#d + 1] = { type = "tri", x1 = mx, y1 = my - 3, x2 = mx, y2 = my + 3, x3 = mx + 5, y3 = my, colour = S.GOLD }
      end
    end
    d[#d + 1] = { type = "text", x = p.name.x, y = p.name.y, text = p.name.text, size = 0.78, colour = p.name.colour,
      font = p.name.font, outline = S.OUTLINE }
    d[#d + 1] = { type = "text", x = p.pct.x, y = p.pct.y, text = p.pct.text, size = 0.72, colour = p.pct.colour,
      align = "right", outline = S.OUTLINE }
    d[#d + 1] = { type = "rect", x = p.bar.x, y = p.bar.y, w = p.bar.w, h = p.bar.h, colour = S.TRACK, round = 2 }
    if p.bar.frac > 0 then
      d[#d + 1] = { type = "rect", x = p.bar.x, y = p.bar.y, w = p.bar.w * p.bar.frac, h = p.bar.h,
        colour = S.FILL_HP, round = 2 }
    end
    d[#d + 1] = { type = "rect", x = p.bar.x, y = p.bar.y, w = p.bar.w, h = p.bar.h, line = 1, colour = S.EDGE, round = 2 }
    for _, ic in ipairs(p.icons) do
      local tip_title, tip_text = Debuffs.tip(r.id, ic.id)
      d[#d + 1] = { type = "icon", x = ic.x, y = ic.y, size = S.ICON, kind = "status", id = ic.id }
      d[#d + 1] = { type = "tip", x = ic.x, y = ic.y, w = S.ICON, h = S.ICON, title = tip_title, text = tip_text,
        icon = { kind = "status", id = ic.id } }
    end
  end
  return d
end

local function target_row(r)
  if not r or r._dummy or r.id == 0 then return end
  actions.target(r.id)
end

local function remember_window_place()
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

local function overlay_origin(u, n)
  if last_place then return last_place.x, last_place.y end
  local place = storage.account[PLACE]
  if place and type(place.x) == "number" then return math.floor(place.x), math.floor(place.y) end
  local rect = ui.native.rect("target")
  if rect and rect.shown then return math.floor(rect.x), math.floor(rect.y) end
  local scr = hud.screen()
  return math.floor(scr.width / 2 - S.FRAME_W * u / 2), math.floor(scr.height * 0.12)
end

local function refresh_window(list)
  if #list == 0 then
    ui.close(WIN)
    return
  end
  local h, draw = frame_h(#list), canvas_draw(list)
  if not ui.is_open(WIN) then
    ui.window(WIN, {
      edge = true, title = "Targets",
      elements = { { type = "canvas", id = CANVAS, w = S.FRAME_W, h = h, draw = draw } },
    })
    ui.open(WIN)
  else
    ui.update(WIN, CANVAS, { h = h, draw = draw })
  end
  remember_window_place()
end

local function part_ids(i)
  local base = PREFIX .. i
  local ids = { base .. "_bg", base .. "_mk", base .. "_n", base .. "_p", base .. "_bt", base .. "_bf", base .. "_bo" }
  for k = 1, S.MAX_ICONS do ids[#ids + 1] = base .. "_i" .. k end
  return ids
end

local function clear_overlay()
  touch_rect = nil
  for i = 1, overlay_n do
    for _, id in ipairs(part_ids(i)) do
      hud.off(id)
      hud.remove(id)
    end
  end
  overlay_n = 0
end

local function draw_overlay(list)
  remember_window_place()
  clear_overlay()
  overlay_n = #list
  if overlay_n == 0 then return end
  local u = hud.screen().ui_scale or 1
  local x0, y0 = overlay_origin(u, #list)
  touch_rect = { x = x0, y = y0, w = S.FRAME_W * u, h = (S.PAD + #list * S.ROW_H) * u }
  local function at(x, y) return x0 + x * u, y0 + y * u end
  for i, r in ipairs(list) do
    local base = PREFIX .. i
    local y = S.PAD + (i - 1) * S.ROW_H
    local p = row_pieces(r, y)
    local bx, by = at(0, y)
    hud.rect(base .. "_bg", { x = bx, y = by, w = S.FRAME_W * u, h = (S.ROW_H - 2) * u,
      colour = r.top and S.MARK or { 0, 0, 0, 100 }, round = 3 * u, layer = 2 })
    if p.mark then
      local mx, my = at(p.mark.x, p.mark.y)
      if hud.tri then
        hud.tri(base .. "_mk", { x = mx, y = my, x1 = 0, y1 = -3 * u, x2 = 0, y2 = 3 * u, x3 = 5 * u, y3 = 0,
          colour = S.GOLD, layer = 4 })
      else
        hud.text(base .. "_mk", { x = mx, y = my - 4 * u, text = ">", size = 0.7, font = "bold", colour = S.GOLD, layer = 4 })
      end
    end
    local nx, ny = at(p.name.x, p.name.y)
    hud.text(base .. "_n", { x = nx, y = ny, text = p.name.text, size = 0.78, colour = p.name.colour,
      font = p.name.font, outline = S.OUTLINE, layer = 4 })
    local px, py = at(p.pct.x, p.pct.y)
    hud.text(base .. "_p", { x = px, y = py, text = p.pct.text, size = 0.72, colour = S.INK, align = "right",
      outline = S.OUTLINE, layer = 4 })
    local rx, ry = at(p.bar.x, p.bar.y)
    hud.rect(base .. "_bt", { x = rx, y = ry, w = p.bar.w * u, h = p.bar.h * u, colour = S.TRACK, round = 2 * u, layer = 3 })
    hud.rect(base .. "_bf", { x = rx, y = ry, w = p.bar.w * u * p.bar.frac, h = p.bar.h * u, colour = S.FILL_HP,
      round = 2 * u, layer = 4 })
    hud.rect(base .. "_bo", { x = rx, y = ry, w = p.bar.w * u, h = p.bar.h * u, line = math.max(1, u), colour = S.EDGE,
      round = 2 * u, layer = 5 })
    for k, ic in ipairs(p.icons) do
      local ix, iy = at(ic.x, ic.y)
      local tip_title, tip_text = Debuffs.tip(r.id, ic.id)
      hud.icon(base .. "_i" .. k, { x = ix, y = iy, size = S.ICON * u, kind = "status", id = ic.id, layer = 5,
        tip = { title = tip_title, text = tip_text } })
    end
    if not r._dummy then
      local row = r
      hud.on(base .. "_bg", function(_, e)
        if e.kind == "click" and e.button == "left" then target_row(row) end
      end)
    end
  end
end

local function tick()
  if not active then return end
  local now = clock()
  if now < next_poll then
    if not F.overlay_mode() and now >= next_place_check then
      next_place_check = now + F.PLACE_SAVE_SEC
      remember_window_place()
    end
    return
  end
  next_poll = now + S.POLL
  local p = game.player()
  if not p or p.name == "" then return end
  rows = current_rows()
  local sig = sig_of(rows) .. "#" .. (dock_side or "") .. (F.overlay_mode() and "O" or "W")
  if sig == last_sig then return end
  last_sig = sig
  if F.overlay_mode() then
    ui.close(WIN)
    draw_overlay(rows)
  else
    clear_overlay()
    refresh_window(rows)
  end
end

ui.on(WIN, function(_, e)
  if not active then return end
  if e.kind == "dock" then
    dock_side = e.side
    last_sig, place_sig = nil, nil
    return
  end
  if e.id ~= CANVAS or e.kind ~= "click" or e.button ~= "left" then return end
  local i = math.floor((e.y - S.PAD) / S.ROW_H) + 1
  target_row(rows[i])
end)

local M = {}

function M.enable()
  active = true
  hide_native(true)
  last_sig, place_sig, next_poll, next_place_check = nil, nil, 0, 0
  local place = storage.account[PLACE]
  if place and type(place.x) == "number" then last_place = place end
  tick()
end

function M.disable()
  active = false
  hide_native(false)
  Combat.clear()
  Debuffs.clear()
  clear_overlay()
  ui.close(WIN)
  last_sig, last_place, place_sig = nil, nil, nil
  cached_ours, cached_idx, cached_scope_at = nil, nil, -math.huge
end

events.on("frame", tick)
events.on("target_change", function() next_poll, last_sig = 0, nil end)
events.on("action", function(a)
  if not active then return end
  Combat.on_action(a)
  Debuffs.on_action(a)
  last_sig = nil
end)
events.on("damage", function(actor, target, _)
  if not active then return end
  Combat.on_damage(actor, target)
  last_sig = nil
end)
events.on("battle_message", function(_, target, message, param1)
  if not active then return end
  Debuffs.on_battle_message(target, message, param1)
  last_sig = nil
end)
events.on("zone_change", function()
  Debuffs.clear()
  last_sig = nil
end)

function M.touch_bounds()
  if not active then return {} end
  if touch_rect then return { touch_rect } end
  local b = ui.is_open(WIN) and ui.bounds(WIN, CANVAS)
  return b and { b } or {}
end

return M