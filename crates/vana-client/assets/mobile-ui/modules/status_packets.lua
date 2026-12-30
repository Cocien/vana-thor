-- Battle message ids for status landed / removed (party buff tracking and mob debuffs).

local LANDED = { [127] = true, [186] = true, [230] = true, [236] = true, [237] = true, [242] = true, [243] = true,
  [266] = true, [267] = true, [268] = true, [271] = true, [277] = true, [278] = true, [319] = true, [320] = true }
local REMOVED = { [83] = true, [123] = true, [159] = true, [321] = true, [341] = true, [343] = true, [378] = true,
  [453] = true }
local WORN = { [204] = true, [206] = true }

local function apply_results(results, put, take)
  for _, r in ipairs(results or {}) do
    if LANDED[r.message] and r.value and r.value > 0 then
      put(r.value)
    elseif REMOVED[r.message] then
      take(r.value)
    end
    local p = r.proc
    if p and (p.message == 160 or p.message == 164) and p.value and p.value > 0 then
      put(p.value)
    end
  end
end

return {
  WORN = WORN,
  apply_results = apply_results,
}