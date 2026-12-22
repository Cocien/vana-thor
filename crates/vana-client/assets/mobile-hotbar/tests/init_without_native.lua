-- Hotbars: without the ui.native grant the mod still loads (the host's notice names the permission); only hiding the
-- stock palette waits, and it is hidden once the grant comes.

chat = { add = function() end }
-- The client's own ui.native.hide, which refuses without the grant; HIDDEN is what it last took.
local HIDDEN = nil
local real_hide = ui.native.hide
ui.native.hide = function(name, on)
  real_hide(name, on)
  HIDDEN = on
end
res = setmetatable({ job = function(id) return ({ [1] = "WAR" })[id] end },
  { __index = function() return function() end end })
game = setmetatable({
  player = function() return { main_job = 1, sub_job = 0 } end,
  recasts = function() return { spells = {}, abilities = {}, totals = { spells = {}, abilities = {} } } end,
  info = function() return { server = "Test" } end,
}, { __index = function() return function() return {} end end })
local TIMERS = {}
local real_every = timer.every
timer.every = function(s, f) TIMERS[#TIMERS + 1] = f return real_every(s, f) end
local OVER = { on = true, hide_stock = true }
local real_get = settings.get
settings.get = function(k) if OVER[k] ~= nil then return OVER[k] end return real_get(k) end

local ok, err = pcall(require, "init")
assert(ok, "loads without ui.native: " .. tostring(err))
assert(commands.usage("hb")[1] ~= nil, "//hb is registered")

local function tick()
  for _, f in ipairs(TIMERS) do
    local fine, why = pcall(f)
    assert(fine, "a timer raised without ui.native: " .. tostring(why))
  end
end

tick()
assert(HIDDEN == nil, "nothing hidden without the grant")

TEST.grant("ui.native")
tick()
assert(HIDDEN == true, "hidden once granted")
