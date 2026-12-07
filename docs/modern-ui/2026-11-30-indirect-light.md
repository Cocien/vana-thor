- Enhanced Graphics' Indirect Light row (ours, 2026-11-30): Off / On, under Lighting on Lighting & Shadows (modern) and
  Enhanced World (classic). On, a grid of probes around our character (render/probes.rs), baked on worker threads from
  the zone's collision mesh, holds how much of the sky each spot sees; characters under arches, roofs and in narrow
  alleys keep only that share of their ambient (never under 0.55, half as much at night), the darker of it and the
  Dynamic shadows' shade. The open and the scenery are unchanged, rooms with a fixed light are left alone. Config key
  `indirect_light`, off by default; on an adapter that can't run Enhanced Graphics it stays off.
