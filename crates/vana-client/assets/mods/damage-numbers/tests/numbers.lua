-- Damage Numbers: nothing while off (no frame handler, the game's numbers left on). On, every number's alpha rises once
-- and falls once, never by more than a 0.2 s fade's step a frame (at 60 fps), whatever ends it: its time, the cap, its
-- place leaving the screen, its target going, the switch going off. The cap holds, the filters pick whose.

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
local visible = true
draw = { to_screen = function(p) return { x = 900 + p.x, y = 500 + p.y, on_screen = visible } end }
client = { set_option = function(k, v) opts[k] = v end }
local me = { id = 1, index = 10, name = "Nine", pet = 3 }
local ents = {
  [1] = me, [2] = { id = 2, index = 11, master = 0, pos = { x = 0, y = 0, z = 0 }, height = 2 },
  [3] = { id = 3, index = 12, master = 10, pos = { x = 50, y = 0, z = 0 }, height = 1 },
  [4] = { id = 4, index = 13, master = 0, pos = { x = 100, y = 0, z = 0 }, height = 2 },
  [5] = { id = 5, index = 14, master = 0, pos = { x = 150, y = 0, z = 0 }, height = 2 },
  [6] = { id = 6, index = 15, master = 10, trust = true, pos = { x = 200, y = 0, z = 0 }, height = 2 },
}
game = {
  player = function() return me end,
  party = function()
    return { { party = 0, id = 1, index = 10 }, { party = 0, id = 5, index = 14 }, { party = 0, id = 6, index = 15 } }
  end,
  entity = function(id) return ents[id] end,
}
load(TEST.source("init.lua"), "@init.lua")()

local function count(t) local c = 0 for _ in pairs(t) do c = c + 1 end return c end
local function num(actor, target, value, extra)
  local n = { kind = "damage", value = value, actor = actor, target = target, colour = { 200, 100, 50 }, crit = false,
    hit = 1, hits = 1, which = 0 }
  for k, v in pairs(extra or {}) do n[k] = v end
  H.damage_number(n)
end

-- Every frame checks each number's alpha against its last: steps of at most a 0.2 s fade's (one byte of rounding),
-- and one rise then one fall (a number that came back would rise twice).
local STEP = 255 / (0.2 * 60) + 1
local seen = {}
local function step(dt)
  now = now + dt
  for _, f in pairs(frames) do f(dt) end
  for key in pairs(texts) do
    seen[key] = seen[key] or { a = 0 }
  end
  for key, s in pairs(seen) do
    local a = texts[key] and texts[key].colour[4] or 0
    assert(math.abs(a - s.a) <= STEP, key .. " alpha jumped " .. s.a .. " -> " .. a)
    if a > s.a and s.falling then error(key .. " rose again: a blink") end
    if a < s.a then s.falling = true end
    s.a = a
  end
end
local function frames_for(seconds) for _ = 1, math.floor(seconds * 60 + 0.5) do step(1 / 60) end end
local function newest()
  local best
  for key in pairs(texts) do
    local k = tonumber(key:sub(2))
    if not best or k > best then best = k end
  end
  return best and "n" .. best
end
local function all_gone() return count(texts) == 0 and count(frames) == 0 end

-- Off: the game's numbers stay, no handler runs per frame.
assert(opts.damage_numbers == true)
num(1, 2, 120)
assert(count(frames) == 0 and count(texts) == 0)

-- On: the game's hidden; a number fades in, rises, fades out, and the frame handler goes with it.
S.on = true
H.settings_changed("on", true)
assert(opts.damage_numbers == false)
num(1, 2, 1234, { crit = true })
assert(count(frames) == 1)
local last_y
for _ = 1, 120 do
  step(1 / 60)
  local t = texts.n1
  if t then
    assert(t.text == "1,234!" and t.size == 1.6 * 1.25 and t.colour[1] == 200, t.text)
    assert(not last_y or t.y <= last_y, "rises only")
    last_y = t.y
  end
end
assert(seen.n1.falling and all_gone(), "gone after its time")

-- The cap: past Most at Once the oldest steady number fades out early, from where it was.
S.most = 4
for i = 1, 4 do num(1, 2, i) frames_for(0.05) end
frames_for(0.3)
num(1, 2, 5)
frames_for(0.3)
assert(texts.n2 == nil and texts.n3 ~= nil and texts.n6 ~= nil, "the oldest went first")
-- A burst: never more than twice the cap up, the steady ones within it, and numbers cut unseen take no place.
for i = 1, 20 do num(1, 2, i) end
step(1 / 60)
-- The four before it fade out; of the burst only the last four stay.
assert(count(texts) == 8 and texts.n26 and texts.n23 and not texts.n22, count(texts))
frames_for(0.3)
num(1, 2, 99)
step(1 / 60)
local found = false
for _, t in pairs(texts) do found = found or t.text == "99" end
assert(found, "a number after the burst shows")
frames_for(3)
assert(all_gone())

-- A target at the screen's edge: the number fades out where it was and does not come back.
S.most = 16
num(1, 2, 9)
frames_for(0.5)
local key = newest()
local at = key and { texts[key].x, texts[key].y }
assert(at, "drawn")
for _ = 1, 30 do
  visible = not visible
  step(1 / 60)
  local t = texts[key]
  assert(not t or (t.x == at[1] and t.y < at[2] + 1), "stays where it was")
end
visible = true
assert(texts[key] == nil, "faded within 0.25 s")
frames_for(3)
assert(all_gone())

-- Its target goes: it fades where it was.
num(1, 4, 7)
frames_for(0.5)
ents[4] = nil
step(1 / 60)
assert(count(texts) == 1)
frames_for(0.3)
assert(all_gone())
ents[4] = { id = 4, index = 13, master = 0, pos = { x = 100, y = 0, z = 0 }, height = 2 }

-- Whose numbers: Only Mine keeps ours and our pet's (not a trust's); Me and My Party adds members and trusts.
S.show = "Only Mine"
num(4, 2, 1)
num(3, 4, 2)
num(5, 4, 3)
num(6, 4, 4)
step(1 / 60)
frames_for(0.1)
assert(count(texts) == 1, count(texts))
frames_for(3)
S.show = "Me and My Party"
num(4, 2, 1)
num(3, 4, 2)
num(5, 4, 3)
num(6, 4, 4)
frames_for(0.1)
assert(count(texts) == 3, count(texts))
frames_for(3)

-- A zone change takes them all at once (the screen is dark then).
num(1, 2, 3)
frames_for(0.1)
H.zone_change(2, 1)
assert(all_gone())
seen = {}

-- Misses read "Miss"; By Kind colours; switched off, the numbers fade out and the game's come back.
S.show, S.colours = "Everyone", "By Kind"
num(1, 2, 0, { kind = "miss" })
frames_for(0.3)
local m
for _, t in pairs(texts) do m = t end
assert(m.text == "Miss" and m.colour[1] == 190, m.text)
S.on = false
H.settings_changed("on", false)
assert(opts.damage_numbers == true and count(texts) == 1)
frames_for(0.3)
assert(all_gone())
num(1, 2, 5)
assert(count(frames) == 0)

-- Settings set by hand to anything: their defaults, in range.
S.on, S.most, S.size, S.time = true, "lots", 99, false
H.settings_changed("on", true)
num(1, 2, 5)
step(1 / 60)
assert(texts[newest()].size == 3)
frames_for(1.5)
assert(all_gone())
