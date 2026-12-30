-- Dual touch sticks (floating in field or edge-docked) with context-aware menu navigation. Canvas input works on Android.

local keys = require("src.keys")
local panel = require("src.panel")

local CANVAS = "c"
local function panel_scale(zone)
  local v = settings.get(zone .. "_scale")
  if v == nil then
    v = settings.get("scale")
  end
  return v or 100
end

local WINS = {
  { id = "touch_move", zone = "move", title = "Move", geo = function() return panel.geo_stick("move") end,
    draw = panel.draw_move, hit = panel.hit_stick },
  { id = "touch_cam", zone = "cam", title = "Cam", geo = function() return panel.geo_stick("cam") end,
    draw = panel.draw_cam, hit = panel.hit_stick },
}

local sticks = {
  move = { drag = false, finger = nil, float = nil, kx = 0, ky = 0, x = 0, y = 0 },
  cam = { drag = false, finger = nil, float = nil, kx = 0, ky = 0, x = 0, y = 0 },
}
local mouse_stick
local window_sig
local hidden_panels = {} -- ui.native piece -> true while we hid it
local last_mode = nil
local float_drawn = {}

local HIDES = {
  { setting = "hide_party", piece = "party" },
  { setting = "hide_log", piece = "log" },
  { setting = "hide_compass", piece = "compass" },
}

local function sync_hides()
  for _, h in ipairs(HIDES) do
    local want = settings.get(h.setting)
    if want and not hidden_panels[h.piece] then
      ui.native.hide(h.piece, true)
      hidden_panels[h.piece] = true
    elseif not want and hidden_panels[h.piece] then
      ui.native.hide(h.piece, false)
      hidden_panels[h.piece] = nil
    end
  end
end

local function clear_hides()
  for p in pairs(hidden_panels) do
    ui.native.hide(p, false)
  end
  hidden_panels = {}
end

local function touch_active()
  return settings.get("on") and game.player() and game.player().name ~= ""
end

local function floating_enabled()
  local v = settings.get("floating_sticks")
  return v == nil or v == true
end

local function context()
  if not touch_active() or input.typing() then return "typing" end
  local open = {}
  local any_win = false
  if ui.native and ui.native.windows then
    for _, w in ipairs(ui.native.windows() or {}) do
      open[w] = true
      if w ~= "prompt" then any_win = true end
    end
  end
  if open.prompt then return "field" end
  if open["mod window"] or open.config or open.settings or open.map
      or open.auction or open.shop or open.trade or open.post then
    return "typing"
  end
  if any_win
      or (ui.native and ui.native.menu_open and ui.native.menu_open())
      or (ui.native and ui.native.list and ui.native.list() ~= nil) then
    return "menu"
  end
  return "field"
end

