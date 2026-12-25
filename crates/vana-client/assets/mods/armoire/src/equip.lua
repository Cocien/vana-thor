-- Armoire core logic: slot definitions, Vanadreams subjob eligibility, bag scanning, and 0x050 packet sending.

local M = {}

M.SLOTS = {
  [0] = "Main", [1] = "Sub", [2] = "Range", [3] = "Ammo",
  [4] = "Head", [5] = "Body", [6] = "Hands", [7] = "Legs",
  [8] = "Feet", [9] = "Neck", [10] = "Waist", [11] = "L.Ear",
  [12] = "R.Ear", [13] = "L.Ring", [14] = "R.Ring", [15] = "Back",
}

M.SLOT_KEYS = {
  main = 0, sub = 1, range = 2, ammo = 3,
  head = 4, body = 5, hands = 6, legs = 7, feet = 8,
  neck = 9, waist = 10,
  left_ear = 11, lear = 11, ear1 = 11, l_ear = 11,
  right_ear = 12, rear = 12, ear2 = 12, r_ear = 12,
  left_ring = 13, lring = 13, ring1 = 13, l_ring = 13,
  right_ring = 14, rring = 14, ring2 = 14, r_ring = 14,
  back = 15,
}

M.EQUIP_BAGS = { 0, 8, 10, 11, 12, 13, 14, 15, 16, 17 }

M.BAG_NAMES = {
  [0] = "Inv", [8] = "W1", [10] = "W2", [11] = "W3", [12] = "W4",
  [13] = "W5", [14] = "W6", [15] = "W7", [16] = "W8", [17] = "W9",
}

-- Host hooks (overridden in unit tests).
M.H = {
  player = function() return game.player() end,
  me = function()
    local p = game.player()
    return p and p.id and game.entity(p.id) or nil
  end,
  equipment = function() return game.equipment() or {} end,
  items = function(bag) return game.items(bag) or {} end,
  item = function(id) return res.item(id) end,
  inject = function(id, body) packets.inject_out(id, body) end,
}

local function bit(n) return 1 << n end

--- Returns "main", "sub", or nil depending on whether `player` can wear `rec` on Vanadreams.
function M.eligible(rec, player, race)
  if not rec or not rec.slots or rec.slots == 0 then return nil end
  if race and rec.races and rec.races ~= 0 and (rec.races & bit(race)) == 0 then return nil end
  local main_job = player and player.main_job or 0
  local main_lvl = player and player.main_level or 0
  local sub_job = player and player.sub_job or 0
  local jobs = rec.jobs or 0
  local lvl = rec.level or 0
  if lvl > main_lvl then return nil end
  if main_job > 0 and jobs ~= 0 and (jobs & bit(main_job)) ~= 0 then
    return "main"
  end
  if sub_job > 0 and jobs ~= 0 and (jobs & bit(sub_job)) ~= 0 then
    return "sub"
  end
  return nil
end

--- Builds the sorted list of candidate items for `slot`.
function M.candidates(slot, filter_text, show_all)
  local p = M.H.player() or {}
  local me = M.H.me()
  local race = me and me.race or nil
  local eq = M.H.equipment()
  local cur = eq[slot]
  local q = filter_text and filter_text:lower() or ""
  if q == "" then q = nil end

  local out = {}
  for _, bag in ipairs(M.EQUIP_BAGS) do
    for _, it in ipairs(M.H.items(bag)) do
      local rec = M.H.item(it.id)
      if rec and rec.slots and (rec.slots & bit(slot)) ~= 0 then
        local kind = M.eligible(rec, p, race)
        if kind or show_all then
          local name = rec.name or ("Item #" .. tostring(it.id))
          local log_name = rec.log_name or ""
          if not q or name:lower():find(q, 1, true) or log_name:lower():find(q, 1, true) then
            local worn_here = cur and cur.bag == bag and cur.slot == it.slot and cur.id == it.id or false
            out[#out + 1] = {
              bag = bag,
              slot = it.slot,
              id = it.id,
              count = it.count or 1,
              name = name,
              level = rec.level or 0,
              kind = kind or "other",
              worn = worn_here,
              rec = rec,
            }
          end
        end
      end
    end
  end

  local rank = { main = 1, sub = 2, other = 3 }
  table.sort(out, function(a, b)
    if a.worn ~= b.worn then return a.worn end
    if a.kind ~= b.kind then return (rank[a.kind] or 9) < (rank[b.kind] or 9) end
    if a.level ~= b.level then return a.level > b.level end
    if a.name ~= b.name then return a.name < b.name end
    if a.bag ~= b.bag then return a.bag < b.bag end
    return a.slot < b.slot
  end)
  return out
end

function M.send_equip(slot, bag, index)
  M.H.inject(0x050, string.pack("BBBB", index, slot, bag, 0))
end

function M.send_unequip(slot)
  M.H.inject(0x050, string.pack("BBBB", 0, slot, 0, 0))
end

--- Parses `/equip <slot> <item>` (or `remove`/`none`/`off`) and sends c2s 0x050 if handled.
--- Returns true if handled, false otherwise.
function M.handle_equip_args(rest)
  local slot_word, item_name = rest:match("^%s*(%S+)%s+(.+)$")
  if not slot_word then return false end
  local slot = M.SLOT_KEYS[slot_word:lower()]
  if not slot then return false end

  item_name = item_name:gsub("^%s+", ""):gsub("%s+$", "")
  if item_name:sub(1, 1) == '"' and item_name:sub(-1) == '"' and #item_name >= 2 then
    item_name = item_name:sub(2, -2)
  end
  local lower = item_name:lower()
  if lower == "remove" or lower == "none" or lower == "off" or lower == "" then
    M.send_unequip(slot)
    return true
  end

  local p = M.H.player() or {}
  local me = M.H.me()
  local race = me and me.race or nil
  for _, bag in ipairs(M.EQUIP_BAGS) do
    for _, it in ipairs(M.H.items(bag)) do
      local rec = M.H.item(it.id)
      if rec and rec.slots and (rec.slots & bit(slot)) ~= 0 and M.eligible(rec, p, race) then
        local n = (rec.name or ""):lower()
        local ln = (rec.log_name or ""):lower()
        if n == lower or ln == lower then
          M.send_equip(slot, bag, it.slot)
          return true
        end
      end
    end
  end
  return false
end

return M
