-- Status effects on mobs we are fighting, from action / battle_message packets.

local Dur = require("modules.targets.duration")
local Pk = require("modules.status_packets")

local M = {}

local DEFEATED = { [6] = true, [20] = true, [97] = true }

local on = {}

local function format_mmss(secs)
  secs = math.max(0, math.floor(secs))
  return ("%d:%02d"):format(math.floor(secs / 60), secs % 60)
end

local function put(target, status)
  if not target or target == 0 or not status or status == 0 then return end
  local bag = on[target]
  if not bag then
    bag = {}
    on[target] = bag
  end
  bag[status] = { landed = clock(), duration = Dur.seconds(status) }
end

local function take(target, status)
  local bag = on[target]
  if not bag then return end
  bag[status] = nil
  if not next(bag) then on[target] = nil end
end

function M.on_action(a)
  for _, t in ipairs(a.targets or {}) do
    local tid = t.id
    if not tid or tid == 0 then goto next end
    Pk.apply_results(t.results,
      function(status) put(tid, status) end,
      function(status) take(tid, status) end)
    ::next::
  end
end

function M.on_battle_message(target, message, param1)
  if Pk.WORN[message] then
    take(target, param1)
  elseif DEFEATED[message] then
    on[target] = nil
  end
end

function M.ids(target_id, max_n)
  local out = {}
  local bag = on[target_id]
  if bag then
    for status in pairs(bag) do out[#out + 1] = status end
  end
  table.sort(out)
  while #out > max_n do table.remove(out) end
  return out
end

function M.tip(target_id, status_id)
  local title = res.status(status_id) or ("Status " .. tostring(status_id))
  local bag = on[target_id]
  local e = bag and bag[status_id]
  if not e or not e.landed then return title, "" end
  local info = res.status_info(status_id)
  if info and info.untimed then
    return title, ("Up %s (no wear timer)"):format(format_mmss(clock() - e.landed))
  end
  if e.duration and e.duration > 0 then
    local left = e.landed + e.duration - clock()
    if left > 0 then
      return title, ("%s left (est.)"):format(format_mmss(left))
    end
    return title, "Should wear off soon"
  end
  return title, ("Up %s (wear time unknown)"):format(format_mmss(clock() - e.landed))
end

function M.tick_slice()
  local now = clock()
  for _, bag in pairs(on) do
    for _, e in pairs(bag) do
      if e.duration and e.duration > 0 and e.landed + e.duration > now then
        return math.floor(now)
      end
    end
  end
  return ""
end

function M.clear()
  for k in pairs(on) do on[k] = nil end
end

return M