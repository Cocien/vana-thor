-- Damage Numbers: nothing while off (no frame handler, the game's numbers left on); on, each number fades in, rises
-- and fades out with no jump in its alpha (no flash), the cap fades the oldest out early, the filters pick whose.

local H, frames, texts, opts, next_id = {}, {}, {}, {}, 0
local S = { on = false, replace = true, show = "Everyone", colours = "The Game's", size = 1.6, time = 1.5, most = 16 }
settings = { get = function(k) return S[k] end }
events = {
  on = function(name, f)
    next_id = next_id + 1
    if name == "frame" then frames[next_id] = f else H[name] = f end
    return next_id
  end,
  off = function(id) frames[id] = nil end,
}
local now = 100
clock = function() return now end
hud = {
  text = function(id, spec) texts[id] = spec end,
  remove = function(id) texts[id] = nil end,
  screen = function() return { ui_scale = 1, width = 1920, height = 1080 } end,
}
draw = { to_screen = function(p) return { x = 900 + p.x, y = 500 + p.y, on_screen = true } end }
client = { set_option = function(k, v) opts[k] = v end }
local me = { id = 1, index = 10, name = "Nine" }
local ents = {
  [1] = me, [2] = { id = 2, index = 11, master = 0, pos = { x = 0, y = 0, z = 0 }, height = 2 },
  [3] = { id = 3, index = 12, master = 10, pos = { x = 50, y = 0, z = 0 }, height = 1 },
  [4] = { id = 4, index = 13, master = 0, pos = { x = 100, y = 0, z = 0 }, height = 2 },
  [5] = { id = 5, index = 14, master = 0, pos = { x = 150, y = 0, z = 0 }, height = 2 },
}
game = {
  player = function() return me end,
  party = function() return { { party = 0, id = 1, index = 10 }, { party = 0, id = 5, index = 14 } } end,
  entity = function(id) return ents[id] end,
}
load(TEST.source("init.lua"), "@init.lua")()

local function count(t) local c = 0 for _ in pairs(t) do c = c + 1 end return c end
local function step(dt)
  now = now + dt
  for _, f in pairs(frames) do f(dt) end
end
local function num(actor, target, value, extra)
  local n = { kind = "damage", value = value, actor = actor, target = target, colour = { 200, 100, 50 }, crit = false,
    hit = 1, hits = 1 }
  for k, v in pairs(extra or {}) do n[k] = v end
  H.damage_number(n)
end

-- Off: the game's numbers stay, no handler runs per frame.
assert(opts.damage_numbers == true)
num(1, 2, 120)
assert(count(frames) == 0 and count(texts) == 0)

-- On: the game's hidden; a number fades in over 0.2 s, rises, fades out, and the frame handler goes with it.
S.on = true
H.settings_changed("on", true)
assert(opts.damage_numbers == false)
num(1, 2, 1234, { crit = true })
assert(count(frames) == 1)
local last_a, last_y, ups, downs, rising = 0, nil, 0, 0, nil
for _ = 1, 120 do
  step(1 / 60)
  local t = texts.n1
  local a = t and t.colour[4] / 255 or 0
  assert(math.abs(a - last_a) <= 1 / (0.2 * 60) + 1 / 255, "alpha jumped " .. last_a .. " -> " .. a)
  if a > last_a then
    if rising == false then downs = downs + 1 end
    if rising ~= true then ups = ups + 1 end
    rising = true
  elseif a < last_a then
    rising = false
  end
  if t then
    assert(t.text == "1,234!" and t.size == 1.6 * 1.25 and t.colour[1] == 200, t.text)
    assert(not last_y or t.y <= last_y, "rises only")
    last_y = t.y
  end
  last_a = a
end
-- One rise and one fall of its alpha: no blink.
assert(ups == 1 and downs == 0, ups .. " " .. downs)
assert(count(texts) == 0 and count(frames) == 0, "gone after its time")

-- The cap: past Most at Once the oldest steady number fades out early, from where it was, never jumping.
S.most = 4
for i = 1, 4 do num(1, 2, i) step(0.05) end
step(0.3)
local before = texts.n2.colour[4]
num(1, 2, 5)
step(1 / 60)
local a1 = texts.n2.colour[4]
assert(math.abs(a1 - before) <= 255 / (0.2 * 60) + 1, before .. " -> " .. a1)
step(0.3)
assert(texts.n2 == nil and texts.n3 ~= nil and texts.n6 ~= nil, "the oldest went first")
-- Never more than twice the cap up at once.
for i = 1, 20 do num(1, 2, i) end
step(1 / 60)
assert(count(texts) <= 8, count(texts))
step(3)
assert(count(texts) == 0 and count(frames) == 0)

-- A frame in the same instant as the number (alpha 0) does not lose it.
num(1, 2, 8)
step(0)
step(0.1)
assert(count(texts) == 1)
step(3)

-- A target at the screen's edge: once its number leaves the screen it stays away (no blinking in and out).
local edge = true
draw.to_screen = function(p) return { x = 900 + p.x, y = 500 + p.y, on_screen = edge } end
num(1, 2, 9)
step(0.1)
assert(count(texts) == 1)
for _ = 1, 30 do
  edge = not edge
  step(1 / 60)
  assert(count(texts) == 0, "came back")
end
edge = true
step(3)
assert(count(frames) == 0)

-- Whose numbers: Only Mine keeps ours and our pet's; Me and My Party adds members; Everyone all.
S.show = "Only Mine"
num(4, 2, 1)
num(3, 4, 2)
num(5, 4, 3)
step(1 / 60)
assert(count(texts) == 1, count(texts))
step(3)
S.show = "Me and My Party"
num(4, 2, 1)
num(3, 4, 2)
num(5, 4, 3)
step(1 / 60)
assert(count(texts) == 2, count(texts))
step(3)

-- Misses read "Miss"; By Kind colours; off again clears everything and gives the game's numbers back.
S.show, S.colours = "Everyone", "By Kind"
num(1, 2, 0, { kind = "miss" })
step(0.3)
local m
for _, t in pairs(texts) do m = t end
assert(m.text == "Miss" and m.colour[1] == 190, m.text)
S.on = false
H.settings_changed("on", false)
assert(count(texts) == 0 and count(frames) == 0 and opts.damage_numbers == true)
