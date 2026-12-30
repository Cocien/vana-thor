-- Toggle ui.native.hide for one or more stock panels with per-panel state.

return {
  -- setting_key: when false, party/targets force want off; where uses require_setting (no-op entire call).
  track = function(panels, setting_key, opts)
    opts = opts or {}
    local hidden = {}
    return function(want)
      if setting_key and not settings.get(setting_key) then
        if opts.require_setting then return end
        want = false
      end
      for _, id in ipairs(panels) do
        if want and not hidden[id] then
          ui.native.hide(id, true)
          hidden[id] = true
        elseif not want and hidden[id] then
          ui.native.hide(id, false)
          hidden[id] = nil
        end
      end
    end
  end,
}