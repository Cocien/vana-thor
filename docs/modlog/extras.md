# Extras

Our gameplay additions: timers, the minimap, the training regime, the skillchain helper.

Part of the RE journal; [MODLOG.md](../../MODLOG.md) is the index of every area.

## Timers (an Extra): recasts, our effects and the ones we put on others (2026-10-25)

- Not retail: the user's Ashita "Timers" add-on built in (Extras rows Timers and Timers Position; /timers [in | out]).
  client/timers.rs (rows, the window, the drawer, the tracking), client/durations.rs (LSB's lengths), tables
  data/timers/*.tsv made from LSB's scripts and data (ids and numbers only).
- Since 2026-11-06 the windows are the bundled Timers mod's (assets/mods/timers): three edge windows, panels
  timers_recasts / timers_buffs / timers_debuffs, each with a `timers` element for its section (the user, 2026-11-06:
  three windows so /uimodes shows and hides each). The tracking stays the client's (timers.rs, durations.rs); an
  element's `builtin` (the mod's setting, config `timers` carried over) adds the client's rows, the mods'
  timers.add rows show either way. The modern UI draws one edge window per section (its heading with the count folds
  it; the drawer in folds all three; config timers_out / timers_folded keep the folds), the recasts' window in the one
  window's saved place, modes and pins that named "timers" naming the three; the classic UI keeps the one window with
  three sections, drawn from the panels that are open.
- Since 2026-11-11 (Timers mod 2.0.0) all of it is the mod's Lua: the tracking (engine.lua), LSB's lengths
  (durations.lua, the tables now assets/mods/timers/data/*.tsv) and the rows (rows.lua). client/durations.rs is gone;
  client/timers.rs keeps the classic dock (place, drawer, sections, drawing) and the retail charge rule for /recast.
  The `timers` element takes the mod's rows (`groups`: name, rows {name, left, total, fills, icon}) and counts them
  down from when it got them; the `timers` namespace calls the mod's service. The rules below are the mod's now, as
  they were the client's; where they name timers.rs / durations.rs, read engine.lua / durations.lua / rows.lua.
- Retail's charge abilities (/recast's "[%s] %s (%d)", now done too): FUN_10222c90 maps an ability (or the sub-list
  row opening it, record +0xe 9 / 0xf / 0x12, via FUN_10222c10) by its kind (+2): 9 Quick Draw (COR main or sub;
  2 charges from level 0x28; full 0x78 s), 0xf Stratagems (SCH main or sub; (level - 10) / 0x14 + 1; full 0xf0 s),
  0x12 Ready (main BST, or a sub job of 0x14 - retail tests SCH there; 3 from 0x19; full 0x5a s). FUN_10225120 /
  FUN_10225220: the 0x119 slot's i16 @+4 (Calc2) is added to the full time when non-zero, then full - (u8 @+2 & 0x3f)
  x full / 60 (the float at 0x1032b160 is 1/60); a charge's share = that / n (ftol), the time to the next charge =
  ceil(left) mod the share (the share when it divides and time is left), charges ready = (total - left) / (total /
  n). 0x119's Calc1 / Calc2 are now kept (NetEvent::AbilityRecasts).
- s2c 0x068 type 4 (LSB CPetSyncPacket): u8 @4 low 6 bits the type, pet target index u16 @0xc (0 none), HP% @0xe,
  MP% @0xf, TP u16 @0x10, its target u32 @0x14 while attacking, the name from @0x18. We keep the TP (jug pet moves'
  TP-scaled lengths).
- Recasts: the 0x119 timers named by the ability we know on them (a sub-list row such as Phantom Roll over its
  moves), spells from our casts; the list icons of the magic / ability lists; the gauge fills toward ready over
  the longest time seen. Our effects: 0x037 / 0x063's end times (exact), named by what we cast when it was ours.
- Others' effects: our 0x028 (and our pet's: categories 11 / 13, a pet's spells without our inputs)
  looked up by (spell / ability / weapon skill / pet move, id); a row lands on its messages with the value its
  param kind expects (the effect, damage for Dia / Bio / helix, a roll total, a step level); several effects in one
  result land together when the value names the action's first. Lengths: LSB's formulas (below) over
  our job, levels, merits (0x08C; the main job at 75, the level's cap), job points (main 99), gear mods (equipped
  items' rows, standard augment slots 0..3, none above our level, two latents by zone), our effects (and those that
  wore off in the last 1.5 s: the action that used them reports after their wear-off), working skills (0x062),
  the target's level (party) and icons (0x076, Embolden). Resist rolls and random terms are not known: the longest
  is predicted (Bind 60, Stun 7, Sneak + 120), the monster taken as no NM.
- Ends: 0x029 204 / 206 by icon (sleep II / lullaby as 2, Copy Image's 444..446, Doubt as 22; copies of a song: the
  one ending first), 0x028 removals (83, 123, 159, 321, 341, 343, 378, 453, proc 168, bust 426 / 427), defeats
  (0x029 6 / 20 / 97, result info bit 0; the death flag on players), despawns (party members' stay), a party
  member's zone change (their zone-flagged effects), their 0x076 list (as many song copies as icons), another
  player's landing of the same effect (a song: the same tier), the predicted end (+3 s while a wear-off is due;
  at once where none comes: icon 0 / no-loss effects, pets', songs and Valiance on others, Gambit).
- Replacement on our landing: the same effect (songs and other ignore_duplicate ones by tier), the effect's remove,
  negative and exclusion group, Dia ending Bio, the stat boosts and storms; songs: at our cap (1, 2 with a string /
  wind instrument, + MAXIMUM_SONGS_BONUS, Clarion Call) ours ending first goes (LSB counts the replaced copy);
  rolls: 2 of ours a target as COR main, else 1; Double-Up keeps the end and renames; steps from anyone add 30 s up
  to 120; Arise's Reraise when the raised player's Arise action comes; a Geo- spell's luopan (min(600, ceil(HP /
  drain) x 3), Bolster and Blaze of Glory at the cast) once it is our pet.
- The window (layout pixels): one frame 184 wide, sections Recasts / Buffs / Debuffs (headings in the Config
  captions, a click folds one), groups by bearer in fontshp (us first, then party order; the targeted monster
  first), rows of a 16-px icon, the name in the game font, windowps 38 / 97 (recasts, tinted 0x800060b0) or 98
  (effects) gauge and the time (fontshp, "m:ss" / "h:mm:ss"); an effect's icon dims as the status icons do in its
  last 15 s; past the predicted end it greys at 0:00. Rows drop from the last section up when out of room (a
  heading counts them). Docks: Left (16, from 122 or below the status icon rows, to the compass's top), Right (its
  foot on the party / target windows, the target's room kept, the alliance windows, the log where it reaches
  under; up to the main menu's foot at 252), Top (centred, clear of the icons and the main menu column, from 50).
  The drawer slides over 12 ticks (smoothstep) to a 22-px sliver at the dock's edge (the top dock into the help
  bar's foot, clipped at y 48); the red page arrows (frames 25 / 26, turned for the top) point where it goes. Drawn
  before the party / target windows and every menu; hidden in events, under the map, and with nothing to show;
  its clicks only where no window is over it; the drawer and folds are kept in the config.
- Live (Lnxcsfix as RDM / BRD / COR 75 with bots Nonopiko and Kazuto, West Ronfaure): Haste / Refresh on a level-21
  party member 94.5 / 76.8 s (the level penalty) and gone at their ends; Slow / Paralyze / Blind / Dia on a Forest
  Hare, cleared at its death; Dia's and Paralyze's wear-offs came 0.7 / 0.1 s after the predicted ends; Minuet IV
  then Victory March on us and Kazuto (no instrument: March evicted Minuet in both); Chaos Roll (4) on both, Double-Up
  renamed it (10) with the end kept; all three docks and the drawer, the right dock on the log.
- Weapon skill debuffs start on the skill's damage (185 / 264, value > 0) as probably landed, the chance-gated ones
  not at all; the wear-off or the predicted end ends them. Not done: blue magic's and pet damage moves' added
  effects, hidden ancient magic / elemental ninjutsu debuffs, charm timers (need the mob's level) and Spirit Link's
  copies are not timed (the server never shows them landing); TP Bonus from traits (Fencer) is not known.

From the research notes:
LSB's rules as read from its scripts and C++ (facts only; the labels are what client/durations.rs and timers.rs cite).
- Event flow: LSB runs the whole action before it queues the 0x028, so effects the action consumes (Saboteur, Stymie,
  Marcato, Elemental / Dark Seal, Divine Emblem; inferred for Presto and Snake Eye) send their 0x029 wear-off before it:
  take our state at the start, or count an effect lost in the same tick.
- Lookup: category 4 -> the spell id (an automaton / Light Spirit casts with its stats); 6 / 14 / 15 -> the ability
  id (a pet command's category 6 carries nothing timed: wait for the pet's packet); 3 -> a weapon skill when the
  message is 185 / 188 / 189 (later AoE targets 264 / 282 / 283), else one of the 18 actionType-3 abilities (Jumps,
  Steal, Mug, Shield Bash, Shadowbind, Weapon Bash, Tomahawk, Blade Bash, Angon, Despoil, Bounty Shot, Larceny,
  Intervene, Eagle Eye Shot), whose ids collide with weapon skills (their messages 110 / 125 / 127 / 129 / 153 / 158 /
  593..599 / 608 tell them apart); 11 -> a mob skill id (jug pets and luopans send pet_skills.mob_skill_id, e.g. Foot
  Kick 672 -> 3840); 13 -> an avatar / wyvern ability id (512..970, 639..654). Then the target type, and the param
  checked where it should be the effect id.
- Units: seconds as floats truncated to ms, then raised to the effect's min_duration (1 s for most debuffs); expiry is
  checked every 400 ms tick; 0 means no expiry (resist rate 0 under Magic Shield). Merits count only for the merit's job
  as main at 75+ (general ones always, WS merits at 96), job points only as main at 99. At most 15 targets per action
  are written.
- Replacement: timers keyed by (target, effect), the caster a field; ignore_duplicate effects (songs 195..223, maneuvers
  300..307, runes 523..530, Bust 309, 233 / 234, 287, 162) by (target, id, caster, tier), a 0x029 for the icon ending
  the copy that ends first. Our landing ends our older same effect (Double-Up, Quick Draw boosts and Modus Veritas keep
  the end) and every timer for its remove / negative effect and its exclusion group (silent on the server), plus the
  family rules: Dia / Bio tiers, the elemental DoT cycle Burn > Frost > Choke > Rasp > Shock > Drown > Burn, helix, the
  stat Boosts' and storms' exclusivity, song slots, rolls per Corsair, step dazes shared by every Dancer, runes, the
  Indi colure. Other players' landings that we see apply the same rules.
- ENH (useEnhancingSpell): d = base; Deodorize / Invisible / Sneak + 60 x randomInt(0, 2); a WHITE-group spell on a
  target with Embolden: d x (0.5 + its EMBOLDEN_DURATION 1019 / 100); + d x ENH_MAGIC_DURATION (890) / 100; RDM main: +
  merit 2320 (6 s each) + job points 169 (1 s each); Regen + REGEN_DURATION 339 + 3 x WHM job points 104; Invisible /
  Sneak / en-spells + the target's 947 / 946 / 938; Composure (419) on ourselves x 3 (not Protect(ra) / Shell(ra));
  Perpetuance (469) on WHITE spells x 2; a target below the spell's level x level / spell level. No rounding. Player
  enhancing spells never land on pets; AoE buffs reach the party (with trusts), not the alliance.
- Other buffs: Reraise I-III 3600 s, self (I fails silently under II+ yet reports message 0, param 113); Arise: once
  accepted the server adds Reraise power 3 for 3600 s with no origin, right after the raised player's category-4 Arise
  action; Klimaform, Enlight, Endark 180 s fixed; Cure under Afflatus Solace adds a 25 s tier-1 Stoneskin when the
  target has none (not in the packet); Absorb-* boost the caster for floor(clamp(180 + floor((dark skill - 490.5) / 5),
  0, 10000) x (1 + DARK_MAGIC_DURATION 1072 / 100) x (1 + ABSORB_EFFECT_DURATION 1138 / 100)) + ENHANCES_ABSORB_EFFECTS
  1136.
- Resist rate: R = 1, 1/2, 1/4 or 1/8 (calculateResistRate: hit rate clamped 0.05..0.95, up to 3 rolls); a debuff lands
  when R >= 1 / 2^n: n 0 for any effect not listed (R 1 only); 1 sleep, poison, paralysis, blind, silence, weight,
  flash, inhibit TP, elegy, threnody, requiem, nocturne, mute, charm; 2 petrification, curse, stun, bind, amnesia,
  addle, terror, plague, the elemental DoTs; 3 attack / evasion / defense / magic evasion down, helix; always Dia, Bio,
  Haste. No packet shows a partial resist: predict R = 1 as an upper bound.
- ENF (useEnfeeblingSpell): d = base; Bind randomInt(13, 60); Stun randomFloat(2, 8) (2..7 after the floor); the
  elemental DoTs + BLM merit 2258 (12 s each); Enfeebling Magic (skill 35) only: Saboteur x 2 (x 1.25 on an NM; only the
  AoE's first target), RDM main + merit 2316 (6 s each) + job points 167 (+ job points 162 under Stymie), then floor(d x
  (1 + ENF_MAG_DURATION 1151 / 100)); floor; R (Stymie forces 1, Fealty 0) must pass the effect's n; floor(d R); Bind
  clamped 5..60; then min_duration. Example: RDM 99, 5/5 merits, 20 job points, 1151 = 20, Saboteur, Slow 180 s -> 492 s
  (246 on a half resist). Same-tier recasts never refresh, only a higher tier replaces; Dia / Bio land with no roll even
  when the nuke is resisted.
- Hidden debuffs: ancient magic (204..215) puts ninjutsu_ele_debuff (793, MEVA down 30) for 10 s, elemental ninjutsu
  (320..337) for 15 + its NIN merit (1154..1164, 2 s each); icon 0 and no_loss_message: never a message or an icon; the
  latest replaces silently.
- Songs: d = floor(120 x (1 + 0.1 B + SONG_DURATION_BONUS 454 / 100)), B = the family's song mod + ALL_SONGS_EFFECT 452;
  Clarion Call + 2 x job points 322, Marcato + job points 328, Tenuto + 2 x job points 326; Hymnus, Scherzo and the
  Mazurkas: Soul Voice x 2, else Marcato x 1.5; Troubadour x 2. Job points only as BRD main at 99; the 1200-JP gift adds
  SONG_DURATION_BONUS 5. Songs carry origin 0: no wear-off reaches the bard for songs on others. Example: B 3 -> 156 s,
  312 with Troubadour.
- Song slots: per caster on a target 2, 1 without a string / wind instrument in the ranged slot, + MAXIMUM_SONGS_BONUS
  453 (Clarion Call + 1); the same id and tier from any bard is replaced silently (all tier-1 Etudes, all Carols and
  both Mazurkas share one); at the cap the bard's song ending first goes, silently; replaced copies still count, so
  re-singing at the cap can evict a second song.
- Blue magic: Diffusion with merit level m > 0: d + (m - 5) x d / 100 (Occultation, Regeneration d + m x d / 100), for
  the caster only (Diffusion is deleted in the caster's onSpellCast: party members get the base); no other blue duration
  mods. Added effects of damage spells: only after damage, none when R <= 0.25, floor(base R), no message: not timed.
- Geomancy: the Indi colure lasts 180 + INDI_DURATION 960 (on a party member through Entrust); the newest Indi replaces
  silently. A luopan: at most 600 s; max HP floor(250 x level / 15) (+3 % per Bolster job point under Bolster); drain
  per 3 s floor(level / 4) (- the Bolster job points with Bolster at the cast; + floor(level / 16) after Ecliptic
  Attrition; - floor(level / 14) with Lasting Emanation); Blaze of Glory at the cast: HP = max / 2 + max x its job
  points %; estimate min(600 - age, ceil(HP / drain) x 3).
- Charm (not a status effect): t = floor(1.25 x CHR + 150) x mult(d), d = our main level - the target's: 1/24 below -6,
  6 from 9, else 0.9997336 + 0.3652882 d + 0.02097742 d² - 0.004106429 d³ + 0.000007231037 d⁴ + 0.00005102634 d⁵; t += t
  x CHARM_TIME (360) x 0.05; floor. Familiar adds 25..30 min (+ FAMILIAR_BONUS 1169 min) once per pet. Spirit Link
  copies up to merit EMPATHY (2884) of the dragoon's empathy-flag effects to the wyvern with their remaining time,
  chosen at random.
- Pet casters: automaton and Light Spirit spells run the same scripts with the pet as caster: no Composure, Perpetuance,
  Embolden, RDM merits / job points or Saboteur, the pet's (zero) mods; the level penalty still applies; origin the
  pet, so no wear-off reaches the master.
- Weapon skills: the effect is added (origin us) when the damage on that target is > 0 and it has no copy of the effect
  at all (never a refresh); no resist floor. tp = min(3000, TP spent + TP_BONUS 345 - the off-hand's (for a ranged WS
  also the main hand's, for a melee WS the ranged slot's) + FENCER_TP_BONUS 903 when single-wielding a one-handed
  weapon); R is the element-only resist. Floored keys: floor(D R), floor(f(tp) R), floor(a + b(tp) R) (Weapon Break,
  Full Break: R scales only the TP term); chance-gated ones are tried only if randomInt(1, 100) <= tp / 30 x R1. E.g.
  Armor Break 120 + 6 tp / 100, Full Break 60 + (3 tp / 100) R each, Viper Bite 30 + 6 tp / 100, Blade: Retsu fTP 30 /
  60 / 120 at 1000 / 2000 / 3000, Shijin Spiral floor(15 + 3 tp / 1000) with no R.
- Weapon procs: duration = floor(ITEM_ADDEFFECT_DURATION 953 of the weapon that procced x R), R 1 or 1/2 (no proc below
  1/2); proc message 164, proc value the effect id, reported even when the container then refuses the effect; no proc
  from an item above our level.
- Messages: landed with the effect as param 230, 236, 237, 268 / 271 (magic burst), AoE 266 / 277 / 278 (abilities 100 /
  101 and theirs; rolls 420 / 421 / 424 carry the total); landed with damage as param 2 (Dia, Bio, helix), 252, 110,
  185, 317, 522, 593..599 (Despoil: the item); not landed 75, 85, 114, 156, 158, 188, 189, 282..284, 323, 324, 422, 423,
  425, 523, 655. A partial resist shows nowhere.
- Wear-off: 0x029 206, or 204 for 40 effects (ko, weakness, sleep, poison, paralysis, blind, silence, petrification,
  disease, curse, stun, bind, weight, charm, doom, amnesia, ...), Data = the effect's icon; sent only for a non-silent
  removal of an effect with an icon and no no_loss_message flag, to the owner and to an origin character in the zone
  with the owner in its spawn list (for a mob owner only to the origin, while it lives). Dispels (Dispel, Finale, Dark
  Shot, Despoil, Blank Gaze, Geist Wall, ...) and overwrites are silent; -na, Erase, Healing Waltz and steals are not.
- getMod: equipped items' mods and their augments, all zero while our level is below the item's (sync); item latents
  (Millennium Horn ALL_SONGS_EFFECT + 2 in Dynamis, Storm Fife BALLAD_EFFECT + 1 in Assault); our effects: Light Arts /
  Addendum: White REGEN_DURATION + 2 x 3 x floor((SCH level - 10) / 10) (SCH main 20+), Tabula Rasa its term; Dark
  Arts / Addendum: Black HELIX_DURATION + 72, Tabula Rasa + 108; Dark Seal DARK_MAGIC_DURATION; Saber Dance
  SAMBA_PDURATION; Naturalist's Roll ENH_MAGIC_DURATION; Clarion Call a song slot; and the BRD 1200-JP gift. Skills come
  from 0x062 (working skills, gear and merits included).
- Augments: at every character load, slots 0..3 of every non-charged equipment item's extdata (bytes 2..9, u16 each: id
  bits 0..10, value bits 11..15) are read as standard augments whatever bytes 0..1 say; per SQL row of that id: (value >
  0 ? value + v : value - v) x max(multiplier, 1). Mezzotint, bundled and evolith augments apply nothing.
- Not knowable from packets: R; the random terms (Bind, Stun, the bashes, Holy II 20..25 s, Charm's bind 1..5 s, ...);
  whether a mob is an NM; other players' SNEAK / INVISIBLE / ENSPELL / EMBOLDEN duration gear (the only target-side
  mods); silent add-ons (WS debuffs, blue and pet damage moves' added effects, Feint, the bash stuns, Solace's
  Stoneskin). Not worked out: charmed pets' moves (about 1,790 mob skill scripts), item-script added effects, whether an
  always-overwrite recast's 0x029 always arrives before its 0x028 *(inf)*.

## Minimap (Extra, 2026-10-25; ours, the add-ons' minimap)

- Since 2026-11-11 (Minimap mod 2.0.0) the mod picks what it shows: the dots (each entity's `radar` colour, as the
  compass radar's colour() gives it with monsters on; the target ringed; names as tooltips), the zoom (the wheel over
  its `map` element sends `wheel`; the mod sets the client option minimap_span, a quarter a notch within 48..512) and
  the heading (zone and grid). client/minimap.rs keeps the place, the map and our marker; the modern panel Wide Scan.

- client/minimap.rs, map::Overlay::draw_mini: the zone map in the style frame (inset 5), north up and centred on us,
  SPAN map pixels across (48..512, the wheel over it: x 1.25 a notch, saved as config minimap_span); our marker as the
  map window's (keytops3 159, turned by our facing); the compass radar's entities (radar::shown, radar::colour with the
  monsters on) as 4-px squares on a dark border at half the radar colour (the compass's added dot vanishes on the
  parchment; the mod's marker texture is red), the target 6 px on a red border. World to map: x / 5 x |scale|.
- The map is a separate Overlay: another zone opens it again, another page (the sub-map key under us) follows.
  Nothing without a map, a key item or a record (as the map window), in events, under the map window or Conquest.
- Places (layout pixels): top right (W - side, 50) at the screen's edge, moving 4 left of the windows that reach the
  screen's right edge over its rows (GameUi::edge_column over last frame's window frames: the main menu column at
  W - 128, the Config list, the menu's sub-menus) while one is open (user, 2026-10-25: the Config list covered it);
  top left (16, 122, past the status icons as the
  Timers' left dock). Sizes 154 / 211 / 269 (20 % over the first 128 / 176 / 224, user, 2026-10-25). The Timers keep clear: the left dock starts 6 under
  it, the top dock ends 4 left of it, the right dock's top stays 6 under a large one. Extras rows Minimap, Minimap
  Position, Minimap Size. Offscreen: topbar-shot --map ZONE,X,Z,minimap[,DOCK,SIZE,SPAN] with sample dots.
- Live (Lnxcsfix, 230, map key item 385): top right with the NPCs around the Westgate.
- The marker (overlay and minimap, map::marker): the map window's at its size. Its added orange glow fades out on
  light parchment, so the map loader also keeps the image's mean luminance in 8 x 8 blocks (map::Shade, off the UI
  thread); over the 3 x 3 blocks under the marker (times the overlay's opacity) it fades from the glow (luminance
  0.35) to the same cells alpha blended in dark red 0x600800 (0.6). A bigger marker over a dark copy was rejected
  (user, 2026-10-25: "the size was fine, just adjust the colour").

## Training regime window (an Extra, 2026-10-28)

Not retail (retail has no tracker and no regime packet; the user's wish). Since 2026-11-06 the bundled Training Regime
mod (assets/mods/regime) tracks it and fills the edge window `panel = "regime"`; client/regime.rs keeps the panel
(its drawer `regime_out`, slide, place in the Timers' dock, the classic drawing). The mod's setting carries over
config `regime`; the client's kept state (regime/<server>/<name>.json) goes into its storage.character once. The
packets: the event start (0x032..0x034) and the page answer (0x05C) through packets.on_in, our option (c2s 0x05B:
option @8, mode @0xe, 1 an update) through packets.on_out, the confirmation through the zone_text event (the installed
id after MsgShift), the battle messages through battle_message; the labels through res.zone_text / zone_text_find.
Seen live 2026-11-06 (East Ronfaure's Field Manual, page 1 "6 members of the pugil family"): accepted, Review and
cancel each logged by the mod, the window as master drew it in both UIs. The state comes from packets alone; nothing
is sent for it:
- the book's event (an NPC named "Field Manual" / "Grounds Tome"): the start's num[7] is the server's regime id
  (0 or a hunt's 147..559: none); our update option 2 | page << 4 gets s2c 0x05C num[0..3] needed, num[7] the id; our
  end with that option (bit 31 repeat) and then s2c 0x02A with MesNum bit 15 about us is the accept, its installed id
  the block base R; option 3 (a Hunt Registry's 4) then 0x02A is a cancel; option 1 (Review) gets num[0..3] needed and
  num[4..7] killed;
- s2c 0x029 558 (about us: Data killed, Data2 needed) a credit, 559 complete, 643 begun anew; 6 / 20 (the defeated
  monster) name the credit's target when two slots need the same count (below).
- The names are never sent: the client's zone dialogue holds them by id (R - 2050 + id a line per target,
  "[Siege Bat/Siege Bats]", "member[/s] of the worm family", "undead-type creature[/s]"; R + 3 + id the area), the
  same text the book shows. A book seen with a regime but no accept finds R as the entry "New training regime
  registered!" *(English only)*.
- The server re-sends nothing at login: the state is kept per character (regime/<name>.json beside the chat history).
  Credits with no page known make rows named after the monsters (or "Target n") until a book is visited.
- Window: classic on the Timers' dock under the Timers window (above it on the right), the area as its heading, a row
  per target "Siege Bat:" with "3/4" and a gauge (windowps 38 / 97), full rows dimmed; the drawer as the Timers'.
  Modern: an edge window ("regime", left edge at 0.6 by default) folding to a "Training" tab.
- Live (Lnxcsfix, Valkurm Dunes Field Manual, classic): page 1 accepted (regime 7: Hill Lizard 0/7, Sand Hare 0/1 shown
  at the "registered" line), credits 3/7 and 1/1 (`!exec player:messageBasic(558, k, n)`), the Review reset them to
  the server's 0/7 and 0/1, the cancel hid it; modern: a kills-only row "Target 1: 2/4", hidden by 559.

From the research notes:
- Id ranges in the book's bytecode (West Ronfaure's actor 0x010642dd, Gustav Tunnel's 0x010d4157): 1..146 FoV,
  147..559 hunts, 560..601 unused by LSB *(inf: elite training)*, 602..819 GoV. LSB: 146 FoV and 218 GoV pages in 60
  zones, up to 4 targets, the non-zero counts always a prefix.
- The book's start (s2c 0x034): num[1] page mask (bit p = page p hidden), num[2] cipher campaign, num[3] 1 with the
  key item Rhapsody in White, num[6] tabs, num[7] the current regime (a hunt's id while a hunt is on). Updates: 1
  review (needed num[0..3], killed num[4..7]; no 0x05C without a regime, so the VM sees num[0] = 0), 6 (FoV) / 5 (GoV)
  details (levels num[5] / [6]), 7 GoV prowess, 2 | page << 4 (FoV pages 1..5, GoV 1..10) a page. Ends: 2 | page << 4
  accepts (bit 31 repeat): 0x02A R | 0x8000, then (R + 1) | 0x8000; 3 cancels: (R + 2) | 0x8000; not enough tabs:
  (R + 1032) | 0x8000. An update or end is accepted only inside that book's event (a Talk within 6.0), so there is no
  Review without standing at a book.
- The book's event registers: Z0 the choice, Z1 the option, Z2..Z9 num[0..7]; menu rows by L6 (num[7]): 0 hides Review
  and Cancel, a FoV / GoV id hides "Read about individual training" (a new regime needs a cancel first), a hunt hides
  Review and Cancel.
- The zone dialogue's block (byte-identical in all 60 book zones, every regime id; R = the zone's "New training regime
  registered!", mapped through MsgShift): R - 2051 "The information on this page instructs you to defeat the
  following:", R - 2050 + id the targets (a line per non-zero slot k, `{0a 0k}`), R - 1026 + id the review list (`{0a
  0(k+4)}/{0a 0k}`), R - 2 "Target level range: ...", R - 1 the "Undertake this training regime?" prompt, R + 1 the
  job-change warning, R + 2 "Training regime canceled.", R + 3 + id "Training area: <zone>.", R + 1027 "(End of
  list.)". Line forms: 617 `{0a k} {7f 92 k}[Singular/Plural].`, 137 `{0a k} member{7f 92 k}[/s] of the <family>
  family.`, 5 `{0a k} <kind>-type creature{7f 92 k}[/s].`, separated by {07}. The event's constants hold the bases
  (zone 100: 8400 / 9424 / 10453).
- LSB's credit (checkRegime, for every alliance member in the zone): none when the member is dead, the id differs, in an
  alliance (unless the REWARD_ALLIANCE settings), the mob gives no EXP, or the slot is full (no message). A full page:
  559, for GoV a prowess line (609..620 / 625..636), once a Vana'diel day 565 (gil) and 566 (tabs), EXP, then with
  repeat 643 (counts back to 0) or the vars cleared: all in one tick. Before it the defeat (6 / 20) goes to everyone
  within 50 of the mob, so a member out of range gets 558 without it. A Hunt Registry (event 1500) end with option 4
  cancels: 0x02A REGIME_CANCELED "Current training regime canceled." *(inf for retail)*.
- LSB keeps the state in char vars only ([regime]type / zone / id / repeat / lastReward / needed1..4 / killed1..4),
  untouched by zoning, logout or a job change; retail cancels on a job change *(inf, from the R + 1 text)*.
- Attributing a 558 (k, n) (ours: it names no slot): the candidates are the slots with needed == n and killed == k -
  1 (with unknown counts, the unknown slots); one: it; several: the defeat within about 1 s whose name matches a
  specific label (singular or plural) or a family word as a word prefix ("Orc" ~ "Orcish"; not all: "Giant Guard" is
  Gigas, "Wespe" a bee, "Sand Digger" a worm, "Sagittarius X-XIII" an Antica); one family candidate left: it; else the
  lowest index (the next Review corrects swapped labels); none: the slot with needed == n nearest to k - 1. Of LSB's
  pages 94 have two slots with equal counts, 7 of them two families (FoV 74 Goblin / Orc; GoV 777, 778, 784, 790, 814,
  816).
- Retail: no tracker and no "regime" string in FFXiMain; the 0x029 queue (FUN_100c3480) special-cases only 1, 9, 0xb,
  0x32, 0x2cf, 0x2d, 0x32b, 0x32d, so 558 / 559 / 643 take the generic path into the log.

## Extras: target distance and HP %, text auto-advance, /find, /dps; op 0xb6 0x11 (2026-10-29)

- Ours, not retail (the add-on candidates in CLAUDE.md), all off by default, rows on the Extras page's misc list:
  - Target Distance (config `target_distance`): centre to centre, one decimal. Classic: left of the target window's
    HP gauge, on its row. Modern: the target panel title's note. Seen live in both UIs (Rock Jaw 13.2, Biora 4.3).
  - Target HP % (`target_hpp`): the classic target window's HP percent at its right edge, in the gauge's tint (the
    modern panel shows it anyway). Seen live (100%, a Rock Lizard at 56%).
  - Text Auto-Advance (`auto_advance`, OFF / 3 / 5 / 8 s): an event page that waits for a key goes on once it has
    been open that long, through retail's auto-advance branch (FUN_10136cd0: the page sound, then message 5).
    Never with a choice up. Seen live: event 20089 (Mumor) played from start to end with no key but the answers.
  - `/find <words>`: one line per matching item in every bag held, with the count in each ("(none)" without one).
  - `/dps [reset]`: the damage our party, trusts and pets dealt since the first hit after a reset. It counts every
    battle message that puts up a damage number (main and proc records) by actor, whatever the chat filters show.
    It prints the span, then each actor's total, share, damage a second and hits (client/dps.rs). Seen live (one
    Rock Lizard: 34 damage, 2.1/s, 3 hits).
- Event op 0xb6 0x11 (FUN_1008a750 -> FUN_100c4380): a model actor's (SubKind 4 prop) model becomes furniture-table
  model val (FUN_100c51c0(2, val)), chosen by the same MMB rules. Other actors are left alone. Ours: ships::swap_model
  reloads the file and keeps the actor (place, state, sequence). A prop's 'init' scheduler plays once when its
  model loads *(retail: the second update)*. Event 20089 sets 16 props this way (models 3696, 3697, 370, ...) before
  any is made; they loaded live with the swapped meshes (m_evn_36, m_evn_37, ...).
- The ferry ride (task: ride a ship) went end to end live on Lnxcsfix: Selbina, ticket (key item 101), the boarding
  event 200 in cuboid 485, the voyage zone 221, then Mhaura.
- Not done: the airship ride (needs an airship pass), the skillchain helper (needs each weapon skill's skillchain
  properties, which the client has no table of; LSB keeps them server side). Remapster's 109 extra maps stay
  blocked: no file says which zone or floor each belongs to.

## Skillchain helper and the battle menu's suggestions (ours, 2026-10-29)

- Since 2026-11-11 both are Lua mods wholly: the Skillchain mod (assets/mods/skillchain: tracker.lua, sc.lua,
  data/skillchains.txt) and the Battle Suggestions mod (assets/mods/suggestions: rules.lua, facts.lua,
  data/resistances.txt). client/skillchain.rs keeps the classic dock drawing the mod's `lines` element; client/suggest.rs
  the battle menu's rows (the battle_rows slot), cursor and family submenu; dat/skillchains.rs only the generator.
  The rules below are the mods' now, as they were the client's.

- Not retail (the skillchain add-ons; user's spec 2026-10-29: "a flyout ... anytime we're in a party, what skillchains
  we can make and what their elements are"). The client has no table of skill properties: the server applies them.
  So the data is LandSandBoat's, bundled as `crates/vana-client/data/skillchains.txt`. It is made by
  `vana-client skillchain-gen --lsb ~/landsandboat` from sql/ weapon_skills, mob_skills, pet_skills, blue_spell_list
  and mob_skill_lists (209 weapon skills, 359 mob / pet skills with properties, 52 blue spells, 52 trust lists).
  dat/skillchains.rs holds the rules, taken from battleutils.cpp:
  - `skillchain_map`: a closer's property against the resonance's, in the resonance's order (FormSkillchain);
  - the chain's elements (GetSkillchainMagicElement);
  - the levels: 1 for Transfixion .. Impaction, 2 for Gravitation .. Fragmentation, 3 for Light / Darkness, 4 for
    their second level.
- Timing as LSB applies it (GetSkillChainEffect):
  - an opener leaves its properties on the monster for 10 s;
  - a closer counts only when it lands more than 3 s after the last skill;
  - each chain link takes 1 s off the window;
  - the magic burst window is open while a chain (tier above 0) stands.
- The chain made comes from the 0x028 record's proc. ActionProcSkillChain's kind maps to a property: 1 Light,
  2 Darkness, 3 Gravitation, 4 Fragmentation, 5 Distortion, 6 Fusion, 7 Compression, 8 Liquefaction, 9 Induration,
  10 Reverberation, 11 Transfixion, 12 Scission, 13 Detonation, 14 Impaction, 15 / 16 the second Light / Darkness.
- client/skillchain.rs follows each monster the party hits:
  - a weapon skill (category 3), mob skill (11, 13; trusts and pets) or blue spell with properties opens a resonance
    on every target it hit;
  - a proc makes the chain instead;
  - a monster's last party target is kept from its melee, spells and skills (for the suggestions).
- Each member's skills:
  - ours from the weapon skill list;
  - a trust's from its LSB skill list, by name; one skill under several ids is shown once;
  - anyone's as seen used.
  `combos` lists every chain two members can make, strongest first; `closers` lists what closes the open resonance.
- Modern (modern/extras.rs): an edge window, right edge under the minimap by default, shown in a party of two or more.
  - On the target (or the latest resonating monster): the properties, or "Skillchain: X" in gold with "Burst
    <elements> on <monster>: N s"; who used what; a bar for the 3 s wait, then for the window left; up to 6 closers
    with the chain and element icons.
  - "Party chains": each chain once with its elements and up to two ways (ours first; an opener with 1000 TP
    bright), "and N more".
  - It ends above the next panel under it on its edge (the target and party windows), and long lines end in an
    ellipsis.
- Classic (skillchain.rs's window): a game-art window docked with the Timers, under the Timers and training regime
  windows (above them on the right), 240 wide. Its drawer folds it like theirs. The same content in text lines,
  elements by name; `topbar-shot --window skillchain:DOCK` draws a sample.
- Seen live (Lnxcsfix with a Bronze Sword, Naji and Ayame, an immortal Tunnel Worm in South Gustaberg):
  - Ayame's Tachi: Yukikaze opened Induration / Detonation, and the window showed the wait;
  - Fast Blade 1 s after it opened a new Scission, as LSB rules it (too early to close);
  - Fast Blade then Burning Blade 4.5 s later made "Skillchain: Liquefaction", "Burst Fire", and listed Vorpal Blade
    / Goten to continue it into Fusion.
- Suggestions (suggest.rs, rewritten): rules over facts taken every half second, at most four, each with its reason.
  - In order: raise, shadows (Utsusemi with no Copy Image), ailments, healing (Curaga for three, else the Cure tier,
    a waltz with no cure), burst the chain made with the strongest nuke of its elements, close the open resonance
    with the strongest closing weapon skill (with the wait left), Provoke / Flash when the monster hits a non-tank,
    job abilities for the fight (Berserk ... Third Eye when targeted, Sneak Attack before a weapon skill), Yonin
    while targeted else Innin, a samba, debuffs missing on the monster (Dia / Bio, Slow, Paralyze, Blind, Gravity, the
    ninjutsu, Elegy, Requiem), open a chain a partner with TP can close, the strongest weapon skill, renew our
    buffs under 30 s, and Protect / Shell / Reraise between fights.
  - They head the root battle menu (modern), not each list. Up from the first command walks into them, Enter or a
    click takes one: the ability or spell list opens on it and Enter, so retail's target prompt follows. A
    suggestion that names a member starts that prompt on them.
  - Seen live: "Provoke: the Tunnel Worm is attacking Naji", "Fast Blade: closes the open chain in 2.7 s: Scission
    (Earth)", "Red Lotus Blade: opens Fusion (Light, Fire) with Naji's ...". Up, Up, Enter, Enter used Provoke; a
    click on Berserk opened its prompt.
- Not seen live: bursts (no caster in the test), the classic window in a live party (offscreen only), blue magic as a
  skill.
- (2026-11-03) Casters: the debuffs come whenever a monster is the target, engaged or not, two at most at once (Poison
  / Poison II added). A nuke rule: the elemental spell of the element the target resists least, by LSB's
  rank_element (data/resistances.txt from `python3 -I data/resist_gen.py ~/landsandboat OUT`: data/ecosystems.yaml's
  ecosystem, family and species layers merged as dataset.cpp merges them, and zones/*/mobs.yaml's templates by zone
  and shown name: 499 species, 13,070 monsters; dat/resists.rs), then the element today's weather (LSB weather ids
  4..19 in pairs) or day strengthens, then single-target, then MP. A spell suggestion stands for its family when the
  family has more than the one spell castable now: an elemental nuke's element (tiers, -ga, ancient magic), else the
  name without its tier and area form (Protect / Protectra, Cure / Curaga, Dia / Diaga ...). Its row reads the family's
  name with the more mark; Right, Enter or a click opens the spells beside the battle menu (single-target first,
  strongest first), the cursor on the one suggested. Seen live on Lnxcsfix as BLM 75 / WHM 37, unengaged, a Wild
  Rabbit targeted on Watersday: Dia, Bio, Water ("weak to water": water and thunder tie at -3, the day breaks it),
  Protect, whose submenu listed Protect II, Protect, Protectra II, Protectra.
