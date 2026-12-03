#!/usr/bin/env python3
"""Build the companion keyboard's swipe word list.

English words come from tools/swipe_english.txt (SCOWL, permissive; see that file).
The FFXI part is regenerated here, the same way tools/gen_nmcat.py regenerates NM names:

  - NM names from crates/vana-client/src/client/nmcat_data.rs
  - zone names from the client's warp-helper place list and, when present, the
    server's zone_settings.sql (same names the client shows)
  - spell and item names from the server's spell_list.sql and item_basic.sql
    when those files are on disk (the client reads the same names from the DATs)
  - job names, abbreviations, and the chat words players actually type

    python3 tools/gen_swipe_words.py

Writes crates/vana-client/src/client/swipe_words.txt
"""

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[1]
ENGLISH = ROOT / "tools" / "swipe_english.txt"
NMCAT = ROOT / "crates" / "vana-client" / "src" / "client" / "nmcat_data.rs"
PLACES = ROOT / "crates" / "vana-client" / "assets" / "mods" / "warp-helper" / "src" / "places.lua"
OUT = ROOT / "crates" / "vana-client" / "src" / "client" / "swipe_words.txt"
SERVER = pathlib.Path.home() / "src" / "server" / "sql"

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


def load_ffxi(words: dict) -> None:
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
    spells = SERVER / "spell_list.sql"
    items = SERVER / "item_basic.sql"
    zones = SERVER / "zone_settings.sql"
    if spells.is_file():
        for m in SPELL.finditer(spells.read_text(errors="replace")):
            add(words, m.group(1).replace("_", " "), 25000)
    if items.is_file():
        for m in ITEM.finditer(items.read_text(errors="replace")):
            add(words, m.group(1).replace("_", " "), 6000)
    if zones.is_file():
        for m in ZONE.finditer(zones.read_text(errors="replace")):
            add(words, m.group(1).replace("_", " "), 20000)


def main() -> None:
    words = load_english()
    english = len(words)
    load_ffxi(words)
    lines = [
        "# Generated by tools/gen_swipe_words.py. Do not edit.",
        "# English: SCOWL 2020.12.07 (Kevin Atkinson, permissive; see tools/swipe_english.txt).",
        "# FFXI: nmcat, zone names, spell and item names, jobs, and chat words.",
        "# Each line is word<TAB>frequency. Higher is more common.",
    ]
    for word in sorted(words):
        lines.append(f"{word}\t{words[word]}")
    OUT.write_text("\n".join(lines) + "\n")
    print(f"wrote {OUT} ({len(words)} words, {english} english)")


if __name__ == "__main__":
    main()
