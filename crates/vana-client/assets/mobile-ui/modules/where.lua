-- Location panel, three rows at a fixed width:
--   NE  Bastok Markets        F-11
--   Sun. 14:35        Clear - 3:42 PM
--   Vanadreams              87% ^  S12 R34

local W = require("modules.where.style")
local F = require("modules.frame")
local Net = require("modules.where.netstat")
local hide_compass = require("modules.native_hide").track({ "compass" }, "where_hide_native", { require_setting = true })
local hide_network = require("modules.native_hide").track({ "network" }, "where_server_status", { require_setting = true })

local WIN, CANVAS = "mui_where", "c"
local HUD_PREFIX = "mui_where_"
local HUD_PARTS = { "bg", "dir", "zone", "grid", "vana", "right", "server", "pct", "sr" }

local active
local touch_rect
local last_sig, last_place, place_sig, dock_side, next_place_check
local cached_net, next_net_sample
local NET_UI_SEC = 3

local DUMMY = {
  dir = "N",
  zone = "Preview Zone",
  grid = "F-7",
  vana = "Sun. 12:00",
  right = "Clear - 12:00",
  server = "Preview",
  net = { pct = 87, sent = 12, recv = 34, level = 3, trend = 1, up = true },
}

local function compass_dir(h)
  if not h then return "?" end
  local labels = { "E", "SE", "S", "SW", "W", "NW", "N", "NE" }
  return labels[math.floor(h / (math.pi / 4) + 0.5) % 8 + 1]
end

local function net_colour(net)
  if not net.up then return W.NET_OFF end
  if net.level >= 3 then return W.NET_GOOD end
  if net.level == 2 then return W.NET_FAIR end
  if net.level == 1 then return W.NET_POOR end
  return W.NET_OFF
end

local function trend_glyph(t)
  if t > 0 then return "^" end
  if t < 0 then return "v" end
  return "-"
end

local function net_display()
  if not settings.get("where_server_status") then return nil end
  local now = clock()
  if not cached_net or now >= next_net_sample then
    cached_net = Net.snapshot()
    next_net_sample = now + NET_UI_SEC
  end
  return cached_net
end

local function content()
  local p = game.player()
  if not p or p.name == "" then return F.layout_mode() and DUMMY or nil end
  local info = game.info()
  local zid = game.zone()
  local t = game.time()
  local wid = game.weather()
  local clock = game.clock()
  local right = (wid and res.weather(wid)) or "?"
  if clock and clock.earth and clock.earth ~= "" then right = right .. " - " .. clock.earth end
  return {
    dir = compass_dir(p.heading),
    zone = F.shorten((zid and res.zone(zid)) or "?", W.ZONE_MAX),
    grid = info.map_grid or "",
    vana = t and ("%s %02d:%02d"):format(res.day(t.weekday) or "?", t.hour, t.minute) or "",
    right = right,
    server = F.shorten(info.server or "?", W.SERVER_MAX),
    net = net_display(),
  }
end

local function sig_of(c)
  if not c then return "" end
  local n = c.net
  local net_sig = n and ("%d,%d,%d,%d,%s"):format(n.pct, n.sent, n.recv, n.trend, n.up) or ""
  return table.concat({ c.dir, c.zone, c.grid, c.vana, c.right, c.server, net_sig }, "\1")
end

local function pieces(c)
  local y1, y2 = W.PAD, W.PAD + W.ROW_H
  local y3 = W.PAD + 2 * W.ROW_H
  local xr = W.FRAME_W - W.PAD
  local out = {
    dir = { x = W.PAD, y = y1, text = c.dir, colour = W.GOLD, font = "bold" },
    zone = { x = W.ZONE_X, y = y1, text = c.zone, colour = W.INK, font = "bold" },
    grid = { x = xr, y = y1, text = c.grid, colour = W.MUTED, align = "right" },
    vana = { x = W.PAD, y = y2, text = c.vana, colour = W.INK },
    right = { x = xr, y = y2, text = c.right, colour = W.MUTED, align = "right" },
  }
  if c.net then
    local n = c.net
    local lit = net_colour(n)
    local sr_text = ("S%d R%d"):format(n.sent, n.recv)
    out.server = { x = W.PAD, y = y3, text = c.server, colour = n.up and W.INK or W.NET_OFF }
    out.sr = { x = xr, y = y3, text = sr_text, colour = W.MUTED, align = "right", size = 0.72 }
    out.pct = {
      x = xr,
      y = y3,
      text = ("%d%% %s"):format(n.pct, trend_glyph(n.trend)),
      colour = lit,
      align = "right",
      size = 0.72,
      pad = #sr_text * 4 + 6,
    }
  end
  return out
end

local function row_count(c)
  return c and c.net and 3 or 2
end

local function frame_h(c)
  return row_count(c) * W.ROW_H + 2 * W.PAD
end

