-- Damage Numbers (the floating combat text add-ons): each number the game puts up (the damage_number event) drawn over
-- whoever takes it, larger and outlined, rising and fading out; the game's own can be hidden (client option
-- damage_numbers). Off until its switch is on, and then it only works while numbers are up.
--
-- Motion is calm by rule: a number fades in and out over at least 0.2 s, rises at an easing speed, never pulses or
-- blinks, and only so many are up at once (the oldest fades out early, it never vanishes).

local FADE_IN, FADE_OUT, EARLY = 0.2, 0.45, 0.25
-- How far a number rises over its time, in UI units, and the side steps that keep a round's hits apart.
local RISE = 42
local STEPS = { 0, -14, 14, -7, 7 }
local LAYER = 6
local OUTLINE = { 0, 0, 0, 200 }
local BY_KIND = { damage = { 255, 232, 170 }, heal = { 150, 236, 150 }, miss = { 190, 190, 190 } }

-- The numbers up, oldest first: {key, n, born, life, ends, step, fade_from}; `ends` is born + life unless the cap cut
-- it short, `fade_from` the alpha it had then.
local live = {}
local serial = 0
local frame_handler

local function commas(v)
  local s = tostring(math.floor(v)):reverse():gsub("(%d%d%d)", "%1,"):reverse()
  return (s:gsub("^,", ""))
end

-- Whether a server id is us, our party (trusts included) or a pet of either; `party` false: us and our pet only.
local function ours(id, party)
  local me = game.player()
  if not me then return false end
  if id == me.id then return true end
  local members = party and game.party() or {}
  for _, m in ipairs(members) do
    if m.party == 0 and m.id == id then return true end
  end
  local e = game.entity(id)
  if not e or not e.master or e.master == 0 then return false end
  if e.master == me.index then return true end
  for _, m in ipairs(members) do
    if m.party == 0 and m.index == e.master then return true end
  end
  return false
end

local function wanted(n)
  local show = settings.get("show")
  if show == "Me and My Party" then return ours(n.actor, true) or ours(n.target, true) end
  if show == "Only Mine" then return ours(n.actor, false) or ours(n.target, false) end
  return true
end

local function clear()
  for _, x in ipairs(live) do hud.remove(x.key) end
  live = {}
  if frame_handler then
    events.off(frame_handler)
    frame_handler = nil
  end
end

-- 0..1: how far through its fade in, steady, and fade out (from where it was when cut short) a number is.
local function alpha(x, now)
  local a = math.min(1, (now - x.born) / FADE_IN)
  local left = x.ends - now
  local out = x.fade_from and EARLY or FADE_OUT
  if left < out then a = math.min(a, (x.fade_from or 1) * left / out) end
  return math.max(0, a)
end

local function draw_one(x, now, u)
  local n = x.n
  local e = game.entity(n.target)
  local height = e and e.height or 1.8
  local p = e and e.pos and draw.to_screen({ x = e.pos.x, y = e.pos.y - height, z = e.pos.z })
  local t = math.min(1, (now - x.born) / x.life)
  local y = p and p.y - (12 + RISE * (1 - (1 - t) * (1 - t))) * u
  local a = alpha(x, now)
  -- Off screen, behind the camera or near an edge (a hud place below 0 counts from the far edge): not drawn, and not
  -- again in its time, so a target at the edge cannot make it blink in and out.
  x.gone = x.gone or not p or not p.on_screen or y < 24 * u or p.x < 24 * u
  if x.gone or a <= 0 then
    hud.remove(x.key)
    return
  end
  local c = settings.get("colours") == "By Kind" and BY_KIND[n.kind] or n.colour
  local size = settings.get("size") * (n.crit and 1.25 or 1)
  local text = n.kind == "miss" and "Miss" or commas(n.value) .. (n.crit and "!" or "")
  hud.text(x.key, {
    x = p.x + x.step * u, y = y, align = "center", text = text, size = size, font = "bold",
    colour = { c[1], c[2], c[3], math.floor(255 * a) }, outline = { 0, 0, 0, math.floor(OUTLINE[4] * a) },
    outline_width = 1.5, layer = LAYER,
  })
end

local function frame()
  local now = clock()
  local u = hud.screen().ui_scale
  local keep = {}
  for _, x in ipairs(live) do
    if now < x.ends then
      draw_one(x, now, u)
      keep[#keep + 1] = x
    else
      hud.remove(x.key)
    end
  end
  live = keep
  if #live == 0 then clear() end
end

events.on("damage_number", function(n)
  if not settings.get("on") or not wanted(n) then return end
  local now = clock()
  -- Over the cap the oldest still steady fades out early; past twice the cap new ones wait their turn (dropped).
  local most = settings.get("most")
  if #live >= most * 2 then return end
  -- Steady: not fading out yet (a number in its own fade-out is left to finish it).
  local function steady(x) return not x.fade_from and x.ends - now >= FADE_OUT end
  local count = 0
  for _, x in ipairs(live) do
    if steady(x) then count = count + 1 end
  end
  for _, x in ipairs(live) do
    if count < most then break end
    if steady(x) then
      x.fade_from = alpha(x, now)
      x.ends = now + EARLY
      count = count - 1
    end
  end
  serial = serial + 1
  local hit = n.hit or 1
  local life = settings.get("time")
  live[#live + 1] = { key = "n" .. serial, n = n, born = now, life = life, ends = now + life,
    step = STEPS[(hit - 1) % #STEPS + 1] }
  frame_handler = frame_handler or events.on("frame", frame)
end)

local function apply()
  client.set_option("damage_numbers", not (settings.get("on") and settings.get("replace")))
  if not settings.get("on") then clear() end
end

apply()
events.on("settings_changed", apply)
events.on("zone_change", clear)
