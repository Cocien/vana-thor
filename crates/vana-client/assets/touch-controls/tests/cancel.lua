-- Touch Controls: floating dual-thumb sticks, mobile-ui/native panel protection, and context switching.

local cfg = { on = true, floating_sticks = true }
local H, touch_cb = {}, nil
local rects, pressed, sent, open_wins = {}, {}, {}, {}
local typing_now, menu_open_now = false, false
local native_panels, mobile_regions = {}, {}

settings = { get = function(k) return cfg[k] end }
events = { on = function(n, f) H[n] = f end }
client = { window = function() return { w = 1280, h = 720 } end }
game = { player = function() return { name = "Nine" } end }
ui = {
  window = function() end,
  on = function() end,
  update = function() end,
  open = function(id) open_wins[id] = true end,
  close = function(id) open_wins[id] = nil end,
  is_open = function(id) return open_wins[id] == true end,
  bounds = function() return { x = 0, y = 0, w = 100, h = 100 } end,
}
ui.native = {
  hide = function() end,
  windows = function() return {} end,
  menu_open = function() return menu_open_now end,
  panels = function() return native_panels end,
  rect = function() return nil end,
}
mods = {
  call = function(name, fn)
    if name == "mobile-ui" and fn == "touch_regions" then return mobile_regions end
  end,
}
hud = {
  screen = function() return { ui_scale = 1, width = 1280, height = 720 } end,
  rect = function(id, s) rects[id] = s end,
  text = function() end,
  remove = function(id) rects[id] = nil end,
}
input = {
  on_mouse = function() end,
  on_touch = function(f) touch_cb = f end,
  send = function(k, down) sent[k] = down end,
  press = function(k) pressed[#pressed + 1] = k end,
  typing = function() return typing_now end,
}

load(TEST.source("init.lua"), "@init.lua")()

-- Floating dual-thumb sticks in field mode respect mobile-ui and native panels.
mobile_regions = { { x = 40, y = 40, w = 120, h = 80 } }
H.frame(0.016)
assert(not ui.is_open("touch_move") and not ui.is_open("touch_cam") and not ui.is_open("touch_btns"))
assert(touch_cb({ kind = "start", id = 1, x = 80, y = 80 }) == false)
assert(touch_cb({ kind = "start", id = 1, x = 220, y = 420 }) == true)
assert(rects.tc_float_move ~= nil)
assert(touch_cb({ kind = "move", id = 1, x = 320, y = 420 }) == true)
H.frame(0.016)
assert(sent.numpad6 == true)
assert(touch_cb({ kind = "end", id = 1, x = 320, y = 420 }) == true)
assert(rects.tc_float_move == nil)

-- Menu context halts touch controls (keeps stick panels closed and lets touches pass through).
menu_open_now = true
H.frame(0.016)
assert(not ui.is_open("touch_cam") and not ui.is_open("touch_move"))
assert(touch_cb({ kind = "start", id = 3, x = 220, y = 420 }) == false)

-- Typing context clears sticks and blocks touches.
typing_now = true
H.frame(0.016)
assert(not ui.is_open("touch_cam"))
assert(touch_cb({ kind = "start", id = 2, x = 220, y = 420 }) == false)
