-- Shared layout width and settings helpers for Mobile UI panels.

return {
  FRAME_W = 200,
  PLACE_SAVE_SEC = 0.25,
  shorten = function(s, n)
    if #s <= n then return s end
    return s:sub(1, n - 1) .. "..."
  end,
  layout_mode = function()
    return settings.get("layout_all_panels")
  end,
  overlay_mode = function()
    return settings.get("party_display") == "Overlay"
  end,
}