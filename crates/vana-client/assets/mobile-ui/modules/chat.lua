-- Chat log in a dockable window: channel tabs and scroll back.

local WIN = "mui_chat"
local MAX = 600
local DEDUPE = 0.2

local TAB_NAMES = { "All", "Say", "Party", "Tell", "Battle" }

local MODES = {
  say = 9, shout = 10, yell = 11, tell = 12, party = 13, linkshell = 14, emote = 15,
}
local TAB_MODE = { nil, MODES.say, MODES.party, MODES.tell, "battle" }

local KIND_MODE = { [0] = 9, [1] = 10, [0x1a] = 11, [3] = 12, [4] = 13, [5] = 14, [0x1b] = 14 }

local active, native_hidden, hooked
local filter_id, battle_id
local buffer = {}
local seen = {}
local tab_at = 1
local list_at = 1
local follow = true
local list_height
local dirty
local line_synced = ""
local line_was_open = false

local TAB_PREFIX = { "", "/s ", "/p ", "/t ", "" }

local function hide_native(want)
  if not settings.get("chat_hide_native") then want = false end
  if want then
    ui.native.hide("log", true)
    ui.native.hide("chat", true)
    native_hidden = true
  elseif native_hidden then
    ui.native.hide("log", false)
    ui.native.hide("chat", false)
    native_hidden = nil
  end
end

local function enforce_native_hidden()
  if not active or not settings.get("chat_hide_native") then return end
  if not ui.native.hidden("log") then ui.native.hide("log", true) end
  if not ui.native.hidden("chat") then ui.native.hide("chat", true) end
end

local function display_line(line)
  if not line or line == "" then return "" end
  local ok, t = pcall(function() return text.strip(text.plain(line)) end)
  if ok and t and t ~= "" then return t end
  return text.strip(line)
end

local function push(text, mode, battle)
  text = display_line(text)
  if text == "" then return end
  local now = clock()
  if seen[text] and now - seen[text] < DEDUPE then return end
  seen[text] = now
  buffer[#buffer + 1] = { text = text, mode = mode, battle = battle and true or false }
  while #buffer > MAX do table.remove(buffer, 1) end
  dirty = true
end

local function tab_match(e, tab)
  local m = TAB_MODE[tab]
  if m == nil then return true end
  if m == "battle" then return e.battle end
  return not e.battle and e.mode == m
end

local function filtered_rows()
  local rows = {}
  for _, e in ipairs(buffer) do
    if tab_match(e, tab_at) then rows[#rows + 1] = e.text end
  end
  return rows
end

local function list_visible()
  return math.max(4, math.min(20, settings.get("chat_rows") or 12))
end

local function window_elements(rows, at)
  local h = list_visible()
  return {
    { type = "tabs", id = "tabs", items = TAB_NAMES, at = tab_at },
    { type = "list", id = "lines", rows = rows, height = h, at = at },
    {
      type = "input", id = "line", label = "Say", text = "", max = 150, filter = true,
      tip = "Type here; Enter sends. Matches the game's chat line.",
    },
  }
end

local function scroll_at(rows)
  local n = #rows
  if n == 0 then return 1 end
  if follow then return math.max(1, n) end
  return math.max(1, math.min(list_at, n))
end

local function open_window(rows, at)
  list_height = list_visible()
  ui.window(WIN, {
    edge = true, grow = "up", resize = true, title = "Chat", width = 420,
    elements = window_elements(rows, at),
  })
  ui.open(WIN)
end

local function refresh()
  if not active then return end
  local rows = filtered_rows()
  local at = scroll_at(rows)
  list_at = at
  if not ui.is_open(WIN) then
    open_window(rows, at)
    return
  end
  local h = list_visible()
  if h ~= list_height then
    open_window(rows, at)
    return
  end
  ui.update(WIN, "lines", { rows = rows, at = at, height = h })
  ui.update(WIN, "tabs", { at = tab_at })
end

local function hook_window()
  if hooked then return end
  hooked = true
  ui.on(WIN, function(_, e)
    if not active then return end
    if e.kind == "set" and e.id == "tabs" then
      tab_at = e.index
      follow = true
      list_at = 1
      dirty = true
      return
    end
    if e.kind == "set" and e.id == "lines" then
      list_at = e.index or 1
      local rows = filtered_rows()
      local tail = math.max(1, #rows - list_height + 1)
      follow = list_at >= tail
      return
    end
    if e.kind == "edit" and e.id == "line" then
      local t = e.text or ""
      chat.set_line(t, true)
      line_synced = t
      return
    end
    if e.kind == "change" and e.id == "line" then
      local t = (e.text or ""):match("^%s*(.-)%s*$") or ""
      if t ~= "" then
        commands.run(t)
      end
      chat.set_line("", false)
      line_synced = ""
      ui.update(WIN, "line", { text = "" })
    end
  end)
end

local function sync_chat_line()
  if not active then return end
  local cl = chat.line()
  if ui.is_open(WIN) then
    local text = cl.open and cl.text or ""
    if text ~= line_synced then
      ui.update(WIN, "line", { text = text })
      line_synced = text
    end
    if cl.open and not line_was_open then
      local pre = TAB_PREFIX[tab_at]
      if pre ~= "" and cl.text == "" then
        chat.set_line(pre, true)
        line_synced = pre
        ui.update(WIN, "line", { text = pre })
      end
    end
  end
  line_was_open = cl.open
end

local function install_filters()
  if not filter_id then
    filter_id = filters.chat(function(line, mode, battle)
      if not active then return nil end
      push(line, mode, battle)
      return nil
    end)
  end
  if not battle_id then
    battle_id = filters.battle(function(m)
      if not active then return nil end
      for _, line in ipairs(m.lines or {}) do
        push(line, nil, true)
      end
      return nil
    end)
  end
end

local function remove_filters()
  if filter_id then
    filters.off(filter_id)
    filter_id = nil
  end
  if battle_id then
    filters.off(battle_id)
    battle_id = nil
  end
end

local function tick()
  if not active then return end
  enforce_native_hidden()
  sync_chat_line()
  if dirty then
    dirty = false
    refresh()
  end
end

local M = {}

function M.enable()
  active = true
  install_filters()
  hide_native(true)
  hook_window()
  dirty = true
  tick()
end

function M.disable()
  active = false
  remove_filters()
  hide_native(false)
  chat.set_line("", false)
  ui.close(WIN)
  buffer, seen = {}, {}
  tab_at, list_at, follow = 1, 1, true
  line_synced, line_was_open = "", false
  dirty = false
end

events.on("chat_message", function(msg, sender, kind)
  if not active then return end
  local row = sender ~= "" and (sender .. ": " .. msg) or msg
  push(row, KIND_MODE[kind] or kind, false)
end)

events.on("frame", tick)
events.on("settings_changed", function()
  if active and (settings.get("chat_rows") or 12) ~= list_height then dirty = true end
end)

return M