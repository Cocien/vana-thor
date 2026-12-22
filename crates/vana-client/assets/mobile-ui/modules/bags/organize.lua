-- Organize tools: options window, progress UI, wardrobe gear defrag, stack & sort.

local Cat = require("modules.bags.categories")

local WIN, GAUGE, MSG = "mui_bags_organize", "p", "msg"
local MENU, MENU_BTN = "mui_bags_organize_menu", "pick"
local SORT_GAP = 0.18
local MOVE_MIN_WAIT = 0.04
local MOVE_MAX_WAIT = 0.31
local MOVE_BATCH = 4
local PACK_VER = "0.1.32"
local YIELD_EVERY = 48

local WARDROBES = { 8, 10, 11, 12, 13, 14, 15, 16 }
local FIELD_HOLD = { 0, 5, 6, 7 }
local FIELD_CONSUMABLE = { 5, 6, 7 }
local MOG_STORAGE = { 1, 9, 2, 4 }

local WARDROBE_BAG, FIELD_BAG, MOG_BAG = {}, {}, {}
for _, w in ipairs(WARDROBES) do WARDROBE_BAG[w] = true end
for _, b in ipairs(FIELD_CONSUMABLE) do FIELD_BAG[b] = true end
for _, b in ipairs(MOG_STORAGE) do MOG_BAG[b] = true end
local EQUIP_SLOTS = { "main", "sub", "range", "ammo", "head", "body", "hands", "legs", "feet", "neck", "waist",
  "left_ear", "right_ear", "left_ring", "right_ring", "back" }

local busy
local cancel
local prog_hooked
local menu_hooked
local pending_reachable
local pending_ids
local pending_done

local function is_wardrobe(bag)
  return WARDROBE_BAG[bag] == true
end

local function is_gear(id)
  local r = res.item(id)
  return r and (r.kind == "armor" or r.kind == "weapon") and (r.slots or 0) ~= 0
end

local function worn()
  local out = {}
  for _, e in pairs(game.equipment() or {}) do
    if e.bag and e.slot then out[e.bag .. ":" .. e.slot] = true end
  end
  return out
end

local function movable(bag, slot, w)
  return w[bag .. ":" .. slot] == nil
end

local function primary_slot(slots)
  if not slots or slots == 0 then return 99 end
  for s = 0, 15 do
    if slots & (1 << s) ~= 0 then return s end
  end
  return 99
end

local function gear_key(id)
  local r = res.item(id)
  if not r then return { 9, 0, 0, 0, id } end
  local kind_i = r.kind == "weapon" and 0 or (r.kind == "armor" and 1 or 2)
  if r.kind == "weapon" then
    return { kind_i, r.skill or 0, r.type or 0, -(r.level or 0), r.name or "", id }
  end
  return { kind_i, primary_slot(r.slots), r.type or 0, -(r.level or 0), r.name or "", id }
end

local function cmp_key(a, b)
  for i = 1, #a do
    local x, y = a[i], b[i]
    if x ~= y then return x < y end
  end
  return false
end

local function set_status(line)
  ui.update(WIN, MSG, { text = line or "" })
end

local function set_bar(frac, working)
  local v = math.max(0, math.min(1, frac))
  local pct = working and math.min(99, math.floor(v * 100 + 0.5)) or 100
  ui.update(WIN, GAUGE, {
    value = working and v or 1,
    text = working and (pct .. "%") or "Done",
  })
end

local function make_progress(estimate)
  local step, total = 0, math.max(30, estimate)
  local function tick(msg)
    step = step + 1
    total = math.max(total, step + math.max(15, math.floor(step * 0.5)))
    set_bar(step / total, true)
    set_status(msg)
  end
  local function finish(msg)
    set_bar(1, false)
    set_status(msg or "Finished.")
  end
  return tick, finish
end

local function open_progress(title)
  if not ui.is_open(WIN) then
    ui.window(WIN, {
      modal = true,
      title = title or "Organizing",
      elements = {
        { type = "text", id = MSG, text = "Starting…", dim = true },
        { type = "gauge", id = GAUGE, label = "Progress", value = 0, text = "0%", kind = "hp" },
      },
    })
    ui.open(WIN)
  end
end

