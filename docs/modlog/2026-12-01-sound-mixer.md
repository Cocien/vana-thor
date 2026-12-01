## Sound: a mixer for world, ambient and interface sounds, and more effect channels (2026-12-01)

- Retail has two in-game volumes (Gameplay page config 10 music, 9 sound effects) and the Config tool's Sound (0007),
  Sound Effect Channels (0029, 12 to 20) and sound in the background (0035). All are unchanged.
- Ours (not retail): in game, Settings > Sound gives World Effects, Ambient and Interface sliders, each a share (0 to
  100%, default 100%) of the Sound Effects volume. World takes play_se, the positioned voices and the scheduler's
  stream; Ambient the zone loop (FUN_10036170's voice); Interface the menu and targeting sounds, the chat `<call>`
  (FUN_100380f0) and Lua mod sounds. At 100% each level is retail's to the unit. The event volumes (ops 0x69 / 0x6a)
  still multiply on top, and a slider move does not reset them (only config 9 / 10 do, FUN_101aa650).
- The shares apply in game only, where their rows are; the title, lobby and character creator sound as retail does.
- Sound Effect Channels goes on to 24, 32, 48, 64 and 100 (not retail). The mixer keeps retail's 20 slots unless more
  are set, so at 12 to 20 a full table steals at 20 as FUN_1023fb90 does. Event op 0xd9 still raises the limit to 20
  for the event, or keeps the setting's own when that is more.
- VanaCore reports that in the retail exe a sound that fails to start gets handle -1 and a later stop of it stops every
  sound. Ours has no such handle: callers own their handles, 0 is none, and a stop only reaches voices with its handle
  (mixer test a_refused_sound_stops_nothing).
