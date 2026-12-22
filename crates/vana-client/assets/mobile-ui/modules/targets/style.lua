local F = require("modules.frame")
local PAD = 3
local NAME_X = 12
local FRAME_W = F.FRAME_W

return {
  INK = { 235, 230, 215, 255 },
  MUTED = { 165, 160, 150, 255 },
  GOLD = { 228, 192, 119, 255 },
  CLAIMED = { 240, 120, 110, 255 },
  AGGRO = { 235, 200, 120, 255 },
  OTHER = { 190, 140, 220, 255 },
  EDGE = { 196, 176, 120, 140 },
  TRACK = { 0, 0, 0, 120 },
  FILL_HP = { 210, 55, 55, 255 },
  MARK = { 228, 192, 119, 70 },
  OUTLINE = { 0, 0, 0, 170 },
  FRAME_W = FRAME_W,
  PAD = PAD,
  ROW_H = 36,
  NAME_X = 12,
  NAME_DY = 2,
  BAR_DY = 14,
  BAR_H = 5,
  BAR_W = FRAME_W - NAME_X - 2 * PAD,
  ICON = 12,
  ICON_GAP = 1,
  ICON_ROW_GAP = 2,
  MAX_ICONS = 8,
  MAX_ROWS = 8,
  NAME_MAX = 22,
  POLL = 0.2,
}