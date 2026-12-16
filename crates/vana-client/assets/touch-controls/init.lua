-- Three edge windows (move, cam, buttons) plus an always-on-top Cancel button over menus. Canvas input works on Android.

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
  { id = "touch_btns", zone = "btns", title = "Keys", geo = panel.geo_btns, draw = panel.draw_btns,
    hit = panel.hit_btns },
}

local sticks = {
  move = { drag = false, finger = nil, kx = 0, ky = 0, x = 0, y = 0 },
  cam = { drag = false, finger = nil, kx = 0, ky = 0, x = 0, y = 0 },
}
local mouse_stick
local window_sig
local hidden_panels = {} -- ui.native piece -> true while we hid it
local top_rects = nil
local top_pressed = false
local top_fingers = {}
local btn_fingers = {}
local top_sig = nil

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

local TOP_LABELS = { "Accept", "Cancel", "Menu" }

local function clear_top_keys()
  if top_sig ~= nil then
    for i = 1, 3 do
      hud.remove("tc_key_bg_" .. i)
      hud.remove("tc_key_lbl_" .. i)
    end
    top_sig = nil
    top_rects = nil
    top_pressed = false
  end
end

local function sync_top_keys()
  local pos = settings.get("top_keys") or "Follow Keys"
  if not touch_active() or pos == "Off" then
    clear_top_keys()
    return
  end
  local g = panel.geo_btns()
  local b = pos == "Follow Keys" and ui.bounds("touch_btns", CANVAS) or nil
  local rects = {}
  local text_size
  if b then
    local s = b.scale or (g.w > 0 and (b.w / g.w) or 1)
    local bw = math.floor(g.btn * s + 0.5)
    text_size = (g.btn / (54 * g.u)) * s
    for i = 1, 3 do
      local bx = math.floor(b.x + (g.tray.x + (i - 1) * (g.btn + g.gap)) * s + 0.5)
      local by = math.floor(b.y + g.tray.y * s + 0.5)
      rects[i] = { x = bx, y = by, w = bw, h = bw }
    end
  else
    local win = client and client.window and client.window()
    if not win or not win.w or not win.h then return end
    local sc = panel_scale("btns") / 100
    local pad, gap = 12, math.floor(8 * sc + 0.5)
    local bw = math.floor(66 * sc + 0.5)
    local bh = math.floor(34 * sc + 0.5)
    local total_w = 3 * bw + 2 * gap
    local left = (pos == "Top Left" or pos == "Bottom Left")
    local top = (pos == "Top Left" or pos == "Top Right" or pos == "Follow Keys")
    local x0 = left and pad or (win.w - total_w - pad)
    local y0 = top and pad or (win.h - bh - pad)
    text_size = sc
    for i = 1, 3 do
      rects[i] = { x = x0 + (i - 1) * (bw + gap), y = y0, w = bw, h = bh }
    end
  end
  local lite = settings.get("lite") and "1" or "0"
  local sig = ("%d:%d:%d:%d:%d:%s"):format(rects[1].x, rects[1].y, rects[1].w, rects[1].h, rects[3].x, lite)
  top_rects = rects
  if top_sig == sig then return end
  top_sig = sig
  local bg = lite == "1" and { 20, 24, 34, 90 } or { 32, 38, 54, 235 }
  for i = 1, 3 do
    local r = rects[i]
    hud.rect("tc_key_bg_" .. i, {
      x = r.x, y = r.y, w = r.w, h = r.h,
      round = 5,
      colour = bg,
      top = true,
    })
    hud.text("tc_key_lbl_" .. i, {
      x = r.x + r.w / 2, y = r.y + r.h * 0.26,
      text = TOP_LABELS[i],
      align = "center",
      size = text_size,
      colour = { 240, 238, 230, 255 },
      shadow = true,
      top = true,
    })
  end
end

local function dead()
  return (settings.get("deadzone") or 18) / 100
end

local function refresh_all()
  for _, w in ipairs(WINS) do
    if touch_active() and ui.is_open(w.id) then
      local lite = settings.get("lite")
      local draw = w.zone == "btns" and w.draw(lite) or w.draw(sticks, lite)
      ui.update(w.id, CANVAS, { draw = draw })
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
  top_fingers = {}
  btn_fingers = {}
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

  if zone == "btns" and hit and hit.zone == "btn" and e.kind == "click" and e.button == "left" then
    local map = { keys.accept, keys.cancel, keys.menu }
    input.press(map[hit.index])
    return
  end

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
  local draw = win.zone == "btns" and win.draw(lite) or win.draw(sticks, lite)
  ui.update(win.id, CANVAS, { draw = draw })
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