- (2026-11-04, user: "BLM shouldn't be getting suggestions for white magic, just like WHM shouldn't be getting
  suggestions for black magic") A white-magic main (WHM, PLD) is offered no black magic (spell record +2 kind 2)
  from its support job, a black-magic main (BLM, DRK) no white (kind 1); every other main keeps both (RDM, SCH, and
  WAR / GEO / BLU with WHM keep their Cure). So the BLM 75 / WHM 37 above now gets Bio and Water, not Dia or Protect.
- (2026-11-04, user) A nuke family's row reads the element (Fire, Ice, Wind, Earth, Lightning, Water, Light, Dark),
  not its first spell. Its list is single-target, then area, then ancient magic (spells 204..215, Flare .. Flood II),
  each strongest first: Blizzard II, Blizzard, Blizzaga II, Blizzaga, Freeze. The suggested spell (the nuke rule's and
  a burst's) is the top of that list, so ancient magic only when nothing else of the element is castable; test
  nuke_family_order.
- (2026-11-04, user: a cast II / -aga / -aga II "won't come back on the list until I cast something else") The rows
  were held whole while the cursor was on one, and while engaged nothing let go of them: Escape keeps the battle menu
  up and closing a family list keeps the cursor on its row; only a cast (pick_root closes the menu) or the cursor on
  the commands for half a second retook them. A list taken while a tier recast lacked it from then on. Held rows now
  keep their places but their families are retaken every half second (regroup), the open list's cursor kept on its
  spell, and a nuke family's suggestion goes back to its list's top; test held_rows_regroup.
- (2026-11-10, user: "do better on the suggestions for RUN and GEO") The facts took job abilities only (ability kind
  1), so no row of a list a job ability opens was ever offered: the runes (kind 21), Vallation .. Battuta (22), Swipe
  .. Rayke (23), and the waltzes and sambas the old rules asked for (12, 11). They now take every kind a kind-1 opener
  names (record +0xe). The facts also gained our main / support job and level, MP % and our pet (a luopan by its model,
  0xb22..0xb31). Rules after the samba, before the debuffs; cases rune_tank, rune_tank_held, rune_damage, geo_fight,
  geo_after.
  - RUN (LSB rune_fencer.lua): rune statuses 523..530 (Ignis .. Tenebrae) in the spells' element order; each resists
    the element it beats (Ignis ice, Gelus wind, Flabra earth, Tellus thunder, Sulpor water, Unda fire; Lux dark,
    Tenebrae light: the runes' MEVA and Vallation / Valiance's SDT), and Swipe (one rune), Lunge (all) and Gambit spend
    them as their element. Up to 1 rune, 2 from RUN 35, 3 from 65, 300 s each. The rune to hold: on the monster,
    the one that resists its element, the element its ranks resist most by a clear margin (inferred: monsters
    deal their element); otherwise its weakness (resisted least, below 0), for Swipe and Lunge. Offered while
    fewer than the most are that rune or one wears off within 30 s. Then: Elemental Sforzo under 35% HP on the
    monster, Swordplay; with runes up and the monster on us Vallation (Valiance first with others here), Pflug,
    Liement under 50% HP, Battuta with every rune up; not holding it, the runes spent unless the monster resists the
    newest's element (spent first, getNewestRuneEffect): Gambit when a BLM / RDM / SCH / GEO is here and the monster
    has none, else Lunge with two or more, else Swipe.
  - GEO (main): an Indicolure while Colure Active (612) is off; a Geocolure on the target while no luopan is out,
    Blaze of Glory first; with one out Ecliptic Attrition in a fight, Full Circle with nothing targeted, Life Cycle
    under 50% (Dematerialize under 70%) of its HP, Radial Arcana under 25% MP, Mending Halation with three below 60%
    HP. Melee colures (Indi-Fury / Precision / Haste / Regen, Geo-Frailty / Fury / Wilt) when the others here have more
    melee than nukers, else magic ones (Indi-Acumen / Focus / Refresh / Regen, Geo-Malaise / Acumen / Languor); a GEO
    alone nukes. Status ids from LSB effect.codegen.lua (Vallation 531 .. One for All 538, Battuta 570, Blaze of Glory
    569, Ecliptic Attrition 516, Dematerialize 518).
  - Seen live (Lnxcsfix as RUN 99, a River Crab: water ranked highest, ice lowest): engaged and not held, Gelus
    ("weak to ice, for Swipe and Lunge"); the Hotbars' rune group slot glowed and its list showed Gelus in gold. GEO
    not seen live.

## Extras: Clock and Trust Speech (ours, 2026-10-29)

- Clock (config `earth_clock`, the Extras misc list, off by default; client/clock.rs; the clock add-ons):
  - shows Earth local time in retail's format (msgfmt::earth_datetime with flag 8, config 0x95 / 0x96 as /clock);
  - the moon's percent (VanaParts, as /clock; the phase name in the modern tooltip);
  - the next Vana'diel day and the Earth minutes until it (a day is 3456 s).
  - Classic: two lines right of the compass clock's time (under it is the log): "Earth 05:23  Moon 60%" over
    "Firesday in 46 min".
  - Modern: a line under the location panel's zone, time and compass, "Earth 05:24 · Moon 60% · Firesday in 46
    min", with a tooltip.
  - Seen live in both UIs (classic placement fixed after it first drew under the log); the modern-shot sample has it.
- Trust Speech (config `hide_trust_speech`, Shown / Hidden): a trust's party line is LSB's trustPartyMessage, battle
  message 711 over s2c 0x02D (MODLOG "Trust party lines"). Hidden drops it at on_battle_message, before the queue.
  Retail's chat filters (0x32 / 0x33, by caster / target relation) have no row for it. Seen live: summoning Naji
  printed only "starts casting Naji", without "(Naji) All right! Let me at 'em!".
- Party TP and party buffs, the other candidates, were already there: config `party_tp` (retail 0xae bit 0, on by
  default) and the party members' status icons.
- Ready Lines (config `hide_ready_lines`, All / "Mine, Monsters'"; Battlemod's per-actor "readies" / "casting"
  filters): a 0x028 start line (categories 7 weapon / mob skill, 8 spell, 9 item, 12 ranged) prints only for us and
  for a monster outside the party (dps::ours: party, trusts, pets hidden). Seen live: Ayame's Tachi: Yukikaze
  printed only "uses", ours still "readies Fast Blade". A monster's line under the filter was not seen live (the worm
  used no move in the window).

## Extras: Battle Text (short) and Battle Names (coloured) (2026-10-29; ours, Battlemod's simplify and colours)

- Two Extras rows, off by default: Battle Text Retail / Short (config `short_battle`), Battle Names Plain / Coloured
  (`battle_name_colours`). Both UIs.
- Names: dat::battle::Who.colour; the expander wraps the actor / target name (grammar kinds 0x10 / 0x11, code 1c 0 / 1)
  in `1e colour` .. `1e 01`, after any article. combat::name_colour for battle messages only (print): us and our pet
  7 (pale yellow), our party (trusts and pets in it) 6 (cyan), the alliance 3 (blue), a monster our party claimed 8
  (orange), anyone else's claim 5 (magenta), others the line's colour (table 0x103353c8, x2 as drawn). The condensed
  target lists keep each name's colour.
- Short (client/battlemod.rs): the message's retail lines read back with the actor's and target's printed forms ("The
  Wild Rabbit", "the Wild Rabbit", "Wild Rabbit") as tokens, then matched: "A hits T for N points of damage." / "A
  misses T." / "A uses X, but misses T." / "A uses X on T." on one line; "A uses / casts X." or "A scores a critical
  hit!" or "Skillchain: S." over a target line (takes N points of damage, recovers N HP / MP, gains / receives the
  effect of E, E effect wears off, N HP / MP drained, resists, no effect, evades, a Magic Burst! prefix); a target line
  alone. Out: "A [X] → T: R" (R: N, N! for a critical, miss, +N HP, +E, -E, resisted, ...), "T: R" alone. Anything else
  prints as retail. Short lines are not condensed (the modern chat's repeat fold still counts equal lines).
- `battle-dump [ids]`: every basic battle message's English text with sample names and its raw codes.
- Live (Lnxtest at a Snipper, modern UI): "Snipper → Lnxtest: 17", "Lnxtest → Snipper: miss (x2)", "32!" for a
  critical, the claimed Snipper orange; "uses Provoke on the Snipper" then added as a form.

## Training regime: kept per server and character (2026-11-03)

Ours (a fix to the Extra, not retail). The regime state was kept by character name alone: in the data dir for a plain
run, beside the `FFXI_CONFIG` copy for the wrapper's runs. A regime begun in one kind of run was missing from the
other, so after a restart the Training window stayed away until the next kill credit, and then came back with only
the monster's name. It is now kept in the data dir for every run, a folder per server (its search address,
"127.0.0.1-54002") and a file per character (`config::regime_path`): it mirrors what that server keeps, so both kinds
of run agree and a same-named character on another server has its file. With no file there yet, a zone-in reads the
newest by-name file of an earlier build that parses (a kept `null`, a cancel, counts as read).
- A run with `FFXI_CONFIG` keeps its regime folder beside that copy again (2026-11-04), as chat history and the known
  servers do: test runs must never write the player's files. Within each kind of run it is still per server and
  character.