local function protected_rects()
  local out = {}
  local function add(r)
    if r and r.x and r.y and r.w and r.h and r.w > 0 and r.h > 0 then
      out[#out + 1] = { x = math.floor(r.x), y = math.floor(r.y), w = math.ceil(r.w), h = math.ceil(r.h) }
    end
  end
  if ui.native and ui.native.panels then
    for _, p in ipairs(ui.native.panels() or {}) do
      if p.shown then add(p) end
    end
  end
  if ui.native and ui.native.rect then
    local chat = ui.native.rect("chat")
    if chat and chat.shown then add(chat.room or chat) end
  end
  if mods and mods.call then
    for _, spec in ipairs({ { "mobile-ui", 12 }, { "mobile-hotbar", 24 } }) do
      local ok, regions = pcall(mods.call, spec[1], "touch_regions")
      if ok and type(regions) == "table" then
        for i, r in ipairs(regions) do
          if i > spec[2] then break end
          add(r)
        end
      end
    end
  end
  return out
end

local function clear_floating()
  for id in pairs(float_drawn) do hud.remove(id) end
  float_drawn = {}
end

local function draw_floating()
  local old = float_drawn
  float_drawn = {}
  local lite = settings.get("lite")
  local line = { 167, 190, 218, 170 }
  local bg = { 22, 30, 44, 150 }
  for _, z in ipairs({ "move", "cam" }) do
    local st = sticks[z]
    local r = st.float
    if r then
      local id = "tc_float_" .. z
      float_drawn[id] = true
      hud.rect(id, {
        x = r.x, y = r.y, w = r.w, h = r.h, round = r.r,
        colour = lite and line or bg,
        line = lite and 2 or nil,
        top = true,
      })
      local kr = r.r * 0.24
      local kx = r.cx + st.x * r.r * 0.70
      local ky = r.cy + st.y * r.r * 0.70
      float_drawn[id .. "_knob"] = true
      hud.rect(id .. "_knob", {
        x = kx - kr, y = ky - kr, w = 2 * kr, h = 2 * kr, round = kr,
        colour = { 208, 221, 237, 200 },
        top = true,
      })
    end
  end
  for id in pairs(old) do
    if not float_drawn[id] then hud.remove(id) end
  end
end

local function dead()
  return (settings.get("deadzone") or 18) / 100
end

local function refresh_all()
  for _, w in ipairs(WINS) do
    if touch_active() and ui.is_open(w.id) then
      local lite = settings.get("lite")
      ui.update(w.id, CANVAS, { draw = w.draw(sticks, lite) })
    end
  end
end

local function any_open()
  for _, w in ipairs(WINS) do
    if ui.is_open(w.id) and ui.bounds(w.id, CANVAS) then return true end
  end
  return false
end

local function snap_stick(zone)
  if not zone then return end
  local st = sticks[zone]
  st.drag = false
  st.finger = nil
  st.float = nil
  st.kx, st.ky, st.x, st.y = 0, 0, 0, 0
end

local function snap_sticks()
  if mouse_stick then snap_stick(mouse_stick) end
  mouse_stick = nil
  refresh_all()
end

local function clear_sticks()
  for z in pairs(sticks) do
    snap_stick(z)
  end
  mouse_stick = nil
end

local function stick_zone(zone, g, x, y)
  local cx, cy, r = g.cx, g.cy, g.r
  local dx, dy = x - cx, y - cy
  local mag = math.sqrt(dx * dx + dy * dy)
  if mag > r and mag > 0 then
    dx, dy = dx * r / mag, dy * r / mag
  end
  local st = sticks[zone]
  st.kx, st.ky = dx / r, dy / r
  st.x, st.y = st.kx, st.ky
end

local function on_pointer(win, e, lx, ly)
  local g = win.geo()
  local hit = win.hit(g, lx, ly)
  local zone = win.zone

  if (zone == "move" or zone == "cam") and hit and hit.mode == "stick" and (e.kind == "drag_start" or e.kind == "drag") then
    if not mouse_stick and not sticks[zone].finger then
      mouse_stick = zone
      sticks[zone].drag = true
    end
    if mouse_stick == zone then
      stick_zone(zone, g, lx, ly)
      refresh_all()
    end
    return
  end

  if mouse_stick == zone and (e.kind == "drag" or e.kind == "drag_end") then
    stick_zone(zone, g, lx, ly)
    refresh_all()
    if e.kind == "drag_end" then snap_sticks() end
  end
end

local function refresh_one(win)
  if not touch_active() or not ui.is_open(win.id) then return end
  local lite = settings.get("lite")
  ui.update(win.id, CANVAS, { draw = win.draw(sticks, lite) })
end

local function window_frame(win)
  local g = win.geo()
  return ("%s:%d:%d:%d"):format(win.id, g.w, g.h, panel_scale(win.zone))
end

local function define_window(win)
  local g = win.geo()
  local lite = settings.get("lite") and "1" or "0"
  local key = window_frame(win) .. ":" .. lite
  if window_sig and window_sig[win.id] == key and ui.is_open(win.id) then return end
  window_sig = window_sig or {}
  window_sig[win.id] = key
  ui.window(win.id, {
    title = win.title,
    heading = win.title,
    edge = true,
    hud = true,
    grow = "up",
    width = g.w + 34,
    elements = { { type = "canvas", id = CANVAS, w = g.w, h = g.h } },
  })
  ui.open(win.id)
  refresh_one(win)
end

local function ensure_windows(mode)
  if not touch_active() or mode == "typing" or mode == "menu" then
    for _, w in ipairs(WINS) do
      if ui.is_open(w.id) then ui.close(w.id) end
    end
    window_sig = nil
    return
  end
  local hide_sticks = mode == "field" and floating_enabled()
  for _, w in ipairs(WINS) do
    if hide_sticks and (w.zone == "move" or w.zone == "cam") then
      if ui.is_open(w.id) then ui.close(w.id) end
      if window_sig then window_sig[w.id] = nil end
    else
      define_window(w)
    end
  end
end

for _, win in ipairs(WINS) do
  ui.on(win.id, function(_, e)
    if e.kind == "dock" then
      refresh_all()
    elseif e.id == CANVAS then
      on_pointer(win, e, e.x, e.y)
    end
  end)
end

local function canvas_local(win, x, y, inside_only)
  if not ui.is_open(win.id) then return nil end
  local b = ui.bounds(win.id, CANVAS)
  if not b then return nil end
  if inside_only and (x < b.x or x > b.x + b.w or y < b.y or y > b.y + b.h) then
    return nil
  end
  local g = win.geo()
  local s = b.scale or (g.w > 0 and (b.w / g.w) or 1)
  if s <= 0 then s = 1 end
  return g, (x - b.x) / s, (y - b.y) / s
end

local function stick_by_finger(id)
  for _, win in ipairs(WINS) do
    if (win.zone == "move" or win.zone == "cam") and sticks[win.zone].finger == id then
      return win
    end
  end
  return nil
end

if input.on_touch then
  input.on_touch(function(e)
    if (e.blocked or e.over_ui) and e.kind == "start" then return false end
    if not touch_active() then return false end
    local mode = context()
    if mode == "typing" or mode == "menu" then return false end
    if e.kind == "start" then
      for _, win in ipairs(WINS) do
        local g, lx, ly = canvas_local(win, e.x, e.y, true)
        if g then
          local hit = win.hit(g, lx, ly)
          if hit and hit.mode == "stick" and not sticks[win.zone].finger then
            sticks[win.zone].finger = e.id
            sticks[win.zone].drag = true
            stick_zone(win.zone, g, lx, ly)
            refresh_all()
            return true
          end
        end
      end
      if mode == "field" and floating_enabled() and not panel.blocked(protected_rects(), e.x, e.y) then
        local scr = hud.screen()
        local w, h = scr.width or 0, scr.height or 0
        if (w <= 0 or h <= 0) and client and client.window then
          local cw = client.window()
          if cw then w, h = cw.w or 0, cw.h or 0 end
        end
        local zone = e.x < w / 2 and "move" or "cam"
        local st = sticks[zone]
        if not st.finger then
          local r = panel.floating_stick(w, h, zone, e.x, e.y, panel_scale(zone) / 100)
          if r then
            st.finger = e.id
            st.drag = true
            st.float = r
            st.kx, st.ky, st.x, st.y = 0, 0, 0, 0
            draw_floating()
            return true
          end
        end
      end
      return false
    elseif e.kind == "move" then
      local win = stick_by_finger(e.id)
      if win then
        local st = sticks[win.zone]
        if st.float then
          st.x, st.y = panel.vector(st.float, e.x, e.y)
          st.kx, st.ky = st.x, st.y
          draw_floating()
        else
          local g, lx, ly = canvas_local(win, e.x, e.y, false)
          if g then
            stick_zone(win.zone, g, lx, ly)
            refresh_all()
          end
        end
        return true
      end
      return false
    elseif e.kind == "end" or e.kind == "cancel" then
      local win = stick_by_finger(e.id)
      if win then
        local was_float = sticks[win.zone].float ~= nil
        snap_stick(win.zone)
        if was_float then draw_floating() else refresh_all() end
        return true
      end
      return false
    end
  end)
end

input.on_mouse(function(e)
  if mouse_stick and e.kind == "up" and (e.button == "left" or e.button == nil) then
    snap_sticks()
  end
end)

events.on("frame", function(dt)
  sync_hides()
  local mode = context()
  if mode ~= last_mode then
    keys.clear_all()
    clear_sticks()
    clear_floating()
    last_mode = mode
  end
  if mode == "typing" or mode == "menu" then
    ensure_windows(mode)
    return
  end
  ensure_windows(mode)
  if sticks.move.drag or sticks.cam.drag then
    refresh_all()
    if sticks.move.float or sticks.cam.float then draw_floating() end
  end
  if not any_open() and not (mode == "field" and floating_enabled()) then
    keys.clear_all()
    return
  end
  local d = dead()
  if mode == "menu" then
    keys.clear_move()
    keys.navigate(sticks.cam.x, sticks.cam.y, d, dt)
  else
    keys.reset_nav()
    keys.apply(keys.move, sticks.move.x, sticks.move.y, d)
    keys.apply(keys.cam, sticks.cam.x, sticks.cam.y, d)
  end
end)

events.on("settings_changed", function()
  window_sig = nil
  clear_sticks()
  clear_floating()
  sync_hides()
  ensure_windows(context())
end)

events.on("login", function()
  window_sig = nil
  last_mode = nil
end)

events.on("logout", function()
  keys.clear_all()
  clear_sticks()
  clear_floating()
  for _, w in ipairs(WINS) do ui.close(w.id) end
  window_sig = nil
  last_mode = nil
end)

events.on("unload", function()
  keys.clear_all()
  clear_hides()
  clear_floating()
  for _, w in ipairs(WINS) do ui.close(w.id) end
end)
