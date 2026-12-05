-- Damage Numbers (the floating combat text add-ons): each number the game puts up (the damage_number event) drawn over
-- whoever takes it, larger and outlined, rising and fading out; the game's own can be hidden (client option
-- damage_numbers). Off until its switch is on, and then it only works while numbers are up.
--
-- Motion is calm by rule: every number fades in and out (never faster than over 0.2 s), rises at an easing speed and
-- never pulses or blinks. A number whose place leaves the screen fades out where it last stood, and over the cap the
-- oldest fades out early; nothing is taken off the screen at once while it is visible.

local FADE_IN, FADE_OUT, EARLY = 0.2, 0.45, 0.25
-- How far a number rises over its time, in UI units, and the side steps that keep numbers on one target apart.
local RISE = 42
local STEPS = { 0, -14, 14, -7, 7 }
local LAYER = 6
local OUTLINE_A = 200
local BY_KIND = { damage = { 255, 232, 170 }, heal = { 150, 236, 150 }, miss = { 190, 190, 190 } }

-- The numbers up, oldest first: {key, n, text, size, colour, step, born, life, ends, fade_from, height, gone, lx, ly}.
-- `ends` is born + life unless cut short (the cap, the place lost, the switch off); `fade_from` the alpha it had then.
-- `gone`: its place left the screen; it stays where it was last drawn (lx, ly) while it fades.
local live = {}
local serial = 0
local frame_handler

-- A number setting as a number in its range (a value set by hand may be anything).
local function num_setting(key, lo, hi, default)
  local v = tonumber(settings.get(key)) or default
  return math.max(lo, math.min(hi, v))
end

local function commas(v)
  local s = tostring(math.floor(v)):reverse():gsub("(%d%d%d)", "%1,"):reverse()
  return (s:gsub("^,", ""))
end

-- Whether a server id is us or our pet; with `party`, also a party member (trusts included) or a member's pet.
local function ours(id, party)
  local me = game.player()
  if not me then return false end
  if id == me.id or (me.pet and id == me.pet) then return true end
  if not party then return false end
  local members = game.party() or {}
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

local function stop()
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

-- Starts a number's early fade-out from its alpha now (no change when it is already ending sooner).
local function cut(x, now)
  if x.fade_from or x.ends - now < EARLY then return end
  x.fade_from = alpha(x, now)
  x.ends = now + EARLY
end

-- Where the number stands this frame, or nil when its place is off the screen (or the target is gone).
local function place(x, now, u)
  local e = game.entity(x.n.target)
  if not (e and e.pos) then return nil end
  -- The first height seen is kept, so a model loading under the number does not move it.
  x.height = x.height or e.height or 1.8
  local p = draw.to_screen({ x = e.pos.x, y = e.pos.y - x.height, z = e.pos.z })
  if not (p and p.on_screen) then return nil end
  local t = math.min(1, (now - x.born) / x.life)
  local px, py = p.x + x.step * u, p.y - (12 + RISE * (1 - (1 - t) * (1 - t))) * u
  -- Near the left or top edge: a hud place below 0 would count from the far edge.
  if px < 24 * u or py < 24 * u then return nil end
  return px, py
end

local function draw_one(x, now, u)
  local px, py
  if not x.gone then
    px, py = place(x, now, u)
    if px then
      x.lx, x.ly = px, py
    else
      -- Lost: it fades out where it was last drawn and is not placed again (a target at the edge cannot make it
      -- blink); never drawn, nothing to fade.
      x.gone = true
      if not x.lx then x.ends = now end
      cut(x, now)
    end
  end
  local a = alpha(x, now)
  if not x.lx or a <= 0 then
    hud.remove(x.key)
    return
  end
  local c = x.colour
  hud.text(x.key, {
    x = x.lx, y = x.ly, align = "center", text = x.text, size = x.size, font = "bold",
    colour = { c[1], c[2], c[3], math.floor(255 * a) }, outline = { 0, 0, 0, math.floor(OUTLINE_A * a) },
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
    end
    if now < x.ends then
      keep[#keep + 1] = x
    else
      hud.remove(x.key)
    end
  end
  live = keep
  if #live == 0 then stop() end
end

events.on("damage_number", function(n)
  if not settings.get("on") or not wanted(n) then return end
  local now = clock()
  local most = math.floor(num_setting("most", 4, 40, 16))
  -- Steady: not fading out yet. Over the cap the oldest steady ones fade out early; one cut before it was ever seen
  -- just goes.
  local steady = {}
  for _, x in ipairs(live) do
    if not x.fade_from and x.ends - now >= FADE_OUT then steady[#steady + 1] = x end
  end
  for i = 1, #steady - most + 1 do
    local x = steady[i]
    cut(x, now)
    if x.fade_from == 0 then x.ends = now end
  end
  -- With the fading ones, never more than twice the cap: past that a new number is not shown.
  local up = 0
  for _, x in ipairs(live) do
    if x.ends > now then up = up + 1 end
  end
  if up >= most * 2 then return end
  serial = serial + 1
  local life = num_setting("time", 1, 3, 1.5)
  local colour = settings.get("colours") == "By Kind" and BY_KIND[n.kind] or n.colour or BY_KIND.damage
  local crit = n.crit and n.kind ~= "miss"
  local text = n.kind == "miss" and "Miss" or commas(n.value or 0) .. (crit and "!" or "")
  -- Apart from the other numbers on the target: a round's hits, and an additional effect beside its hit.
  local slot = (n.hit or 1) - 1 + (n.which or 0) * 2
  live[#live + 1] = {
    key = "n" .. serial, n = n, text = text, colour = colour, step = STEPS[slot % #STEPS + 1],
    size = num_setting("size", 1, 3, 1.6) * (crit and 1.25 or 1), born = now, life = life, ends = now + life,
  }
  frame_handler = frame_handler or events.on("frame", frame)
end)

local function apply()
  local on = settings.get("on")
  client.set_option("damage_numbers", not (on and settings.get("replace")))
  -- Switched off: the numbers up fade out; the frame handler goes with the last.
  if not on then
    local now = clock()
    for _, x in ipairs(live) do cut(x, now) end
  end
end

apply()
events.on("settings_changed", apply)
events.on("zone_change", stop)
