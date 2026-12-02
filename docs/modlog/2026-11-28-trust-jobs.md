## Trusts' jobs: none from the server or FFXiMain; ours by model (2026-11-28)

FFXiMain 30261006_0.

- Three handlers write a party record's jobs (+0x69 main job, +0x6a level, +0x6b sub job, +0x6c level, +0x6d master
  level): 0x0DD (LAB_100ea380, packet @0x22..0x27), 0x0E2 (LAB_100ea560 at 0x100ea663, the same bytes) and 0x0DF
  (LAB_100e9cb0 at 0x100e9de2, @0x20..0x25). None has a trust branch. A server may leave them 0 for a trust; LSB fills
  them (s2c 0x0dd_group_list.cpp, 0x0df_group_attr.cpp). No other packet about a trust carries a job: 0x00E gives its
  model and name, 0x0C8 its id, index and flags, 0x067 its owner, 0x02D its call line (message 711).
- The only reader: FUN_102028a0, the party window's row helper while Rearrange holds the cursor (DAT_106643e8, set by
  FUN_10202d60). It packs slot +0x6d / +0x6f (jobs) and +0x6e / +0x70 (levels) into a kind 0x40 record for
  FUN_101ca6c0, which draws a job only for 1..0x16. Member List and Level Sync take jobs from search results.
- The trust test FUN_10201eb0 (slot used, ActIndex > 0x6ff) gates the TP number, Focus and the trusts-only counts,
  never a job. No table in .rdata / .data maps a trust (spell, number or model) to a job.
- Trust spell records: nothing reads +0x52 (a u16 stepping by 4 from 11000) or +0x54 (the trust's number). +0x3e is
  the auto-sort key, +0x40 the list icon (22 for all), +0x42 the HD icon *(inf: a role mark, not a job: shields for
  tanks, swords, bows, staves, clubs, banners; the sort key follows the same grouping)*.
- Ours: data/trusts.txt (spell, model, main, sub), from BG-Wiki's Trusts list, keyed by model (unique per trust,
  Shantotto II apart from Shantotto). client/trusts.rs `shown` gives a member's jobs, the table's for a trust whose
  main job came as 0 (levels 0). The modern party and alliance rows and `game.party()` use it; the roster keeps the
  server's bytes, so the classic Rearrange row draws what FFXiMain would.
