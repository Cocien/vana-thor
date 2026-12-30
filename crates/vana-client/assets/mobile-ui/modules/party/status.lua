-- Party status: buff icons; debuffs in row tooltips; timers from packets and optional Timers mod.

local Dur = require("modules.targets.duration")
local Pk = require("modules.status_packets")

local M = {}

local MAX_ROW = 7
local LIST_LAG = 3

local on = {} -- member id -> status id -> { landed, duration, remaining? }

local function format_time(secs)
  secs = math.max(0, math.floor(secs))
  if secs >= 3600 then
    return ("%dh"):format(math.min(99, math.floor(secs / 3600)))
  end
  return ("%d:%02d"):format(math.floor(secs / 60), secs % 60)
end

local DEBUFF = {}
for _, r in ipairs({ { 1, 21 }, { 28, 31 }, { 128, 149 }, { 156, 156 }, { 167, 168 }, { 174, 175 }, { 186, 186 },
  { 192, 194 }, { 223, 223 }, { 404, 404 }, { 540, 540 }, { 557, 567 } }) do
  for id = r[1], r[2] do DEBUFF[id] = true end
end

function M.is_debuff(status)
  return DEBUFF[status] == true
end

local function bag_for(mid)
  local b = on[mid]
  if not b then
    b = {}
    on[mid] = b
  end
  return b
end

local function put(mid, status)
  if not mid or mid == 0 or not status or status == 0 then return end
  bag_for(mid)[status] = { landed = clock(), duration = Dur.seconds(status) }
end

local function take(mid, status)
  local b = on[mid]
  if not b or not status then return end
  b[status] = nil
  if not next(b) then on[mid] = nil end
end

local function timers_left(mid, status)
  local ok, list = pcall(mods.call, "timers", "effects_on", mid)
  if not ok or not list then return nil end
  for _, e in ipairs(list) do
    if e.status == status and e.left and e.left > 0 then return e.left end
  end
  return nil
end

function M.on_action(a)
  for _, t in ipairs(a.targets or {}) do
    local mid = t.id
    if not mid or mid == 0 then goto next_target end
    Pk.apply_results(t.results,
      function(status) put(mid, status) end,
      function(status) take(mid, status) end)
    ::next_target::
  end
end

function M.on_battle_message(target, message, param1)
  if Pk.WORN[message] then take(target, param1) end
end

function M.sync()
  local me = game.player()
  local rem = {}
  if me then
    for _, b in ipairs(game.buffs()) do
      if b.id and b.remaining and b.remaining > 0 then rem[b.id] = b.remaining end
    end
  end
  local now = clock()
  for _, m in ipairs(game.party()) do
    local listed = {}
    local has_list = false
    for _, status in ipairs(m.buffs or {}) do
      if status ~= 0 and status ~= 0xffff then
        listed[status] = true
        has_list = true
      end
    end
    local bag = on[m.id]
    if bag then
      for status, e in pairs(bag) do
        local gone
        if has_list or (me and m.id == me.id) then
          gone = not listed[status] and (now - e.landed) >= LIST_LAG
        else
          -- No server list (trusts): only estimated wear times end an effect.
          gone = e.duration and e.duration > 0 and now - e.landed > e.duration + LIST_LAG
        end
        if gone then bag[status] = nil end
      end
      if not next(bag) then on[m.id] = nil end
    end
    if me and m.id == me.id then
      for status, remaining in pairs(rem) do
        local b = bag_for(m.id)
        local e = b[status]
        if not e then
          e = { landed = now, duration = Dur.seconds(status) }
          b[status] = e
        end
        e.remaining = remaining
      end
    end
  end
end

function M.tracked(member_id)
  local out = {}
  for status in pairs(on[member_id] or {}) do out[#out + 1] = status end
  table.sort(out)
  return out
end

function M.split(buffs)
  local deb, buf = {}, {}
  for _, id in ipairs(buffs or {}) do
    if id == 0 or id == 0xffff then goto skip end
    if M.is_debuff(id) then
      if #deb < MAX_ROW then deb[#deb + 1] = id end
    elseif #buf < MAX_ROW then
      buf[#buf + 1] = id
    end
    ::skip::
  end
  return deb, buf
end

function M.buffs_only(buffs)
  local _, buf = M.split(buffs)
  return buf
end

function M.tip(member_id, status_id)
  local title = res.status(status_id) or ("Status " .. tostring(status_id))
  if member_id then
    local me = game.player()
    if me and member_id == me.id then
      for _, b in ipairs(game.buffs()) do
        if b.id == status_id and b.remaining and b.remaining > 0 then
          local info = res.status_info(status_id)
          if not (info and info.untimed) then
            return title, ("%s left"):format(format_time(b.remaining))
          end
        end
      end
    end
    local tleft = timers_left(member_id, status_id)
    if tleft and tleft > 0 then
      return title, ("%s left"):format(format_time(tleft))
    end
  end
  local e = member_id and on[member_id] and on[member_id][status_id]
  if not e then return title, "" end
  if e.remaining and e.remaining > 0 then
    return title, ("%s left"):format(format_time(e.remaining))
  end
  local info = res.status_info(status_id)
  if info and info.untimed then
    return title, ("Up %s (no wear timer)"):format(format_time(clock() - e.landed))
  end
  if e.duration and e.duration > 0 then
    local left = e.landed + e.duration - clock()
    if left > 0 then
      return title, ("%s left (est.)"):format(format_time(left))
    end
    return title, "Should wear soon"
  end
  return title, ("Up %s"):format(format_time(clock() - e.landed))
end

function M.debuff_tip_lines(member_id, buffs)
  local deb = select(1, M.split(buffs))
  if #deb == 0 then return "" end
  local lines = {}
  for _, id in ipairs(deb) do
    local title, text = M.tip(member_id, id)
    if text and text ~= "" then
      lines[#lines + 1] = title .. " - " .. text
    else
      lines[#lines + 1] = title
    end
  end
  return table.concat(lines, "\n")
end

function M.tick_slice()
  local now = clock()
  local me = game.player()
  if me then
    for _, b in ipairs(game.buffs()) do
      if b.remaining and b.remaining > 0 then return math.floor(now) end
    end
  end
  for _, bag in pairs(on) do
    for _, e in pairs(bag) do
      if (e.remaining and e.remaining > 0) or (e.duration and e.duration > 0 and e.landed + e.duration > now) then
        return math.floor(now)
      end
    end
  end
  return ""
end

function M.sig(m)
  if not m.buffs or #m.buffs == 0 then return "" end
  return table.concat(m.buffs, ",")
end

function M.clear()
  on = {}
end

return M