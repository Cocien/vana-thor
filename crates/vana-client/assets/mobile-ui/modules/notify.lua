-- Party and trade requests: modal pop-up with accept, decline, and a timeout.
-- Party: stock party_invite + join/decline. Trade: s2c 0x021 via packets.read; accept opens main-menu Trade.

local WIN = "mui_notify"
local BODY, TIMER, BTNS = "body", "time", "act"

local active
local hooked
local showing
local wait_q = {}
local trade_hook
local pending_trade

local open_current
local close_alert
local accept

local function timeout_secs()
  local n = settings.get("notify_timeout")
  if type(n) ~= "number" then n = 60 end
  return math.max(5, math.min(300, math.floor(n)))
end

local function kind_label(req)
  if req.kind == "trade" then return "Trade request" end
  if req.detail == "alliance" then return "Alliance invite" end
  return "Party invite"
end

local function body_text(req)
  local who = req.from ~= "" and req.from or "Someone"
  if req.kind == "trade" then
    return ("%s wishes to trade with you."):format(who)
  end
  if req.detail == "alliance" then
    return ("%s invites you to an alliance."):format(who)
  end
  return ("%s invites you to a party."):format(who)
end

local function hook_once()
  if hooked then return end
  hooked = true
  ui.on(WIN, function(_, e)
    if not active or not showing then return end
    if e.id == BTNS and (e.kind == "press" or e.kind == "set") then
      if e.index == 1 then accept()
      elseif e.index == 2 then close_alert(showing.kind == "party") end
      return
    end
    if e.kind == "close" then
      close_alert(showing.kind == "party")
    end
  end)
end

open_current = function()
  if showing or #wait_q == 0 then return end
  showing = table.remove(wait_q, 1)
  local total = showing.total
  hook_once()
  ui.window(WIN, {
    modal = true,
    width = 320,
    title = kind_label(showing),
    elements = {
      { type = "text", id = BODY, text = body_text(showing) },
      { type = "gauge", id = TIMER, label = "Time left", value = 1, text = ("%ds"):format(total),
        kind = "recast" },
      { type = "buttons", id = BTNS, label = "", items = { "Accept", "Decline" } },
    },
  })
  ui.open(WIN)
end

close_alert = function(decline_party)
  if not showing then return end
  if decline_party then
    pcall(actions.decline)
  end
  showing = nil
  ui.close(WIN)
  open_current()
end

accept = function()
  if not showing then return end
  local kind = showing.kind
  if kind == "party" then
    pcall(actions.join)
  elseif kind == "trade" then
    pcall(actions.open_menu, "trade")
  end
  showing = nil
  ui.close(WIN)
  open_current()
end

local function enqueue(kind, from, detail)
  from = from or ""
  for _, req in ipairs(wait_q) do
    if req.kind == kind and req.from == from then return end
  end
  if showing and showing.kind == kind and showing.from == from then return end
  local total = timeout_secs()
  wait_q[#wait_q + 1] = { kind = kind, from = from, detail = detail, expires = clock() + total, total = total }
  open_current()
end

local function trade_name_from_packet(p)
  local d = p.data
  if #d < 10 then return "" end
  local id = string.unpack("<I4", d, 5)
  local e = game.entity(id)
  return (e and e.name) or ""
end

local function ensure_trade_hook()
  if trade_hook or not packets or not packets.on_in then return end
  trade_hook = packets.on_in(0x021, function(p)
    if not active or not settings.get("notify_trade") then return end
    pending_trade = trade_name_from_packet(p)
  end)
end

local function clear_trade_hook()
  if trade_hook and packets and packets.off then
    packets.off(trade_hook)
  end
  trade_hook = nil
  pending_trade = nil
end

local next_gauge = 0

local function tick()
  if not active then return end
  if pending_trade ~= nil then
    local name = pending_trade
    pending_trade = nil
    if settings.get("notify_trade") then
      enqueue("trade", name, nil)
    end
  end
  if not showing and #wait_q > 0 then open_current() end
  if not showing then return end
  local left = showing.expires - clock()
  if left <= 0 then
    close_alert(showing.kind == "party")
    return
  end
  local now = clock()
  if now < next_gauge then return end
  next_gauge = now + 0.1
  if ui.is_open(WIN) then
    local frac = left / showing.total
    ui.update(WIN, TIMER, { value = frac, text = ("%ds"):format(math.ceil(left)) })
  end
end

local M = {}

function M.enable()
  active = true
  ensure_trade_hook()
end

function M.disable()
  active = false
  wait_q = {}
  pending_trade = nil
  clear_trade_hook()
  if showing then
    showing = nil
    ui.close(WIN)
  end
end

events.on("frame", tick)
events.on("party_invite", function(from, kind)
  if not active or not settings.get("notify_party") then return end
  enqueue("party", from, kind)
end)
events.on("zone_change", function()
  wait_q = {}
  pending_trade = nil
  if showing then
    showing = nil
    ui.close(WIN)
  end
end)

return M