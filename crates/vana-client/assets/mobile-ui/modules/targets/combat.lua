-- Who is fighting us, from action / damage packets (combat log source), with a short memory.

local M = {}

local TTL = 15
local PARTY_IDS_TTL = 1
local seen = {}
local party_cache, party_cache_at = nil, 0

local function party_ids()
  local now = clock()
  if party_cache and now - party_cache_at < PARTY_IDS_TTL then
    return party_cache
  end
  party_cache_at = now
  local me = game.player()
  if not me then
    party_cache = {}
    return party_cache
  end
  local out = { [me.id] = true }
  if me.pet then out[me.pet] = true end
  local masters = { [me.index] = true }
  for _, m in ipairs(game.party()) do
    out[m.id] = true
    if m.index then masters[m.index] = true end
  end
  for _, e in ipairs(game.entities({ distance = 50 }) or {}) do
    if e.master and masters[e.master] then out[e.id] = true end
  end
  party_cache = out
  return out
end

local function touch_mob(id)
  if id and id ~= 0 then seen[id] = clock() end
end

local function mob_hit_us(actor, target, party)
  local src = game.entity(actor)
  local tgt = game.entity(target)
  if not src or src.kind ~= "mob" then return end
  if not tgt then return end
  if party[target] or tgt.me or tgt.in_party or tgt.in_alliance or tgt.pet then
    touch_mob(actor)
  end
end

local function we_hit_mob(actor, target, party)
  if not party[actor] then return end
  local tgt = game.entity(target)
  if tgt and tgt.kind == "mob" then touch_mob(target) end
end

function M.on_action(a)
  if not a or not a.actor then return end
  local party = party_ids()
  for _, t in ipairs(a.targets or {}) do
    local tid = t.id
    if tid and tid ~= 0 then
      mob_hit_us(a.actor, tid, party)
      we_hit_mob(a.actor, tid, party)
    end
  end
end

function M.on_damage(actor, target, _)
  if not actor or not target then return end
  local party = party_ids()
  mob_hit_us(actor, target, party)
  we_hit_mob(actor, target, party)
end

function M.active()
  local now = clock()
  local out = {}
  for id, at in pairs(seen) do
    if now - at <= TTL then
      local e = game.entity(id)
      if e and e.kind == "mob" and e.hpp > 0 and e.status ~= 2 and e.status ~= 3 and not e.hidden then
        out[id] = true
      else
        seen[id] = nil
      end
    else
      seen[id] = nil
    end
  end
  return out
end

function M.clear()
  for k in pairs(seen) do seen[k] = nil end
  party_cache = nil
end

return M