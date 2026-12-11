-- The companion's Crossbar tab edits through the mod. An unmigrated pair still shows its old layout, an edit is what
-- LT plus a button fires, and a save the mod makes right after does not put the old file back.

local OLD = { WHM = {
  library = { ["1"] = { name = "Cure", lines = { '/ma "Cure" <t>' } } },
  pad = {
    lt = {
      up = { ref = "1" },
      right = { name = "Dia", lines = { '/ma "Dia" <t>' } },
    },
  },
} }
local files = { ["macros.json"] = json.encode(OLD) }
local data = require("src.data")
data.init({
  read = function(f) return files[f] end,
  write = function(f, t) files[f] = t end,
  decode = json.decode,
  encode = json.encode,
})
local companion = require("src.companion")

local function names()
  local view = companion.slots("WHM", "BLM")
  local out = {}
  for i, slot in ipairs(view.slots) do out[i] = slot.name or "" end
  return out, view
end

-- Nothing has been saved as WHM/BLM yet. The tab still shows the old crossbar, both slots.
local shown = names()
assert(shown[1] == "Cure", "LT Up lost the old layout: " .. tostring(shown[1]))
assert(shown[2] == "Dia", "LT Right lost the old layout: " .. tostring(shown[2]))

local ok, why = companion.put("WHM", "BLM", 2, { name = "Cure II", lines = { '/ma "Cure II" <t>' } })
assert(ok and not why, tostring(why))
-- The mod saves its own memory right after the edit. That write must keep the edit and the other slots.
assert(data.save())
data.load()
shown = names()
assert(shown[1] == "Cure" and shown[2] == "Dia" and shown[3] == "Cure II",
  table.concat({ shown[1], shown[2], shown[3] }, " | "))

-- A read error does not rename the live file or replace an older .bad.
files["macros.json"] = "{not json"
files["macros.json.bad"] = "kept"
data.load()
assert(files["macros.json"] == "{not json", "a bad read renamed the live file")
assert(files["macros.json.bad"] == "kept", "a bad read overwrote the older copy")
assert(data.fault(), "the read failure was forgotten")

-- The edit is what holding LT and pressing the button runs.
files["macros.json"] = json.encode(OLD)
data.load()
companion.put("WHM", "BLM", 2, { name = "Cure II", lines = { '/ma "Cure II" <t>' } })
data.save()
data.load()

res = {
  job = function(id) return ({ [3] = "WHM", [4] = "BLM" })[id] end,
  spell = function() end,
  ability = function() end,
}
game = {
  player = function() return { main_job = 3, sub_job = 4, mp = 100, tp = 0 } end,
  spells = function() return {} end,
  abilities = function() return {} end,
  find_items = function() return {} end,
  info = function() return { pet_index = 0, macros = true } end,
  recasts = function() return { spells = {}, abilities = {}, totals = { spells = {}, abilities = {} } } end,
}
chat = { add = function() end }
local SENT = {}
commands.run = function(line) SENT[#SENT + 1] = line end
actions = actions or {}
local FILTERS = {}
input.on_pad = function(f) FILTERS[#FILTERS + 1] = f return #FILTERS end
input.pad = function() return { connected = true, buttons = {} } end
ui.native = ui.native or {}
ui.native.list = function() return nil end
ui.native.windows = function() return {} end
timer.after = function() end
local pad = require("src.pad")
SENT = {}
pad.fire("lt", "up")
assert(SENT[1] == '/ma "Cure" <t>', "LT Up fired " .. tostring(SENT[1]))
SENT = {}
pad.fire("lt", "down")
assert(SENT[1] == '/ma "Cure II" <t>', "LT Down fired " .. tostring(SENT[1]))
SENT = {}
pad.fire("rt", "y")
assert(#SENT == 0, "an empty slot fired")
