local M = {}

function M.trim(s)
  return (s or ""):gsub("^%s+", ""):gsub("%s+$", "")
end

--- Ensures a mod command line starts with //.
function M.slash_cmd(line)
  line = M.trim(line)
  if line == "" then return "" end
  if not line:find("^//") then line = "//" .. line end
  return line
end

return M