local function close_progress()
  ui.close(WIN)
end

local function define_prog_hooks()
  if prog_hooked then return end
  prog_hooked = true
  ui.on(WIN, function(_, e)
    if e.kind == "close" then cancel = true end
  end)
end

local function bag_has_room(bag, reachable)
  if not reachable(bag) then return false end
  local size = game.bag_size(bag) or 0
  return size > #game.items(bag)
end

local function first_bag_with_room(order, reachable)
  for _, bag in ipairs(order) do
    if bag_has_room(bag, reachable) then return bag end
  end
end

local yield_scan
local function reset_yield()
  yield_scan = 0
end

local function maybe_yield()
  yield_scan = yield_scan + 1
  if yield_scan >= YIELD_EVERY then
    yield_scan = 0
    sleep(0)
  end
end

-- id_in_bag[id][bag] = stack count; group_in_bag[bag][group_cat] = true
local function build_pack_index(bags, reachable)
  local id_in_bag, group_in_bag = {}, {}
  reset_yield()
  for _, bag in ipairs(bags) do
    if is_wardrobe(bag) or not reachable(bag) then goto skip_bag end
    for _, it in ipairs(game.items(bag)) do
      local id = it.id
      local by_bag = id_in_bag[id]
      if not by_bag then
        by_bag = {}
        id_in_bag[id] = by_bag
      end
      by_bag[bag] = (by_bag[bag] or 0) + math.max(it.count or 1, 1)
      local gcat = Cat.group_cat(id)
      if gcat then
        local bg = group_in_bag[bag]
        if not bg then
          bg = {}
          group_in_bag[bag] = bg
        end
        bg[gcat] = true
      end
      maybe_yield()
    end
    ::skip_bag::
  end
  return id_in_bag, group_in_bag
end

-- Pick one home bag per lane: prefer where this id already stacks, else same group, else first free slot.
local function dest_bag_for_item(id, lane, reachable, id_in_bag, group_in_bag)
  local order = lane == "field" and FIELD_CONSUMABLE or Cat.mog_dest_order(id)
  local by_bag = id_in_bag[id]
  local best_id_bag, best_id_n = nil, 0
  for _, bag in ipairs(order) do
    if not reachable(bag) then goto skip_order end
    local n = by_bag and by_bag[bag] or 0
    if n > best_id_n then
      best_id_n, best_id_bag = n, bag
    end
    ::skip_order::
  end
  if best_id_bag and bag_has_room(best_id_bag, reachable) then return best_id_bag end
  local gcat = Cat.group_cat(id)
  if gcat then
    for _, bag in ipairs(order) do
      if reachable(bag) and group_in_bag[bag] and group_in_bag[bag][gcat] and bag_has_room(bag, reachable) then
        return bag
      end
    end
  end
  return first_bag_with_room(order, reachable)
end

local function consumable_dest_reachable(reachable)
  for _, b in ipairs(FIELD_CONSUMABLE) do
    if reachable(b) then return true end
  end
end

local function mog_dest_reachable(reachable)
  for _, b in ipairs(MOG_STORAGE) do
    if reachable(b) then return true end
  end
end

local function should_pack_move(from_bag, id, reachable, id_in_bag, group_in_bag)
  local lane = Cat.pack_lane(id)
  if not lane or not reachable(from_bag) then return false end
  local dest = dest_bag_for_item(id, lane, reachable, id_in_bag, group_in_bag)
  if not dest or from_bag == dest then return false end
  if from_bag == 0 then
    return lane == "field" and consumable_dest_reachable(reachable) or mog_dest_reachable(reachable)
  end
  if lane == "field" then return FIELD_BAG[from_bag] ~= nil end
  return MOG_BAG[from_bag] ~= nil
end

local function find_slot(bag, slot)
  for _, it in ipairs(game.items(bag)) do
    if it.slot == slot then return true end
  end
end

local function move_one(from_bag, slot, to_bag, count)
  if count then
    actions.move(from_bag, slot, to_bag, count)
  else
    actions.move(from_bag, slot, to_bag)
  end
  sleep(MOVE_MIN_WAIT)
  if wait_until then
    wait_until(function() return cancel or not find_slot(from_bag, slot) end, MOVE_MAX_WAIT)
  else
    sleep(MOVE_MAX_WAIT)
  end
