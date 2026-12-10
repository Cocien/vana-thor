## Character Distance and Voyage Distance (ours, 2026-12-03)

- Two Enhanced Graphics rows on a new classic page, Enhanced Distance (with Draw Distance and Model Detail, moved
  from Enhanced Scenery, which was full); modern: Enhanced Graphics > World. Both start at Same (config
  `character_distance` / `voyage_distance` = 1, enhanced::SAME_DISTANCE), which is the Draw Distance row's, so a new
  or older config draws as before. Weak adapters (GL / GLES, software) stay retail as for every Enhanced Graphics row,
  and the weak-adapter reset puts both back to Same.
- Character Distance: retail culls characters at the scenery's D (FUN_100c63d0, by the box's farthest corner); ours
  culls them at D x the row's percent (ZoneRenderer::actor_clip, 0 Unlimited), apart from the scenery's. Effects keep
  the scenery's distance.
- Voyage Distance: in a zone with a voyage path (the ferries and airships, client/voyage.rs) the scenery's clip and the
  camera list's far fill take this row in place of Draw Distance, unless Same.
- Targeting stays retail's: an actor drawn only because a row reaches past Retail (box depth beyond retail's D at the
  player's Clipping) is drawn but no target candidate (World::past_reach in target::candidate, the keys and the mouse
  alike). Before this, Draw Distance past Retail also let far characters be targeted.
- Cost: one box depth per actor a frame, as before.
