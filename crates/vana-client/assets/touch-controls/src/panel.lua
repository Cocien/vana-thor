-- Edge-window canvas: layout, drawing and hit tests.
local M = {}

local LABELS = { "Accept", "Cancel", "Menu" }

local function u_scale()
  return hud.screen().ui_scale
end

local function offsets()
  local s = storage.account
  s.touch = s.touch or { move = { x = 0, y = 0 }, cam = { x = 0, y = 0 }, tray = { x = 0, y = 0 } }
  for _, k in ipairs({ "move", "cam", "tray" }) do
    s.touch[k] = s.touch[k] or { x = 0, y = 0 }
  end
  return s.touch
end

function M.nudge(which, dx, dy)
  local o = offsets()[which]
  o.x, o.y = o.x + dx, o.y + dy
  storage.save()
end

function M.reset_layout()
  storage.account.touch = nil
  storage.save()
end

function M.opts()
  local u = u_scale()
  local r = math.floor(settings.get("size") * u)
  local btn = math.max(40, math.floor(r * 0.72))
  local gap = math.floor(8 * u)
  local tray_w = 3 * btn + 2 * gap
  return u, r, btn, gap, tray_w
end

function M.geo()
  local u, r, btn, gap, tray_w = M.opts()
  local pad = math.floor(12 * u)
  local label = math.floor(16 * u)
  local off = offsets()
  local row_h = 2 * r + label
  local row_y = pad
  local h = pad + row_h + pad
  local move_x = pad + r + off.move.x
  local tray_x = pad + 2 * r + gap + off.tray.x
  local cam_x = tray_x + tray_w + gap + r + off.cam.x
  local y = row_y + r + off.move.y
  local tray_y = row_y + (row_h - btn) / 2 + off.tray.y
  local cam_y = y + off.cam.y - off.move.y
  local w = pad + 2 * r + gap + tray_w + gap + 2 * r + pad
  return {
    w = w, h = h, u = u, r = r, btn = btn, gap = gap, tray_w = tray_w, label = label, pad = pad,
    move = { cx = move_x, cy = y, tag_y = row_y + 2 * r + 4 },
    cam = { cx = cam_x, cy = cam_y, tag_y = row_y + 2 * r + 4 },
    tray = { x = tray_x, y = tray_y },
  }
end

function M.hit(g, x, y)
  local function in_circle(cx, cy, rad)
    local dx, dy = x - cx, y - cy
    return dx * dx + dy * dy <= rad * rad
  end
  if in_circle(g.move.cx, g.move.cy, g.r) then
    return { zone = "move", mode = settings.get("rearrange") and "layout" or "stick" }
  end
  if in_circle(g.cam.cx, g.cam.cy, g.r) then
    return { zone = "cam", mode = settings.get("rearrange") and "layout" or "stick" }
  end
  local tx, ty, btn, gap = g.tray.x, g.tray.y, g.btn, g.gap
  if x >= tx - 6 and x < tx + g.tray_w + 6 and y >= ty - 6 and y < ty + btn + 6 then
    if settings.get("rearrange") then
      return { zone = "tray", mode = "layout" }
    end
    for i = 1, 3 do
      local x0 = tx + (i - 1) * (btn + gap)
      if x >= x0 and x < x0 + btn and y >= ty and y < ty + btn then
        return { zone = "btn", index = i }
      end
    end
  end
  return nil
end

function M.draw(sticks, g)
  local u, r, kr = g.u, g.r, math.floor(g.r * 0.22)
  local d = {}
  local function add(t) d[#d + 1] = t end
  local dim = { 18, 22, 32, 200 }
  local knob = { 220, 225, 235, 230 }

  local function stick(zone, cx, cy, tag, def)
    local st = sticks[zone]
    local dx, dy = 0, 0
    if st.drag then
      dx, dy = st.kx * r, st.ky * r
    end
    add({ type = "rect", x = cx - r, y = cy - r, w = 2 * r, h = 2 * r, round = r, colour = dim, line = 1.5 })
    add({ type = "rect", x = cx + dx - kr, y = cy + dy - kr, w = 2 * kr, h = 2 * kr, round = kr, colour = knob })
    add({ type = "text", x = cx, y = cy + r + 4, text = tag, size = 0.75, align = "center",
      colour = { 200, 205, 215 } })
  end

  stick("move", g.move.cx, g.move.cy, "Move")
  stick("cam", g.cam.cx, g.cam.cy, "Camera")

  local tx, ty, btn, gap, tw = g.tray.x, g.tray.y, g.btn, g.gap, g.tray_w
  add({ type = "rect", x = tx - 6, y = ty - 6, w = tw + 12, h = btn + 12, round = 8, colour = { 18, 22, 32, 190 } })
  for i = 1, 3 do
    local x = tx + (i - 1) * (btn + gap)
    add({ type = "rect", x = x, y = ty, w = btn, h = btn, round = 6, colour = { 32, 38, 54, 235 } })
    add({ type = "text", x = x + btn / 2, y = ty + btn * 0.28, text = LABELS[i], size = btn / (52 * u),
      align = "center", colour = { 240, 238, 230 } })
  end
  if settings.get("rearrange") then
    add({ type = "text", x = g.w / 2, y = 4, text = "Drag parts to move them — turn off Rearrange to play.", size = 0.7,
      align = "center", colour = { 228, 196, 120 } })
  end
  return d
end

return M