## Legacy command layout (2026-12-21)

- Read the command rows at the /say anchor used by parse_rows in client/textcmd.rs. In the 2,869,840-byte
  2019 installation the /heal, /yes, /no and /wave IDs were 0x30, 0x9f, 0x9e and 0xa0. In the 2,896,464-byte
  installation reporting 30251101_2 they were 0x32, 0xa9, 0xa8 and 0xaa.
- Compared the latter to the dispatch constants in client/textcmd.rs and the emote numbering in FUN_1007fcc0.
  The old IDs reach other handlers in the present client. The default English macro texts contain the intended
  command names.
- Comparing all 264 named rows in the 2019 table against the 277 in 30251101_2 found 249 names with
  different IDs, including aliases. For example, /yes and /nod share an ID in both tables. Remapping
  /yes alone separated those aliases and left 245 names with different IDs.
- Dispatch keeps the installed IDs and flags. The server installer checks the four original IDs above
  against the handlers and rejects the 2019 layout. This check covers only those four commands.
  The existing-folder picker does not perform it.
