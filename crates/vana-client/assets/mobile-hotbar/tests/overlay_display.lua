-- Hotbars overlay display: HUD slots and knobs, bar order, library drops, suggestion glow, and display / mode switches.

local HUD = { elems = {}, handlers = {}, removed = {} }
local function hud_put(kind, id, spec)
  HUD.elems[id] = { kind = kind, spec = spec }
  HUD.removed[id] = nil
end
hud = {
  screen = function() return { width = 800, height = 600, ui_scale = 1 } end,
  rect = function(id, spec) hud_put("rect", id, spec) end,
  tri = function(id, spec) hud_put("tri", id, spec) end,
  icon = function(id, spec) hud_put("icon", id, spec) end,
  text = function(id, spec) hud_put("text", id, spec) end,
  on = function(id, f) HUD.handlers[id] = f end,
  off = function(id) HUD.handlers[id] = nil end,
  remove = function(id) HUD.elems[id] = nil; HUD.removed[id] = true end,
}
local TYPING = false
local PAD_SENT = {}
local TOUCH_FN = nil
input.mouse = function() return { x = 400, y = 550 } end
input.typing = function() return TYPING end
input.on_touch = function(f) TOUCH_FN = f end
input.on_mouse = function() end
input.pad_send = function(btn, down) PAD_SENT[#PAD_SENT + 1] = { btn = btn, down = down } end
input.pad_press = function(btn) PAD_SENT[#PAD_SENT + 1] = { btn = btn, press = true } end

local FRAME = {}
events = {
  on = function(n, f)
    FRAME[n] = FRAME[n] or {}
    FRAME[n][#FRAME[n] + 1] = f
  end,
  off = function(h) for _, list in pairs(FRAME) do for i, f in ipairs(list) do if f == h then table.remove(list, i); break end end end end,
  emit = function(n, ...)
    for _, f in ipairs(FRAME[n] or {}) do f(...) end
  end,
}
timer.after = function(_, f) f() end
timer.every = function() end
chat = { add = function() end }
storage = { character = { hb_shown = 2 }, account = {}, save = function() end }

local OVER = { on = true, visible = true, display = "Mobile", bars = 2, slots = 12, size = 40, gap = 4,
  show_keys = false, pad_size = 36, pad_autohide = false }
local real_get = settings.get
settings.get = function(k) if OVER[k] ~= nil then return OVER[k] end return real_get(k) end

res = setmetatable({
  spell = function(id) if id == 1 then return { name = "Cure", kind = 1 } end end,
  job = function(id) return ({ [5] = "RDM" })[id] end,
}, { __index = function() return function() end end })
game = setmetatable({
  player = function() return { main_job = 5, sub_job = 0 } end,
  recasts = function() return { spells = {}, abilities = {}, totals = { spells = {}, abilities = {} } } end,
}, { __index = function() return function() return {} end end })

local OPEN = {}
ui.window = function() end
local HANDLERS = {}
ui.on = function(id, f) HANDLERS[id] = f end
ui.update = function() end
ui.close = function(id) OPEN[id] = nil end
ui.open = function(id) OPEN[id] = true end
ui.is_open = function(id) return OPEN[id] end

local data = require("src.data")
data.init({ read = function() return nil end, write = function() end, decode = json.decode, encode = json.encode })
local lib_id = data.save_entry("RDM", nil, { name = "Cure", action = { kind = "ma", name = "Cure", target = "t" },
  lines = { '/ma "Cure" <t>' } })
local grp_id = data.save_entry("RDM", nil, { name = "Sets", group = {
  { name = "A", lines = { '/echo a' } },
  { name = "B", lines = { '/echo b' } },
} })
data.assign("RDM", nil, 1, 1, lib_id)
data.assign("RDM", nil, 1, 3, grp_id)

local bar = require("src.bar")
bar.hooks = { changed = function() end, open_manager = function() end }
bar.rebuild()

assert(HUD.elems["ovb_1_1"], "overlay draws slot 1:1")
assert(HUD.elems["ovb_1_3_g"] and HUD.elems["ovb_1_3_g"].kind == "tri", "group slots draw a gold hud.tri marker")
assert(HUD.elems["ovb_plus"] and HUD.elems["ovb_minus"], "overlay draws grow knobs")
local y1, y2 = HUD.elems["ovb_1_1"].spec.y, HUD.elems["ovb_2_1"].spec.y
assert(y1 > y2, ("bar 1 (y=%s) sits below bar 2 (y=%s)"):format(y1, y2))

events.emit("suggestions", { { kind = "spell", id = 1 } })
assert(HUD.elems["ovb_1_1_sg0"], "suggestion glow draws without error")

local overlay = require("src.overlay")
local slot = HUD.elems["ovb_1_3"].spec
assert(overlay.drop_at(slot.x + 2, slot.y + 2, lib_id))
local dropped, from = data.resolve("RDM", nil, 1, 3)
assert(dropped and dropped.name == "Cure" and from == "main", "a library drop lands on the slot under the pointer")

-- A client without hud.tri: the group marker is a text chevron, and the overlay still draws every slot.
data.assign("RDM", nil, 1, 4, grp_id)
local tri = hud.tri
hud.tri = nil
HUD.elems = {}
bar.rebuild()
local g = HUD.elems["ovb_1_4_g"]
assert(g and g.kind == "text" and g.spec.text == "^", ("without hud.tri the group marker is a text chevron: %s %s, slot 1:1 %s"):format(
  g and g.kind, g and g.spec.text, tostring(HUD.elems["ovb_1_1"] ~= nil)))
assert(HUD.elems["ovb_2_12"], "without hud.tri the overlay still draws the later slots")
hud.tri = tri

-- The window docked on top, then Mobile: the closed window's dock does not turn the mobile overlay over.
OVER.display = "Desktop"
bar.rebuild()
HANDLERS.bars(nil, { kind = "dock", side = "top" })
OVER.display = "Mobile"
bar.rebuild()
y1, y2 = HUD.elems["ovb_1_1"].spec.y, HUD.elems["ovb_2_1"].spec.y
assert(y1 > y2, ("after a top dock, bar 1 (y=%s) still sits below bar 2 (y=%s)"):format(y1, y2))
assert(HUD.elems["ovb_1_4_g"].spec.y3 < 0, "after a top dock, the group marker still points up to its list")
OVER.display = "Desktop"
bar.rebuild()
HANDLERS.bars(nil, { kind = "dock", side = "bottom" })
OVER.display = "Mobile"
bar.rebuild()

-- A library tile dragged from the manager drops on an overlay slot only where no window covers it.
local manager = require("src.manager")
manager.open()
local target = HUD.elems["ovb_1_5"].spec
local function drag_to(covered, window)
  HANDLERS.manager(nil, { kind = "drag_start", id = "tiles", x = 5, y = 5, dx = 0, dy = 0 })
  HANDLERS.manager(nil, { kind = "drag_end", id = "tiles", x = -50, y = -50, dx = 0, dy = 0,
    sx = target.x + 2, sy = target.y + 2, covered = covered, window = window })
  return data.resolve("RDM", nil, 1, 5)
end
assert(not drag_to(true), "a drop under a window (covered) reached the overlay slot under it")
assert(not drag_to(nil, "bars"), "a drop over another of our windows (no covered field) reached the slot")
assert(drag_to(false), "a drop where nothing covers the slot did not land")

OVER.display = "Desktop"
bar.rebuild()
assert(OPEN.bars and HUD.removed["ovb_1_1"], "desktop mode opens the bars canvas and clears overlay slots")

OVER.display = "Mobile"
HUD.elems, HUD.removed = {}, {}
bar.rebuild()
assert(HUD.elems["ovb_1_1"], "overlay slots come back when display switches to Mobile")

local mode = require("src.mode")
input.pad = function() return { connected = true, buttons = {} } end
mode.set("gamepad")
local pad = require("src.pad")
pad.hooks = { changed = function() end, open_manager = function() end,
  editing = function() return false end }
bar.rebuild()
pad.rebuild()
assert(not HUD.elems["ovb_1_1"] and HUD.elems["ovp_lt_up"], "gamepad overlay replaces keyboard bars")

-- Gamepad tiles are circular and drawn on top of menus (`top = true`).
local up_spec = HUD.elems["ovp_lt_up"].spec
assert(up_spec.round == up_spec.w / 2, ("gamepad tile round %s != w/2 %s"):format(up_spec.round, up_spec.w / 2))
assert(up_spec.top == true, "gamepad tiles should have top = true to stay over menus and events")
-- Touching a gamepad tile with no trigger held sends standard gamepad input.
assert(TOUCH_FN, "pad did not register touch handler")
local tx = math.floor(up_spec.x + up_spec.w / 2)
local ty = math.floor(up_spec.y + up_spec.h / 2)
assert(TOUCH_FN({ id = 1, kind = "start", x = tx, y = ty }) == true, "touch start on gamepad tile was not taken")
assert(PAD_SENT[#PAD_SENT] and PAD_SENT[#PAD_SENT].btn == "up" and PAD_SENT[#PAD_SENT].down == true, "touch start did not send pad button 'up' down")
assert(TOUCH_FN({ id = 1, kind = "end", x = tx, y = ty }) == true, "touch end on gamepad tile was not taken")
assert(PAD_SENT[#PAD_SENT] and PAD_SENT[#PAD_SENT].btn == "up" and PAD_SENT[#PAD_SENT].down == false, "touch end did not send pad button 'up' up")
-- Keyboard (typing) hides the gamepad crossbars; closing keyboard restores them.
TYPING = true
pad.sync()
assert(HUD.elems["ovp_lt_up"] == nil, "keyboard typing should hide gamepad crossbars")
TYPING = false
pad.sync()
assert(HUD.elems["ovp_lt_up"], "closing keyboard should restore gamepad crossbars")

mode.set("hotbars")
pad.rebuild()
bar.rebuild()
assert(HUD.elems["ovb_1_1"] and HUD.removed["ovp_lt_up"], "keyboard overlay returns after leaving gamepad mode")

OVER.pad_autohide = true
mode.set("gamepad")
pad.rebuild()
assert(HUD.elems["ovp_idle"], "folded crossbars show an Open Manager HUD button in Mobile mode")
-- A screen narrower than the crossbars: the block scales down to fit, every slot on screen.
OVER.pad_autohide = false
local wide = hud.screen
hud.screen = function() return { width = 300, height = 600, ui_scale = 1 } end
HUD.elems = {}
pad.rebuild()
local n = 0
for id, el in pairs(HUD.elems) do
  if el.kind == "rect" and id:match("^ovp_[^_]+_[^_]+$") then
    n = n + 1
    assert(el.spec.x >= 0 and el.spec.x + el.spec.w <= 300, ("%s off screen at x %s w %s"):format(id, el.spec.x, el.spec.w))
  end
end
assert(n > 0, "no crossbar slots drawn on the narrow screen")
-- Their text scales with them: the key hints are smaller than at full size.
local HINT = require("src.slotview").HINT_SIZE
local hints = 0
for id, el in pairs(HUD.elems) do
  if el.kind == "text" and id:match("^ovp_[^_]+_[^_]+_k$") then
    hints = hints + 1
    assert(el.spec.size < HINT, ("%s hint size %s, not scaled below %s"):format(id, el.spec.size, HINT))
  end
end
assert(hints > 0, "no crossbar key hints drawn on the narrow screen")
hud.screen = wide