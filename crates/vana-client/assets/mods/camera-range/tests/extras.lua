-- Camera Range: off sends the game's camera (every extra off); on sends the settings, the extras as they are set;
-- unloading puts the game's back.

local vals = { on = false, distance = 1.5, battle = 0, speed = 1, true_zoom = false, lock = false, offset_x = 0,
  offset_y = 0, view_reset = false }
local sent, handlers = {}, {}
settings = { get = function(k) return vals[k] end }
render = { set_camera = function(t) sent[#sent + 1] = t end }
events = { on = function(name, f) handlers[name] = f end }
load(TEST.source("init.lua"), "@init.lua")()

local last = sent[#sent]
assert(last.zoom == "game" and last.lock == false and last.view_reset == false, "off: the game's camera")
assert(last.offset_x == 0 and last.offset_y == 0 and last.distance == 1, "off: no offset, the game's distance")

vals.on = true
handlers.settings_changed()
last = sent[#sent]
assert(last.distance == 1.5 and last.zoom == "game" and last.lock == false, "on: the extras stay off by default")

vals.true_zoom, vals.lock, vals.offset_x, vals.offset_y, vals.view_reset = true, true, 10, -8, true
handlers.settings_changed()
last = sent[#sent]
assert(last.zoom == "distance" and last.lock == true and last.view_reset == true, "on: the extras as set")
assert(last.offset_x == 10 and last.offset_y == -8, "on: the offset as set")

handlers.unload()
last = sent[#sent]
assert(last.zoom == "game" and last.lock == false and last.offset_x == 0 and last.view_reset == false,
  "unload: the game's back")
