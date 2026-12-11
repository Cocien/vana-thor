-- The companion's Crossbar tab. Slots are read and written through the same pair sets the crossbar fires,
-- so an old layout is copied across on first use and a later save keeps the edit.

local data = require("src.data")
local mode = require("src.mode")

local M = {}

-- The two diamonds, in the companion's order: d-pad, then face buttons. L1, R1, L3 and R3 stay in the manager.
local SIDES = { "lt", "rt", "lr" }
local BUTTONS = { "up", "right", "down", "left", "y", "b", "a", "x" }

local function sub_of(sub)
  if sub == nil or sub == "" or sub == "-" then return nil end
  return sub
end

local function lines_of(macro)
  local src = macro
  if macro.group then src = data.current_member(macro) or macro.group[1] or macro end
  local lines = {}
  for _, l in ipairs((src and src.lines) or {}) do
    if l ~= nil and tostring(l) ~= "" then lines[#lines + 1] = tostring(l) end
  end
  return lines
end

-- One cell as the tab draws it. A group keeps the group's name; its lines are the member the crossbar would run.
local function view_of(macro)
  if type(macro) ~= "table" then return { empty = true } end
  local name = data.trim(data.name_of(macro))
  local lines = lines_of(macro)
  if name == "" and lines[1] then name = lines[1] end
  local out = { name = name, lines = lines }
  if macro.ref ~= nil then out.ref = tostring(macro.ref) end
  return out
end

-- The pair's 24 cells and its library, including a layout that has not been saved as a pair yet.
function M.slots(main, sub)
  sub = sub_of(sub)
  local slots = {}
  for _, side in ipairs(SIDES) do
    for _, button in ipairs(BUTTONS) do
      slots[#slots + 1] = view_of(data.pad_resolve(main, sub, side, button))
    end
  end
  local lib = {}
  for _, item in ipairs(data.library(main) or {}) do
    local name = item.entry and data.trim(data.name_of(item.entry)) or ""
    if name ~= "" then lib[#lib + 1] = { id = tostring(item.id), name = name } end
  end
  local why = data.fault()
  return { slots = slots, library = lib, rev = data.rev(), bad = why, mode = mode.get() }
end

-- Sets or clears one cell (index 0..23). The pair is the one the caller names, and the save is the mod's.
function M.put(main, sub, index, value)
  sub = sub_of(sub)
  if type(main) ~= "string" or not main:match("^%u%u%u$") then return nil, "a job is three letters" end
  if sub and not tostring(sub):match("^%u%u%u$") then return nil, "a sub job is three letters" end
  index = tonumber(index)
  if not index or index < 0 or index > 23 or index ~= math.floor(index) then
    return nil, "that slot is not on the crossbar"
  end
  local side = SIDES[math.floor(index / 8) + 1]
  local button = BUTTONS[(index % 8) + 1]
  if value == nil or value == false then return data.pad_place(main, sub, side, button, nil) end
  if type(value) ~= "table" then return nil, "that action is not a macro" end
  if value.ref ~= nil then
    local id = tostring(value.ref)
    if not id:match("^%w+$") or #id > 12 then return nil, "that library entry has no id" end
    return data.pad_place(main, sub, side, button, { ref = id })
  end
  local lines = {}
  for _, l in ipairs(value.lines or {}) do
    l = data.trim(l)
    if l ~= "" then lines[#lines + 1] = l end
  end
  local name = data.trim(value.name)
  if name == "" or #lines == 0 then return nil, "that action has no name" end
  return data.pad_place(main, sub, side, button, { name = name, lines = lines })
end

return M
