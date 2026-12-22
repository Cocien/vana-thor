-- Find items related to R/E/M/A (and ergon) upgrades from name + description heuristics.
-- Run //mui-rema-scan in-game; writes data/rema_materials_scan.tsv in the mod data folder.

local M = {}

local OUT = "data/rema_materials_scan.tsv"
local YIELD_EVERY = 320

local function lower(s)
  return (s or ""):lower()
end

-- Each rule: id, label, matches(name, description, record) -> boolean
local RULES = {
  {
    id = "oboro_stone",
    label = "Oboro i119 stones (Pluton / Beitetsu / Riftborn Boulder)",
    match = function(n, d)
      return n:find("pluton", 1, true) or n:find("beitetsu", 1, true) or n:find("riftborn boulder", 1, true)
    end,
  },
  {
    id = "oboro_case",
    label = "Cases of i119 stones",
    match = function(n)
      return n:find("case of pluton", 1, true) or n:find("case of beitetsu", 1, true)
        or n:find("case of riftborn", 1, true)
    end,
  },
  {
    id = "heroism",
    label = "Dynamis - Divergence aug (Heroism)",
    match = function(n)
      return n:find("heroism crystal", 1, true) or n:find("heroism aggregate", 1, true)
    end,
  },
  {
    id = "dynamis_currency",
    label = "Dynamis currency (Lithos / Phobos / Triot / …)",
    match = function(n)
      return n:find(" lithos", 1, true) or n:find(" phobos", 1, true) or n:find(" triot", 1, true)
        or n:find(" meat", 1, true) or n:find(" oxblood", 1, true)
    end,
  },
  {
    id = "dynamis_material",
    label = "Dynamis - Divergence craft mats",
    match = function(n, d)
      return d:find("dynamis", 1, true) and (d:find("divergence", 1, true) or d:find("volte", 1, true))
    end,
  },
  {
    id = "magian",
    label = "Trial of the Magian",
    match = function(n, d)
      return n:find("magian", 1, true) or d:find("trial of the magian", 1, true)
        or n:find("trial t", 1, true) or n:find("trial s", 1, true)
    end,
  },
  {
    id = "relic_currency",
    label = "Relic / Dynamis upgrade currency",
    match = function(n)
      return n:find("forgotten ", 1, true) or n:find("vortex", 1, true) or n:find("luminian", 1, true)
        or n:find("phuabo", 1, true) or n:find("penumbr", 1, true)
    end,
  },
  {
    id = "empyrean_material",
    label = "Empyrean weapon materials",
    match = function(n, d)
      return n:find("cinder", 1, true) and d:find("empyrean", 1, true)
        or (n:find("key", 1, true) and n:find("sliver", 1, true))
        or (d:find("magian trial", 1, true) and d:find("empyrean", 1, true))
    end,
  },
  {
    id = "mythic_material",
    label = "Mythic weapon materials",
    match = function(n, d)
      return n:find("cinquedezza", 1, true) or n:find("primarium", 1, true)
        or (d:find("mythic weapon", 1, true) and not d:find("empyrean", 1, true))
    end,
  },
  {
    id = "aeonic_material",
    label = "Aeonic / Unity weapon materials",
    match = function(n, d)
      return d:find("aeonic", 1, true) or d:find("unity weapon", 1, true)
        or n:find("escha", 1, true) and (n:find("bead", 1, true) or n:find("sliver", 1, true))
    end,
  },
  {
    id = "abjuration",
    label = "Abjuration (gear reforging)",
    match = function(n)
      return n:find("^abjuration", 1, true)
    end,
  },
  {
    id = "oboro_text",
    label = "Description mentions Oboro / ultimate weapon upgrade",
    match = function(_, d)
      return d:find("oboro", 1, true) or d:find("ultimate weapon", 1, true)
        or d:find("reforging", 1, true) or d:find("reinforcement point", 1, true)
    end,
  },
}

function M.classify_id(id)
  local r = res.item(id)
  if not r or not r.name or r.name == "" then return nil end
  local n, d = lower(r.name), lower(r.description)
  local tags = {}
  for _, rule in ipairs(RULES) do
    if rule.match(n, d, r) then tags[#tags + 1] = rule.id end
  end
  if #tags == 0 then return nil end
  return tags, r
end

function M.scan()
  local by_tag = {}
  local rows = {}
  for id = 1, 65534 do
    if id % YIELD_EVERY == 0 then sleep(0) end
    local tags, r = M.classify_id(id)
    if tags then
      local tag_s = table.concat(tags, ",")
      rows[#rows + 1] = { id = id, name = r.name, tags = tag_s, kind = r.kind or "" }
      for _, t in ipairs(tags) do
        by_tag[t] = (by_tag[t] or 0) + 1
      end
    end
  end
  table.sort(rows, function(a, b)
    if a.tags ~= b.tags then return a.tags < b.tags end
    if a.name ~= b.name then return a.name < b.name end
    return a.id < b.id
  end)
  return rows, by_tag
end

function M.run(to_chat)
  local rows, by_tag = M.scan()
  local lines = {
    "# id\tname\tkind\ttags",
    ("# scanned %s — retail-style heuristics; review on your server"):format(os.date("%Y-%m-%d %H:%M")),
  }
  for _, row in ipairs(rows) do
    lines[#lines + 1] = ("%d\t%s\t%s\t%s"):format(row.id, row.name:gsub("\t", " "), row.kind, row.tags)
  end
  fs.write(OUT, table.concat(lines, "\n") .. "\n")
  if to_chat then
    chat.add(("Mobile UI: REMA scan — %d items, written to %s"):format(#rows, OUT), { colour = 0x8b })
    local summary = {}
    for _, rule in ipairs(RULES) do
      local n = by_tag[rule.id] or 0
      if n > 0 then summary[#summary + 1] = ("%s: %d"):format(rule.label, n) end
    end
    for _, line in ipairs(summary) do chat.add(line, { colour = 0x8b }) end
  end
  return rows, OUT
end

return M