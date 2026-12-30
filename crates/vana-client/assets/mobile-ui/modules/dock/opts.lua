local U = require("modules.dock.util")

local WIN = "mui_dock_opts"
local PIN_LIST = "pins"
local CMD_LIST = "cmds"
local IN_LABEL = "lbl"
local IN_LINE = "line"
local IN_BAGS = "n_bags"
local IN_CONFIG = "n_cfg"
local BTN_ROW = "btns"

local hooked, built
local hooks = {}
local pick_meta = {}

local function pins_rows(pins)
  local rows = {}
  for _, p in ipairs(pins) do
    rows[#rows + 1] = ("%s  →  %s"):format(p.label or "?", p.line or "")
  end
  if #rows == 0 then rows[1] = "(no add-on buttons yet)" end
  return rows
end

local function command_rows()
  local rows = {}
  pick_meta = {}
  for _, info in ipairs(mods.installed()) do
    if not info.loaded or info.id == mod.id then goto skip end
    for _, cmd in ipairs(info.commands or {}) do
      local line = "//" .. cmd
      rows[#rows + 1] = ("%s  (%s)"):format(line, info.name or info.id)
      pick_meta[#pick_meta + 1] = {
        line = line,
        label = (#cmd > 8 and cmd:sub(1, 8) or cmd),
        tip = info.name or info.id,
      }
    end
    ::skip::
  end
  if #rows == 0 then rows[1] = "(no other loaded mods with commands)" end
  return rows
end

local function build_elements()
  local n = hooks.get_fixed_labels()
  local els = {
    { type = "text", text = "Click this window once if typing goes to the game.", dim = true },
    { type = "text", text = "Main bar button names", dim = true },
  }
  if settings.get("mod_bags") then
    els[#els + 1] = { type = "input", id = IN_BAGS, label = "Bags button", text = n.bags, max = 12 }
  end
  els[#els + 1] = { type = "input", id = IN_CONFIG, label = "Config button", text = n.config, max = 12 }
  els[#els + 1] = { type = "separator" }
  els[#els + 1] = { type = "input", id = IN_LABEL, label = "Add-on button label", text = "", max = 12 }
  els[#els + 1] = { type = "input", id = IN_LINE, label = "Command", text = "", max = 64, filter = true }
  els[#els + 1] = {
    type = "buttons", id = BTN_ROW, label = "", items = {
      "Save bar names", "Add button", "Update selected", "Remove selected",
      "Mobile UI settings", "Client Mods window",
    },
  }
  els[#els + 1] = { type = "separator" }
  els[#els + 1] = { type = "text", text = "Add-on buttons", dim = true }
  els[#els + 1] = { type = "list", id = PIN_LIST, rows = pins_rows(hooks.get_pins()), height = 5, at = 1 }
  els[#els + 1] = { type = "separator" }
  els[#els + 1] = { type = "text", text = "Loaded mod commands (select, then Add)", dim = true }
  els[#els + 1] = { type = "list", id = CMD_LIST, rows = command_rows(), height = 8, at = 1 }
  return els
end

local function ensure_window()
  if built then return end
  built = true
  ui.window(WIN, {
    title = "Bar options",
    width = 400,
    help = "Pins run when you tap a bar button. Turn on Scan loaded mod commands in Mobile UI settings to auto-add known window shortcuts.",
    elements = build_elements(),
  })
end

local function refresh_lists(pins)
  ui.update(WIN, PIN_LIST, { rows = pins_rows(pins), at = 1 })
  ui.update(WIN, CMD_LIST, { rows = command_rows(), at = 1 })
end

local function sync_fixed_inputs()
  local n = hooks.get_fixed_labels()
  if settings.get("mod_bags") then
    ui.update(WIN, IN_BAGS, { text = n.bags })
  end
  ui.update(WIN, IN_CONFIG, { text = n.config })
end

local function save_fixed_names()
  local labels = hooks.get_fixed_labels()
  if settings.get("mod_bags") then
    labels.bags = U.trim(ui.get(WIN, IN_BAGS).text)
    if labels.bags == "" then labels.bags = "Bags" end
  end
  labels.config = U.trim(ui.get(WIN, IN_CONFIG).text)
  if labels.config == "" then labels.config = "Config" end
  hooks.set_fixed_labels(labels)
  hooks.refresh()
  sync_fixed_inputs()
end

local function read_new_pin()
  local label = U.trim(ui.get(WIN, IN_LABEL).text)
  local line = U.slash_cmd(ui.get(WIN, IN_LINE).text)
  if label == "" or line == "" then return end
  return label, line
end

local function set_pins_and_refresh(pins)
  hooks.set_pins(pins)
  hooks.refresh()
  refresh_lists(pins)
end

local function hook_once()
  if hooked then return end
  hooked = true
  ui.on(WIN, function(_, e)
    if e.kind == "select" and e.id == CMD_LIST then
      local m = pick_meta[e.index]
      if m then
        ui.update(WIN, IN_LINE, { text = m.line })
        ui.update(WIN, IN_LABEL, { text = m.label })
      end
      return
    end
    if e.kind == "select" and e.id == PIN_LIST then
      local p = hooks.get_pins()[e.index]
      if p then
        ui.update(WIN, IN_LABEL, { text = p.label or "" })
        ui.update(WIN, IN_LINE, { text = p.line or "" })
      end
      return
    end
    if e.kind ~= "press" or e.id ~= BTN_ROW then return end

    local pins = hooks.get_pins()
    if e.index == 1 then
      save_fixed_names()
    elseif e.index == 2 then
      local label, line = read_new_pin()
      if label then
        pins[#pins + 1] = { label = label, line = line }
        set_pins_and_refresh(pins)
      end
    elseif e.index == 3 then
      local at = ui.get(WIN, PIN_LIST).at
      local label, line = read_new_pin()
      if at and at >= 1 and at <= #pins and label then
        pins[at] = { label = label, line = line }
        set_pins_and_refresh(pins)
      end
    elseif e.index == 4 then
      local at = ui.get(WIN, PIN_LIST).at
      if at and at >= 1 and at <= #pins then
        table.remove(pins, at)
        set_pins_and_refresh(pins)
      end
    elseif e.index == 5 then
      commands.run("/lua settings " .. mod.id)
    elseif e.index == 6 then
      commands.run("/lua mods")
    end
  end)
end

local M = {}

function M.setup(h)
  hooks = h
end

function M.open()
  hook_once()
  ensure_window()
  refresh_lists(hooks.get_pins())
  sync_fixed_inputs()
  ui.open(WIN)
end

function M.close()
  ui.close(WIN)
end

function M.reset()
  built = false
end

return M