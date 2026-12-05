## A rider and its mount cast one Dynamic shadow (ours, 2026-12-05)

- Retail (30261102 FUN_100cbde0, the mode gate): with config 0x3a High, every actor past the zone / surface / Off /
  height tests takes the silhouette before the riding test, so the rider and its chocobo or mount each lay one, and
  they multiply where they overlap (ZERO / INVSRCCOLOR, "Actor ground shadows"). At Normal ours lays the mount's alone
  and others' riders none. Both are kept as they are: Shadows Retail draws what retail draws.
- Dynamic shadows: an actor drawn into the characters' map (or a lamp's) takes no retail shadow. An actor under half
  its alpha or whose textures are not yet in is not drawn into the map. The mount fades out as the rider gets off, and
  as the rider mounts it can lag the rider's fade in (seen live: rider at alpha 1.0, mount at 0.19 and 0.38), so for
  those frames it took retail's silhouette (ours) or blob (others) under the rider's Dynamic shadow: two shadows
  stacked, the silhouette in retail's light direction, then gone as the mount reached half its alpha.
- Now a rider and its mount (actor ids `id` and `id | ride::ANIMAL`) cast as one (client/shadows.rs `with_pairs`):
  when one takes a Dynamic shadow and the other is not drawn into the maps (its alpha or textures), neither takes
  retail's; the fading one has no shadow of its own until it is drawn into the map. A partner drawn in full but left out
  for where it stands (the characters' map's edge, a lamp's cover, a lit area) keeps retail's, as any actor does. With
  Shadows Retail no actor takes a Dynamic shadow, so nothing changes there.
- Seen live (La Theine Plateau, a Galka on a chocobo, Medium, frame by frame): before, the mount's retail silhouette
  showed under the rider's shadow for the frames of the fade in and out; after, none.
