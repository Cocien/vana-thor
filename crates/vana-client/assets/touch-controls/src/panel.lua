-- One canvas per stick cluster (move stick, cam stick).
local M = {}

local function u_scale()
  return hud.screen().ui_scale
end

local function scale_pct(zone)
  local v = settings.get(zone .. "_scale")
  if v == nil then
    v = settings.get("scale")
  end
  return v or 100
end

local function radius(zone)
  local u = u_scale()
  local base = 64 * scale_pct(zone) / 100
  local r = math.floor(base * u)
  local pad = math.floor(6 * u)
  return u, r, pad
end

function M.stick_size(zone)
  local u, r, pad = radius(zone or "move")
  local side = pad + 2 * r + pad
  return u, r, side, pad
end

function M.geo_stick(zone)
  local u, r, side, pad = M.stick_size(zone)
  local cx, cy = side / 2, pad + r
  return { w = side, h = side, u = u, r = r, cx = cx, cy = cy, zone = zone }
end

function M.hit_stick(g, x, y)
  local dx, dy = x - g.cx, y - g.cy
  if dx * dx + dy * dy <= g.r * g.r then
    return { zone = "stick", mode = "stick" }
  end
  return nil
end

local function stick_cmds(st, cx, cy, r, u, tag, lite)
  local kr = math.floor(r * 0.22)
  local knob = { 220, 225, 235, 230 }
  local outline = { 150, 158, 175, 200 }
  local dim = { 18, 22, 32, 200 }
  local d = {}
  local function add(t) d[#d + 1] = t end
  local dx, dy = 0, 0
  if st.drag then dx, dy = st.kx * r, st.ky * r end
  if lite then
    add({ type = "rect", x = cx - r, y = cy - r, w = 2 * r, h = 2 * r, round = r, line = 1.5 * u, colour = outline })
  else
    add({ type = "rect", x = cx - r, y = cy - r, w = 2 * r, h = 2 * r, round = r, colour = dim, line = 1.5 })
  end
  add({ type = "rect", x = cx + dx - kr, y = cy + dy - kr, w = 2 * kr, h = 2 * kr, round = kr, colour = knob })
  add({ type = "text", x = cx, y = cy - r + math.max(5, r * 0.14), text = tag, size = math.min(0.82, r / (40 * u)),
    align = "center", colour = { 200, 205, 215 } })
  return d
end

function M.draw_move(sticks, lite)
  local g = M.geo_stick("move")
  return stick_cmds(sticks.move, g.cx, g.cy, g.r, g.u, "Move", lite)
end

function M.draw_cam(sticks, lite)
  local g = M.geo_stick("cam")
  return stick_cmds(sticks.cam, g.cx, g.cy, g.r, g.u, "Cam", lite)
end

function M.contains(r, x, y)
  return r and x >= r.x and x < r.x + r.w and y >= r.y and y < r.y + r.h
end

function M.blocked(rects, x, y)
  for _, r in ipairs(rects) do
    if M.contains(r, x, y) then return true end
  end
  return false
end

-- A field stick is anchored at the initial touch, even near a screen edge.
-- The visual circle may clip at the edge; its vector origin must never move.
function M.floating_stick(W, H, zone, x, y, scale)
  if W < 240 or H < 180 or x < 0 or y < 0 or x >= W or y >= H then return nil end
  if (x < W / 2 and zone ~= "move") or (x >= W / 2 and zone ~= "cam") then return nil end
  local side = math.floor(math.max(H * 0.20, math.min(math.min(H * 0.48, W * 0.48), H * 0.34 * (scale or 1))))
  local r = side / 2
  return { x = x - r, y = y - r, w = side, h = side, cx = x, cy = y, r = r }
end

function M.vector(g, x, y)
  local dx, dy = x - g.cx, y - g.cy
  local mag = math.sqrt(dx * dx + dy * dy)
  if mag > g.r and mag > 0 then
    dx, dy = dx * g.r / mag, dy * g.r / mag
  end
  if not g.r or g.r <= 0 then return 0, 0 end
  return dx / g.r, dy / g.r
end

return M
