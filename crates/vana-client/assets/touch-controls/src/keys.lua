-- Hat keys the joysticks hold (movement: numpad hat; camera: arrow hat).
local M = {
  move = { up = "numpad8", down = "numpad2", left = "numpad4", right = "numpad6" },
  cam = { up = "up", down = "down", left = "left", right = "right" },
}

local all_move = {}
local all_cam = {}
for _, k in pairs(M.move) do all_move[#all_move + 1] = k end
for _, k in pairs(M.cam) do all_cam[#all_cam + 1] = k end

function M.clear_move()
  for _, k in ipairs(all_move) do input.send(k, false) end
end

function M.clear_cam()
  for _, k in ipairs(all_cam) do input.send(k, false) end
end

local nav_dir, nav_time = nil, 0

function M.reset_nav()
  nav_dir, nav_time = nil, 0
end

function M.clear_all()
  M.clear_move()
  M.clear_cam()
  M.reset_nav()
end

-- Explicit menu repeat, cardinal direction only. Never drive the camera in menu mode.
function M.navigate(x, y, dead, dt)
  M.clear_cam()
  local dir
  if x * x + y * y > dead * dead then
    if math.abs(x) > math.abs(y) then
      dir = x > 0 and "right" or "left"
    else
      dir = y > 0 and "down" or "up"
    end
  end
  if not dir then
    M.reset_nav()
    return
  end
  if dir ~= nav_dir then
    input.press(M.cam[dir])
    nav_dir, nav_time = dir, 0.32
  else
    nav_time = nav_time - math.min(dt or 0, 0.10)
    if nav_time <= 0 then
      input.press(M.cam[dir])
      nav_time = 0.12
    end
  end
end

local function active(hat, x, y, dead)
  local mag = math.sqrt(x * x + y * y)
  if mag <= dead then
    return { up = false, down = false, left = false, right = false }
  end
  local nx, ny = x / mag, y / mag
  local t = 0.38
  return {
    up = ny < -t,
    down = ny > t,
    left = nx < -t,
    right = nx > t,
  }
end

-- Joystick deflection (x right, y down) in -1..1; dead is 0..1 fraction of radius past which a direction fires.
function M.active(hat, x, y, dead)
  return active(hat, x, y, dead)
end

function M.apply(hat, x, y, dead)
  local on = active(hat, x, y, dead)
  input.send(hat.up, on.up)
  input.send(hat.down, on.down)
  input.send(hat.left, on.left)
  input.send(hat.right, on.right)
end

return M
