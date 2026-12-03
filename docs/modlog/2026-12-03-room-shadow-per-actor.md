## Each character's room shadow from where it stands (2026-12-03)

<!-- dll-build: 30261102_0 -->

- Each character's shadow in a fixed light's room from its own light (ours, 2026-12-03; render/worldshadow.rs
  `RoomCaster`, `room_shear`; zone.wgsl `vs_char_shadow`, `room_sheared`): the room's characters' map fell along the
  light worked out for our character alone, so in a Mog House the moogle's shadow swung round with ours as we walked
  though the moogle stood still. Retail keeps a light state per silhouette caster (FUN_10033080's eased light, one per
  caster; render/shadow.rs `state`), each from the strongest light its own floor takes at its own place. Indoors every
  other character now keeps its own eased room light, settled on its lamp when it first casts, and goes into the map
  sheared about its feet so its shadow on its floor falls along that light; it shades its own surface the same way.
  Our character and its mount cast as before. Outdoors, and with the Dynamic shadows off, nothing changes.
- The skinned pose region gains a row (POSE_HEAD 7): the room shear, zero everywhere but there.
