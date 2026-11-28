## c2s 0x015: TargetMode, RunMode, TimeNow and the game's clock (2026-11-28)

<!-- dll-build: 30261102_0 -->

Modlog-gaps item 256. Ours sent @0x15 with GroundMode alone and @0x18 as 0. FUN_100983f0 (asm 0x1009855b on) fills,
in packet offsets: the heading @0x14 (FUN_100dd970), x / y / z @4 / @8 / @0xc, the move's ticks @0x12, then @0x15
bit 0 = our actor's +0x124 bit 18 (TargetMode), bit 1 = +0x124 bit 19 (RunMode), bit 2 = GroundMode (+0x128 bit 14 |
+0x120 bits 21 / 20), 0 @0x16, FUN_100dc120() @0x18 (TimeNow), and @0x16 again with the target's ActIndex when
FUN_1015adc0 has one. It never writes @0x10, bits 3..7 of @0x15 or @0x1c: the packet is a send-queue slot
(FUN_100fc510 -> FUN_100dda60 sets only the id and size word), so those bytes are what the slot last carried.
*Not modelled: ours sends 0 there.* In 11 retail captures (34,905 0x015) @0x10 is 0 in 30,588 and a stray u16 in
the rest, @0x1c is always 0.

- **TargetMode / RunMode.** +0x124 bits 18 / 19 have two writers in the whole DLL, both packet handlers, with the
  position (mask 0x01): FUN_10099ae0 (s2c 0x00D, 0x1009a02e / 0x1009a060) and FUN_1009b550 (0x00E, 0x1009bbc5 / 0x1009bbf7), from u32 @0x18
  bit 14 (-> bit 18) and bit 13 (-> bit 19). Their one reader is FUN_100983f0. So the two bits are what the last
  0x00D about us said, sent back; no input or state of ours sets them. `EntityUpdate::modes` / `own_modes`,
  `SelfState::modes`. In the captures all 135 0x00D about us have both clear and every 0x015 sends both clear.
  The 0x00D rules around it, for our own actor: the full mask (0x1f) sets the full update's mark (+0x145); a despawn
  (0x20) writes no field and clears the mark; a partial update without the mark resets the actor (FUN_1008a350,
  +0x124 = 0x880) and returns (`World::my_known`).
- **Two gates of FUN_100983f0 ours lacked.** No 0x015 while our model is not made (+0x120 bit 9, 0x10098416:
  `World::my_model_up` into `SelfState::silent`), nor for a place whose z + y + x is exactly 0 (0x10098513, x87 sum
  against 0.0 at 0x1032a5d8; `sends_position`).
- **The clock** (the block DAT_10493fc0 points at, 0x10493f68): +0x00 timeGetTime at the last advance, +0x0c
  seconds, +0x10 ms, +0x14 the ms still to slew, +0x18.. ten timers. `net::map::clock::Clock`.
  - FUN_100dbf20 (the advance): d = timeGetTime since the last call; when +0x14 is not 0 and d > 20, up to 20 ms of
    +0x14 (either sign) moves into d; ms += d, carrying into seconds. FUN_100dc060 reads ms + seconds * 1000 (u32,
    wrapping); FUN_100dc120 = advance + that read; FUN_100dc130 / FUN_100dc140 = advance + seconds / ms.
  - FUN_10102490 (the network setup) clears the block (FUN_100dbe50) and sets 0 s 0 ms (FUN_100dc150(0, 0)): until
    the first zone-in the clock counts from there. *Ours starts it when the map connection's thread starts; it sent
    the computer's time, 0 ms before.*
  - The zone-in (FUN_100fae40, s2c 0x00A; 0x100faffa): FUN_100dc150(u32 @0x38, u32 @0x34) sets seconds and ms, zeroes +0x14 and
    stops every timer. In the captures @0x38 is the Unix time and @0x34 its ms.
  - FUN_100fa710 (a datagram read): after its sub-packets, when the header's sequence divides by 30 (0x100faa00),
    FUN_100fbe60 -> FUN_100dc1b0: +0x14 = (header u32 @8 - seconds) * 1000 + (header u32 @4 + (+0x4190 >> 1) - ms).
    Then (0x100faa13) +0x4188 = FUN_100dc120(). Ours set the clock to the header outright, with no half gap and
    no 20 ms steps.
  - +0x4190 (FUN_100fa2d0, each frame once zoned in, state 3): when +0x418c != +0x4188, |clock - +0x418c| and
    +0x418c = +0x4188; else, each time timer 6 passes 1000 ms (FUN_100dbfe0: a stopped timer is due at once),
    |clock - +0x418c|. It is the time since the receive before the newest, not a round trip.
  - A sent header (FUN_100fdd40): ms @4 from FUN_100dc140, then seconds @8 from FUN_100dc130. FUN_100fab40 reads
    FUN_100dc120 once more after the send.
  - *Modelled:* the game advances the clock once a frame (FUN_100dbeb0) and at each of the calls above; ours makes
    the frame's advance from the network thread once 33 ms have passed, so the slew keeps the game's pace (20 ms
    a frame at most), and takes TimeNow when the datagram is put together rather than in the frame before.

A capture's first 0x015 after a zone-in whose 0x00A carried 1795653514 s 92 ms has TimeNow 0x154a3b80: the wrapped ms
count 2.07 s later. Not seen live against a retail server.

Ours, around the two threads: the zone-in's clock is set where the datagram is read (the game's handler runs inside
the read; a mod's hook may hold the sub-packet while later datagrams come), and from the zone-in until the main thread
has taken it no 0x015 is built (`SelfState::arriving`): what the main thread wrote before is the last zone's place
and model.