end

local function move_to_bag(from_bag, slot, to_bag)
  if not find_slot(from_bag, slot) then return false end
  move_one(from_bag, slot, to_bag)
  return not find_slot(from_bag, slot)
end

local function collect_pack_moves(bags, reachable, w, id_in_bag, group_in_bag)
  local stash = {}
  reset_yield()
  for _, bag in ipairs(bags) do
    if is_wardrobe(bag) then goto skip_bag end
    for _, it in ipairs(game.items(bag)) do
      if it.locked ~= 0 or not movable(bag, it.slot, w) then goto skip_it end
      if not should_pack_move(bag, it.id, reachable, id_in_bag, group_in_bag) then goto skip_it end
      local lane = Cat.pack_lane(it.id)
      local pri = bag == 0 and 0 or 1
      stash[#stash + 1] = {
        id = it.id,
        bag = bag,
        slot = it.slot,
        dest = dest_bag_for_item(it.id, lane, reachable, id_in_bag, group_in_bag),
        key = Cat.sort_key(it.id),
        bucket = lane,
        pri = pri,
      }
      maybe_yield()
      ::skip_it::
    end
    ::skip_bag::
  end
  maybe_yield()
  table.sort(stash, function(a, b)
    if a.pri ~= b.pri then return a.pri < b.pri end
    if a.id ~= b.id then return a.id < b.id end
    return cmp_key(a.key, b.key)
  end)
  return stash
end

