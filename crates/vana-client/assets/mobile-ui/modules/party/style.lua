-- Shared XIV-like chrome (colour only — no xiv-ui renderer or status/cast logic).

local F = require("modules.frame")

return {
  EDGE = { 196, 176, 120, 140 },
  EDGE_MUTED = { 120, 110, 90, 90 },
  INK = { 235, 230, 215, 255 },
  MUTED = { 160, 155, 145, 255 },
  GOLD = { 228, 192, 119, 255 },
  AWAY = { 140, 140, 150, 255 },
  TP_MAX = 3000,
  ROW_H = 52,
  PAD = 4,
  ROW_GAP = 2,
  NAME_DY = 4,
  BAR_DY = 22,
  FRAME_W = 260,
  BAR_H = 7,
  BAR_GAP = 2,
  ICON = 16,
  ICON_GAP = 2,
  ICON_ROW_GAP = 3,
  FILL_HP = { 210, 55, 55, 255 },
  FILL_MP = { 65, 125, 220, 255 },
  FILL_TP = { 240, 240, 245, 255 },
  TRACK = { 0, 0, 0, 120 },
}