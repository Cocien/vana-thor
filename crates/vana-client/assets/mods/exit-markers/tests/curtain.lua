-- Exit Markers: Outline draws the footprint and posts only; Curtain draws a still sheet along the box's long middle,
-- set on the floor once per zone line (it stays put as we move), clear at the ground line, the top and both ends.

E, tick, lines, quads, floors = {}, nil, {}, {}, 0
S = { on = true, style = "Outline", height = 3, range = 60 }
settings = { get = function(k) return S[k] end }
events = { on = function(n, f) E[n] = f end }
timer = { every = function(_, f) tick = f end }
draw = {
  line = function(id, s) lines[id] = s end,
  quad = function(id, s) quads[id] = s end,
  remove = function(id) lines[id], quads[id] = nil, nil end,
}
local me = { x = 0, y = -5, z = 0 }
game = {
  player = function() return { pos = me } end,
  -- One box 12 long (x) by 2 deep (z), its floor at y 0 (y down: it reaches 4 up from 2 below).
  zone_lines = function()
    return { {
      name = "zaaazbbb", centre = { x = 10, y = -1, z = 0 }, size = { x = 12, y = 6, z = 2 }, yaw = 0,
      corners = { { x = 4, y = 2, z = -1 }, { x = 16, y = 2, z = -1 }, { x = 16, y = 2, z = 1 }, { x = 4, y = 2, z = 1 } },
    } }
  end,
  floor = function(x, z, y) floors = floors + 1; return 0.25 * x / 16 end,
}
load(TEST.source("init.lua"), "@init.lua")()

local function count(t) local n = 0; for _ in pairs(t) do n = n + 1 end; return n end

tick()
assert(count(lines) == 8 and count(quads) == 0, "Outline drew more than the outline")

S.style = "Curtain"
E.settings_changed()
assert(count(lines) == 0, "Curtain left the outline")
assert(count(quads) > 0, "Curtain drew nothing")
local sampled = floors
assert(sampled > 0, "Curtain never asked for the floor")
local top, peak = math.huge, 0
for _, q in pairs(quads) do
  for k, p in ipairs(q.corners) do
    -- Along the middle (z 0), within the box's length.
    assert(p.z == 0 and p.x >= 4 - 1e-6 and p.x <= 16 + 1e-6, "a curtain corner off the box's middle")
    local a = q.colours[k][4]
    peak = math.max(peak, a)
    top = math.min(top, p.y)
    -- Clear at both ends and at the top (3 up from a floor near 0) and under the floor.
    if math.abs(p.x - 4) < 1e-6 or math.abs(p.x - 16) < 1e-6 then assert(a == 0, "an end not clear") end
    if p.y < -2.9 then assert(a == 0, "the top not clear") end
    if p.y > 0.25 + 0.1 then assert(a == 0, "under the floor not clear") end
  end
end
assert(peak > 0 and peak <= 110, "peak alpha " .. peak)
assert(top < -2.5, "the curtain is not 3 tall")

-- We move up and down within the box: the curtain stays where it was (no floor asked again).
local before = {}
for id, q in pairs(quads) do before[id] = q.corners[1].y end
me.y = -2
tick()
assert(floors == sampled, "the floor was asked again as we moved")
for id, q in pairs(quads) do assert(before[id] == q.corners[1].y, "the curtain moved as we moved") end

-- A new zone asks again; out of range or off draws nothing.
E.zone_change()
assert(floors == 2 * sampled, "a new zone kept the old floors")
S.on = false
tick()
assert(count(quads) == 0 and count(lines) == 0, "off still draws")
