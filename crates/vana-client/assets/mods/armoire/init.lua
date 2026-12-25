-- Armoire: Vanadreams Equipment frame allowing main-job and subjob-eligible gear via c2s 0x050.

local equip = require("src.equip")

local GRID = { { 0, 1, 2, 3 }, { 4, 9, 11, 12 }, { 5, 6, 13, 14 }, { 15, 10, 7, 8 } }
local CELL, GAP = 40, 4
local SIZE = 4 * CELL + 3 * GAP

local JOBS = {
  "WAR", "MNK", "WHM", "BLM", "RDM", "THF", "PLD", "DRK", "BST", "BRD", "RNG",
  "SAM", "NIN", "DRG", "SMN", "BLU", "COR", "PUP", "DNC", "SCH", "GEO", "RUN",
}

local is_open = false
local selected_slot = 0
local filter_text = ""
local current_rows = {}
local last_sig = nil
local typed_filter_id = nil

local function slot_at(x, y)
  for r, row in ipairs(GRID) do
    for c, s in ipairs(row) do
      local px, py = (c - 1) * (CELL + GAP), (r - 1) * (CELL + GAP)
      if x >= px and x < px + CELL and y >= py and y < py + CELL then
        return s
      end
    end
  end
  return nil
end

local function item_count(bag, slot)
  for _, it in ipairs(game.items(bag) or {}) do
    if it.slot == slot then return it.count end
  end
  return nil
end

local function job_line()
  local p = game.player() or {}
  local m = JOBS[p.main_job or 0] or "???"
  local ml = p.main_level or 0
  local line = string.format("%s%d", m, ml)
  if (p.sub_job or 0) > 0 then
    line = line .. string.format("/%s%d", JOBS[p.sub_job] or "???", p.sub_level or 0)
  end
  return line .. "  —  Slot: " .. (equip.SLOTS[selected_slot] or tostring(selected_slot))
end

