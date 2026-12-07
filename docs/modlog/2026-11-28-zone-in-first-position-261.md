## The first c2s 0x015 after a zone-in, and the datagrams before it (2026-11-28)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 261. Ours built 0x015 from the frame our model was up, and queued c2s 0x00C with 0x011 the moment
the 0x00A came. Retail's 0x015 has one caller, FUN_10096640 (each frame, from the entity loop FUN_100106c0;
0x10096b08), and that pass returns early through a zone load's waits.

- **The pass's returns before FUN_100983f0**, in order:
  - session +0x3c40c bit 0 clear (FUN_100fc2b0; the 0x00A handler FUN_100fae40 sets it);
  - FUN_10094190, the zone's load, on the first pass after FUN_10093720 (DAT_1048674c): scene, handlers, our actor.
    It runs on the game's one thread;
  - FUN_10093db0 (0x100966f7): with DAT_10486b94 set (FUN_10093720) it builds c2s 0x00C, then 0x061
    (FUN_10097fd0), sets DAT_1047e5a0 and, without a zone-in event, fade state 1; it returns 0 only when the
    0x00C got no slot;
  - the wait DAT_104840f3 (0x10096704). While clear: DAT_10480cec (600 from FUN_10093720) loses the frame's ticks
    (FUN_10014cf0); negative sets the flag. Then DAT_104867e0 < session +0x40e98 returns, else sets the flag. The
    frame the ticks run out therefore still returns short of the count. +0x40e98 is the 0x00A's SendCount (u16
    @0xac); DAT_104867e0 counts in FUN_1009b550 (s2c 0x00E, 0x1009c75b) each actor once (+0x12c bit 14) whose update
    has u32 @0x18 bit 16, KingFlag. In the Mog House (session flag 0x100) FUN_10094190 sets the flag itself;
  - FUN_1008abe0 runs here (the zone's fade in, state 1 once our model is up): it waits on the flag alone;
  - game mode `*DAT_10457bd8` not 0x60;
  - in the Mog House (DAT_104840f4) the room object's +0x18 not 0 (its 20-frame count);
  - then the zone-in event's start (0x1009677c), FUN_100882d0 (c2s 0x01A ActionID 0x14, once our model is up) and
    the queued event's check (FUN_100aea40); a frame an actor's update set DAT_1048aaa9 (event ops 0x34 / 0x35, the
    area swap) returns before the call *(not modelled: one frame)*.
  - FUN_100983f0 itself: status 0x1c / 0x1f, model bit 9, the event binding, the zero place, DAT_104840c8 (built
    before: items 256 and the control lock).
- **Other readers of DAT_104840f3**: the walk gate FUN_100964f0 (no move input before it), FUN_10087010 and
  FUN_100ad7c0.
- **The send timer.** FUN_100fae40 sets the clock from the 0x00A (FUN_100dc150, 0x100faffa), which zeroes all ten
  timers and their running flags, so FUN_100dbfe0(0, interval) in the pump FUN_100fa2d0 is due at its next call.
  The same pump first runs FUN_100fb980, which in state 3 with +0xd clear builds c2s 0x011 (FUN_100fbc90). So the
  first datagram after a zone-in goes at once and carries 0x011 alone; the next goes one interval later (2000 ms
  from the connect, FUN_100fa000, plus FUN_100fab40's 50 ms step) with what the first pass built.
- **Retail captures** (11 sessions, 75 zone-ins; re-notes/pl261-notes/zi.py, zi2.py):
  - 0x011 leaves 0.00 to 0.03 s after the 0x00A (once 0.12), alone;
  - the next datagram, 2.06 to 2.11 s after the 0x00A, starts 0x00C 0x061 0x118 0x11B 0x053 (then 0x0E0 0x00F 0x0DB
    0x112 0x05A where they are owed); the gaps after it are 1.65, 1.25, 0.85, 0.45 and 0.41 s (FUN_100fab40's
    steps from 2050 ms);
  - SendCount 0 (41 zone-ins) or the Mog House: 0x01A 0x14 and the first 0x015 are in that same datagram;
  - SendCount 1, 4 or 7 (Lower Jeuno, Southern and Northern San d'Oria, West Ronfaure, Mhaura, ...): the server
    sends its first 0x00E, the King NPCs among them, 7.25 to 8.56 s after the 0x00A (about 5.2 s after our 0x00C),
    and 0x01A 0x14 and the first 0x015 go in the next datagram, 0.17 to 0.26 s later. No 0x015 before it in any;
  - with a zone-in event the event's 0x016 requests start in that datagram too, and 0x015 only after its 0x05B.
  - LSB sends SendCount 1 with a zone-in event, else 0 (`0x00a_login.cpp`), and never KingFlag: there the wait is
    over at once, or runs its 600 ticks ahead of a zone-in cutscene, as with the retail client.
- **Ours.**
  - `ResRdy` (client/mod.rs) holds the pass's state for one zone load: `loaded` (FUN_10093db0 ran), `open`
    (DAT_104840f3, `wait_step`), `pass` (past the room's count too). Its ticks count from the first frame the zone is
    loaded and shown (`event::zone_ready`), as the game's pass starts after its load; they counted from the 0x00A.
  - `SelfState::silent` includes `!pass`: no 0x015 before the pass gets to its call. The walk gate's `held` and the
    fade in's `ready` include `!open`, and `event::ready` waits for `pass` (the zone-in event's start, and any queued
    event's check, are in the pass). Without the walk hold the first 0x015 would carry a place moved to during the
    wait.
  - Net thread: the 0x00A makes the send timer due (`Session::due`) and c2s 0x011 goes in that datagram alone
    (`early`). The main thread's sends stay in the queue (`park`) until its first frame with the zone loaded sends
    `NetCommand::ZoneLoaded`, which puts c2s 0x00C at the queue's head; a mod's injected packets and the 0x015 are
    held with them. *Ours: a failed load sends it too, so the server still hears from us.*
  - *Not modelled:* ours loads the zone on a second thread, so datagrams with nothing of the game's go on at the
    interval through a long load, where the game's one thread sends none; the wait's ticks are wall time x 60, the
    game's the sum of its frames' ticks.
- Order inside the datagram: retail's 0x015 is a queue slot like any other (FUN_100fc510), so it is not always last
  (after the wait both `0x015, 0x01A` and `0x01A, 0x015` are captured). Ours puts it last. Open: item 263.
- Tests: client/mod.rs `zone_load_wait`, client/net.rs `zone_in_datagrams`.
