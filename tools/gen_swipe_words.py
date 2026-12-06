#!/usr/bin/env python3
"""Build the companion keyboard's swipe word list.

English words come from tools/swipe_english.txt (SCOWL; licence and notices in tools/SCOWL-COPYRIGHT).
The FFXI part is regenerated here, the same way tools/gen_nmcat.py regenerates NM names:

  - NM names from crates/vana-client/src/client/nmcat_data.rs
  - zone names from the client's warp-helper place list and the LandSandBoat
    zone_settings.sql (same names the client shows)
  - item names from LandSandBoat's sql/item_basic.sql, and spell names from its
    data/spells.yaml (or sql/spell_list.sql in a checkout from before spells moved
    to YAML); the client reads the same names from the DATs
  - job names, abbreviations, and the chat words players actually type

A LandSandBoat checkout (https://github.com/LandSandBoat/server) is required: pass its root
with --lsb or set LSB_DIR. Pass --no-lsb to build without item, spell and LSB zone names
(a smaller list). --lsb-sql DIR (or LSB_SQL_DIR) still works and names the checkout's sql/
directory; it is deprecated.

    python3 tools/gen_swipe_words.py --lsb path/to/LandSandBoat
    LSB_DIR=path/to/LandSandBoat python3 tools/gen_swipe_words.py

Writes crates/vana-client/src/client/swipe_words.txt
"""

import argparse
import os
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[1]
ENGLISH = ROOT / "tools" / "swipe_english.txt"
NMCAT = ROOT / "crates" / "vana-client" / "src" / "client" / "nmcat_data.rs"
PLACES = ROOT / "crates" / "vana-client" / "assets" / "mods" / "warp-helper" / "src" / "places.lua"
OUT = ROOT / "crates" / "vana-client" / "src" / "client" / "swipe_words.txt"

# Display names and the abbreviations people type. Frequency sits above ordinary English
# so a swipe that matches both prefers the game word.
JOBS = [
    ("warrior", "war"),
    ("monk", "mnk"),
    ("white mage", "whm"),
    ("black mage", "blm"),
    ("red mage", "rdm"),
    ("thief", "thf"),
    ("paladin", "pld"),
    ("dark knight", "drk"),
    ("beastmaster", "bst"),
    ("bard", "brd"),
    ("ranger", "rng"),
    ("samurai", "sam"),
    ("ninja", "nin"),
    ("dragoon", "drg"),
    ("summoner", "smn"),
    ("blue mage", "blu"),
    ("corsair", "cor"),
    ("puppetmaster", "pup"),
    ("dancer", "dnc"),
    ("scholar", "sch"),
    ("geomancer", "geo"),
    ("rune fencer", "run"),
]

CHAT = [
    "lfp", "lfm", "pt", "inv", "ty", "np", "brb", "afk", "ws", "sc", "mb", "tp", "hp", "mp",
    "exp", "camp", "pull", "invite", "thanks", "omw", "inc", "dps", "dd", "tank", "heal",
    "pst", "wtb", "wts", "full", "spot", "lock", "assist", "please", "hello", "party",
    "shout", "tell", "linkshell", "unity", "claim", "pop", "window", "lot", "dice", "need",
    "greed", "pass", "reraise", "raise", "haste", "refresh", "cure", "curaga", "protect",
    "shell", "sneak", "invisible", "warp", "teleport", "sleep", "silence", "paralyna",
    "poisona", "erase", "dispel", "stun", "bind", "gravity", "slow", "dia", "bio", "stone",
    "water", "aero", "fire", "blizzard", "thunder", "flare", "freeze", "burst", "flood",
    "quake", "tornado", "banish", "holy", "aspir", "drain", "absorb", "enfire", "enblizzard",
    "enaero", "enstone", "enthunder", "enwater", "phalanx", "stoneskin", "blink", "aquaveil",
    "barfire", "barblizzard", "baraero", "barstone", "barthunder", "barwater", "barsleep",
    "barpoison", "barparalyze", "barblind", "barsilence", "barpetrify", "barvirus",
]

NM_NAME = re.compile(r'name:\s*"((?:\\.|[^"])*)"')
QUOTED = re.compile(r'"([^"]+)"')
SPELL = re.compile(r"INSERT INTO `spell_list` VALUES \(\d+,'([a-z0-9_]+)'")
ITEM = re.compile(r"INSERT INTO `item_basic` VALUES \(\d+,\d+,'([a-z0-9_]+)'")
ZONE = re.compile(r"INSERT INTO `zone_settings` VALUES \(\d+,'[^']*',\d+,'([A-Za-z0-9_]+)'\)")


def letters(s: str) -> str:
    return "".join(ch for ch in s.lower() if "a" <= ch <= "z")


def add(words: dict, text: str, freq: int) -> None:
    for piece in re.split(r"[^A-Za-z]+", text):
        w = letters(piece)
        if 2 <= len(w) <= 16:
            words[w] = max(words.get(w, 0), freq)
    joined = letters(text)
    if 2 <= len(joined) <= 16 and joined not in words:
        words[joined] = freq
    elif 2 <= len(joined) <= 16:
        words[joined] = max(words[joined], freq)


