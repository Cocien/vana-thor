-- Photo Mode (the photo mode add-ons): //photo turns the client's free camera on and off (render.set_photo). Its
-- window keeps this zone's shots (in the account's storage, by zone) and plays them back (render.photo_play).

local WIN = "photo"
local FOCAL_MIN, FOCAL_MAX, ZOOM_STEPS = 100, 1600, 41
local ROLL_STEPS, ROLL_STEP = 19, 5
local SPEEDS = { 0.25, 0.5, 1, 2, 4 }
local SPEED_NAMES = { "1/4", "1/2", "1", "2", "4" }
local SECS = { 1, 2, 3, 4, 6, 8, 10, 15, 20, 30 }
local SECS_DEFAULT = 4
local FOCUS_MIN, FOCUS_MAX, FOCUS_STEPS = 0.5, 50, 31
local FRAME_STEPS, FRAME_SECS = 49, 4
-- The zone weathers (their numbers) photo mode may draw. Thunder and thunderstorms are left out: their lightning
-- flashes the whole screen.
local WEATHERS = {
  { 0, "Clear" }, { 1, "Sunshine" }, { 2, "Clouds" }, { 3, "Fog" }, { 4, "Hot Spells" }, { 5, "Heat Wave" },
  { 6, "Rain" }, { 7, "Squall" }, { 8, "Dust Storm" }, { 9, "Sand Storm" }, { 10, "Wind" }, { 11, "Gales" },
  { 12, "Snow" }, { 13, "Blizzards" }, { 16, "Auroras" }, { 17, "Stellar Glare" }, { 18, "Gloom" }, { 19, "Darkness" },
}

local sel, zone, ticker, starting, hid = 1, nil, nil, false, false
local RANGE = 50
-- Sliders moved since the last tick: their new values reach render.photo() only after the mod phase.
local moved = {}

local function say(t) chat.add("Photo Mode: " .. t) end

-- This zone's shots as saved: {x, y, z, yaw, pitch, roll, focal, secs} each.
local function shots()
  local s = storage.account
  s.shots = s.shots or {}
  local k = tostring(zone or game.zone() or 0)
  s.shots[k] = s.shots[k] or {}
  return s.shots[k]
end

local function save()
  render.set_photo_shots(shots())
  storage.save()
end

local function zoom_at(focal)
  local k = (math.log(focal) - math.log(FOCAL_MIN)) / (math.log(FOCAL_MAX) - math.log(FOCAL_MIN))
  return math.max(1, math.min(ZOOM_STEPS, math.floor(k * (ZOOM_STEPS - 1) + 1.5)))
end

local function zoom_focal(at)
  return math.exp(math.log(FOCAL_MIN) + (at - 1) / (ZOOM_STEPS - 1) * (math.log(FOCAL_MAX) - math.log(FOCAL_MIN)))
end

-- A value on a log slider of `steps` between lo and hi, and back.
local function log_at(v, lo, hi, steps)
  local k = (math.log(v) - math.log(lo)) / (math.log(hi) - math.log(lo))
  return math.max(1, math.min(steps, math.floor(k * (steps - 1) + 1.5)))
end

local function log_value(at, lo, hi, steps)
  return math.exp(math.log(lo) + (at - 1) / (steps - 1) * (math.log(hi) - math.log(lo)))
end

local function weather_names()
  local out = { "Server's" }
  for i, w in ipairs(WEATHERS) do out[i + 1] = w[2] end
  return out
end

-- The dropdown's row for weather n: 1 for the server's, nil for one it does not list (thunder, set elsewhere).
local function weather_at(n)
  if n == nil then return 1 end
  for i, w in ipairs(WEATHERS) do
    if w[1] == n then return i + 1 end
  end
end

-- The depth of field slider: 1 the setting's, 2 off, then 10..100 %.
local function dof_of(at)
  if at == 1 then return false end
  return (at - 2) * 10
end

local function dof_name(d)
  if not d then return "Setting's" end
  return d == 0 and "Off" or ("%d%%"):format(d)
