-- Bags grid: retail item cells (52px + 4px gap), five columns.

local P = require("modules.party.style")

local COLS, GAP, CELL = 5, 4, 52

return {
  EDGE = P.EDGE,
  EDGE_MUTED = P.EDGE_MUTED,
  INK = P.INK,
  MUTED = P.MUTED,
  GOLD = P.GOLD,
  OUTLINE = { 0, 0, 0, 170 },
  TRACK = P.TRACK,
  PAD = P.PAD,
  FRAME_W = P.FRAME_W,
  CELL = CELL,
  GAP = GAP,
  COLS = COLS,
  MAX_VIEW_ROWS = 6,
  SBAR_GAP = 4,
  SBAR_W = 8,
  THUMB_MIN = 18,
}