local function draw_grid()
  local out = {}
  local eq = game.equipment() or {}
  local p = game.player() or {}
  local me = p.id and game.entity(p.id) or nil
  local race = me and me.race or nil

  for r, row in ipairs(GRID) do
    for c, s in ipairs(row) do
      local x, y = (c - 1) * (CELL + GAP), (r - 1) * (CELL + GAP)
      local e = eq[s]
      local rec = e and e.id and res.item(e.id) or nil
      local kind = rec and equip.eligible(rec, p, race) or nil

      out[#out + 1] = { type = "rect", x = x, y = y, w = CELL, h = CELL, colour = { 0, 0, 0, 110 } }

      local border = { 160, 150, 120, 110 }
      local lw = 1
      if s == selected_slot then
        border = { 240, 200, 80, 230 }
        lw = 2
      elseif kind == "sub" then
        border = { 100, 195, 255, 210 }
        lw = 1.5
      end
      out[#out + 1] = { type = "rect", x = x, y = y, w = CELL, h = CELL, line = lw, colour = border }

      if e and e.id then
        out[#out + 1] = { type = "icon", kind = "item", id = e.id, x = x + 3, y = y + 3, size = CELL - 6 }
        if s == 3 then
          local n = item_count(e.bag, e.slot)
          if n and n > 1 then
            out[#out + 1] = {
              type = "text", x = x + CELL - 3, y = y + CELL - 13,
              text = tostring(n), align = "right", size = 0.85, colour = { 255, 255, 255, 255 }, outline = { 0, 0, 0, 220 },
            }
          end
        end
        if kind == "sub" then
          out[#out + 1] = {
            type = "text", x = x + 3, y = y + 2,
            text = "SJ", size = 0.75, font = "bold", colour = { 120, 210, 255, 255 }, outline = { 0, 0, 0, 220 },
          }
        end
        local title = (rec and rec.name) or ("Item #" .. tostring(e.id))
        local tip_text = equip.SLOTS[s] .. (kind == "sub" and " (Subjob)" or "")
        if rec and rec.level and rec.level > 0 then
          tip_text = tip_text .. "  Lv." .. tostring(rec.level)
        end
        if rec and rec.description and rec.description ~= "" then
          tip_text = tip_text .. "\n" .. rec.description
        end
        out[#out + 1] = {
          type = "tip", x = x, y = y, w = CELL, h = CELL,
          title = title, text = tip_text, icon = { kind = "item", id = e.id },
        }
      else
        out[#out + 1] = {
          type = "text", x = x + CELL / 2, y = y + CELL / 2 - 6,
          text = equip.SLOTS[s], align = "center", size = 0.8, colour = { 150, 150, 150, 160 },
        }
        out[#out + 1] = {
          type = "tip", x = x, y = y, w = CELL, h = CELL,
          title = equip.SLOTS[s], text = "Empty — left-click to browse, right-click to unequip.",
        }
      end
    end
  end
  return out
end

local function build_list_rows()
  local show_all = settings.get("show_all_jobs")
  current_rows = equip.candidates(selected_slot, filter_text, show_all)
  local rows = {}
  for _, item in ipairs(current_rows) do
    local tag = ""
    local colour = nil
    if item.worn then
      tag = " [Worn]"
      colour = { 140, 235, 140, 255 }
    elseif item.kind == "sub" then
      tag = " [SJ]"
      colour = { 120, 210, 255, 255 }
    elseif item.kind == "other" then
      tag = " [Other]"
      colour = { 155, 155, 155, 255 }
    end
    local bag_label = equip.BAG_NAMES[item.bag] or tostring(item.bag)
    local lvl_label = item.level > 0 and ("Lv." .. tostring(item.level)) or "All"
    local desc = (item.rec and item.rec.description) or ""
    rows[#rows + 1] = {
      item.name .. tag,
      lvl_label,
      bag_label,
      icon = { kind = "item", id = item.id },
      colour = colour,
      hover = {
        title = item.name,
        text = lvl_label .. " • " .. bag_label .. (desc ~= "" and ("\n" .. desc) or ""),
        icon = { kind = "item", id = item.id },
      },
    }
  end
  if #rows == 0 then
    rows[1] = { "(no matching gear)", "", "" }
  end
  return rows
end

local function refresh()
  if not is_open then return end
  ui.update("armoire", "header", { text = job_line() })
  ui.update("armoire", "grid", { draw = draw_grid() })
  ui.update("armoire", "gear", { rows = build_list_rows() })
end

local function open_window()
  is_open = true
  ui.window("armoire", {
    title = "Armoire",
    width = 540,
    help = "Vanadreams equipment frame: click a slot to list main & subjob gear, right-click a slot to unequip.",
    elements = {
      { type = "text", id = "header", text = job_line() },
      { type = "canvas", id = "grid", w = SIZE, h = SIZE, draw = draw_grid(), float = "right" },
      { type = "input", id = "filter", label = "Filter", text = filter_text, filter = true },
      {
        type = "list", id = "gear", height = 9,
        columns = {
          { title = "Item", width = 185 },
          { title = "Lv", width = 44, align = "right" },
          { title = "Bag", width = 36, align = "right" },
        },
        rows = build_list_rows(),
      },
      { type = "buttons", id = "actions", items = { "Unequip Slot", "Refresh" } },
    },
  })
  ui.on("armoire", function(_, ev)
    if ev.kind == "close" then
      is_open = false
      return
    end
    if ev.id == "grid" and ev.kind == "click" then
      local s = slot_at(ev.x, ev.y)
      if s then
        if ev.button == "right" then
          equip.send_unequip(s)
        else
          selected_slot = s
          refresh()
        end
      end
    elseif ev.id == "filter" and (ev.kind == "edit" or ev.kind == "change") then
      filter_text = ev.text or ""
      refresh()
    elseif ev.id == "gear" and ev.kind == "select" then
      local item = current_rows[ev.index]
      if item then
        if item.worn then
          equip.send_unequip(selected_slot)
        else
          equip.send_equip(selected_slot, item.bag, item.slot)
        end
      end
    elseif ev.id == "actions" and ev.kind == "press" then
      if ev.index == 1 then
        equip.send_unequip(selected_slot)
      elseif ev.index == 2 then
        refresh()
      end
    end
  end)
  ui.open("armoire")
end

local function close_window()
  is_open = false
  ui.close("armoire")
end

local function equip_signature()
  local eq = game.equipment() or {}
  local t = { tostring(selected_slot) }
  for s = 0, 15 do
    local e = eq[s]
    t[#t + 1] = e and e.id and (e.bag .. ":" .. e.slot .. ":" .. e.id) or "-"
  end
  return table.concat(t, ",")
end

commands.register("armoire", function(...)
  local args = { ... }
  local sub = (args[1] or ""):lower()
  if sub == "" or sub == "toggle" then
    if is_open then close_window() else open_window() end
  elseif sub == "open" then
    open_window()
  elseif sub == "close" then
    close_window()
  elseif sub == "equip" then
    local rest = table.concat(args, " ", 2)
    if not equip.handle_equip_args(rest) then
      chat.add("Armoire: could not match slot or eligible item.")
    end
  else
    chat.add("Armoire: //armoire [open|close|toggle|equip <slot> <item>]")
  end
end)

local function sync_typed_filter()
  if settings.get("intercept_equip") then
    if not typed_filter_id then
      typed_filter_id = filters.typed(function(line)
        local cmd, rest = line:match("^(/%S+)%s+(.+)$")
        if not cmd or cmd:lower() ~= "/equip" then return nil end
        if equip.handle_equip_args(rest) then
          return false
        end
        return nil
      end)
    end
  elseif typed_filter_id then
    filters.off(typed_filter_id)
    typed_filter_id = nil
  end
end

sync_typed_filter()

for _, ev_name in ipairs({ "item_add", "item_remove", "item_change", "job_change", "level_up", "level_down" }) do
  events.on(ev_name, function()
    if is_open then refresh() end
  end)
end

events.on("settings_changed", function()
  sync_typed_filter()
  if is_open then refresh() end
end)

timer.every(0.5, function()
  if not is_open then return end
  local sig = equip_signature()
  if sig ~= last_sig then
    last_sig = sig
    refresh()
  end
end)