end

local function secs_at(secs)
  local best = 1
  for i, v in ipairs(SECS) do
    if math.abs(v - secs) < math.abs(SECS[best] - secs) then best = i end
  end
  return best
end

local function rows()
  local out = {}
  for i, s in ipairs(shots()) do
    out[i] = { ("Shot %d"):format(i), ("%g s"):format(s.secs or SECS_DEFAULT) }
  end
  return out
end

local function status(p)
  local n = #shots()
  if p and p.playing then
    return ("Playing: %.1f of %.1f s%s"):format(p.at, p.length, p.looped and " (looped)" or "")
  end
  return n == 0 and "No shots in this zone yet: Add saves the view." or ("%d shot%s in this zone."):format(n, n == 1 and "" or "s")
end

-- The window from the photo camera's state, but for the sliders just moved (render.photo() still has their old
-- values until the mod phase ends).
local function refresh()
  local p = render.photo()
  if not p then return end
  if not moved.zoom then
    ui.update(WIN, "zoom", { at = zoom_at(p.focal), shown = ("%d"):format(math.floor(p.focal + 0.5)) })
  end
  if not moved.roll then
    local r = math.floor(p.roll / ROLL_STEP + 0.5)
    ui.update(WIN, "roll", { at = r + (ROLL_STEPS + 1) / 2, shown = ("%d"):format(r * ROLL_STEP) })
  end
  if not moved.focus then
    ui.update(WIN, "focus", { at = log_at(p.focus, FOCUS_MIN, FOCUS_MAX, FOCUS_STEPS), shown = ("%.1f"):format(p.focus) })
  end
  local wa = weather_at(p.weather)
  if not moved.weather and wa then ui.update(WIN, "weather", { at = wa }) end
  if not moved.hour then
    ui.update(WIN, "hour", { at = p.hour and math.floor(p.hour) + 2 or 1,
      shown = p.hour and ("%d:00"):format(math.floor(p.hour)) or "Server's" })
  end
  if not moved.dof then
    ui.update(WIN, "dof", { at = p.dof and math.floor(p.dof / 10 + 0.5) + 2 or 1, shown = dof_name(p.dof) })
  end
  if not moved.frame then
    ui.update(WIN, "frame", { at = math.floor(p.frame / FRAME_SECS * (FRAME_STEPS - 1) + 1.5),
      shown = ("%.2f s"):format(p.frame), hidden = not p.paused })
  end
  if not moved.anim then ui.update(WIN, "anim", { marked = p.paused and 2 or 1 }) end
  local list = shots()
  sel = math.max(1, math.min(sel, #list))
  ui.update(WIN, "shots", { rows = rows(), at = sel })
  local s = list[sel]
  ui.update(WIN, "secs", { at = secs_at(s and s.secs or SECS_DEFAULT), shown = ("%g s"):format(s and s.secs or SECS_DEFAULT) })
  ui.update(WIN, "status", { text = status(p) })
end

local function window()
  ui.window(WIN, { title = "Photo Mode", width = 400, elements = {
    { type = "text", dim = true, text = "Fly: movement keys or left stick. Turn: drag, camera keys or right stick." },
    { type = "text", dim = true, text = "Q / E: down / up. Wheel: zoom. Shift held: slow." },
    { type = "tabs", id = "tabs", items = { "Camera", "Shots", "Scene" }, at = 1 },
    { type = "slider", id = "zoom", page = 1, label = "Zoom", steps = ZOOM_STEPS, at = zoom_at(350), shown = "350" },
    { type = "slider", id = "focus", page = 1, label = "Focus Distance", steps = FOCUS_STEPS, at = 1, shown = "",
      tip = "Where depth of field is sharp, and where the shadows centre." },
    { type = "slider", id = "roll", page = 1, label = "Roll (degrees)", steps = ROLL_STEPS, at = (ROLL_STEPS + 1) / 2,
      shown = "0" },
    { type = "buttons", id = "speed", page = 1, label = "Flying Speed", items = SPEED_NAMES, marked = 3 },
    { type = "list", id = "shots", page = 2, rows = rows(), at = sel, height = 6 },
    { type = "buttons", id = "edit", page = 2, items = { "Add", "Replace", "Remove", "Go To" } },
    { type = "slider", id = "secs", page = 2, label = "Seconds to the Next Shot", steps = #SECS,
      at = secs_at(SECS_DEFAULT), shown = ("%g s"):format(SECS_DEFAULT) },
    { type = "buttons", id = "play", page = 2, items = { "Play", "Play Looped", "Stop" } },
    { type = "dropdown", id = "weather", page = 3, label = "Weather (only you see it)", items = weather_names(), at = 1 },
    { type = "slider", id = "hour", page = 3, label = "Time of Day (only you see it)", steps = 25, at = 1,
      shown = "Server's" },
    { type = "slider", id = "dof", page = 3, label = "Depth of Field", steps = 12, at = 1, shown = "Setting's",
      tip = "Blurs what lies past the focus distance. Needs Enhanced Graphics." },
    { type = "buttons", id = "anim", page = 3, label = "Your Character", items = { "Moving", "Held" }, marked = 1 },
    { type = "slider", id = "frame", page = 3, label = "Frame", steps = FRAME_STEPS, at = 1, shown = "0.00 s",
      hidden = true, tip = "Moves the held pose on, up to 4 seconds past where it was held." },
    { type = "separator" },
    { type = "buttons", id = "leave", items = { "Hide Interface", "Exit Photo Mode" },
      tip = "Hide Interface hides every window for a clean shot; Escape brings them back." },
    { type = "text", id = "status", text = "" },
  } })
end

local function stop()
  if ticker then
    timer.cancel(ticker)
    ticker = nil
  end
  starting = false
  if hid then
    hid = false
    ui.native.interface(true)
  end
  if ui.is_open(WIN) then ui.close(WIN) end
  local p = render.photo()
  if p and p.mine then render.set_photo(false) end
end

local function tick()
  local p = render.photo()
  if not p or not p.mine then
    if starting then say("photo mode can't start now (an event, a talk, K.O., fishing or zoning).") end
    stop()
    return
  end
  starting = false
  refresh()
  moved = {}
end

local function start()
  if render.photo() then return end
  zone = game.zone()
  render.set_photo(true)
  render.set_photo_shots(shots())
  starting = true
  window()
  ui.show(WIN)
  if not ticker then ticker = timer.every(0.2, tick) end
end

-- Whether shot s lies farther from us than the photo camera may go (it is drawn held in range).
local function far(s)
  local me = game.player()
  local at = me and me.pos
  if not at then return false end
  local dx, dy, dz = s.x - at.x, s.y - at.y, s.z - at.z
  return dx * dx + dy * dy + dz * dz > RANGE * RANGE
end

local function warn_far(list)
  for i, s in ipairs(list) do
    if far(s) then
      say(("shot %d is more than %d away: the camera stops %d from you. Stand nearer for it."):format(i, RANGE, RANGE))
      return
    end
  end
end

local function play(loop)
  local list = shots()
  if #list < 2 then
    say("playback needs two shots or more.")
    return
  end
  warn_far(list)
  render.photo_play({ from = 1, loop = loop })
end

local function go(n)
  local s = shots()[n]
  if not s then
    say(("this zone has no shot %d."):format(n))
    return
  end
  warn_far({ s })
  sel = n
  render.set_photo({ x = s.x, y = s.y, z = s.z, yaw = s.yaw, pitch = s.pitch, roll = s.roll, focal = s.focal,
    focus = s.focus })
end

local function here(secs)
  local p = render.photo()
  return { x = p.x, y = p.y, z = p.z, yaw = p.yaw, pitch = p.pitch, roll = p.roll, focal = p.focal, focus = p.focus,
    secs = secs or SECS_DEFAULT }
end

ui.on(WIN, function(_, e)
  local p = render.photo()
  if e.kind == "close" then
    stop()
    return
  end
  if not p or not p.mine then return end
  local list = shots()
  if e.id == "zoom" and e.kind == "set" then
    render.set_photo({ focal = zoom_focal(e.index) })
    ui.update(WIN, "zoom", { shown = ("%d"):format(math.floor(zoom_focal(e.index) + 0.5)) })
  elseif e.id == "roll" and e.kind == "set" then
    render.set_photo({ roll = (e.index - (ROLL_STEPS + 1) / 2) * ROLL_STEP })
    ui.update(WIN, "roll", { shown = ("%d"):format((e.index - (ROLL_STEPS + 1) / 2) * ROLL_STEP) })
  elseif e.id == "focus" and e.kind == "set" then
    local f = log_value(e.index, FOCUS_MIN, FOCUS_MAX, FOCUS_STEPS)
    render.set_photo({ focus = f })
    ui.update(WIN, "focus", { shown = ("%.1f"):format(f) })
  elseif e.id == "weather" and e.kind == "set" then
    local w = WEATHERS[e.index - 1]
    render.set_photo({ weather = w and w[1] or false })
  elseif e.id == "hour" and e.kind == "set" then
    render.set_photo({ hour = e.index > 1 and e.index - 2 or false })
    ui.update(WIN, "hour", { shown = e.index > 1 and ("%d:00"):format(e.index - 2) or "Server's" })
  elseif e.id == "dof" and e.kind == "set" then
    render.set_photo({ dof = dof_of(e.index) })
    ui.update(WIN, "dof", { shown = dof_name(dof_of(e.index) or nil) })
  elseif e.id == "anim" and e.kind == "set" then
    render.set_photo({ pause = e.index == 2 })
    ui.update(WIN, "frame", { hidden = e.index ~= 2, at = 1, shown = "0.00 s" })
    moved.frame = true
  elseif e.id == "frame" and e.kind == "set" then
    local t = (e.index - 1) / (FRAME_STEPS - 1) * FRAME_SECS
    render.set_photo({ frame = t })
    ui.update(WIN, "frame", { shown = ("%.2f s"):format(t) })
  elseif e.id == "speed" and e.kind == "set" then
    render.set_photo({ speed = SPEEDS[e.index] or 1 })
  elseif e.id == "shots" and e.kind == "select" then
    go(e.index)
  elseif e.id == "edit" and e.kind == "press" then
    if e.index == 1 then
      table.insert(list, math.min(sel + 1, #list + 1), here())
      sel = math.min(sel + 1, #list)
      save()
    elseif e.index == 2 and list[sel] then
      list[sel] = here(list[sel].secs)
      save()
    elseif e.index == 3 and list[sel] then
      table.remove(list, sel)
      save()
    elseif e.index == 4 and list[sel] then
      go(sel)
    end
  elseif e.id == "secs" and e.kind == "set" and list[sel] then
    list[sel].secs = SECS[e.index] or SECS_DEFAULT
    save()
  elseif e.id == "play" and e.kind == "press" then
    if e.index == 3 then
      render.photo_play(false)
    else
      play(e.index == 2)
    end
  elseif e.id == "leave" and e.kind == "press" then
    if e.index == 1 then
      hid = true
      ui.native.interface(false)
    else
      stop()
    end
  end
  if e.kind == "set" then moved[e.id] = true end
  refresh()
end)

commands.register("photo", function(cmd, arg)
  if not settings.get("on") then return end
  cmd = (cmd or ""):lower()
  if cmd == "" then
    if render.photo() then stop() else start() end
  elseif cmd == "go" then
    local n = tonumber(arg)
    if not n then
      say("//photo go <n> takes a shot's number.")
      return
    end
    start()
    go(math.floor(n))
  elseif cmd == "play" then
    start()
    play((arg or ""):lower() == "loop")
  elseif cmd == "stop" then
    render.photo_play(false)
  else
    say("//photo, //photo go <n>, //photo play [loop], //photo stop.")
  end
end)

events.on("settings_changed", function()
  if not settings.get("on") then stop() end
end)
events.on("unload", stop)
