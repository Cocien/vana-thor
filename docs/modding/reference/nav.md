# `nav`

Walking routes over the zone's ground, as Navigator uses them. Points are tables `{ x = , y = , z = }` in world units.
These calls need a character in the world.

## `nav.step`

```lua
nav.step(start, goals, rejoin) -> boolean, table?
```

Starts a route search in the background when `start` is given, and polls it when called without arguments. A new start
replaces the search that runs.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `start` | `table` | no | Where the route begins. Leave it out to poll. |
| `goals` | `table` | no | A list of up to 64 points, each with an optional `tolerance` (1.25). |
| `rejoin` | `boolean` | no | Search for a way back onto a route. |

**Returns** whether the search is over, then the route: a list of `{ x, y, z, remaining }` (`remaining` is the distance
left from there), or nil when there is none.

**Errors** `Invalid waypoint` for a point that is not finite or too far out.

## `nav.cancel`

```lua
nav.cancel()
```

Stops the search that runs, if any.

**Returns** nothing.

## `nav.reaches`

```lua
nav.reaches(a, b) -> boolean
```

Whether a straight walk from `a` to `b` works on the zone's ground.

**Parameters**

| Parameter | Type | Required | Description |
| --- | --- | --- | --- |
| `a` | `table` | yes | The first point. |
| `b` | `table` | yes | The second point. |

**Errors** `Invalid waypoint` for a point that is not finite or too far out.

## `nav.travel_speeds`

```lua
nav.travel_speeds() -> number, number
```

The current walking speed and the mounted (chocobo) speed, in world units per second.

## `nav.sub_area`

```lua
nav.sub_area() -> integer?
```

The current sub-area's id in the zone, or nil when there is none.
