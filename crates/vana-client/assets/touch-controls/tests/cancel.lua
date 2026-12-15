-- Touch Controls: always-on-top Accept, Cancel, and Menu buttons follow the Keys panel and intercept clicks.

local cfg = { on = true, top_keys = "Follow Keys", btns_scale = 100 }
local H, mouse_cb = {}, nil
local rects, texts, pressed = {}, {}, {}
local btns_bounds = { x = 500, y = 600, w = 160, h = 60, scale = 1 }

settings = { get = function(k) return cfg[k] end }
events = { on = function(n, f) H[n] = f end }
client = { window = function() return { w = 1280, h = 720 } end }
game = { player = function() return { name = "Nine" } end }
ui = {
  window = function() end,
  on = function() end,
  update = function() end,
  open = function() end,
  close = function() end,
  is_open = function() return true end,
  bounds = function(id) return id == "touch_btns" and btns_bounds or { x = 0, y = 0, w = 100, h = 100 } end,
}
ui.native = { hide = function() end }
hud = {
  screen = function() return { ui_scale = 1 } end,
  rect = function(id, s) rects[id] = s end,
  text = function(id, s) texts[id] = s end,
  remove = function(id) rects[id], texts[id] = nil, nil end,
}
input = {
  on_mouse = function(f) mouse_cb = f end,
  send = function() end,
  press = function(k) pressed[#pressed + 1] = k end,
  typing = function() return false end,
}

load(TEST.source("init.lua"), "@init.lua")()

H.frame()
for i = 1, 3 do
  assert(rects["tc_key_bg_" .. i] and rects["tc_key_bg_" .. i].top == true)
  assert(texts["tc_key_lbl_" .. i] and texts["tc_key_lbl_" .. i].top == true)
end

local want = { "enter", "escape", "numpad-" }
for i = 1, 3 do
  local r = rects["tc_key_bg_" .. i]
  assert(mouse_cb({ kind = "down", button = "left", x = r.x + 5, y = r.y + 5 }) == true)
  assert(mouse_cb({ kind = "up", button = "left", x = r.x + 5, y = r.y + 5 }) == true)
  assert(pressed[i] == want[i])
end

-- Clicks outside the buttons pass through.
assert(mouse_cb({ kind = "down", button = "left", x = 10, y = 10 }) == nil)

-- Moving the Keys panel moves all three top buttons with it.
local old_x, old_y = rects.tc_key_bg_1.x, rects.tc_key_bg_1.y
btns_bounds.x, btns_bounds.y = 200, 300
H.frame()
assert(rects.tc_key_bg_1.x == old_x - 300 and rects.tc_key_bg_1.y == old_y - 300)
