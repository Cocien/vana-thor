-- Party + alliance panels (separate placement). Layout mode fills empty panels with preview rows.

local S = require("modules.party.style")
local St = require("modules.party.status")
local F = require("modules.frame")
local hide_native = require("modules.native_hide").track({ "party", "buffs" }, "party_hide_native")

local PANELS = {
  party = {
    win = "mui_party", canvas = "c", prefix = "mui_p_", place = "mui_party_place", title = "Party",
    hooked = false, overlay_n = 0, last_place = nil, place_sig = nil, dock = nil,
  },
  alliance = {
    win = "mui_alliance", canvas = "c", prefix = "mui_a_", place = "mui_alliance_place", title = "Alliance",
    hooked = false, overlay_n = 0, last_place = nil, place_sig = nil, dock = nil,
  },
}

local active
local layout_key, vitals_key
local next_status_sync, next_place_check, next_win_vitals = 0, 0, 0
local STATUS_SYNC = 1
local WIN_VITALS_SEC = 0.1

local BAR_SUFFIX = { "hp", "mp", "tp" }

local ROW_CLICK_PARTS = { "_j", "_n" }
for _, sfx in ipairs(BAR_SUFFIX) do
  for _, part in ipairs({ "_t", "_f", "_o" }) do
    ROW_CLICK_PARTS[#ROW_CLICK_PARTS + 1] = "_" .. sfx .. part
  end
end

local function quote_name(name)
  if name:find("%s") then return ('"%s"'):format(name:gsub('"', "")) end
  return name
end

local function me_record()
  local me = game.player()
  if not me then return nil end
  for _, m in ipairs(game.party()) do
    if m.id == me.id then return m end
  end
  return nil
end

local function trust_member(m)
  return m.index and m.index >= 0x700
end

local function can_lead_commands(me, m, alliance_panel)
  if not me or trust_member(m) or m.id == me.id then return false end
  if alliance_panel then
    if me.alliance_leader then return true end
    if me.leader and m.party == me.party then return true end
    return false
  end
  return me.leader
end

local function open_member_menu(m, alliance_panel)
  if not m or m._dummy or not m.name or m.name == "" then return end
  local me = game.player()
  if not me then return end
  local prefix = alliance_panel and "/acmd" or "/pcmd"
  local items, fn = {}, {}
  local function item(label, run)
    items[#items + 1] = label
    fn[#fn + 1] = run
  end
  if trust_member(m) then
    local who = quote_name(m.name)
    item("Release", function() commands.run(("/refa %s"):format(who)) end)
  elseif m.id == me.id then
    item("Leave Party", function() actions.party_leave() end)
  else
    item("Send Tell", function() chat.set_line(("/tell %s "):format(quote_name(m.name)), true) end)
    local rec = me_record()
    if can_lead_commands(rec, m, alliance_panel) then
      local who = quote_name(m.name)
      item("Pass Lead", function() commands.run(("%s leader %s"):format(prefix, who)) end)
      item("Remove Member", function() commands.run(("%s kick %s"):format(prefix, who)) end)
    end
  end
  if #items == 0 then return end
  ui.menu(items, function(i)
    if i then fn[i]() end
  end)
end

local function target_member(m)
  if not m or m._dummy or not m.in_zone then return end
  local me = game.player()
  if me and m.id == me.id then
    actions.target(m.id)
    return
  end
  local ent
  if m.index then ent = game.entity(m.index) end
  if not ent and m.id and m.id > 0 then ent = game.entity(m.id) end
  if ent then
    actions.target(ent.id)
    return
  end
  if m.id and m.id > 0 then actions.target(m.id) end
end

local function bind_row_clicks(base, m, alliance_panel)
  if m._dummy then return end
  local function on_click(_, e)
    if e.kind ~= "click" then return end
    if e.button == "right" then
      open_member_menu(m, alliance_panel)
      return
    end
    if e.button == "left" then target_member(m) end
  end
  for _, sfx in ipairs(ROW_CLICK_PARTS) do
    hud.on(base .. sfx, on_click)
  end
  hud.on(base .. "_hit", on_click)
end

local DUMMY_JOBS = { 1, 4, 3, 5, 6, 7, 8, 9, 10, 11, 12, 14 }
local DUMMY_BUFFS = { { 2, 13, 177 }, { 134, 4 }, { 126 }, { 33 }, {}, { 15, 16 } }

local function build_dummy_alliance()
  local out = {}
  for slot = 6, 17 do
    local party = slot < 12 and 1 or 2
    local idx = party == 1 and (slot - 5) or (slot - 11)
    local n = slot - 5
    out[#out + 1] = {
      slot = slot, party = party, id = 0,
      name = ("Preview %s%d"):format(party == 1 and "A" or "B", idx),
      main_job = DUMMY_JOBS[n],
      hpp = 38 + (n * 11) % 58, mpp = 18 + (n * 13) % 75, tp = 400 + (n * 217) % 2600,
      in_zone = slot ~= 10 and slot ~= 16,
      leader = idx == 1,
      alliance_leader = slot == 6,
      buffs = DUMMY_BUFFS[(n - 1) % #DUMMY_BUFFS + 1],
      _dummy = true,
    }
  end
  return out
end

local DUMMY_ALLIANCE = build_dummy_alliance()

local function row_tip_text(m)
  if m._dummy then return "Layout preview" end
  local base = m.in_zone and (m.hpp .. "% HP") or "Elsewhere"
  local deb = St.debuff_tip_lines(m.id, m.buffs)
  if deb == "" then return base end
  return base .. "\n\n" .. deb
end

local function row_tip_table(m)
  return { title = m.name or "", text = row_tip_text(m) }
end

local function split_party_raw()
  local party, alliance = {}, {}
  for _, m in ipairs(game.party()) do
    if m.party == 0 then party[#party + 1] = m
    else alliance[#alliance + 1] = m end
  end
  table.sort(party, function(a, b) return a.slot < b.slot end)
  table.sort(alliance, function(a, b) return a.slot < b.slot end)
  return party, alliance
end

local function real_members()
  local party, alliance = {}, {}
  local me = game.player()
  for _, m in ipairs(game.party()) do
    if me and m.id == me.id then
      local own = {}
      for _, b in ipairs(game.buffs()) do own[#own + 1] = b.id end
      m.buffs = own
    elseif not m.buffs or #m.buffs == 0 then
      m.buffs = St.tracked(m.id)
    end
    if m.party == 0 then party[#party + 1] = m
    else alliance[#alliance + 1] = m end
  end
  table.sort(party, function(a, b) return a.slot < b.slot end)
  table.sort(alliance, function(a, b) return a.slot < b.slot end)
  return party, alliance
end

local function panel_members(kind, party, alliance)
  if kind == "party" then return party end
  if #alliance > 0 then return alliance end
  if F.layout_mode() then return DUMMY_ALLIANCE end
  return {}
end

local function visible_panels(alliance)
  local out = { PANELS.party }
  if F.layout_mode() or settings.get("party_alliance") or #alliance > 0 then
    out[#out + 1] = PANELS.alliance
  end
  return out
end

local function vitals_sig(party, alliance, visible)
  local parts = {}
  for _, panel in ipairs(visible) do
    local kind = panel == PANELS.party and "party" or "alliance"
    for _, m in ipairs(panel_members(kind, party, alliance)) do
      parts[#parts + 1] = (m.hpp or 0) .. "/" .. (m.mpp or 0) .. "/" .. (m.tp or 0)
    end
  end
  return table.concat(parts, "|")
end

local function job_tag(m)
  return res.job(m.main_job) or "?"
end

local function layout_sig(m)
  local d = m._dummy and 1 or 0
  return ("%d/%d/%s/%d/%d/%d/%d"):format(
    m.slot, m.id or 0, m.name or "", m.in_zone and 1 or 0, m.leader and 1 or 0, m.alliance_leader and 1 or 0, d)
end

local function keys(panels, party, alliance)
  local lay, vit = {}, {}
  for _, panel in ipairs(panels) do
    lay[#lay + 1] = panel.win
    for _, m in ipairs(panel_members(panel == PANELS.party and "party" or "alliance", party, alliance)) do
      lay[#lay + 1] = layout_sig(m)
      lay[#lay + 1] = St.sig(m)
      vit[#vit + 1] = (m.hpp or 0) .. "/" .. (m.mpp or 0) .. "/" .. (m.tp or 0)
    end
    lay[#lay + 1] = (panel.dock or "") .. (F.overlay_mode() and "O" or "W")
  end
  local flags = (F.layout_mode() and "L" or "") .. (settings.get("party_alliance") and "A" or "")
  return table.concat(lay, "|") .. "#" .. flags, table.concat(vit, "|")
end

local function name_colour(m)
  if m._dummy then return S.MUTED end
  if not m.in_zone then return S.AWAY end
  if m.alliance_leader or m.leader then return S.GOLD end
  return S.INK
end

local function bar_edge(m)
  if m._dummy then return S.EDGE_MUTED end
  return m.in_zone and S.EDGE or S.EDGE_MUTED
end

local function bar_value(pct)
  if pct == nil then return 0 end
  return math.max(0, math.min(1, pct / 100))
end

local function tp_value(m)
  return math.max(0, math.min(1, (m.tp or 0) / S.TP_MAX))
end

local function display_name(m)
  return m.name or ""
end

local function name_bold(m)
  return m.leader and not m._dummy
end

local function tri_bar_widths(bw)
  local g = S.BAR_GAP
  return (bw - 2 * g) / 3, g
end

local function bar_canvas(d, bx, by, bw, frac, fill)
  d[#d + 1] = { type = "rect", x = bx, y = by, w = bw, h = S.BAR_H, colour = S.TRACK, round = 2 }
  if frac > 0 then
    d[#d + 1] = { type = "rect", x = bx, y = by, w = bw * frac, h = S.BAR_H, colour = fill, round = 2 }
  end
end

local function bar_one_canvas(d, bx, by, seg, frac, fill, edge)
  bar_canvas(d, bx, by, seg, frac, fill)
  d[#d + 1] = { type = "rect", x = bx, y = by, w = seg, h = S.BAR_H, line = 1, colour = edge, round = 2 }
end

local function vitals_canvas(d, bx, by, bw, m, edge)
  local seg, g = tri_bar_widths(bw)
  bar_one_canvas(d, bx, by, seg, bar_value(m.hpp), S.FILL_HP, edge)
  bx = bx + seg + g
  bar_one_canvas(d, bx, by, seg, bar_value(m.mpp), S.FILL_MP, edge)
  bx = bx + seg + g
  bar_one_canvas(d, bx, by, seg, tp_value(m), S.FILL_TP, edge)
end

local function buff_row_y(row_y)
  return row_y + S.BAR_DY + S.BAR_H + S.ICON_ROW_GAP
end

local function canvas_buff_icons(d, m, bx, row_y)
  local buf = St.buffs_only(m.buffs)
  if #buf == 0 then return end
  local iy = buff_row_y(row_y)
  for i, id in ipairs(buf) do
    local x = bx + (i - 1) * (S.ICON + S.ICON_GAP)
    local title, text = St.tip(m.id, id)
    d[#d + 1] = { type = "icon", x = x, y = iy, size = S.ICON, kind = "status", id = id }
    d[#d + 1] = { type = "tip", x = x, y = iy, w = S.ICON, h = S.ICON, title = title, text = text,
      icon = { kind = "status", id = id } }
  end
end

local function hud_buff_icons(base, m, bx, row_y, u)
  local buf = St.buffs_only(m.buffs)
  if #buf == 0 then return end
  local iy = row_y + (S.BAR_DY + S.BAR_H + S.ICON_ROW_GAP) * u
  local step = (S.ICON + S.ICON_GAP) * u
  local sz = S.ICON * u
  for i, id in ipairs(buf) do
    local title, text = St.tip(m.id, id)
    hud.icon(base .. "_b" .. i, { x = bx + (i - 1) * step, y = iy, size = sz, kind = "status", id = id, layer = 6,
      tip = { title = title, text = text } })
  end
end

local function canvas_draw(list)
  local d = {}
  local y = S.PAD
  for _, m in ipairs(list) do
    local w = S.FRAME_W - 2 * S.PAD
    d[#d + 1] = { type = "text", x = S.PAD + 6, y = y + S.NAME_DY, text = job_tag(m), size = 0.95, font = "bold", colour = S.GOLD }
    local name_spec = { type = "text", x = S.PAD + 54, y = y + S.NAME_DY, text = display_name(m), size = 1.02,
      colour = name_colour(m) }
    if name_bold(m) then name_spec.font = "bold" end
    d[#d + 1] = name_spec
    local bx, by, bw = S.PAD + 6, y + S.BAR_DY, w - 12
    vitals_canvas(d, bx, by, bw, m, bar_edge(m))
    d[#d + 1] = { type = "tip", x = S.PAD, y = y, w = w, h = S.BAR_DY + S.BAR_H + 1, title = m.name or "",
      text = row_tip_text(m) }
    if m.buffs and #m.buffs > 0 then canvas_buff_icons(d, m, bx, y) end
    y = y + S.ROW_H
  end
  return d
end

local function window_height(n)
  return math.max(1, n) * S.ROW_H + 2 * S.PAD
end

local function row_at(y, n)
  local i = math.floor((y - S.PAD) / S.ROW_H) + 1
  if i < 1 or i > n then return nil end
  return i
end

local function remember_window_place(panel)
  if not ui.is_open(panel.win) then return end
  local b = ui.bounds(panel.win, panel.canvas)
  if not b then return end
  local ps = ("%d,%d"):format(math.floor(b.x), math.floor(b.y))
  if ps == panel.place_sig then return end
  panel.place_sig = ps
  panel.last_place = { x = math.floor(b.x), y = math.floor(b.y) }
  storage.account[panel.place] = panel.last_place
  storage.save()
end

local function hook_panel(panel, kind)
  if panel.hooked then return end
  panel.hooked = true
  ui.on(panel.win, function(_, e)
    if e.kind == "dock" then
      panel.dock = e.side
      layout_key = nil
      panel.place_sig = nil
      return
    end
    if e.id ~= panel.canvas or e.kind ~= "click" then return end
    local party, alliance = real_members()
    local list = panel_members(kind, party, alliance)
    local i = row_at(e.y, #list)
    local m = i and list[i]
    if not m then return end
    local alliance_panel = kind == "alliance"
    if e.button == "right" then
      open_member_menu(m, alliance_panel)
      return
    end
    if e.button == "left" then target_member(m) end
  end)
end

local function refresh_window(panel, list)
  if #list == 0 then
    ui.close(panel.win)
    return
  end
  local h = window_height(#list)
  hook_panel(panel, panel == PANELS.party and "party" or "alliance")
  if not ui.is_open(panel.win) then
    ui.window(panel.win, {
      edge = true, resize = true, title = panel.title,
      elements = { { type = "canvas", id = panel.canvas, w = S.FRAME_W, h = h, draw = canvas_draw(list) } },
    })
    ui.open(panel.win)
  else
    ui.update(panel.win, panel.canvas, { h = h, draw = canvas_draw(list) })
  end
  remember_window_place(panel)
end

local function overlay_origin(panel, u, list)
  if panel.last_place then return panel.last_place.x, panel.last_place.y end
  local place = storage.account[panel.place]
  if place and type(place.x) == "number" and type(place.y) == "number" then
    return math.floor(place.x), math.floor(place.y)
  end
  local scr = hud.screen()
  local frame_w = math.floor(S.FRAME_W * u)
  local row_h = math.floor(S.ROW_H * u)
  local x = math.floor(scr.width - frame_w - 16 * u)
  local y = math.floor(52 * u)
  if panel == PANELS.alliance then
    local party = (select(1, real_members()))
    y = y + #party * row_h + math.floor(8 * u)
  end
  return x, y
end

local function overlay_part_ids(base)
  local ids = { base .. "_hit", base .. "_j", base .. "_n" }
  for _, sfx in ipairs(BAR_SUFFIX) do
    ids[#ids + 1] = base .. "_" .. sfx .. "_t"
    ids[#ids + 1] = base .. "_" .. sfx .. "_f"
    ids[#ids + 1] = base .. "_" .. sfx .. "_o"
  end
  for k = 1, 7 do ids[#ids + 1] = base .. "_b" .. k end
  return ids
end

local function overlay_bar_geom(u, frame_w)
  local bx_off = 6 * u
  local bw = frame_w - 12 * u
  local bg = math.max(1, math.floor(S.BAR_GAP * u))
  local seg = math.max(4, math.floor((bw - 2 * bg) / 3))
  return bx_off, bw, bg, seg, S.BAR_H * u
end

local function hud_bar_part(base, sfx, x, y, w, h, frac, fill, edge, u)
  local lw = math.max(1, u)
  local id = base .. "_" .. sfx
  hud.rect(id .. "_t", { x = x, y = y, w = w, h = h, colour = S.TRACK, round = 2 * u, layer = 3 })
  hud.rect(id .. "_f", { x = x, y = y, w = math.max(0, w * frac), h = h, colour = fill, layer = 4, round = 2 * u })
  hud.rect(id .. "_o", { x = x, y = y, w = w, h = h, line = lw, colour = edge, round = 2 * u, layer = 5 })
end

local function clear_panel_overlay(panel)
  panel.touch_rect = nil
  if not panel.overlay_n or panel.overlay_n == 0 then return end
  for i = 1, panel.overlay_n do
    for _, id in ipairs(overlay_part_ids(panel.prefix .. i)) do
      hud.off(id)
      hud.remove(id)
    end
  end
  panel.overlay_n = 0
end

local function overlay_alive(panel)
  return hud.bounds(panel.prefix .. "1_hp_t") ~= nil
end

local function draw_panel_overlay(panel, list)
  remember_window_place(PANELS.party)
  remember_window_place(PANELS.alliance)
  clear_panel_overlay(panel)
  panel.overlay_n = #list
  if panel.overlay_n == 0 then return end
  local u = hud.screen().ui_scale or 1
  local row_h = math.floor(S.ROW_H * u)
  local frame_w = math.floor(S.FRAME_W * u)
  local x0, y0 = overlay_origin(panel, u, list)
  panel.touch_rect = { x = x0, y = y0, w = frame_w, h = panel.overlay_n * row_h }
  local bx_off, _, bg, seg, bh = overlay_bar_geom(u, frame_w)
  local alliance_panel = panel == PANELS.alliance
  for i, m in ipairs(list) do
    local y = y0 + (i - 1) * row_h
    local base = panel.prefix .. i
    local edge = bar_edge(m)
    local bx = x0 + bx_off
    local by = y + S.BAR_DY * u
    local tip = m._dummy and { title = m.name, text = "Layout preview (not a player)" } or row_tip_table(m)
    if not m._dummy then
      hud.rect(base .. "_hit", { x = x0, y = y, w = frame_w, h = row_h, colour = { 0, 0, 0, 0 }, layer = 2 })
    end
    hud.text(base .. "_j", { x = x0 + 6 * u, y = y + S.NAME_DY * u, text = job_tag(m), size = 0.95, font = "bold",
      colour = S.GOLD, layer = 4, tip = tip })
    local name_spec = { x = x0 + 54 * u, y = y + S.NAME_DY * u, text = display_name(m), size = 1.02,
      colour = name_colour(m), layer = 4, tip = tip }
    if name_bold(m) then name_spec.font = "bold" end
    hud.text(base .. "_n", name_spec)
    hud_bar_part(base, "hp", bx, by, seg, bh, bar_value(m.hpp), S.FILL_HP, edge, u)
    hud_bar_part(base, "mp", bx + seg + bg, by, seg, bh, bar_value(m.mpp), S.FILL_MP, edge, u)
    hud_bar_part(base, "tp", bx + 2 * (seg + bg), by, seg, bh, tp_value(m), S.FILL_TP, edge, u)
    if m.buffs and #m.buffs > 0 then hud_buff_icons(base, m, bx, y, u) end
    bind_row_clicks(base, m, alliance_panel)
  end
end

local function refresh_panel_vitals(panel, list)
  local u = hud.screen().ui_scale or 1
  local _, _, _, seg = overlay_bar_geom(u, math.floor(S.FRAME_W * u))
  for i, m in ipairs(list) do
    local base = panel.prefix .. i
    local edge = bar_edge(m)
    hud.set(base .. "_hp_f", { w = math.max(0, seg * bar_value(m.hpp)) })
    hud.set(base .. "_mp_f", { w = math.max(0, seg * bar_value(m.mpp)) })
    hud.set(base .. "_tp_f", { w = math.max(0, seg * tp_value(m)) })
    hud.set(base .. "_n", { colour = name_colour(m) })
    hud.set(base .. "_hp_o", { colour = edge })
    hud.set(base .. "_mp_o", { colour = edge })
    hud.set(base .. "_tp_o", { colour = edge })
  end
end

local function close_hidden_windows(visible)
  local want = {}
  for _, p in ipairs(visible) do want[p.win] = true end
  for _, panel in pairs(PANELS) do
    if not want[panel.win] then ui.close(panel.win) end
  end
end

local function remember_visible_places(visible, now)
  if F.overlay_mode() then return end
  if now < next_place_check then return end
  next_place_check = now + F.PLACE_SAVE_SEC
  for _, panel in ipairs(visible) do remember_window_place(panel) end
end

local next_tick = 0

local function tick()
  if not active then return end
  local now = clock()
  if now < next_tick then return end
  next_tick = now + 0.1
  if now >= next_status_sync then
    next_status_sync = now + STATUS_SYNC
    St.sync()
  end
  local p = game.player()
  if not p or p.name == "" then return end
  local party_r, alliance_r = split_party_raw()
  local visible = visible_panels(alliance_r)
  local vit_quick = vitals_sig(party_r, alliance_r, visible)
  if layout_key and vit_quick == vitals_key then
    remember_visible_places(visible, now)
    return
  end
  local party, alliance = real_members()
  local lay, vit = keys(visible, party, alliance)
  if lay == layout_key and vit == vitals_key then
    remember_visible_places(visible, now)
    return
  end
  local layout_changed = lay ~= layout_key
  if not layout_changed then
    vitals_key = vit
    if F.overlay_mode() then
      for _, panel in ipairs(visible) do
        local kind = panel == PANELS.party and "party" or "alliance"
        refresh_panel_vitals(panel, panel_members(kind, party, alliance))
      end
    else
      if now < next_win_vitals then return end
      next_win_vitals = now + WIN_VITALS_SEC
      for _, panel in ipairs(visible) do
        local kind = panel == PANELS.party and "party" or "alliance"
        refresh_window(panel, panel_members(kind, party, alliance))
      end
    end
    return
  end
  layout_key, vitals_key = lay, vit
  if F.overlay_mode() then
    close_hidden_windows(visible)
    local vis = {}
    for _, panel in ipairs(visible) do vis[panel] = true end
    for _, panel in pairs(PANELS) do
      if not vis[panel] then
        clear_panel_overlay(panel)
      end
    end
    for _, panel in ipairs(visible) do
      ui.close(panel.win)
      local kind = panel == PANELS.party and "party" or "alliance"
      local list = panel_members(kind, party, alliance)
      if layout_changed or panel.overlay_n ~= #list or not overlay_alive(panel) then
        draw_panel_overlay(panel, list)
      else
        refresh_panel_vitals(panel, list)
      end
    end
  else
    for _, panel in pairs(PANELS) do clear_panel_overlay(panel) end
    close_hidden_windows(visible)
    for _, panel in ipairs(visible) do
      local kind = panel == PANELS.party and "party" or "alliance"
      refresh_window(panel, panel_members(kind, party, alliance))
    end
  end
end

local M = {}

function M.enable()
  active = true
  hide_native(true)
  St.sync()
  layout_key, vitals_key = nil, nil
  next_tick, next_status_sync, next_place_check, next_win_vitals = 0, 0, 0, 0
  for _, panel in pairs(PANELS) do
    panel.place_sig = nil
    local place = storage.account[panel.place]
    if place and type(place.x) == "number" then panel.last_place = place end
  end
  tick()
end

function M.disable()
  active = false
  hide_native(false)
  St.clear()
  for _, panel in pairs(PANELS) do
    clear_panel_overlay(panel)
    ui.close(panel.win)
    panel.overlay_n = 0
    panel.last_place = nil
    panel.place_sig = nil
  end
  layout_key, vitals_key = nil, nil
end

events.on("frame", tick)
events.on("party_buffs", function()
  if not active then return end
  St.sync()
  layout_key = nil
end)
events.on("action", function(a)
  if not active then return end
  St.on_action(a)
end)
events.on("battle_message", function(_, target, message, param1)
  if not active then return end
  St.on_battle_message(target, message, param1)
end)

function M.touch_bounds()
  local out = {}
  if not active then return out end
  for _, panel in pairs(PANELS) do
    local b = panel.touch_rect or (ui.is_open(panel.win) and ui.bounds(panel.win, panel.canvas))
    if b then out[#out + 1] = b end
  end
  return out
end

return M