local function move_batch(batch)
  if #batch == 0 then return end
  for _, m in ipairs(batch) do
    if m.count then
      actions.move(m.from_bag, m.slot, m.to_bag, m.count)
    else
      actions.move(m.from_bag, m.slot, m.to_bag)
    end
  end
  sleep(MOVE_MIN_WAIT)
  local last = batch[#batch]
  if wait_until then
    wait_until(function() return cancel or not find_slot(last.from_bag, last.slot) end, MOVE_MAX_WAIT)
  else
    sleep(MOVE_MAX_WAIT)
  end
end

local function run_pack_moves(bags, reachable, w, tick)
  local id_in_bag, group_in_bag = build_pack_index(bags, reachable)
  local stash = collect_pack_moves(bags, reachable, w, id_in_bag, group_in_bag)
  local free_in = {}
  local function has_free(bag)
    local f = free_in[bag]
    if f == nil then
      f = wardrobe_free(bag)
      free_in[bag] = f
    end
    return f > 0
  end
  local moved = 0
  local batch = {}
  local last_bucket
  local function flush()
    if #batch == 0 then return end
    move_batch(batch)
    moved = moved + #batch
    if last_bucket == "field" then
      tick("Moving consumables to Satchel/Sack/Case…")
    else
      tick("Moving items to Mog storage…")
    end
    batch = {}
  end
  reset_yield()
  for _, s in ipairs(stash) do
    if cancel then break end
    local dest = s.dest
    if dest and movable(s.bag, s.slot, w) and find_slot(s.bag, s.slot) and has_free(dest) then
      free_in[dest] = free_in[dest] - 1
      batch[#batch + 1] = { from_bag = s.bag, slot = s.slot, to_bag = dest }
      last_bucket = s.bucket
      if #batch >= MOVE_BATCH then flush() end
    end
    maybe_yield()
  end
  flush()
  return moved
end

local function sort_bags_in_order(bags, reachable, tick, msg)
  local done = {}
  local function sort_one(bag)
    if cancel or done[bag] or not reachable(bag) or is_wardrobe(bag) then return end
    done[bag] = true
    actions.sort(bag)
    sleep(SORT_GAP)
    tick(msg or "Sorting bags…")
  end
  for _, bag in ipairs(FIELD_CONSUMABLE) do sort_one(bag) end
  for _, bag in ipairs(MOG_STORAGE) do sort_one(bag) end
  for _, bag in ipairs(bags) do
    if bag ~= 0 then sort_one(bag) end
  end
  sort_one(0)
end

local function inventory_pack_leftovers(reachable, w, id_in_bag, group_in_bag)
  local use, store, need_mog = 0, 0, 0
  reset_yield()
  for _, it in ipairs(game.items(0) or {}) do
    if it.locked ~= 0 or not movable(0, it.slot, w) then goto cont end
    local lane = Cat.pack_lane(it.id)
    if lane == "field" then
      if should_pack_move(0, it.id, reachable, id_in_bag, group_in_bag) then use = use + 1 end
    elseif not lane then
      goto cont
    elseif not mog_dest_reachable(reachable) then
      need_mog = need_mog + 1
    elseif should_pack_move(0, it.id, reachable, id_in_bag, group_in_bag) then
      store = store + 1
    end
    maybe_yield()
    ::cont::
  end
  return use, store, need_mog
end

local function pack_leftover_message(reachable, w, bags)
  local id_in_bag, group_in_bag = build_pack_index(bags or { 0 }, reachable)
  local use, store, need_mog = inventory_pack_leftovers(reachable, w, id_in_bag, group_in_bag)
  if use + store + need_mog == 0 then
    return ("Mobile UI v%s: inventory cleared; consumables in field bags, rest in Mog storage."):format(PACK_VER)
  end
  local parts = {}
  if use > 0 then parts[#parts + 1] = ("%d consumable(s); Satchel/Sack/Case full"):format(use) end
  if store > 0 then parts[#parts + 1] = ("%d item(s); Mog Safe/Storage/Locker full"):format(store) end
  if need_mog > 0 then parts[#parts + 1] = ("%d non-usable(s); need Mog House for storage"):format(need_mog) end
  return ("Mobile UI v%s: could not move everything — %s."):format(PACK_VER, table.concat(parts, "; "))
end

local function reachable_list(reachable, ids)
  local out = {}
  for _, id in ipairs(ids) do
    if reachable(id) then out[#out + 1] = id end
  end
  return out
end

local function wardrobe_index(bag)
  for i, w in ipairs(WARDROBES) do
    if w == bag then return i end
  end
end

local function wardrobe_free(bag)
  local size = game.bag_size(bag) or 0
  return math.max(0, size - #game.items(bag))
end

-- Staging while clearing wardrobe k: later wardrobes first, then earlier, field bags last.
local function staging_dest(reachable, from_bag, packing_index)
  local best_bag, best_free = nil, 0
  local function consider(bag)
    if bag == from_bag or not reachable(bag) or not is_wardrobe(bag) then return end
    local free = wardrobe_free(bag)
    if free > best_free then
      best_free, best_bag = free, bag
    end
  end
  if packing_index then
    for i = packing_index + 1, #WARDROBES do
      consider(WARDROBES[i])
    end
    for i = 1, packing_index - 1 do
      consider(WARDROBES[i])
    end
  else
    for _, bag in ipairs(WARDROBES) do
      consider(bag)
    end
  end
  if best_bag then return best_bag end
  for _, bag in ipairs(FIELD_HOLD) do
    if reachable(bag) and wardrobe_free(bag) > 0 then
      return bag
    end
  end
end

local function collect_gear(bags, w, only_bag_filter)
  local gear = {}
  for _, bag in ipairs(bags) do
    if only_bag_filter and not only_bag_filter(bag) then goto skip_b end
    for _, it in ipairs(game.items(bag)) do
      if it.locked == 0 and movable(bag, it.slot, w) and is_gear(it.id) then
        gear[#gear + 1] = { bag = bag, slot = it.slot, id = it.id, key = gear_key(it.id) }
      end
    end
    ::skip_b::
  end
  table.sort(gear, function(a, b) return cmp_key(a.key, b.key) end)
  return gear
end

local function next_gear_from(list, packing_index, target_W)
  for idx, g in ipairs(list) do
    local wi = wardrobe_index(g.bag)
    if (not wi or wi >= packing_index) and g.bag ~= target_W then
      return g, idx
    end
  end
end

local function progress_label(g)
  if not g then return "Packing wardrobes…" end
  if g.key[1] == 0 then return "Packing weapons (type, then level)…" end
  if g.key[1] == 1 then return "Packing armor (slot, then level)…" end
  return "Packing equipment…"
end

local function estimate_gear_sort_steps(bags, reachable)
  local w = worn()
  local gear, ward_items = 0, 0
  local wards = 0
  for _, W in ipairs(WARDROBES) do
    if reachable(W) then wards = wards + 1 end
  end
  for _, bag in ipairs(bags) do
    for _, it in ipairs(game.items(bag)) do
      if it.locked ~= 0 or not movable(bag, it.slot, w) then goto skip end
      if is_gear(it.id) then gear = gear + 1 end
      if is_wardrobe(bag) then ward_items = ward_items + 1 end
      ::skip::
    end
  end
  return gear * 3 + ward_items + wards * 24 + 32
end

local function snapshot_equipment()
  local saved = {}
  for slot = 0, 15 do
    local e = (game.equipment() or {})[slot]
    if e and e.id then saved[EQUIP_SLOTS[slot + 1]] = e.id end
  end
  return saved
end

local function unequip_all(tick)
  for slot = 0, 15 do
    if cancel then return false end
    if (game.equipment() or {})[slot] then
      actions.unequip(slot)
      sleep(GAP)
      if tick then tick("Unequipping gear…") end
    end
  end
  return not cancel
end

local function restore_equipment(saved, tick)
  for slot = 0, 15 do
    if cancel then return false end
    local name = EQUIP_SLOTS[slot + 1]
    local id = saved[name]
    if id then
      actions.equip(name, id)
      sleep(GAP)
      if tick then tick("Re-equipping…") end
    end
  end
  return not cancel
end

local function estimate_stack_sort_steps(bags)
  local w = worn()
  local items = 0
  for _, bag in ipairs(bags) do
    for _, it in ipairs(game.items(bag)) do
      if it.locked == 0 and movable(bag, it.slot, w) then items = items + 1 end
    end
  end
  return items * 2 + #bags * 4
end

local function plan_wardrobes(bags, reachable, w)
  local gear_list = collect_gear(bags, w, nil)
  local plan_counts = {}
  local idx = 1
  for _, W in ipairs(WARDROBES) do
    if reachable(W) then
      plan_counts[W] = {}
      local cap = game.bag_size(W) or 0
      local fixed = 0
      for _, it in ipairs(game.items(W) or {}) do
        if it.locked ~= 0 or not movable(W, it.slot, w) then
          fixed = fixed + 1
        end
      end
      local avail = math.max(0, cap - fixed)
      for _ = 1, avail do
        local g = gear_list[idx]
        if not g then break end
        idx = idx + 1
        plan_counts[W][g.id] = (plan_counts[W][g.id] or 0) + 1
      end
    end
  end
  return plan_counts
end

local function wardrobe_diff(W, plan, w)
  local kept, excess = {}, {}
  for _, it in ipairs(game.items(W) or {}) do
    if it.locked == 0 and movable(W, it.slot, w) then
      local want = is_gear(it.id) and (plan[it.id] or 0) or 0
      local cur = kept[it.id] or 0
      if cur < want then
        kept[it.id] = cur + 1
      else
        excess[#excess + 1] = { slot = it.slot, id = it.id }
      end
    end
  end
  local need, need_total = {}, 0
  for id, want in pairs(plan) do
    local diff = want - (kept[id] or 0)
    if diff > 0 then
      need[id] = diff
      need_total = need_total + diff
    end
  end
  return excess, need, need_total
end

local function find_evict_dest(id, from_W, packing_index, reachable, get_free, needs_by_ward)
  if is_gear(id) then
    for _, W2 in ipairs(WARDROBES) do
      if W2 ~= from_W and reachable(W2) and get_free(W2) > 0 then
        local nw = needs_by_ward[W2]
        if nw and (nw[id] or 0) > 0 then
          nw[id] = nw[id] - 1
          return W2
        end
      end
    end
  end
  for _, bag in ipairs(FIELD_HOLD) do
    if reachable(bag) and get_free(bag) > 0 then
      return bag
    end
  end
  if is_gear(id) then
    return staging_dest(reachable, from_W, packing_index)
  end
end

local function collect_pull_sources(bags, reachable, w, excess_by_ward)
  local sources = {}
  for _, bag in ipairs(bags) do
    if is_wardrobe(bag) then
      for _, ex in ipairs(excess_by_ward[bag] or {}) do
        if is_gear(ex.id) then
          sources[#sources + 1] = { bag = bag, slot = ex.slot, id = ex.id }
        end
      end
    elseif reachable(bag) then
      for _, it in ipairs(game.items(bag) or {}) do
        if it.locked == 0 and movable(bag, it.slot, w) and is_gear(it.id) then
          sources[#sources + 1] = { bag = bag, slot = it.slot, id = it.id }
        end
      end
    end
  end
  return sources
end

local function orchestrate_gear_moves(bags, reachable, w, plan_counts, tick)
  local dirty = {}
  while not cancel do
    local excess_by_ward, need_by_ward, total_excess, total_need = {}, {}, 0, 0
    for _, W in ipairs(WARDROBES) do
      if reachable(W) then
        local ex, nd, nt = wardrobe_diff(W, plan_counts[W], w)
        excess_by_ward[W] = ex
        need_by_ward[W] = nd
        total_excess = total_excess + #ex
        total_need = total_need + nt
      end
    end
    if total_excess == 0 and total_need == 0 then
      for _, W in ipairs(WARDROBES) do
        if cancel then return false end
        if dirty[W] and reachable(W) then
          actions.sort(W)
          sleep(SORT_GAP)
          tick("Sorting updated wardrobe…")
        end
      end
      return true
    end

    local progressed = false
    if total_need > 0 then
      local sources = collect_pull_sources(bags, reachable, w, excess_by_ward)
      for wi, W in ipairs(WARDROBES) do
        if cancel then return false end
        if reachable(W) then
          local free = wardrobe_free(W)
          local nd = need_by_ward[W]
          if free > 0 and next(nd) then
            local batch = {}
            local limit = math.min(free, MOVE_BATCH)
            for _, src in ipairs(sources) do
              if src.bag ~= W and (nd[src.id] or 0) > 0 and find_slot(src.bag, src.slot) then
                nd[src.id] = nd[src.id] - 1
                batch[#batch + 1] = { from_bag = src.bag, slot = src.slot, to_bag = W }
                if #batch >= limit then break end
              end
            end
            if #batch > 0 then
              ui.update(WIN, MSG, { text = ("Wardrobe %d: packing…"):format(wi) })
              move_batch(batch)
              dirty[W] = true
              tick(("Wardrobe %d: packing…"):format(wi))
              progressed = true
              break
            end
          end
        end
      end
    end

    if not progressed and total_excess > 0 then
      local free_cache = {}
      local function get_free(bag)
        local f = free_cache[bag]
        if f == nil then
          f = wardrobe_free(bag)
          free_cache[bag] = f
        end
        return f
      end
      for wi, W in ipairs(WARDROBES) do
        if cancel then return false end
        local ex = excess_by_ward[W]
        if ex and #ex > 0 then
          local batch = {}
          for _, item in ipairs(ex) do
            local dest = find_evict_dest(item.id, W, wi, reachable, get_free, need_by_ward)
            if dest and get_free(dest) > 0 then
              free_cache[dest] = get_free(dest) - 1
              batch[#batch + 1] = { from_bag = W, slot = item.slot, to_bag = dest }
              if is_wardrobe(dest) then dirty[dest] = true end
              if #batch >= MOVE_BATCH then break end
            end
          end
          if #batch > 0 then
            ui.update(WIN, MSG, { text = ("Wardrobe %d: clearing misplaced…"):format(wi) })
            move_batch(batch)
            dirty[W] = true
            tick(("Wardrobe %d: clearing misplaced…"):format(wi))
            progressed = true
            break
          end
        end
      end
    end

    if not progressed then
      chat.add("Mobile UI: stopped — no space to swap wardrobe items (free a slot).")
      return false
    end
  end
  return false
end

local M = {}

function M.running()
  return busy
end

function M.stop()
  cancel = true
end

-- Runs synchronously from the menu button (keeps the actions permission through sleep).
local function run_job(title, work)
  if busy then return end
  busy = true
  cancel = false
  define_prog_hooks()
  open_progress(title)
  local ok, err = pcall(work)
  if not ok then
    chat.add("Mobile UI: " .. tostring(err))
  end
  close_progress()
  busy = false
  if pending_done then pending_done() end
end

local function job_sort_gear(reachable, all_bag_ids)
  local bags = reachable_list(reachable, all_bag_ids)
  if #bags == 0 then
    chat.add("Mobile UI: no bags available.")
    return
  end
  local tick, finish = make_progress(estimate_gear_sort_steps(bags, reachable))
  local saved = snapshot_equipment()

  ui.update(WIN, MSG, { text = "Unequipping worn gear…" })
  if not unequip_all(tick) then
    finish("Cancelled.")
    chat.add("Mobile UI: sort gear cancelled.")
    return
  end

  local w = worn()
  ui.update(WIN, MSG, { text = "Planning wardrobe sort…" })
  local plan_counts = plan_wardrobes(bags, reachable, w)
  local stopped = not orchestrate_gear_moves(bags, reachable, w, plan_counts, tick)

  ui.update(WIN, MSG, { text = "Re-equipping…" })
  restore_equipment(saved, tick)

  if cancel then
    finish("Cancelled.")
    chat.add("Mobile UI: sort gear cancelled (equipment restored).")
  elseif stopped then
    finish("Stopped.")
    chat.add("Mobile UI: sort gear stopped — no space or cancelled (equipment restored).")
  else
    finish("Finished.")
    chat.add("Mobile UI: wardrobe gear sorted and equipment restored.")
  end
end

local function job_stack_sort(reachable, all_bag_ids)
  local bags = reachable_list(reachable, all_bag_ids)
  if #bags == 0 then return end
  local tick, finish = make_progress(estimate_stack_sort_steps(bags))

  set_bar(0, true)
  set_status("Sorting bags before packing…")
  sort_bags_in_order(bags, reachable, tick, "Sorting before pack…")
  if cancel then
    finish("Cancelled.")
    chat.add("Mobile UI: stack & sort cancelled.")
    return
  end

  for round = 1, 20 do
    local moved = run_pack_moves(bags, reachable, worn(), tick)
    if cancel then
      finish("Cancelled.")
      chat.add("Mobile UI: stack & sort cancelled.")
      return
    end
    if moved == 0 then break end
    set_status(("Pack round %d — sorting…"):format(round))
    sort_bags_in_order(bags, reachable, tick, "Sorting after pack…")
  end

  if cancel then
    finish("Cancelled.")
    chat.add("Mobile UI: stack & sort cancelled.")
  else
    finish("Finished.")
    chat.add(pack_leftover_message(reachable, worn(), bags))
  end
end

local function start_job(which)
  ui.close(MENU)
  local r, ids = pending_reachable, pending_ids
  if which == "gear" then
    run_job("Sort gear", function() job_sort_gear(r, ids) end)
  elseif which == "stacks" then
    run_job("Stack & sort", function() job_stack_sort(r, ids) end)
  elseif pending_done then
    pending_done()
  end
end

local function define_menu_hooks()
  if menu_hooked then return end
  menu_hooked = true
  ui.on(MENU, function(_, e)
    if e.kind == "close" then
      if pending_done then pending_done() end
      return
    end
    if e.kind == "press" and e.id == MENU_BTN then
      if e.index == 1 then start_job("gear")
      elseif e.index == 2 then start_job("stacks")
      else
        ui.close(MENU)
        if pending_done then pending_done() end
      end
    end
  end)
end

function M.open_menu(reachable, all_bag_ids, on_done)
  if busy then return end
  pending_reachable, pending_ids, pending_done = reachable, all_bag_ids, on_done
  define_menu_hooks()
  ui.window(MENU, {
    modal = true,
    title = "Organize",
    help = "Sort gear empties each wardrobe in turn and repacks from sort order (weapons, then armor); overflow uses other wardrobes before inventory. Stack & sort moves and merges: same item id goes to one bag; abjurations, shards, clusters, job cards (P./M.), and i119 stones group together; usable → field bags; other non-equipment → Mog storage (equipment stays in inventory); retail sort after each round.",
    elements = {
      { type = "text", id = "hint", text = "Only reachable bags are touched (Mog storage in a Mog House, wardrobes you own, and so on). Equipped and locked items stay put.", dim = true },
      { type = "buttons", id = MENU_BTN, label = "", items = { "Sort gear", "Stack & sort", "Cancel" } },
    },
  })
  ui.open(MENU)
end

return M