local function canvas_draw(c)
  local d = {}
  local p = pieces(c)
  for _, k in ipairs({ "dir", "zone", "grid", "vana", "right", "server", "sr", "pct" }) do
    local e = p[k]
    if e then
      local x = e.x - (e.pad or 0)
      d[#d + 1] = { type = "text", x = x, y = e.y, text = e.text, size = e.size or W.SIZE, colour = e.colour,
        font = e.font, align = e.align, outline = W.OUTLINE }
    end
  end
  return d
end

local function remember_window_place()
  if not ui.is_open(WIN) then return end
  local b = ui.bounds(WIN, CANVAS)
  if not b then return end
  local ps = ("%d,%d"):format(math.floor(b.x), math.floor(b.y))
  if ps == place_sig then return end
  place_sig = ps
  last_place = { x = math.floor(b.x), y = math.floor(b.y) }
  storage.account.mui_where_place = last_place
  storage.save()
end

local function overlay_origin(u)
  if last_place then return last_place.x, last_place.y end
  local place = storage.account.mui_where_place
  if place and type(place.x) == "number" then
    return math.floor(place.x), math.floor(place.y)
  end
  local rect = ui.native.rect("where")
  if rect and rect.shown then
    return math.floor(rect.x), math.floor(rect.y)
  end
  return math.floor(12 * u), math.floor(12 * u)
end

local function refresh_window(c)
  if not c then
    ui.close(WIN)
    return
  end
  local draw = canvas_draw(c)
  local h = frame_h(c)
  if not ui.is_open(WIN) then
    ui.window(WIN, {
      edge = true, grow = "up", title = "Location",
      elements = { { type = "canvas", id = CANVAS, w = W.FRAME_W, h = h, draw = draw } },
    })
    ui.open(WIN)
  else
    ui.update(WIN, CANVAS, { draw = draw, h = h })
  end
  remember_window_place()
end

local function clear_overlay()
  touch_rect = nil
  for _, k in ipairs(HUD_PARTS) do hud.remove(HUD_PREFIX .. k) end
end

local function draw_overlay(c)
  remember_window_place()
  clear_overlay()
  if not c then return end
  local u = hud.screen().ui_scale or 1
  local x0, y0 = overlay_origin(u)
  local h = frame_h(c)
  touch_rect = { x = x0, y = y0, w = W.FRAME_W * u, h = h * u }
  hud.rect(HUD_PREFIX .. "bg", { x = x0, y = y0, w = W.FRAME_W * u, h = h * u, colour = W.BACK,
    round = 4 * u, layer = 3 })
  local p = pieces(c)
  for _, k in ipairs({ "dir", "zone", "grid", "vana", "right", "server", "sr", "pct" }) do
    local e = p[k]
    if e then
      local x = e.x - (e.pad or 0)
      hud.text(HUD_PREFIX .. k, { x = x0 + x * u, y = y0 + e.y * u, text = e.text, size = (e.size or W.SIZE) * u,
        colour = e.colour, font = e.font, align = e.align, outline = W.OUTLINE, layer = 4 })
    end
  end
end

local function tick()
  if not active then return end
  local p = game.player()
  if not p or p.name == "" then return end
  local c = content()
  local sig = sig_of(c) .. "#" .. (dock_side or "") .. (F.overlay_mode() and "O" or "W")
  if sig == last_sig then
    if not F.overlay_mode() then
      local now = clock()
      if now >= next_place_check then
        next_place_check = now + F.PLACE_SAVE_SEC
        remember_window_place()
      end
    end
    return
  end
  last_sig = sig
  if F.overlay_mode() then
    ui.close(WIN)
    draw_overlay(c)
  else
    clear_overlay()
    refresh_window(c)
  end
end

ui.on(WIN, function(_, e)
  if not active then return end
  if e.kind == "dock" then
    dock_side = e.side
    last_sig = nil
    place_sig = nil
  end
end)

local M = {}

function M.enable()
  active = true
  hide_compass(true)
  hide_network(true)
  Net.reset()
  cached_net, next_net_sample = nil, 0
  if settings.get("where_server_status") then Net.start() end
  last_sig, place_sig, next_place_check = nil, nil, 0
  local place = storage.account.mui_where_place
  if place and type(place.x) == "number" then last_place = place end
  tick()
end

function M.disable()
  active = false
  Net.stop()
  cached_net, next_net_sample = nil, nil
  hide_compass(false)
  hide_network(false)
  clear_overlay()
  ui.close(WIN)
  last_sig, last_place, place_sig = nil, nil, nil
end

events.on("frame", tick)
events.on("zone_change", function()
  Net.reset()
  cached_net, next_net_sample = nil, 0
  last_sig = nil
end)
events.on("weather_change", function() last_sig = nil end)

function M.touch_bounds()
  if not active then return {} end
  if touch_rect then return { touch_rect } end
  local b = ui.is_open(WIN) and ui.bounds(WIN, CANVAS)
  return b and { b } or {}
end

return M