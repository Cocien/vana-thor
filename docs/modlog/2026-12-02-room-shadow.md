## One character shadow in a fixed light's room (2026-12-02)

<!-- dll-build: 30261102_0 -->

- One character shadow in a fixed light's room (ours, 2026-12-02; render/worldshadow.rs `toward_light`, `RoomLight`):
  in a Mog House the characters' map fell straight down from the room's data direction while the room's data light
  also cast a lamp shadow, so a character had two shadows, the lamp's darker one fading in and out with its map. Retail
  draws one silhouette there, from the strongest light its floor takes (weighed by intensity / d^2, FUN_100c94a0), else
  the zone's actor light, held to 40.9 degrees under 60 and eased 0.04 a tick (FUN_10033080). Indoors the characters'
  map now falls from that light, eased the same way, at retail's silhouette strength (it keeps half the light), and no
  lamp shadow is cast in a fixed light's room.
- `actor-shot --effects N` runs the zone's effects first (its data lights light the room and cast as in the client);
  `--walk x0,z0,x1,z1 --frames N --fps F` writes a frame a step along a walk, the camera following.
