-- Pack/sort lanes: consolidate same item id and group similar stacks (abjurations, shards, stones…).

local M = {}

local CAT = {
  abjuration = 10,
  shard = 15,
  cluster = 16,
  rema_stone = 17,
  job_card = 18,
  ancient = 20,
  currency_token = 25,
  crystal = 30,
  usable = 40,
  gear = 50,
  general = 90,
}

local GROUP_CATS = {
  [CAT.abjuration] = true,
  [CAT.shard] = true,
  [CAT.cluster] = true,
  [CAT.rema_stone] = true,
  [CAT.job_card] = true,
  [CAT.ancient] = true,
  [CAT.crystal] = true,
  [CAT.currency_token] = true,
}

local ANCIENT_NAME = {
  "beastcoin", "abyssite", "cruor", "lucid", "pawn", "azureos",
  "mollifier", "penetrator", "herder", "solicitous", "prowler",
}

local MOG_DEFAULT = { 1, 9, 2, 4 }
local MOG_BY_CAT = {
  [CAT.abjuration] = { 4, 9, 2, 1 },
  [CAT.shard] = { 2, 4, 9, 1 },
  [CAT.cluster] = { 2, 4, 9, 1 },
  [CAT.rema_stone] = { 4, 9, 2, 1 },
  [CAT.job_card] = { 9, 2, 4, 1 },
  [CAT.ancient] = { 4, 9, 2, 1 },
  [CAT.currency_token] = { 4, 9, 2, 1 },
  [CAT.crystal] = { 2, 4, 1, 9 },
}

local function lower(s)
  return (s or ""):lower()
end

local classify_cache = {}

function M.classify(id)
  local hit = classify_cache[id]
  if hit then return hit[1], hit[2] end
  local cat, sub = CAT.general, ""
  local r = res.item(id)
  if r then
    local name = r.name or ""
    local lname = lower(name)
    sub = name
    if name:find("^Abjuration") then
      cat, sub = CAT.abjuration, "abjuration"
    elseif lname:find(" shard", 1, true) or lname:match(" shard$") then
      cat, sub = CAT.shard, "shard"
    elseif lname:find(" cluster", 1, true) or lname:match(" cluster$") then
      cat, sub = CAT.cluster, "cluster"
    elseif lname:find("pluton", 1, true) or lname:find("beitetsu", 1, true) or lname:find("riftborn boulder", 1, true) then
      cat, sub = CAT.rema_stone, "rema_stone"
    elseif name:match("^P%. .+ Card$") or name:match("^M%. .+ Card$") then
      cat, sub = CAT.job_card, "job_card"
    else
      local ancient
      for _, bit in ipairs(ANCIENT_NAME) do
        if lname:find(bit, 1, true) then ancient = true break end
      end
      if ancient then
        cat, sub = CAT.ancient, "ancient"
      elseif r.kind == "currency" or name:find("^%d+ x ") then
        cat, sub = CAT.currency_token, "currency"
      elseif lname:find(" crystal", 1, true) or lname:match("^[a-z]+ crystal") then
        cat, sub = CAT.crystal, "crystal"
      elseif r.kind == "weapon" or r.kind == "armor" then
        cat, sub = CAT.gear, name
      elseif r.kind == "usable" then
        cat, sub = CAT.usable, name
      else
        cat, sub = CAT.general, name
      end
    end
  end
  classify_cache[id] = { cat, sub }
  return cat, sub
end

-- Returns grouped category id when items of that type should share a bag (nil otherwise).
function M.group_cat(id)
  local cat = M.classify(id)
  if GROUP_CATS[cat] then return cat end
end

function M.pack_lane(id)
  local cat = M.classify(id)
  if cat == CAT.usable then return "field" end
  if cat == CAT.gear then return nil end
  return "mog"
end

function M.sort_key(id)
  local cat, sub = M.classify(id)
  local r = res.item(id)
  local name = r and r.name or ""
  return { cat, sub, name, id }
end

function M.mog_dest_order(id)
  local cat = M.classify(id)
  return MOG_BY_CAT[cat] or MOG_DEFAULT
end

function M.same_group(id_a, id_b)
  if id_a == id_b then return true end
  local ca = M.classify(id_a)
  local cb = M.classify(id_b)
  if ca ~= cb then return false end
  return GROUP_CATS[ca] == true
end

return M