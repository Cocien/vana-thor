-- The camera's distance (in and out of battle) and pan speed (the camera add-ons), and the optional extras (zoom by
-- distance, the camera locked to you, your place on screen, Change View swinging behind); the game's back when off.
local GAME = { distance = 1, speed = 1, battle_distance = false, zoom = "game", lock = false, offset_x = 0,
  offset_y = 0, view_reset = false }

local function apply()
  if settings.get("on") then
    local d = settings.get("distance")
    local b = settings.get("battle")
    render.set_camera({ max_distance = math.max(3, d, b), distance = d, speed = settings.get("speed"),
      battle_distance = b > 0 and b or false, zoom = settings.get("true_zoom") and "distance" or "game",
      lock = settings.get("lock"), offset_x = settings.get("offset_x"), offset_y = settings.get("offset_y"),
      view_reset = settings.get("view_reset") })
  else
    render.set_camera(GAME)
  end
end

apply()
events.on("settings_changed", apply)
events.on("unload", function() render.set_camera(GAME) end)
