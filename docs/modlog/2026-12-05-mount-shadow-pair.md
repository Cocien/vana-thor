## A rider and its mount cast one Dynamic shadow (ours, 2026-12-05)

- Retail (30261102 FUN_100cbde0, the mode gate): with config 0x3a High, every actor past the zone / surface / Off /
  height tests takes the silhouette before the riding test, so the rider and its chocobo or mount each lay one, and
  they multiply where they overlap (ZERO / INVSRCCOLOR, "Actor ground shadows"). At Normal ours lays the mount's alone
  and others' riders none. Both are kept as they are: Shadows Retail draws what retail draws.
- Dynamic shadows: an actor drawn into the characters' map (or a lamp's) takes no retail shadow. The mount fades in as
  the rider mounts and out as it gets off, and under half its alpha it is not drawn into the map, so for those frames
  it took retail's silhouette (ours) or blob (others) under the rider's Dynamic shadow: two shadows stacked, the
  silhouette in retail's light direction, then gone as the mount reached half its alpha.
- Now a rider and its mount (actor ids `id` and `id | ride::ANIMAL`) cast as one (client/shadows.rs `with_pairs`):
  when either takes a Dynamic shadow, neither takes retail's. The fading mount has no shadow of its own until it is
  drawn into the map. With Shadows Retail no actor takes a Dynamic shadow, so nothing changes there.
- Seen live (La Theine Plateau, a Galka on a chocobo, Medium, frame by frame): before, the mount's retail silhouette
  showed under the rider's shadow for the frames of the fade in and out; after, none.
