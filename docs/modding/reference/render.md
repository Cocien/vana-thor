# `render`

`render` changes how the world is drawn: how a single entity looks (hidden, renamed, recoloured, faded, tinted,
resized), extra post-process shader passes over the 3D scene, and the camera's distance and speed. No permission is
needed. Entity looks and shader passes belong to your mod: they take effect from the next drawn frame and are removed
when the mod unloads. Camera changes are queued (applied after the mod phase, so a value read back in the same frame
is the old one) and last until logout, even after the mod unloads. Scene-wide switches such as the wireframe view, the
background colour, the ambient light and the animation speed are behaviour switches: see
[`client.set_option`](client.md#clientset_option).

```lua
-- Hide every other player's model and name plate while the mod runs.
for _, e in ipairs(game.entities({ kinds = { "player" } })) do
  if not e.me then
    render.entity(e.id, { hidden = true })
  end
end
```

## Functions

| Function | What it does |
| --- | --- |
| [`render.entity(id, look?)`](#renderentity) | Sets or clears how one entity is drawn. |
| [`render.clear()`](#renderclear) | Clears every entity look the mod set. |
| [`render.shader(id, wgsl?)`](#rendershader) | Adds, replaces or removes a post-process shader pass. |
| [`render.shader_params(id, params)`](#rendershader_params) | Sets a shader pass's four parameter vectors. |
| [`render.camera_distance()`](#rendercamera_distance) | The camera distance scale (1 the game's). |
| [`render.set_camera_distance(scale)`](#renderset_camera_distance) | Sets the camera distance scale. |
| [`render.camera()`](#rendercamera) | The camera's settings and where it is. |
| [`render.set_camera(camera)`](#renderset_camera) | Changes the camera's distance, limit, speed, battle distance and extras (true zoom, lock, offset, view reset). |
| [`render.photo()`](#renderphoto) | Photo mode's camera and playback, or `nil` while it is off. |
| [`render.set_photo(photo)`](#renderset_photo) | Turns photo mode on or off, or moves its camera. |
| [`render.photo_shots()`](#renderphoto_shots) | Photo mode's saved shots. |
| [`render.set_photo_shots(shots)`](#renderset_photo_shots) | Replaces photo mode's shots. |
| [`render.photo_play(play)`](#renderphoto_play) | Plays the shots along a smooth path, or stops. |

## `render.entity`

```lua
render.entity(id, look?) -> nothing
```

Sets how one entity (a player, NPC, monster, or your character) is drawn while your mod is loaded, or clears your
mod's look for it when `look` is `nil`. Each call replaces the entity's whole look: fields you leave out go back to
how the game draws it.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | `integer` | yes | The entity's server id (`entity.id`; `game.player().id` for yourself). |
| `look` | `table` | no, default `nil` | The look (below); `nil` removes your mod's look for this entity. |

**`look` fields**

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `hidden` | `boolean` | `false` | `true` hides the entity's model and its name plate. |
| `name` | `string` | the entity's name | The name its plate shows. |
| `name_colour` | `{r, g, b, a}` | the game's colour | The plate's colour, 0..255 per channel (named or positional; each defaults to 255). |
| `alpha` | `number` | unchanged | Opacity 0..1 (clamped). The model is never drawn more opaque than the game would draw it. |
| `tint` | `{r, g, b}` | unchanged | Multipliers for the model's colour, 1 = unchanged, e.g. `{1, 0.5, 0.5}` or `{g = 0.5, b = 0.5}` for reddish (named or positional; each defaults to 1). |
| `scale` | `number` | unchanged | The model's size factor, clamped to 0.05..20. |

**Returns** nothing.

**Example**

```lua
-- Our target in a pale blue, half see-through, half size, renamed.
local t = game.target()
if t then
  render.entity(t.id, {
    name = "Practice Dummy", name_colour = { 120, 200, 255 },
    alpha = 0.5, tint = { 0.6, 0.8, 1.0 }, scale = 0.5,
  })
end
```

A look is kept by server id, so it applies again whenever that entity is drawn, until you clear it. When two mods set
a look for the same entity, the latest call wins; `render.entity(id, nil)` only removes a look your mod set, and
the other mod's earlier look does not come back.

## `render.look`

```lua
render.look(id, look?) -> nothing
```

Draws a player-style character with other parts while your mod is loaded: another race or face, or other gear
models. The parts you leave out stay the character's, and they follow its changes (a gear swap shows in the
slots you did not set). The model is built again whenever the look changes, as a gear change does. `game.entity()`
and `game.player()` still give the real look. Monsters, NPCs drawn from one model and characters in costume are not
changed. The newest mod's look wins for an entity.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | `integer` | yes | The entity's server id; ourselves too (`game.player().id`). |
| `look` | `table` | no | The parts to draw, all optional: `race` (1 Hume male, 2 Hume female, 3 Elvaan male, 4 Elvaan female, 5 Tarutaru male, 6 Tarutaru female, 7 Mithra, 8 Galka), `face` (as `game.entity().look.face`), and `head`, `body`, `hands`, `legs`, `feet`, `main`, `sub`, `range` (model ids, as `game.entity().look` gives them). Left out: your mod's look for the entity is removed. |

**Returns** nothing.

**Errors** `render.look: race is 1..8`, `render.look: face is 0..255`, `render.look: <slot> is a model id 0..4095`.

**Example**

```lua
-- Wear the target's look.
commands.register("copylook", function()
  local t = game.entity(game.player().target or 0)
  if t and t.look then
    local l = t.look
    render.look(game.player().id, { race = t.race, face = l.face, head = l.head, body = l.body, hands = l.hands,
      legs = l.legs, feet = l.feet, main = l.main, sub = l.sub, range = l.range })
  end
end)
```

## `render.clear`

```lua
render.clear() -> nothing
```

Removes every entity look your mod set with `render.entity` and `render.look`. Other mods' looks stay.

**Returns** nothing.

**Example**

```lua
commands.register("looks_off", function()
  render.clear()
  print("Every entity looks as the game draws it again.")
end)
```

## `render.shader`

```lua
render.shader(id, wgsl?) -> nothing
```

Adds a post-process pass written in WGSL (the WebGPU shading language), replaces the source of your pass `id`, or
removes it when `wgsl` is `nil`. A pass runs once a frame over the finished 3D scene (including effects and `draw`
lines, rings and boxes), before the screen fades, name plates and the interface are drawn, so it changes the world
but not the menus.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | `string` | yes | The pass's name (your mod's; another mod's `"blur"` is a different pass). |
| `wgsl` | `string` | no, default `nil` | The shader source (below); `nil` removes the pass. Removing a pass that does not exist does nothing. |

**Returns** nothing.

**Example**

```lua
-- A grayscale pass; its strength is post.p[0].x (0 = full colour, 1 = grey).
render.shader("gray", [[
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let c = textureSample(scene, samp, in.uv);
  let g = dot(c.rgb, vec3<f32>(0.299, 0.587, 0.114));
  return vec4<f32>(mix(c.rgb, vec3<f32>(g), post.p[0].x), c.a);
}
]])
render.shader_params("gray", { { 1 } })
```

**What you write.** Your source must define exactly this entry point; the client adds the declarations below in
front of it, so do not declare them yourself (and do not reuse the names `Post`, `VsOut`, `vs_main`, `scene`, `samp`,
`post` or `depth`):

```wgsl
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32>
```

It is called once for every pixel of the scene. The colour it returns replaces that pixel (no blending), so return
the scene's sample for pixels you want unchanged.

**What the shader gets**

| Name | WGSL type | What it is |
| --- | --- | --- |
| `scene` | `texture_2d<f32>` | A copy of the frame drawn so far, including the passes before this one. Read it with `textureSample(scene, samp, uv)`. |
| `samp` | `sampler` | A linear-filtering sampler for `scene`. |
| `depth` | `texture_depth_2d` | The scene's depth buffer: 0.0 at the camera's near plane (0.1 yalms), 1.0 at the far plane (2000 yalms), not linear in distance. Read it with `textureLoad(depth, vec2<i32>(in.pos.xy), 0)`. `draw` shapes do not write into it. |
| `post.size` | `vec2<f32>` | The scene's size in pixels (width, height): the window's size, unless the 3D scene is drawn at another resolution. `1.0 / post.size` is one pixel in `uv` units. |
| `post.time` | `f32` | Seconds since this login, rising steadily; use it for animation. |
| `post.p[0]` .. `post.p[3]` | `vec4<f32>` each | Your four parameter vectors, set with [`render.shader_params`](#rendershader_params); all zeros until set. |
| `in.uv` | `vec2<f32>` | This pixel's place on the screen, 0..1: (0, 0) is the top-left corner, (1, 1) the bottom-right. |
| `in.pos` | `vec4<f32>` | This pixel's position in the scene, in pixels (`in.pos.xy`; pixel centres are at .5), the same units as `post.size`. |

The view distance in yalms of a pixel, from its depth `d`, is `0.1 * 2000.0 / (2000.0 - d * 1999.9)`. A complete pass
that adds distance fog with it:

```wgsl
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
  let c = textureSample(scene, samp, in.uv);
  let d = textureLoad(depth, vec2<i32>(in.pos.xy), 0);
  let dist = 0.1 * 2000.0 / (2000.0 - d * 1999.9);
  // post.p[0].x: the distance of full fog; post.p[1].rgb: the fog colour.
  let k = clamp(dist / max(post.p[0].x, 1.0), 0.0, 1.0);
  return vec4<f32>(mix(c.rgb, post.p[1].rgb, k), c.a);
}
```

Passes run in the order they were first added, across all mods; giving an existing pass a new source keeps its place
and its parameters. The source is compiled when the next frame is drawn: an error in it shows as a line in the chat log
(`render.shader <id>: <error>`) and the pass is skipped until you give it a source that compiles. Your passes are
removed when the mod unloads.

## `render.shader_params`

```lua
render.shader_params(id, params) -> nothing
```

Sets the four parameter vectors your pass reads as `post.p[0]` .. `post.p[3]`. Use it to drive a pass from Lua
(strength, colour, distances) without recompiling it. It takes effect from the next drawn frame.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | `string` | yes | Your pass's name, as given to `render.shader`. |
| `params` | `number[][]` | yes | Up to four lists of up to four numbers: `params[1]` is `post.p[0]` (x, y, z, w), `params[2]` is `post.p[1]`, and so on. Give the numbers positionally, `{ {1, 0, 0, 0} }`, or by name, `{ {x = 1} }`. |

**Returns** nothing.

**Errors** `no shader <id>` when your mod has no pass with that id.

**Example**

```lua
-- Fade the "gray" pass in over two seconds with /grayin.
commands.register("grayin", function()
  for i = 1, 20 do
    render.shader_params("gray", { { i / 20 } })
    sleep(0.1)
  end
end)
```

Only the numbers you give change: `{ {0.5} }` sets `post.p[0].x` and leaves the other fifteen as they were. Extra
vectors or numbers past four are ignored.

## `render.camera_distance`

```lua
render.camera_distance() -> number
```

The camera distance scale a mod set with `render.set_camera_distance` or `render.set_camera`: how far the drawn eye is
from the point it looks at, as a share of the game's normal distance.

**Returns** `number`: the scale (for example 1.5); `1`, the game's distance, until a mod has set one.

**Errors** `game state is not available here ...` in the lobby or inside a chat filter.

**Example**

```lua
local k = render.camera_distance()
print(("Camera distance: %.2f"):format(k))
```

## `render.set_camera_distance`

```lua
render.set_camera_distance(scale) -> nothing
```

Sets how far the drawn eye is from the point it looks at, as a share of the game's normal distance (1 = normal, 2 =
twice as far). The camera still moves and swings as usual; only the eye's distance is scaled, and the eye is pulled in
short of walls behind it.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `scale` | `number` | yes | The distance scale, clamped to 0.5 .. `max_distance` (3 unless changed with `render.set_camera`, at most 10). |

**Returns** nothing.

**Example**

```lua
-- /far zooms out to twice the normal distance.
commands.register("far", function()
  render.set_camera_distance(2)
end)
```

Queued: applied after the mod phase. It is ignored while the camera is in first person, has no effect while locked on
to a target, and lasts until logout (also after the mod unloads). The same as `render.set_camera({distance = scale})`.

## `render.camera`

```lua
render.camera() -> table
```

The camera's settings and where it is now, as drawn.

**Returns** `table`:

| Field | Type | Description |
| --- | --- | --- |
| `distance` | `number` | The drawn eye's distance scale (1 unless a mod set it). |
| `max_distance` | `number` | The largest `distance` allowed (3 unless a mod changed it). |
| `speed` | `number` | The scale of how fast the camera keys turn and raise the camera (1 unless a mod set it). |
| `battle_distance` | `number?` | The distance used while engaged; `nil` when none is set. |
| `first_person` | `boolean` | Whether the camera is in first person. |
| `zoom` | `string` | `"game"` or `"distance"`, as set with `render.set_camera`. |
| `lock` | `boolean` | Whether the camera is locked to the character. |
| `offset_x`, `offset_y` | `number` | Where the character sits on screen, percent of the screen's height right of and above the middle. |
| `view_reset` | `boolean` | Whether the controller's Change View button swings the camera behind. |
| `eye` | `{x, y, z}` | The camera's position, in world coordinates. |
| `look` | `{x, y, z}` | The point it looks at, in world coordinates. |

**Errors** `game state is not available here ...` in the lobby or inside a chat filter.

**Example**

```lua
local c = render.camera()
local dx, dz = c.look.x - c.eye.x, c.look.z - c.eye.z
print(("Camera %.1f yalms behind, distance x%.2f"):format(math.sqrt(dx * dx + dz * dz), c.distance))
```

## `render.set_camera`

```lua
render.set_camera(camera) -> nothing
```

Changes the camera's settings; only the fields you give change. Use it to let the player zoom out further, slow the
camera down, or pull out automatically in battle.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `camera` | `table` | yes | The settings to change (below). |

**`camera` fields**

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `distance` | `number` | unchanged | The drawn eye's distance scale, as `render.set_camera_distance`: clamped to 0.5 .. `max_distance`. |
| `max_distance` | `number` | unchanged | The largest distance scale allowed, clamped to 0.5..10 (3 to start with). A current distance above it is pulled in to it. |
| `speed` | `number` | unchanged | How fast the camera keys turn and raise the camera, as a scale: clamped to 0.1..5 (1 to start with). |
| `battle_distance` | `number` or `false` | unchanged | The distance scale while engaged (clamped to 0.5..10, and to `max_distance` when used): the camera moves to it on engaging and back to the earlier distance on disengaging. `false` removes it. |
| `zoom` | `string` | unchanged | `"distance"`: the mouse wheel and the zoom keys move the camera nearer and farther (a notch is 10 %, within 0.5 .. `max_distance`) and leave the field of view alone; both zoom keys at once ease it back to 1. `"game"` (to start with): they narrow and widen the field of view, as the game does. |
| `lock` | `boolean` | unchanged | `true`: the camera goes with the character at once as it moves, instead of easing after it and swinging round as it sets off and stops; slopes and stairs don't tilt it. Pulled in by a wall, it eases back out to the game's distance. `false` (to start with): the game's camera. |
| `offset_x`, `offset_y` | `number` | unchanged | Where the character sits on screen: percent of the screen's height right of (negative: left of) and above (negative: below) the middle, clamped to -45..45 (0 to start with). The camera moves aside by a share of its distance, so the character keeps its place at any zoom, and stops short of walls. It eases back to the middle in first person, while locked on, in events and in photo mode. |
| `view_reset` | `boolean` | unchanged | `true`: the controller's Change View button swings the camera round behind the character, as Home does, instead of going to first person (in first person or locked on it still toggles). The keyboard's first-person key is unchanged. `false` (to start with): the game's. |

**Returns** nothing.

**Errors** A conversion error when a field has the wrong type (for example `battle_distance = true`); `zoom must be "distance" or "game"` for any other `zoom`.

**Example**

```lua
-- Allow zooming out to 5x, pull out to 4x in battle, and turn a little slower.
render.set_camera({ max_distance = 5, battle_distance = 4, speed = 0.8 })
```

Queued: applied after the mod phase, limits first, so a `distance` given in the same call is clamped to the new
`max_distance`. Setting or removing `battle_distance` while engaged moves the camera at once. The settings last until
logout, also after the mod unloads: a mod that turns on `zoom`, `lock`, an offset or `view_reset` should turn them off
again when it is turned off or unloaded, as the bundled Camera Range mod does.

## Photo mode

Photo mode is a free camera apart from the game's, for screenshots and camera moves. A mod turns it on (the bundled
Photo Mode mod does with `//photo`). While it is on:

- the movement keys or left stick fly the camera along the view, the camera keys, right stick or a mouse drag turn it,
  Q / E move it down / up (with the default control type, where Q / E turn), the wheel zooms, and Shift / B held flies
  at a quarter speed;
- your character stands where it is: the inputs go to the photo camera, and nothing is sent to the server for it;
- the eye stays within 50 of your character, so the view stays where the zone is loaded around you.

The game camera keeps running underneath, so it is where it was when photo mode ends. Photo mode ends on its own when
an event or a talk starts, on zoning, at K.O., when fishing, in the Mog House layout or the garden, and when the mod
that turned it on is unloaded or suspended. Only that mod can move it; any mod can turn it off. Requests are queued like the
camera's: applied after the mod phase, so `render.photo()` shows them from the next frame.

Poses use the world's coordinates (Y is down, as `game.player()` gives positions), angles in degrees (yaw as
`math.atan(x, z)` of the view, pitch up positive, roll), and `focal`, the zoom as the game camera's focal length
(100..1600; 350 is the game's default, larger is narrower), and `focus`, how far ahead of the eye the view's target
point is (0.5..50): depth of field focuses there, and the shadows centre on it. It starts at the game camera's distance.

## `render.photo`

```lua
render.photo() -> table?
```

Photo mode's state, or `nil` while it is off.

**Returns** `{x, y, z, yaw, pitch, roll, focal, focus, weather, hour, dof, paused, frame, speed, shots, playing, looped,
at, length, mine}`: the pose, the local looks (`nil` where the server's or the setting's are drawn), whether our
character's animation is held and how far past the hold it shows (seconds), the flying speed scale, how many shots there are, whether they are playing (and looped), the seconds into playback, playback's
length in seconds, and whether your mod turned photo mode on.

**Example**

```lua
local p = render.photo()
if p then print(("Photo camera at %.1f, %.1f, %.1f"):format(p.x, p.y, p.z)) end
```

## `render.set_photo`

```lua
render.set_photo(photo) -> nothing
```

`true` turns photo mode on, starting from where the game camera is; `false` turns it off. A table changes it: `on`
first (`true` / `false`), then any of `x`, `y`, `z` (the eye, all three), `yaw`, `pitch`, `roll`, `focal`, `focus` and `speed`
(the flying speed's scale, 0.1..5). Values are kept in range: pitch within 86 degrees, roll within 45, the eye within
50 of your character. Setting a pose field stops playback; `speed` alone does not. Photo mode does not start during an event, while K.O., fishing
or zoning.

Local looks, drawn by this client alone and never sent (`false` gives each back):

| Field | Type | Description |
| --- | --- | --- |
| `weather` | `integer` or `false` | A zone weather number (0 clear, 1 sunshine, 2 clouds, 3 fog, 4 hot spells, 5 heat wave, 6 rain, 7 squall, 8 dust storm, 9 sand storm, 10 wind, 11 gales, 12 snow, 13 blizzards, 14 thunder, 15 thunderstorms, 16 auroras, 17 stellar glare, 18 gloom, 19 darkness): the light, sky, wet ground, footsteps, swaying grass and the weather's effects (rain, snow and their sounds) as in that weather; in a zone without that weather's data, as in sunshine. A change is drawn at most once a second. |
| `hour` | `number` or `false` | A fixed time of day, 0..24: the light, the sky and the effects that follow the hour, as when a cutscene holds the clock. The hour drawn sweeps to a new one (six hours a second) rather than jumping, and back to the real hour when given back (at once when photo mode ends). `render.photo()` gives the weather and hour asked
for; the ones drawn follow them. The clock, the music and everything else keep the real time. |
| `dof` | `number` or `false` | A depth of field strength, 0..100, in place of the setting's; only on an adapter that runs Enhanced Graphics. |
| `pause` | `boolean` | `true` holds your character's animation where it is; `false` lets it go on from there. Other actors keep moving. |
| `frame` | `number` | While held: shows the pose this many seconds past the hold (0..4), as a frame slider (ignored while not held). |

They all go when photo mode ends. Thunder and thunderstorms bring their lightning, which flashes the screen: the
bundled Photo Mode mod leaves them out.

**Example**

```lua
render.set_photo({ on = true, focal = 600, weather = 12, hour = 18 })
```

## `render.photo_shots`

```lua
render.photo_shots() -> table
```

The shots, in order: each a pose as `render.photo()` gives it with `secs`, the time from it to the next shot. Empty
while photo mode is off.

## `render.set_photo_shots`

```lua
render.set_photo_shots(shots) -> nothing
```

Replaces the shots (at most 64): each `{x, y, z, yaw, pitch, roll, focal, focus, secs}` (`focus` default 5, `secs`
0.5..60, default 4). Stops
playback. Shots are kept as given, also when they lie farther than 50 from your character (a zone's saved shots,
for instance): while one plays or is gone to, the eye is held 50 from your character. Shots last while photo mode is
on; keep them in your mod's storage to bring them back.

**Example**

```lua
-- Add where the camera is now as a new shot.
local p = render.photo()
local shots = render.photo_shots()
shots[#shots + 1] = { x = p.x, y = p.y, z = p.z, yaw = p.yaw, pitch = p.pitch, roll = p.roll, focal = p.focal,
  focus = p.focus, secs = 4 }
render.set_photo_shots(shots)
```

## `render.photo_play`

```lua
render.photo_play(play) -> nothing
```

Plays the shots (two or more): the camera moves along a smooth path through each of them in turn, starting at rest
and (not looped) ending at rest, the turn, zoom and roll eased with it (yaw the short way round). The path is timed:
each shot's `secs` is how long the camera takes to the next, and legs of different lengths join without a jump in
speed. `true` plays from the first shot, `{from = n, loop =
true}` from shot `n` (1-based), looping from the last back to the first, and `false` stops. Flying the camera stops
playback too.
