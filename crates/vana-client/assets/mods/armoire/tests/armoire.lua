-- Unit tests for Armoire's Vanadreams subjob eligibility, bag scanning, and 0x050 packet sending.

local equip = require("src.equip")

local WHM, BLM, WAR = 3, 4, 1
local HEAD, MAIN = 4, 0
local BLACK_HAT = 15073
local WAR_AXE = 16640
local WHM_CLUB = 17424
local HIGH_HAT = 15074

local ITEMS = {
  [BLACK_HAT] = { name = "Black Hat", log_name = "black hat", slots = 1 << HEAD, jobs = 1 << BLM, level = 20, races = 0xff },
  [HIGH_HAT]  = { name = "Wizard's Petasos", log_name = "wizard's petasos", slots = 1 << HEAD, jobs = 1 << BLM, level = 60, races = 0xff },
  [WAR_AXE]   = { name = "Battleaxe", log_name = "battleaxe", slots = 1 << MAIN, jobs = 1 << WAR, level = 15, races = 0xff },
  [WHM_CLUB]  = { name = "Ash Club", log_name = "ash club", slots = 1 << HEAD | 1 << MAIN, jobs = 1 << WHM, level = 10, races = 0xff },
}

local sent = {}
local eq = {}

equip.H = {
  player = function() return { main_job = WHM, main_level = 50, sub_job = BLM, sub_level = 25 } end,
  me = function() return { race = 1 } end,
  equipment = function() return eq end,
  items = function(bag)
    if bag == 0 then
      return {
        { bag = 0, slot = 1, id = BLACK_HAT, count = 1 },
        { bag = 0, slot = 2, id = WAR_AXE, count = 1 },
      }
    elseif bag == 8 then
      return {
        { bag = 8, slot = 3, id = HIGH_HAT, count = 1 },
        { bag = 8, slot = 4, id = WHM_CLUB, count = 1 },
      }
    end
    return {}
  end,
  item = function(id) return ITEMS[id] end,
  inject = function(id, body) sent[#sent + 1] = { id = id, body = body } end,
}

-- Eligibility checks: main job, subjob up to main_level, level > main_level, wrong job.
assert(equip.eligible(ITEMS[WHM_CLUB], equip.H.player(), 1) == "main", "main job item should be 'main'")
assert(equip.eligible(ITEMS[BLACK_HAT], equip.H.player(), 1) == "sub", "subjob item should be 'sub'")
assert(equip.eligible(ITEMS[HIGH_HAT], equip.H.player(), 1) == nil, "item above main_level should be nil")
assert(equip.eligible(ITEMS[WAR_AXE], equip.H.player(), 1) == nil, "non-main/non-sub item should be nil")

-- Candidate sorting: main before sub, filtered out unless show_all = true.
local cands = equip.candidates(HEAD, nil, false)
assert(#cands == 2, "expected 2 eligible head items, got " .. #cands)
assert(cands[1].id == WHM_CLUB and cands[1].kind == "main", "main job item first")
assert(cands[2].id == BLACK_HAT and cands[2].kind == "sub", "subjob item second")

local all_cands = equip.candidates(HEAD, nil, true)
assert(#all_cands == 3, "show_all should include Wizard's Petasos")
assert(all_cands[3].kind == "other", "ineligible item marked 'other'")

-- /equip interception sends c2s 0x050 [index, slot, bag, 0].
sent = {}
assert(equip.handle_equip_args("head Black Hat") == true, "should equip subjob hat")
assert(#sent == 1 and sent[1].id == 0x050, "should inject 0x050")
local b1, b2, b3, b4 = string.unpack("BBBB", sent[1].body)
assert(b1 == 1 and b2 == HEAD and b3 == 0 and b4 == 0, "0x050 body mismatch")

sent = {}
assert(equip.handle_equip_args("head remove") == true, "should unequip head")
local u1, u2, u3, u4 = string.unpack("BBBB", sent[1].body)
assert(u1 == 0 and u2 == HEAD and u3 == 0 and u4 == 0, "unequip 0x050 body mismatch")

assert(equip.handle_equip_args("main Battleaxe") == false, "wrong-job item should not be handled")
