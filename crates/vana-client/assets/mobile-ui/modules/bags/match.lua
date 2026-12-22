-- Item name search (same rules as the Find mod's /find).

local M = {}

function M.norm(q)
  q = (q or ""):match("^%s*(.-)%s*$") or ""
  if q == "" then return "" end
  return q:lower()
end

function M.item_name(id)
  local r = res.item(id)
  return r and r.name or nil
end

function M.matches(id, query)
  if query == "" then return true end
  local name = M.item_name(id)
  return name and name:lower():find(query, 1, true) ~= nil
end

return M