def load_english() -> dict:
    words = {}
    for line in ENGLISH.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        word, _, freq = line.partition("\t")
        word = letters(word)
        if 2 <= len(word) <= 16:
            words[word] = max(words.get(word, 0), int(freq or "1"))
    return words


def yaml_spell_names(text: str) -> list:
    """Spell keys from LandSandBoat's data/spells.yaml: each `  name:` entry under `spells:` that has an `id:`.

    A small line reader for that file's fixed layout (two-space keys, four-space fields), so no YAML library.
    """
    names = []
    inside = False
    current = None
    for line in text.splitlines():
        if line.startswith("spells:"):
            inside = True
            continue
        if not inside:
            continue
        if re.match(r"^\S", line):
            break
        key = re.match(r"^  ([a-z0-9_]+):\s*$", line)
        if key:
            current = key.group(1)
            continue
        if current and re.match(r"^    id:\s+\d+", line):
            names.append(current)
            current = None
    return names


def spell_source(lsb: pathlib.Path) -> "pathlib.Path | None":
    """data/spells.yaml, else the older sql/spell_list.sql."""
    for path in (lsb / "data" / "spells.yaml", lsb / "sql" / "spell_list.sql"):
        if path.is_file():
            return path
    return None


def load_ffxi(words: dict, lsb: "pathlib.Path | None") -> None:
    for name, abbr in JOBS:
        add(words, name, 60000)
        add(words, abbr, 70000)
    for w in CHAT:
        add(words, w, 80000)
    if NMCAT.is_file():
        for m in NM_NAME.finditer(NMCAT.read_text(errors="replace")):
            add(words, m.group(1), 12000)
    if PLACES.is_file():
        for m in QUOTED.finditer(PLACES.read_text(errors="replace")):
            add(words, m.group(1), 20000)
    if lsb is None:
        return
    spells = spell_source(lsb)
    items = lsb / "sql" / "item_basic.sql"
    zones = lsb / "sql" / "zone_settings.sql"
    if spells is not None:
        text = spells.read_text(errors="replace")
        names = yaml_spell_names(text) if spells.suffix == ".yaml" else [m.group(1) for m in SPELL.finditer(text)]
        for name in names:
            add(words, name.replace("_", " "), 25000)
    if items.is_file():
        for m in ITEM.finditer(items.read_text(errors="replace")):
            add(words, m.group(1).replace("_", " "), 6000)
    if zones.is_file():
        for m in ZONE.finditer(zones.read_text(errors="replace")):
            add(words, m.group(1).replace("_", " "), 20000)


def parse_args() -> argparse.Namespace:
    ap = argparse.ArgumentParser(description="Write the companion keyboard's swipe word list (swipe_words.txt).")
    ap.add_argument(
        "--lsb",
        default=os.environ.get("LSB_DIR"),
        help="the root of a LandSandBoat checkout (holding sql/ and data/), or set LSB_DIR; "
        "required unless --no-lsb",
    )
    ap.add_argument(
        "--lsb-sql",
        default=os.environ.get("LSB_SQL_DIR"),
        help="deprecated: the checkout's sql/ directory (or LSB_SQL_DIR); use --lsb",
    )
    ap.add_argument(
        "--no-lsb",
        "--no-lsb-sql",
        dest="no_lsb",
        action="store_true",
        help="build without LandSandBoat's item, spell and zone names",
    )
    args = ap.parse_args()
    if args.no_lsb:
        args.lsb = None
        return args
    if args.lsb:
        lsb = pathlib.Path(args.lsb).expanduser()
    elif args.lsb_sql:
        lsb = pathlib.Path(args.lsb_sql).expanduser().resolve().parent
    else:
        ap.error("give --lsb DIR (the LandSandBoat checkout, or set LSB_DIR), or pass --no-lsb")
    missing = [f"sql/{f}" for f in ("item_basic.sql", "zone_settings.sql") if not (lsb / "sql" / f).is_file()]
    if spell_source(lsb) is None:
        missing.append("data/spells.yaml (or sql/spell_list.sql)")
    if missing:
        ap.error(f"{lsb} lacks {', '.join(missing)}: is it a LandSandBoat checkout?")
    args.lsb = lsb
    return args


def main() -> None:
    args = parse_args()
    words = load_english()
    english = len(words)
    load_ffxi(words, args.lsb)
    lines = [
        "# Generated by tools/gen_swipe_words.py. Do not edit.",
        "# English: SCOWL 2020.12.07, Copyright 2000-2018 by Kevin Atkinson and the copyrights in",
        "# tools/SCOWL-COPYRIGHT (its full copyright and permission notices; see THIRD_PARTY_NOTICES.md).",
        "# FFXI: nmcat, zone names, spell and item names (from LandSandBoat data), jobs, and chat words.",
        "# Each line is word<TAB>frequency. Higher is more common.",
    ]
    for word in sorted(words):
        lines.append(f"{word}\t{words[word]}")
    OUT.write_text("\n".join(lines) + "\n")
    print(f"wrote {OUT} ({len(words)} words, {english} english)")


if __name__ == "__main__":
    main()