## Suggestion tests from recorded game states (ours, 2026-11-02)

- suggest.rs (plan G): `Facts` and `Suggestion` serialize; a `Case` is a game state with what the rules made of it
  (`rule`, `note`, `facts`, `expect`). Cases live in client/suggest_cases/*.json (since 2026-11-12 the Suggestions
  mod's tests/cases/*.json, replayed by its tests/cases.lua) and `recorded_cases` replays each one against the rules
  (the whole list must match); `every_rule_has_a_case` checks each name in `RULES` (raise, shadows, ailment,
  curaga, cure, waltz, burst, close, provoke, job_ability, ninja_stance, samba, debuff, open_chain, strongest_ws,
  renew, between) has one.
- Recording: with `VANA_SUGGEST_RECORD=<folder>` the client writes each new non-empty set of battle-menu
  suggestions with its facts there (suggest-<ms>.json); fill in `rule` and `note`, replace the real player names in
  the facts, and move it under suggest_cases/.
  `VANA_SUGGEST_BLESS=1 cargo test suggest` rewrites the expectations from the current rules (check the diff).
- The first 17 cases are written by hand in the recorded format, one per rule; real recordings can replace or join
  them.

## Content trackers: Omen, Delve, Odyssey, Sortie, reives, pop lists (2026-11-07)

Ours (a bundled Lua mod, assets/mods/content-trackers). The lines are matched as printed (numbers filled, plurals and
[a/b] picks made, colour codes stripped). LandSandBoat has no Omen, Delve, Odyssey or Sortie and sends no reive lines;
those are tested with fed lines only. Facts from the zone dialogue DATs of our install:
- Omen (zone 292): floor objectives 7339..7346 ("Vanquish ...", "Open N treasure portents."), 7343 the free floor, 7347
  "A spectral light flares up." (cleared), 7348 "... N omens from your foes!", 7350 / 7351 "You have N seconds
  remaining." (the bonus timer), 7333 "Your stay has been extended by N minutes." (a new floor), 7331 the KO countdown.
  Bonus objectives 7354..7371 start "N: " (slot 1..10) and pick their verb by num3: new, "You have <done> ..." (progress
  or done), "You have failed to ..."; the count is the first number, for 7371 (cures) the second; damage objectives
  (7363..7370) have a threshold, and their "You have" form is the success (inferred).
- Delve: "You receive N corpuscle[s] of mweya plasm." and "..., making for a total of M." (ids per zone: 261 8036, 262
  7932, 263 8769, 264 / 271 7501, 265 7825, 266 8149, 267 8048, 274 7934, 276 7902); after them six "Your ears ..."
  stages, "A dreadful energy emanates ..." / "The oppressive energy passes." (inferred: the fracture's progress and its
  boss); the Delve I time lines 7332..7337 of 264 / 271. Kills are estimated as plasmon does (a gain that is a multiple
  of 50 but not of 500, 750 or 10000 is gain / 50 kills, else one).
- Odyssey and Sortie lines are not in their zones' dialogue files but in files numbered as zones 2019..2026 (Sheol
  A, B, C, Gaol) and 2030..2032 (Sortie); 298 / 279 and 275 / 133 / 189 hold only the common block. Inferred, not
  traced: our zone_text always loads the zone's file, so retail's ids there would print the wrong entries.
  Sheol: 7239 izzat, 7248 Moogle Mastery, 7249 "You receive N moogle segments for a total of M.", 7252 translocators,
  7230 extensions; Gaol 7253 RP. Rabao 12109 "Entering Sheol B: Difficult." names the area and difficulty; 298 / 279
  also host Selbina's fights, so a run counts only from Rabao. The moglophone is key item 3212 (3234..3236 the II);
  the 20 hours to another is the helpers' figure, not the game's.
- Sortie (2030): 7238 "<player> received N gallimaufry for a total of M.", 7239..7242 / 7248..7251 "#A..#H treasure
  coffer status report: n/m #?: n/m." (inferred: the sector's objective and a hidden one), 7236 / 7237 temporary items,
  7244 the plate's seconds (key items 3300 / 3301), 7230 extensions (its "Sorite" typo is the file's).
- Reives (the same ids in every reive zone, 7175..7219): joined, victorious, "<player> obtained N bayld!" ("You have
  obtained N bayld!" 7012 is a quest's), momentum scores and bonuses, the lockout; the Reive Mark is status 511.
- Base time limits of Omen, Sortie, Odyssey and Delve II are in no line: they come as the s2c 0x075 countdown
  (inferred), now given to mods as game.countdown().
- Pop lists: the Empyrean (and other) NMs' pop trees as EmpyPopTracker has them (28 NMs: ids, droppers, how they
  appear); the ZNMs by path with pop items, the seals Sanraku takes, trophies and the seals they give, salts 1016..1018
  and each ???'s place.

## Map Overlay Opacity moves into the Map Overlay mod (2026-11-08)

- The Map Overlay Opacity is now the Map Overlay mod's setting (`settings.opacity`, 10% to 100% in 5% steps, taken
  from config `map_overlay_opacity` at its first load), on the mod's settings page. The mod passes it to the new
  client option `map_opacity` (0..1; kept when the mod unloads, as `minimap_span` is), which HUD maps without their
  alpha and the minimap's marker use as before. The client's row is gone; config `map_overlay_opacity` stays
  as the client's memory of the last value given (saved when it changes, as `minimap_span` is), so the minimap's marker
  keeps the player's shade while the Map Overlay mod is off (user, 2026-11-08).
- The modern Settings window's Maps & Timers page is removed. Minimap Position, Minimap Size and Timers Position were
  only ever shown there with the classic interface; they stay on the classic Extras tabs.
- Settings declared `from` the config: a disabled mod's page now shows the migrated value; character-scoped ones wait
  for a character (they went to the account file, which every character falls back to) and migrate at login for
  running lobby mods.
