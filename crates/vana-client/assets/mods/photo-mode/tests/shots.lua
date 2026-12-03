-- Photo Mode: //photo turns the camera on with this zone's shots; Add saves the view after the selected shot, Go To
-- and //photo go n move the camera there, Play needs two shots; the window closing turns photo mode off.

local on, sent, said, handler, open = nil, {}, {}, nil, false
local pose = { x = 1, y = -2, z = 3, yaw = 90, pitch = 10, roll = 0, focal = 350, focus = 5, frame = 0 }
render.photo = function()
  if not on then return nil end
  local p = {}
  for k, v in pairs(pose) do p[k] = v end
  p.mine, p.playing, p.at, p.length, p.shots = true, false, 0, 0, 0
  return p
end
render.set_photo = function(v)
  sent[#sent + 1] = v
  if v == true then on = true elseif v == false then on = false end
end
render.set_photo_shots = function(s) sent[#sent + 1] = { shots = #s } end
render.photo_play = function(v) sent[#sent + 1] = { play = v } end
ui.window = function() end
ui.show = function() open = true end
ui.close = function() open = false end
ui.is_open = function() return open end
ui.update = function() end
ui.on = function(_, f) handler = f end
timer.every = function() return 1 end
timer.cancel = function() end
game.zone = function() return 230 end
chat.add = function(t) said[#said + 1] = t end
game.player = function() return { pos = { x = 0, y = 0, z = 0 } } end
local shown = true
ui.native = { interface = function(v) shown = v end }
local C = {}
commands.register = function(n, f) C[n] = f end
load(TEST.source("init.lua"), "@init.lua")()

C.photo()
assert(on and open, "//photo turns it on and shows the window")
assert(sent[1] == true and sent[2].shots == 0)

handler("photo", { kind = "press", id = "edit", index = 1 })
pose.x = 5
handler("photo", { kind = "press", id = "edit", index = 1 })
local list = storage.account.shots["230"]
assert(#list == 2 and list[1].x == 1 and list[2].x == 5 and list[1].secs == 4, "two shots saved for zone 230")

handler("photo", { kind = "press", id = "play", index = 2 })
assert(sent[#sent].play.loop == true and sent[#sent].play.from == 1)

C.photo("go", "1")
local last = sent[#sent]
assert(type(last) == "table" and last.x == 1 and last.yaw == 90, "go 1 moves the camera to shot 1")

C.photo("go", "9")
assert(said[#said]:find("no shot 9"))

handler("photo", { kind = "press", id = "edit", index = 3 })
assert(#storage.account.shots["230"] == 1)
handler("photo", { kind = "press", id = "play", index = 1 })
assert(said[#said]:find("two shots"), "playback needs two shots")

handler("photo", { kind = "press", id = "leave", index = 1 })
assert(shown == false, "Hide Interface hides it")
handler("photo", { kind = "close" })
assert(on == false and not open, "closing the window ends photo mode")
assert(shown == true, "and shows the interface again")

-- A shot far from where we stand now is kept, with a word that the camera stops short of it.
C.photo()
storage.account.shots["230"] = { { x = 0, y = 0, z = 0, secs = 4 }, { x = 200, y = 0, z = 0, secs = 4 } }
C.photo("play")
assert(said[#said]:find("shot 2 is more than 50 away"), said[#said])

-- The Scene page: weather (thunder left out), hour, depth of field and the held pose go to set_photo.
handler("photo", { kind = "set", id = "weather", index = 8 })
assert(sent[#sent].weather == 6, "Rain is weather 6")
handler("photo", { kind = "set", id = "weather", index = 16 })
assert(sent[#sent].weather == 16, "after Blizzards comes Auroras: no thunder")
handler("photo", { kind = "set", id = "weather", index = 1 })
assert(sent[#sent].weather == false, "Server's gives it back")
handler("photo", { kind = "set", id = "hour", index = 20 })
assert(sent[#sent].hour == 18)
handler("photo", { kind = "set", id = "dof", index = 7 })
assert(sent[#sent].dof == 50)
handler("photo", { kind = "set", id = "dof", index = 2 })
assert(sent[#sent].dof == 0, "Off")
handler("photo", { kind = "set", id = "dof", index = 1 })
assert(sent[#sent].dof == false, "the setting's")
handler("photo", { kind = "set", id = "anim", index = 2 })
assert(sent[#sent].pause == true)
handler("photo", { kind = "set", id = "frame", index = 49 })
assert(sent[#sent].frame == 4)
