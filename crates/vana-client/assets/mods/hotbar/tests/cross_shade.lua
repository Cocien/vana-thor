-- Crossbar shading, and hiding the pads window without giving the triggers back.
-- settings.get is replaced before pad.lua loads: the window asks for show_crossbar when it rebuilds.

local spells = { [4] = { name = "Cure", mp = 24, kind = 1, levels = { [3] = 1 } } }
local abilities = { [32] = { name = "Raging Axe", kind = 3 }, [512] = { name = "Provoke", kind = 1, recast_id = 40 } }
res = {
  spell = function(id) return spells[id] end,
  ability = function(id) return abilities[id] end,
  job = function(id) return ({ [22] = "RUN" })[id] end,
}
game = {
  player = function() return { main_job = 22, sub_job = 0, mp = 40, tp = 3000 } end,
  spells = function() return { 4 } end,
  abilities = function() return { 512 } end,
  find_items = function() return {} end,
  info = function() return { pet_index = 0 } end,
  recasts = function() return { spells = {}, abilities = {}, totals = { spells = {}, abilities = {} } } end,
}
chat = { add = function() end }
commands.run = function() end

local actions = require("src.actions")
local slotview = require("src.slotview")
local me = { main_job = 3, main_level = 20, sub_job = 0, sub_level = 0, mp = 40, tp = 3000 }
local ready = { spells = {}, abilities = {}, totals = { spells = {}, abilities = {} } }
local counting = { spells = { [4] = 12.2 }, abilities = {}, totals = { spells = { [4] = 30 }, abilities = {} } }

local cure = { lines = { '/ma "Cure" <t>' } }
local shade = slotview.shade(cure, counting, me)
assert(shade and shade.left > 12 and shade.left < 13, "a recast still shades the slot")
me.mp = 8
shade = slotview.shade(cure, ready, me)
assert(shade and shade.left == 0 and shade.usable == false, "not enough MP dims the slot")
me.mp = 40
me.main_job = 1
shade = slotview.shade(cure, ready, me)
assert(shade and shade.usable == false, "a spell this job cannot cast is dimmed")
assert(not actions.usable({ kind = "ability", id = 32, ws = true }, { tp = 500 }))
assert(actions.usable({ kind = "ability", id = 32, ws = true }, { tp = 1000 }))
assert(not actions.usable({ kind = "ability", id = 0x400 }, { tp = 0 }))
game.info = function() return { pet_index = 2 } end
assert(actions.usable({ kind = "ability", id = 0x400 }, { tp = 0 }), "a pet command needs the pet")

-- The pads window. The filter is captured before pad.lua registers it.
local FILTERS = {}
input.on_pad = function(f) FILTERS[#FILTERS + 1] = f return #FILTERS end
local BUTTONS = {}
input.pad = function() return { connected = true, buttons = BUTTONS } end
local QUEUED = {}
timer.after = function(_, f) QUEUED[#QUEUED + 1] = f end
local OVER = {}
local real_get = settings.get
settings.get = function(k) if OVER[k] ~= nil then return OVER[k] end return real_get(k) end
ui.native = ui.native or {}
ui.native.list = function() return nil end

local data = require("src.data")
data.init({ read = function() return nil end, write = function() end, decode = json.decode, encode = json.encode })
local pad = require("src.pad")
local mode = require("src.mode")
assert(#FILTERS == 1, "pad.lua registers one filter")

local function flush()
  for _ = 1, 8 do
    local q = QUEUED
    QUEUED = {}
    if #q == 0 then return end
    for _, f in ipairs(q) do f() end
  end
end
local function press(button, down)
  BUTTONS[button] = down or nil
  local took = FILTERS[1]({ button = button, down = down, blocked = false })
  flush()
  return took
end

OVER.on, OVER.visible, OVER.show_crossbar = true, true, false
mode.set("gamepad")
pad.rebuild()
assert(not ui.is_open("pads"), "show_crossbar off hides the pads window")
assert(press("lt", true) == true, "LT is still taken")
press("lt", false)
OVER.show_crossbar = true
pad.rebuild()
assert(ui.is_open("pads"), "show_crossbar on draws the pads window")
