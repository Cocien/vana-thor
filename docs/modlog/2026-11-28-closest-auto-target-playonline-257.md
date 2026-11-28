## The closest auto-target stays off on PlayOnline; the 0x058 target rule (2026-11-28)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 257. The closest auto-target (config `closest_auto_target`, ours, on by default) answers the
server's auto-target with c2s 0x01A action 0x0f, or engages again when the server lets us go. The game sends
neither:

- c2s 0x01A is built in FUN_100780d0 alone (through FUN_100780a0 and FUN_1007b710). Action 0x0f comes from two
  callers, both typed-command handlers known only to the command table (their one reference each: 0x10357f90 and
  0x10357fb4): FUN_1007a7a0 (/attack: 0x0f when our status (+0x170) is 1, else 2) and FUN_1007a9d0.
- The s2c 0x058 handler (FUN_1009fed0) only sets the target (FUN_10159230, forced) and the lock (FUN_10158c30).
- The engaged pick (per frame, FUN_101597b0 -> FUN_10159330) only sets the target (FUN_10159230, unforced).

So on a PlayOnline login `target::closest_on` is false whatever the setting says (`closest_allowed`): the server's
pick stands, a let-go stays a let-go and the pick is the game's own. Other servers keep the setting.

Read again for this, and brought to the game's rule where ours differed:

- FUN_1009fed0 (0x058): about us (+0x78 of our actor = u32 @0x04), a target id (@0x08) found among slots 0..0x8ff
  with a model (+0x120 bit 9), and the target's kind byte (+0xee) 0, 2, 6 or 7, or 1 with the monster bit (+0x120
  bit 13); any other kind does nothing. Then the lock, when auto lock-on is on (+0x51 of DAT_10579924) and the target
  is a monster, or our team byte and its team byte (+0x1ff) are both 8 or 9 (not compared with each other). Ours took
  every kind and locked monsters only (`assist_rule`, `kind_byte`).
- The kind byte: FUN_10099ae0 (0x00D) writes 0; FUN_1009b550's look switch (0x00E u8 @0x30 & 7) writes 2 for a model
  id, 1 for a slot look or 0 for one with +0x12c bit 30 (the talkable pet), then 3, 4, 5, 6, 7, 8. Cases 0 and 1 write
  only while +0x120 bit 5 is clear, and case 1 only with +0x210 zero: *not modelled, the writers of both are not
  traced*.
- FUN_10159330 (the pick): the first slot of 0..0x900 claimed by us (+0x188 = our id) that is a monster (+0x120 bit
  13) or FUN_1008e8d0(us, it) (both team bytes 8 or 9, Belligerency's sides, and different), with +0x130 bit 7 and
  +0x128 bit 4 clear, status (+0x170) not 2 or 3, and a model. Ours lacked the team case (`opposed`).
- The pick is set unforced, so FUN_10159110 drops it while FUN_10087070(0): an event, frozen or charmed. Ours looked at
  the event only (`textcmd::busy` now).

- +0x188 is u32 @0x2C with mask 0x02 in both handlers: FUN_1009b550 (0x00E) and FUN_10099ae0 (0x00D, 0x10099ae0's
  field updates all under mask 0x20 clear). Ours read it from 0x00E only, so a player never had one and the pick's
  team case could not happen; `net::entity` reads it from 0x00D too. <bt> (FUN_10077d80) compares the same field on
  any actor with a model. LSB sends 0 there for players.
- `<bt>`, FUN_10077d80: the first slot of 0..0x8ff with a model (+0xa0) whose +0x188 is the id of one of our party's
  members (the walk FUN_100e8cc0(0) / FUN_100e8db0, us included) and whose status is not 2 or 3. Ours tested HP above
  0 and no model; `textcmd::battle_rule` is the game's test.

The team byte is 0x00D / 0x00E u8 @0x29 (0x037: u32 @0x34 >> 21), `Marks::alleg` / `World::my_team`. Not seen live:
no server here sets Belligerency sides.
