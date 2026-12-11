-- Virtual joysticks and action buttons in an edge window (dragged along the screen edge; fold the heading to shrink).

local keys = require("src.keys")
local panel = require("src.panel")

local WIN, CANVAS = "touch", "c"
local sticks = {
  move = { drag = false, kx = 0, ky = 0, x = 0, y = 0 },
  cam = { drag = false, kx = 0, ky = 0, x = 0, y = 0 },
}
local layout_drag
local window_key

local function dead()
  return (settings.get("deadzone") or 18) / 100
end

local function playing()
  return settings.get("on") and game.player() and game.player().name ~= ""
end

local function unfolded()
  return ui.is_open(WIN) and ui.bounds(WIN, CANVAS) ~= nil
end

local function clear_sticks()
  for _, s in pairs(sticks) do
    s.drag, s.kx, s.ky, s.x, s.y = false, 0, 0, 0, 0
  end
  layout_drag = nil
end

local function redraw()
  if not playing() or not ui.is_open(WIN) then return end
  local g = panel.geo()
  ui.update(WIN, CANVAS, { draw = panel.draw(sticks, g) })
end

local function ensure_window()
  if not playing() then
    if ui.is_open(WIN) then ui.close(WIN) end
    window_key = nil
    return
  end
  local g = panel.geo()
  local key = ("%d:%d:%d:%s"):format(g.w, g.h, settings.get("size"), settings.get("rearrange") and "1" or "0")
  if key ~= window_key or not ui.is_open(WIN) then
    window_key = key
    ui.window(WIN, {
      title = "Touch",
      heading = "Movement · Camera · Menu",
      help = "Drag the window along a screen edge. Click the heading to fold it to a tab. Use Rearrange to drag the sticks and buttons within the panel.",
      edge = true,
      grow = "up",
      width = g.w + 34,
      elements = { { type = "canvas", id = CANVAS, w = g.w, h = g.h } },
    })
    ui.open(WIN)
    local opa = settings.get("opacity")
    if opa then ui.opacity(WIN, opa) end
    redraw()
  end
end

local function stick_zone(zone, g, x, y)
  local c = g[zone]
  local dx, dy = x - c.cx, y - c.cy
  local mag = math.sqrt(dx * dx + dy * dy)
  local r = g.r
  if mag > r and mag > 0 then
    dx, dy = dx * r / mag, dy * r / mag
  end
  local st = sticks[zone]
  st.kx, st.ky = dx / r, dy / r
  st.x, st.y = st.kx, st.ky
end

local function on_canvas(e)
  if e.id ~= CANVAS then return end
  local g = panel.geo()
  local hit = panel.hit(g, e.x, e.y)

  if layout_drag and (e.kind == "drag" or e.kind == "drag_end") then
    panel.nudge(layout_drag, e.dx, e.dy)
    ensure_window()
    if e.kind == "drag_end" then layout_drag = nil end
    return
  end

  if hit and hit.mode == "layout" then
    if e.kind == "drag_start" then
      layout_drag = hit.zone
    end
    return
  end

  if hit and hit.zone == "btn" and e.kind == "click" and e.button == "left" then
    local map = { keys.accept, keys.cancel, keys.menu }
    input.press(map[hit.index])
    return
  end

  if hit and hit.mode == "stick" then
    local zone = hit.zone
    local st = sticks[zone]
    if e.kind == "drag_start" then
      st.drag = true
      stick_zone(zone, g, e.x, e.y)
      redraw()
    elseif st.drag and (e.kind == "drag" or e.kind == "drag_end") then
      stick_zone(zone, g, e.x, e.y)
      redraw()
      if e.kind == "drag_end" then
        st.drag = false
        st.kx, st.ky, st.x, st.y = 0, 0, 0, 0
        redraw()
      end
    end
  end
end

ui.on(WIN, function(_, e)
  if e.kind == "dock" then
    redraw()
  else
    on_canvas(e)
  end
end)

events.on("frame", function()
  if not playing() then
    keys.clear_all()
    clear_sticks()
    ensure_window()
    return
  end
  ensure_window()
  if not unfolded() or input.typing() then
    keys.clear_all()
    return
  end
  local d = dead()
  keys.apply(keys.move, sticks.move.x, sticks.move.y, d)
  keys.apply(keys.cam, sticks.cam.x, sticks.cam.y, d)
end)

events.on("settings_changed", function()
  window_key = nil
  ensure_window()
end)

events.on("login", function()
  window_key = nil
end)

events.on("logout", function()
  keys.clear_all()
  clear_sticks()
  ui.close(WIN)
  window_key = nil
end)

events.on("unload", function()
  keys.clear_all()
  ui.close(WIN)
end)

commands.register("touchlayout", function(arg)
  if arg == "reset" then
    panel.reset_layout()
    window_key = nil
    ensure_window()
    chat.add("Touch Controls: layout reset.")
  else
    chat.add("Touch Controls: //touchlayout reset — puts the sticks and buttons back in the default row.")
  end
end)