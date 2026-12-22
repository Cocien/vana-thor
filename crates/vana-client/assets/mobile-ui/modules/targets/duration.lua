-- Upper-bound effect lengths (from LSB actions data, same source as the Timers mod tables).

local loaded, by_status = false, {}

local function load()
  if loaded then return end
  loaded = true
  local raw = fs.read("data/status_duration.tsv")
  if not raw then return end
  for line in raw:gmatch("[^\n]+") do
    if line:sub(1, 1) ~= "#" then
      local id, sec = line:match("^(%d+)%s*(%d+)")
      if id then by_status[tonumber(id)] = tonumber(sec) end
    end
  end
end

local M = {}

function M.seconds(status)
  load()
  return by_status[status]
end

return M