local function ensure_windows()
  if not touch_active() then
    for _, w in ipairs(WINS) do
      if ui.is_open(w.id) then ui.close(w.id) end
    end
    window_sig = nil
    return
  end
  for _, w in ipairs(WINS) do
    define_window(w)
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
    if not touch_active() then return false end
    local key_map = { keys.accept, keys.cancel, keys.menu }
    if e.kind == "start" then
      if top_rects then
        for i = 1, 3 do
          local r = top_rects[i]
          if e.x >= r.x and e.x <= r.x + r.w and e.y >= r.y and e.y <= r.y + r.h then
            top_fingers[e.id] = true
            input.press(key_map[i])
            return true
          end
        end
      end
      for _, win in ipairs(WINS) do
        local g, lx, ly = canvas_local(win, e.x, e.y, true)
        if g then
          local hit = win.hit(g, lx, ly)
          if win.zone == "btns" and hit and hit.zone == "btn" then
            btn_fingers[e.id] = true
            input.press(key_map[hit.index])
            return true
          elseif (win.zone == "move" or win.zone == "cam") and hit and hit.mode == "stick"
              and not sticks[win.zone].finger then
            sticks[win.zone].finger = e.id
            sticks[win.zone].drag = true
            stick_zone(win.zone, g, lx, ly)
            refresh_all()
            return true
          end
        end
      end
      return false
    elseif e.kind == "move" then
      local win = stick_by_finger(e.id)
      if win then
        local g, lx, ly = canvas_local(win, e.x, e.y, false)
        if g then
          stick_zone(win.zone, g, lx, ly)
          refresh_all()
        end
        return true
      end
      return top_fingers[e.id] == true or btn_fingers[e.id] == true
    elseif e.kind == "end" or e.kind == "cancel" then
      local win = stick_by_finger(e.id)
      if win then
        snap_stick(win.zone)
        refresh_all()
        return true
      end
      if top_fingers[e.id] then
        top_fingers[e.id] = nil
        return true
      end
      if btn_fingers[e.id] then
        btn_fingers[e.id] = nil
        return true
      end
      return false
    end
  end)
end

input.on_mouse(function(e)
  if top_rects and touch_active() then
    if e.kind == "down" and (e.button == "left" or e.button == nil) then
      local key_map = { keys.accept, keys.cancel, keys.menu }
      for i = 1, 3 do
        local r = top_rects[i]
        if e.x >= r.x and e.x <= r.x + r.w and e.y >= r.y and e.y <= r.y + r.h then
          top_pressed = true
          input.press(key_map[i])
          return true
        end
      end
    elseif e.kind == "up" and top_pressed and (e.button == "left" or e.button == nil) then
      top_pressed = false
      return true
    end
  end
  if mouse_stick and e.kind == "up" and (e.button == "left" or e.button == nil) then
    snap_sticks()
  end
end)

events.on("frame", function()
  sync_hides()
  sync_top_keys()
  if not touch_active() then
    keys.clear_all()
    clear_sticks()
    ensure_windows()
    return
  end
  ensure_windows()
  if sticks.move.drag or sticks.cam.drag then refresh_all() end
  if not any_open() or input.typing() then
    keys.clear_all()
    return
  end
  local d = dead()
  keys.apply(keys.move, sticks.move.x, sticks.move.y, d)
  keys.apply(keys.cam, sticks.cam.x, sticks.cam.y, d)
end)

events.on("settings_changed", function()
  window_sig = nil
  sync_hides()
  sync_top_keys()
  ensure_windows()
end)

events.on("login", function()
  window_sig = nil
end)

events.on("logout", function()
  keys.clear_all()
  clear_sticks()
  clear_top_keys()
  for _, w in ipairs(WINS) do ui.close(w.id) end
  window_sig = nil
end)

events.on("unload", function()
  keys.clear_all()
  clear_hides()
  clear_top_keys()
  for _, w in ipairs(WINS) do ui.close(w.id) end
end)
