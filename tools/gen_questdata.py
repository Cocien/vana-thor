#!/usr/bin/env python3
"""Write quest-data.txt from a LandSandBoat checkout.

The Progress tab reads this file at run time. LandSandBoat is GPL-3.0, so the file is built on the
user's machine and is not committed or shipped. Walkthrough lines, if asked for, come from a local
checkout of jintawk/ffxi-chronicle (BSD-3). That text is BG-Wiki's (CC BY-NC-SA) and stays on the
machine: it is not written into the repository or the APK.

    python3 tools/gen_questdata.py /path/to/land-sandboat --out quest-data.txt
    python3 tools/gen_questdata.py /path/to/land-sandboat --chronicle /path/to/ffxi-chronicle --out quest-data.txt
    python3 tools/gen_questdata.py --check

The file is a tab-separated list. A quest the scripts do not describe is a U line: the tracker
shows the name and the status only.
"""

from __future__ import annotations

import argparse
import re
import sys
import tempfile
from pathlib import Path

# LSB mission log enum -> the client's journal log (dat::journal::MISSION_FILES).
CLIENT_MISSION = {
    "SANDORIA": 0,
    "BASTOK": 1,
    "WINDURST": 2,
    "ZILART": 3,
    "COP": 4,
    "ASSAULT": 5,
    "TOAU": 6,
    "CAMPAIGN": 7,
    "WOTG": 8,
    "SOA": 9,
    "ROV": 10,
    "TVR": 11,
    "ACP": 12,
    "AMK": 13,
    "ASA": 14,
}

QUEST_AREA = {
    0: "San d'Oria",
    1: "Bastok",
    2: "Windurst",
    3: "Jeuno",
    4: "Other Areas",
    5: "Outlands",
    6: "Aht Urhgan",
    7: "Crystal War",
    8: "Abyssea",
    9: "Adoulin",
    10: "Coalition",
}

MISSION_AREA = {
    0: "San d'Oria",
    1: "Bastok",
    2: "Windurst",
    3: "Zilart",
    4: "Chains of Promathia",
    5: "Assault",
    6: "Treasures of Aht Urhgan",
    7: "Campaign",
    8: "Wings of the Goddess",
    9: "Seekers of Adoulin",
    10: "Rhapsodies of Vana'diel",
    11: "The Voracious Resurgence",
    12: "A Crystalline Prophecy",
    13: "A Moogle Kupo d'Etat",
    14: "A Shantotto Ascension",
}

# progress/next file -> (q or m, client log).
CHRONICLE_FILES = {
    "quest_sandoria.lua": ("q", 0),
    "quest_bastok.lua": ("q", 1),
    "quest_windurst.lua": ("q", 2),
    "quest_jeuno.lua": ("q", 3),
    "quest_other.lua": ("q", 4),
    "quest_outlands.lua": ("q", 5),
    "quest_toau.lua": ("q", 6),
    "quest_wotg.lua": ("q", 7),
    "quest_abyssea.lua": ("q", 8),
    "quest_adoulin.lua": ("q", 9),
    "mission_sandoria.lua": ("m", 0),
    "mission_bastok.lua": ("m", 1),
    "mission_windurst.lua": ("m", 2),
    "mission_zilart.lua": ("m", 3),
    "mission_cop.lua": ("m", 4),
    "mission_toau.lua": ("m", 6),
    "mission_wotg.lua": ("m", 8),
    "mission_adoulin.lua": ("m", 9),
    "mission_rov.lua": ("m", 10),
    "mission_tvr.lua": ("m", 11),
    "mission_acp.lua": ("m", 12),
    "mission_mkd.lua": ("m", 13),
    "mission_asa.lua": ("m", 14),
}

SKIP_NPC = {
    "onTrigger",
    "onTrade",
    "onEventFinish",
    "onEventUpdate",
    "onEventStart",
    "onZoneIn",
    "onRegionEnter",
    "onRegionLeave",
}

NEW_RE = re.compile(
    r"(?<![A-Za-z])(Quest|Mission):new\(\s*xi\.(?:questLog|mission\.log_id)\.([A-Z0-9_]+)\s*,\s*xi\.(?:quest|mission)\.id\.([A-Za-z0-9_]+)\.([A-Z0-9_]+)"
)
ENUM_RE = re.compile(r"^\s*([A-Z][A-Z0-9_]*)\s*=\s*(\d+)\s*,?\s*(?:--.*)?$")
AREA_RE = re.compile(r"xi\.(?:questLog|mission\.log_id)\.([A-Z0-9_]+)\s*\]\s*=\s*'([A-Za-z0-9_]+)'")
HEADER_RE = re.compile(r"xi\.(?:questLog|mission\.log_id)\.([A-Z0-9_]+)\]")
ASSIGN_RE = re.compile(r"^\s*([A-Z][A-Z0-9_]*)\s*=\s*(\d+)\s*,")
ZONE_RE = re.compile(r"\[xi\.zone\.([A-Z0-9_]+)\]")
NPC_RE = re.compile(r"\[\s*(['\"])([^'\"]+)\1\s*\]")
KEY_RE = re.compile(r"(not\s+)?player:hasKeyItem\s*\(\s*xi\.(?:keyItem|ki)\.([A-Z0-9_]+)")
ITEM_RE = re.compile(r"player:hasItem\s*\(\s*xi\.item\.([A-Z0-9_]+)")
QTY_RE = re.compile(r"(?:hasItemQty|getItemQty)\s*\(\s*xi\.item\.([A-Z0-9_]+)\s*,\s*(\d+)")
STATUS_RE = re.compile(
    r"\bstatus\s*(==|~=)\s*xi\.questStatus\.(QUEST_AVAILABLE|QUEST_ACCEPTED|QUEST_COMPLETED)"
)
TRADE_CALL_RE = re.compile(r"(?<![A-Za-z0-9_])trade(?:Has(?:Exactly|Only)?|Matches)\s*\(")
ITEM_CALL_RE = re.compile(r"xi\.item\.([A-Z0-9_]+)(?:\s*,\s*(\d+))?")
# A char var, a mission status, a must-zone, or a local var is not in the client packet.
VAR_RE = re.compile(
    r"getCharVar|getLocalVar|getMustZone|getVar|:getVar\b|\bvars\s*[.\[]|MissionStatus|missionStatus"
)
NPC_ROW_RE = re.compile(
    r"VALUES \((\d+),'((?:\\.|[^'\\])*)','((?:\\.|[^'\\])*)',\d+,(-?\d+(?:\.\d+)?),(-?\d+(?:\.\d+)?),(-?\d+(?:\.\d+)?),"
)
# Quest headers: "-- Perih Vashai: !pos 117 -3 92 241". Used when npc_list has no row for that zone.
POS_RE = re.compile(
    r"([A-Za-z0-9][A-Za-z0-9_ .'()?-]*?)\s*:?\s*!pos\s+"
    r"(-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)\s+(-?\d+(?:\.\d+)?)\s+(\d+)"
)
STEP_TEXT_RE = re.compile(r'\["\|(\d+)"\]\s*=\s*"((?:\\.|[^"\\])*)"')
QUEST_HEAD_RE = re.compile(r"^\s*\[(\d+)\]\s*=\s*\{")

MAX_NAME = 80
MAX_TEXT = 240
MAX_STEPS = 64
MAX_NPCS = 8
MAX_NEEDS = 8


def clean(text: str, limit: int) -> str:
    flat = " ".join(text.replace("\t", " ").replace("\r", " ").replace("\n", " ").split())
    return flat[:limit]


def pretty(name: str) -> str:
    small = {"of", "the", "a", "an", "and", "in", "to", "for", "on", "de", "du"}
    parts = []
    words = [w for w in name.replace("_", " ").split(" ") if w]
    for i, word in enumerate(words):
        low = word.lower()
        if i > 0 and low in small:
            parts.append(low)
        elif word[:1].isalpha():
            parts.append(word[:1].upper() + word[1:].lower())
        else:
            parts.append(word)
    return " ".join(parts)


def _long_open(text: str, at: int) -> bool:
    """True when `at` is the `[` of a long bracket `[=*[`."""
    if at >= len(text) or text[at] != "[":
        return False
    i = at + 1
    while i < len(text) and text[i] == "=":
        i += 1
    return i < len(text) and text[i] == "["


def code_mask(text: str) -> bytearray:
    """1 on code, 0 inside a comment or a string. Long brackets of any length are handled."""
    n = len(text)
    mask = bytearray(b"\x01" * n)
    i = 0
    while i < n:
        if text.startswith("--", i) and _long_open(text, i + 2):
            end = _long_end(text, i + 2)
            mask[i:end] = b"\x00" * (end - i)
            i = end
            continue
        if text.startswith("--", i):
            end = text.find("\n", i)
            end = n if end < 0 else end
            mask[i:end] = b"\x00" * (end - i)
            i = end
            continue
        if text[i] in "'\"":
            q = text[i]
            mask[i] = 0
            i += 1
            while i < n:
                mask[i] = 0
                if text[i] == "\\":
                    if i + 1 < n:
                        mask[i + 1] = 0
                    i += 2
                    continue
                if text[i] == q:
                    i += 1
                    break
                i += 1
            continue
        if _long_open(text, i):
            end = _long_end(text, i)
            mask[i:end] = b"\x00" * (end - i)
            i = end
            continue
        i += 1
    return mask


def code_text(text: str) -> str:
    """Comments and strings become spaces, so a scan cannot see them. Newlines stay put."""
    mask = code_mask(text)
    return "".join(ch if mask[i] else ("\n" if ch == "\n" else " ") for i, ch in enumerate(text))


def _long_end(text: str, at: int) -> int:
    eqs = 0
    i = at
    if i < len(text) and text[i] == "[":
        i += 1
    while i < len(text) and text[i] == "=":
        eqs += 1
        i += 1
    if i < len(text) and text[i] == "[":
        i += 1
    close = "]" + ("=" * eqs) + "]"
    found = text.find(close, i)
    return len(text) if found < 0 else found + len(close)


def brace_end(text: str, mask: bytearray, open_at: int) -> int:
    depth = 0
    for i in range(open_at, len(text)):
        if not mask[i]:
            continue
        if text[i] == "{":
            depth += 1
        elif text[i] == "}":
            depth -= 1
            if depth == 0:
                return i + 1
    return len(text)


def function_end(text: str, mask: bytearray, at: int) -> int:
    """`at` points at the word `function`. Returns the index just after its `end`.

    `for` and `while` take one `do`, which must not add a second depth. Other words
    between them and that `do` do not cancel it. `repeat`/`until` and a nested
    `function` each take one depth of their own.
    """
    depth = 0
    pending_do = 0
    n = len(text)
    i = at
    while i < n:
        if not mask[i]:
            i += 1
            continue
        ch = text[i]
        if ch.isalpha() or ch == "_":
            j = i + 1
            while j < n and (text[j].isalnum() or text[j] == "_"):
                j += 1
            word = text[i:j]
            if word in ("function", "if", "repeat"):
                depth += 1
            elif word in ("for", "while"):
                depth += 1
                pending_do += 1
            elif word == "do":
                if pending_do > 0:
                    pending_do -= 1
                else:
                    depth += 1
            elif word in ("end", "until"):
                depth -= 1
                if depth <= 0:
                    return j
            i = j
            continue
        i += 1
    return n


def word_at(text: str, mask: bytearray, word: str) -> int:
    start = 0
    while True:
        at = text.find(word, start)
        if at < 0:
            return -1
        if mask[at] and (at == 0 or not (text[at - 1].isalnum() or text[at - 1] == "_")):
            after = at + len(word)
            if after >= len(text) or not (text[after].isalnum() or text[after] == "_"):
                return at
        start = at + 1


def load_enum(path: Path) -> dict[str, int]:
    out = {}
    if not path.is_file():
        return out
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        m = ENUM_RE.match(line)
        if m:
            out[m.group(1)] = int(m.group(2))
    return out


def load_ids(path: Path) -> dict[tuple[str, str], int]:
    """(area key, NAME) -> id, from quests.lua or missions.lua."""
    out: dict[tuple[str, str], int] = {}
    if not path.is_file():
        return out
    area_of: dict[str, str] = {}
    current: str | None = None
    depth = 0
    seen_id = False
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        for m in AREA_RE.finditer(line):
            area_of[m.group(1)] = m.group(2)
        if "xi.quest.id" in line or "xi.mission.id" in line:
            seen_id = True
        if not seen_id:
            continue
        header = HEADER_RE.search(line)
        if header:
            # The id table puts `{` on the following line. The area name has to be
            # current before that line is counted, or the assignments are skipped.
            current = area_of.get(header.group(1), header.group(1).lower())
            if "{" not in line:
                continue
        if "['nation']" in line or '["nation"]' in line:
            current = "nation"
            if "{" not in line:
                continue
        if current is None:
            continue
        m = ASSIGN_RE.match(line)
        if m:
            out[(current, m.group(1))] = int(m.group(2))
        depth += line.count("{") - line.count("}")
        if depth <= 0:
            current = None
            depth = 0
    return out


def _sql_unescape(text: str) -> str:
    """SQL string escapes used in npc names, such as `Yve\\'noile`."""
    out = []
    i = 0
    while i < len(text):
        if text[i] == "\\" and i + 1 < len(text):
            nxt = text[i + 1]
            out.append({"'": "'", '"': '"', "\\": "\\"}.get(nxt, nxt))
            i += 2
            continue
        out.append(text[i])
        i += 1
    return "".join(out)


def load_npcs(path: Path) -> dict[tuple[int, str], tuple[float, float, str]]:
    """(zone, normalised name) -> (x, z, display). A later row wins when it is further from the origin."""
    found: dict[tuple[int, str], tuple[float, float, str, float]] = {}
    if not path.is_file():
        return {}
    with path.open(encoding="utf-8", errors="replace") as handle:
        for line in handle:
            m = NPC_ROW_RE.search(line)
            if not m:
                continue
            npc_id = int(m.group(1))
            zone = (npc_id >> 12) & 0xFFF
            if zone > 65535:
                continue
            raw, shown = _sql_unescape(m.group(2)), _sql_unescape(m.group(3))
            x, z = float(m.group(4)), float(m.group(6))
            display = shown.strip() or raw.replace("_", " ")
            display = clean(display, MAX_NAME)
            if not display:
                continue
            weight = abs(x) + abs(z)
            for key in _names(raw, shown):
                prev = found.get((zone, key))
                if prev is None or weight > prev[3]:
                    found[(zone, key)] = (x, z, display, weight)
    return {k: (v[0], v[1], v[2]) for k, v in found.items()}


def _names(*parts: str) -> set[str]:
    out = set()
    for part in parts:
        if not part:
            continue
        low = part.strip().lower()
        out.add(low)
        out.add(low.replace("_", " "))
        out.add(low.replace(" ", "_"))
        out.add(re.sub(r"[^a-z0-9]", "", low))
    out.discard("")
    return out


def norm_name(name: str) -> str:
    return re.sub(r"[^a-z0-9]", "", name.lower())


class Step:
    def __init__(self) -> None:
        self.gate = "x"
        self.npcs: list[tuple[int, float, float, str, str]] = []
        self.items: list[tuple[int, int, str, str]] = []
        self.keys: list[tuple[int, str]] = []
        self.generated = ""
        self.walk = ""


class Record:
    def __init__(self, kind: str, log: int, qid: int, area: str, name: str, bare: bool) -> None:
        self.kind = kind
        self.log = log
        self.qid = qid
        self.area = area
        self.name = name
        self.bare = bare
        self.steps: list[Step] = []


def sections_of(text: str, mask: bytearray) -> list[str]:
    at = word_at(text, mask, "sections")
    if at < 0:
        return []
    eq = text.find("=", at)
    if eq < 0:
        return []
    brace = text.find("{", eq)
    if brace < 0 or not mask[brace]:
        return []
    end = brace_end(text, mask, brace)
    body = text[brace + 1 : end - 1]
    body_mask = mask[brace + 1 : end - 1]
    tables = []
    depth = 0
    start = None
    for i, ch in enumerate(body):
        if not body_mask[i]:
            continue
        if ch == "{":
            if depth == 0:
                start = i
            depth += 1
        elif ch == "}":
            depth -= 1
            if depth == 0 and start is not None:
                tables.append(body[start : i + 1])
                start = None
    return tables


def _word_from(text: str, mask: bytearray, word: str, start: int) -> int:
    while True:
        at = text.find(word, start)
        if at < 0:
            return -1
        if mask[at] and (at == 0 or not (text[at - 1].isalnum() or text[at - 1] == "_")):
            after = at + len(word)
            if after >= len(text) or not (text[after].isalnum() or text[after] == "_"):
                return at
        start = at + 1


def check_body(section: str) -> str:
    """The body of `check = function`. `check = helper` does not take a later function."""
    mask = code_mask(section)
    start = 0
    while True:
        at = _word_from(section, mask, "check", start)
        if at < 0:
            return ""
        i = at + len("check")
        n = len(section)
        while i < n and section[i].isspace():
            i += 1
        if i < n and section[i] == "=" and mask[i]:
            i += 1
            while i < n and section[i].isspace():
                i += 1
            if section.startswith("function", i) and mask[i]:
                after = i + len("function")
                if after >= n or not (section[after].isalnum() or section[after] == "_"):
                    end = function_end(section, mask, i)
                    body = section[i:end]
                    close = body.find(")")
                    return body[close + 1 :] if close >= 0 else body
        start = at + len("check")


def leading_not(body: str, start: int) -> bool:
    """True when `not` or `~=` sits in front of a call, skipping `player:` or `npcUtil.`."""
    j = start
    while True:
        while j > 0 and body[j - 1].isspace():
            j -= 1
        if j > 0 and body[j - 1] in ".:":
            j -= 1
            while j > 0 and (body[j - 1].isalnum() or body[j - 1] == "_"):
                j -= 1
            continue
        break
    head = body[max(0, j - 12) : j].rstrip()
    return head.endswith("not") or head.endswith("~=")


def has_top_level_or(body: str) -> bool:
    """A top-level `or` is not something the client can decide. Nested calls are ignored."""
    depth = 0
    i = 0
    n = len(body)
    while i < n:
        ch = body[i]
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth = max(0, depth - 1)
        elif depth == 0 and body.startswith("or", i):
            before = i == 0 or not (body[i - 1].isalnum() or body[i - 1] == "_")
            after_at = i + 2
            after = after_at >= n or not (body[after_at].isalnum() or body[after_at] == "_")
            if before and after:
                return True
        i += 1
    return False


def paren_end(text: str, open_at: int) -> int:
    depth = 0
    for i in range(open_at, len(text)):
        if text[i] == "(":
            depth += 1
        elif text[i] == ")":
            depth -= 1
            if depth == 0:
                return i + 1
    return len(text)


def trade_items(body: str, items: dict[str, int]) -> tuple[list[tuple[int, int, str]], bool]:
    """Every `xi.item` in a tradeHas / tradeMatches call, and whether a negated trade was seen."""
    out: list[tuple[int, int, str]] = []
    seen: set[int] = set()
    negated = False
    for m in TRADE_CALL_RE.finditer(body):
        if leading_not(body, m.start()):
            negated = True
            continue
        end = paren_end(body, m.end() - 1)
        for im in ITEM_CALL_RE.finditer(body[m.end() : end]):
            num = items.get(im.group(1))
            if num is None or num in seen:
                continue
            seen.add(num)
            out.append((num, int(im.group(2) or "1"), pretty(im.group(1))))
    return out, negated


def status_atom(body: str) -> str | None:
    """This quest's status check. A leading `~=` is the other state, not the named one.

    `hasCompletedMission(...)` and `currentMission >=` are after the mission, not the current step.
    """
    if m := STATUS_RE.search(body):
        op, kind = m.group(1), m.group(2)
        if op == "==":
            return {"QUEST_AVAILABLE": "a", "QUEST_ACCEPTED": "c", "QUEST_COMPLETED": "d"}[kind]
        if kind == "QUEST_ACCEPTED":
            return "a"
        # ~= AVAILABLE is accepted or finished. ~= COMPLETED is not finished. The current log shows the accepted half.
        return "c"
    if "mission.id.nation.NONE" in body:
        return "a"
    if re.search(r"currentMission\s*==", body):
        return "c"
    if re.search(r"hasCompletedMission\s*\([^)]*mission\.missionId", body):
        return "d"
    if re.search(r"currentMission\s*>=", body):
        return "d"
    if "mission.missionId" in body:
        return "c"
    return None


def gate_of(body: str, items: dict[str, int], keys: dict[str, int]) -> tuple[str, list, list]:
    """Gate token, key-item requirements, item requirements found in the check itself."""
    body = code_text(body)
    status = status_atom(body)
    key_need = []
    for m in KEY_RE.finditer(body):
        num = keys.get(m.group(2))
        if num is None:
            continue
        key_need.append((num, pretty(m.group(2)), bool(m.group(1))))
    item_need = []
    unseen = False
    for m in ITEM_RE.finditer(body):
        if leading_not(body, m.start()):
            continue
        num = items.get(m.group(1))
        if num is not None:
            item_need.append((num, 1, pretty(m.group(1))))
    for m in QTY_RE.finditer(body):
        if leading_not(body, m.start()):
            # `not hasItemQty` is not a bag count the client can treat as a requirement.
            unseen = True
            continue
        num = items.get(m.group(1))
        if num is not None:
            item_need.append((num, int(m.group(2)), pretty(m.group(1))))
    trades, trade_neg = trade_items(body, items)
    if trade_neg:
        unseen = True
    parts = []
    if status:
        parts.append(status)
    for num, _name, missing in key_need:
        parts.append(f"n{num}" if missing else f"k{num}")
    for num, count, _name in item_need:
        parts.append(f"i{num}:{count}")
    for num, count, _name in trades:
        parts.append(f"i{num}:{count}")
    if unseen or has_top_level_or(body) or VAR_RE.search(body):
        parts.append("v")
    return "+".join(parts) if parts else "x", key_need, item_need


def comment_positions(text: str) -> dict[tuple[int, str], tuple[float, float, str]]:
    """(zone, normalised name) -> (x, z, display) from `!pos` lines in the script header."""
    out: dict[tuple[int, str], tuple[float, float, str]] = {}
    for m in POS_RE.finditer(text):
        raw = m.group(1).split("--")[-1].strip(" \t-:")
        if not raw or raw in SKIP_NPC:
            continue
        zone = int(m.group(5))
        if zone > 65535:
            continue
        x, z = float(m.group(2)), float(m.group(4))
        display = clean(pretty(raw), MAX_NAME)
        for alias in _names(raw):
            out[(zone, alias)] = (x, z, display)
    return out


def _zone_table(section: str, mask: bytearray, zone_end: int) -> int:
    """The `{` this zone key opens. A zone stored in a variable has no table here."""
    i = zone_end
    n = len(section)
    while i < n and section[i].isspace():
        i += 1
    if i >= n or section[i] != "=" or not mask[i]:
        return -1
    i += 1
    while i < n and section[i].isspace():
        i += 1
    if i >= n or section[i] != "{" or not mask[i]:
        return -1
    return i


def _npc_keys(block: str, bmask: bytearray) -> list[str]:
    """Top-level `['Name'] =` keys. `vars['Prog']` and other indexes are not NPCs."""
    names = []
    depth = 0
    i = 0
    n = len(block)
    while i < n:
        if not bmask[i]:
            i += 1
            continue
        ch = block[i]
        if ch == "{":
            depth += 1
            i += 1
            continue
        if ch == "}":
            depth -= 1
            i += 1
            continue
        if depth == 1 and ch == "[":
            prev = i - 1
            while prev >= 0 and block[prev].isspace():
                prev -= 1
            if prev >= 0 and (block[prev].isalnum() or block[prev] in "_]"):
                i += 1
                continue
            nm = NPC_RE.match(block, i)
            if nm and bmask[nm.start()]:
                k = nm.end()
                while k < n and block[k].isspace():
                    k += 1
                if k < n and block[k] == "=":
                    names.append(nm.group(2))
                i = nm.end()
                continue
        i += 1
    return names


def npcs_in(
    section: str,
    zones: dict[str, int],
    npcs: dict,
    hints: dict[tuple[int, str], tuple[float, float, str]],
) -> list[tuple[int, float, float, str, str]]:
    mask = code_mask(section)
    found = []
    seen = set()
    for zm in ZONE_RE.finditer(section):
        if not mask[zm.start()]:
            continue
        zone_id = zones.get(zm.group(1))
        if zone_id is None:
            continue
        place = pretty(zm.group(1))
        brace = _zone_table(section, mask, zm.end())
        if brace < 0:
            continue
        end = brace_end(section, mask, brace)
        block = section[brace:end]
        bmask = mask[brace:end]
        for raw in _npc_keys(block, bmask):
            if raw in SKIP_NPC or raw.startswith("on"):
                continue
            key = (zone_id, norm_name(raw))
            if key in seen:
                continue
            seen.add(key)
            hit = None
            for alias in _names(raw):
                hit = npcs.get((zone_id, alias))
                if hit:
                    break
            if hit is None:
                hit = npcs.get((zone_id, norm_name(raw)))
            if hit:
                x, z, display = hit
            else:
                hinted = None
                for alias in _names(raw):
                    hinted = hints.get((zone_id, alias))
                    if hinted:
                        break
                if hinted:
                    x, z, display = hinted
                else:
                    x, z, display = 0.0, 0.0, pretty(raw)
            found.append((zone_id, x, z, clean(display, MAX_NAME), place))
            if len(found) >= MAX_NPCS:
                return found
    return found


def trades_in(section: str, items: dict[str, int]) -> list[tuple[int, int, str]]:
    found, _negated = trade_items(code_text(section), items)
    return found


def keys_in(section: str, keys: dict[str, int]) -> list[tuple[int, str]]:
    out = []
    seen = set()
    for m in KEY_RE.finditer(code_text(section)):
        num = keys.get(m.group(2))
        if num is None or num in seen:
            continue
        seen.add(num)
        out.append((num, pretty(m.group(2))))
    return out


def sentence(step: Step) -> str:
    trades = [it for it in step.items if it[2] == "trade"]
    npc = step.npcs[0][3] if step.npcs else ""
    place = step.npcs[0][4] if step.npcs else ""
    if trades:
        parts = []
        for _num, count, _role, name in trades:
            parts.append(name if count == 1 else f"{count} {name}")
        what = ", ".join(parts)
        return f"Trade {what} to {npc}" if npc else f"Trade {what}"
    if step.keys:
        return f"Key item: {step.keys[0][1]}"
    if step.items:
        return f"Have {step.items[0][3]}"
    if npc and place:
        return f"{npc} in {place}"
    if npc:
        return npc
    return "Continue"


def parse_file(path: Path, zones, items, keys, qids, mids, npcs) -> tuple[Record | None, str]:
    try:
        text = path.read_text(encoding="utf-8", errors="replace")
    except OSError as err:
        return None, str(err)
    mask = code_mask(text)
    found = None
    for m in NEW_RE.finditer(text):
        if mask[m.start()]:
            found = m
            break
    if found is None:
        return None, "no Quest:new or Mission:new"
    kind_word, log_name, area_key, qname = found.group(1), found.group(2), found.group(3), found.group(4)
    mission = kind_word == "Mission"
    if mission:
        log = CLIENT_MISSION.get(log_name)
        qid = mids.get((area_key, qname))
        area = MISSION_AREA.get(log if log is not None else -1, pretty(log_name))
        kind = "m"
    else:
        # Quest log numbers match the client's quest areas.
        log = None
        qid = qids.get((area_key, qname))
        area = pretty(area_key)
        kind = "q"
    if not mission:
        # Filled by the caller via the enum passed in qids' log map: stored on the function attribute.
        log = parse_file.quest_logs.get(log_name)  # type: ignore[attr-defined]
        if log is not None:
            area = QUEST_AREA.get(log, area)
    if log is None or qid is None or qid > 65535 or log > 65535:
        return None, f"unresolved {kind_word} {log_name}.{area_key}.{qname}"
    tables = sections_of(text, mask)
    hints = comment_positions(text)
    if not tables:
        rec = Record(kind, log, qid, area, pretty(qname), True)
        return rec, "no sections"
    rec = Record(kind, log, qid, area, pretty(qname), False)
    for table in tables[:MAX_STEPS]:
        body = check_body(table)
        gate, key_need, item_need = gate_of(body, items, keys)
        step = Step()
        step.gate = gate or "x"
        step.npcs = npcs_in(table, zones, npcs, hints)
        for num, count, name in item_need:
            if len(step.items) < MAX_NEEDS:
                step.items.append((num, count, "have", name))
        for num, count, name in trades_in(table, items):
            slot = next((i for i, it in enumerate(step.items) if it[0] == num), None)
            if slot is not None:
                step.items[slot] = (num, count, "trade", name)
            elif len(step.items) < MAX_NEEDS:
                step.items.append((num, count, "trade", name))
        for num, name, _missing in key_need:
            if len(step.keys) < MAX_NEEDS:
                step.keys.append((num, name))
        for num, name in keys_in(table, keys):
            if all(k[0] != num for k in step.keys) and len(step.keys) < MAX_NEEDS:
                step.keys.append((num, name))
        step.generated = clean(sentence(step), MAX_TEXT)
        if step.gate == "x" and not step.npcs and not step.items and not step.keys and not body.strip():
            continue
        rec.steps.append(step)
    if not rec.steps:
        rec.bare = True
        return rec, "no steps"
    return rec, ""


def lua_unescape(text: str) -> str:
    """Lua string escapes, without treating the whole line as Latin-1."""
    raw = text.encode("utf-8")
    out = bytearray()
    i = 0
    simple = {ord("n"): 10, ord("t"): 9, ord("r"): 13, ord("\\"): 0x5C, ord('"'): 0x22, ord("'"): 0x27}
    while i < len(raw):
        if raw[i] != 0x5C or i + 1 >= len(raw):
            out.append(raw[i])
            i += 1
            continue
        nxt = raw[i + 1]
        if nxt in simple:
            out.append(simple[nxt])
            i += 2
        elif nxt == ord("x") and i + 3 < len(raw):
            try:
                out.append(int(raw[i + 2 : i + 4], 16))
            except ValueError:
                out.append(nxt)
                i += 2
                continue
            i += 4
        elif 48 <= nxt <= 57:
            j = i + 1
            while j < len(raw) and j < i + 4 and 48 <= raw[j] <= 57:
                j += 1
            out.append(int(raw[i + 1 : j], 10) & 0xFF)
            i = j
        else:
            out.append(nxt)
            i += 2
    return out.decode("utf-8", errors="replace")


def load_chronicle(root: Path) -> dict[tuple[str, int, int], list[tuple[int, str]]]:
    out: dict[tuple[str, int, int], list[tuple[int, str]]] = {}
    folder = root / "progress" / "next"
    if not folder.is_dir():
        folder = root
    for name, (kind, log) in CHRONICLE_FILES.items():
        path = folder / name
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8", errors="replace")
        current = None
        bucket: dict[int, list[tuple[int, str]]] = {}
        for line in text.splitlines():
            head = QUEST_HEAD_RE.match(line)
            if head:
                current = int(head.group(1))
                bucket.setdefault(current, [])
            if current is None:
                continue
            for m in STEP_TEXT_RE.finditer(line):
                raw = lua_unescape(m.group(2))
                bucket[current].append((int(m.group(1)), clean(raw, MAX_TEXT)))
        for qid, lines in bucket.items():
            lines.sort(key=lambda pair: pair[0])
            kept = [(n, t) for n, t in lines if t and qid <= 65535]
            if kept:
                out[(kind, log, qid)] = kept
    return out


def apply_chronicle(records: list[Record], texts: dict) -> None:
    """`["|N"]` lands on section N (1-based). A line is not pasted onto the next section by order."""
    for rec in records:
        if rec.bare:
            continue
        lines = texts.get((rec.kind, rec.log, rec.qid))
        if not lines:
            continue
        for n, line in lines:
            if n < 1:
                continue
            idx = n - 1
            if idx < len(rec.steps) and not rec.steps[idx].walk:
                rec.steps[idx].walk = line


def emit(records: list[Record]) -> str:
    lines = [
        "# vana-thor quest-data 1",
        "# Built on this machine from a LandSandBoat checkout. Not part of vana-thor. Do not commit or ship it.",
        "V1",
    ]
    for rec in records:
        head = "U" if rec.bare or not rec.steps else "Q"
        lines.append(f"{head}\t{rec.kind}\t{rec.log}\t{rec.qid}\t{clean(rec.area, MAX_NAME)}\t{clean(rec.name, MAX_NAME)}")
        if head == "U":
            continue
        for i, step in enumerate(rec.steps[:MAX_STEPS]):
            lines.append(f"S\t{i}\t{step.gate}")
            for zone, x, z, name, place in step.npcs[:MAX_NPCS]:
                lines.append(f"N\t{zone}\t{x:.3f}\t{z:.3f}\t{name}\t{clean(place, MAX_NAME)}")
            for num, count, role, name in step.items[:MAX_NEEDS]:
                lines.append(f"I\t{num}\t{count}\t{role}\t{clean(name, MAX_NAME)}")
            for num, name in step.keys[:MAX_NEEDS]:
                lines.append(f"K\t{num}\t{clean(name, MAX_NAME)}")
            if step.generated:
                lines.append(f"G\t{step.generated}")
            if step.walk:
                lines.append(f"W\t{step.walk}")
    return "\n".join(lines) + "\n"


def build(root: Path, chronicle: Path | None) -> tuple[str, str]:
    zones = load_enum(root / "scripts" / "enum" / "zone.codegen.lua")
    items = load_enum(root / "scripts" / "enum" / "item.lua")
    keys = load_enum(root / "scripts" / "enum" / "key_item.codegen.lua")
    qids = load_ids(root / "scripts" / "globals" / "quests.lua")
    mids = load_ids(root / "scripts" / "globals" / "missions.lua")
    quest_logs = load_enum(root / "scripts" / "enum" / "quest_log.codegen.lua")
    parse_file.quest_logs = quest_logs  # type: ignore[attr-defined]
    npcs = load_npcs(root / "sql" / "npc_list.sql")
    records: list[Record] = []
    seen: dict[tuple[str, int, int], int] = {}
    parsed = bare = missed = 0
    q_parsed = q_total = m_parsed = m_total = 0
    notes = []
    files = []
    for folder in ("quests", "missions"):
        base = root / "scripts" / folder
        if not base.is_dir():
            raise SystemExit(f"{base} is not a directory")
        files.extend(sorted(p for p in base.rglob("*.lua") if p.is_file()))
    for path in files:
        rec, why = parse_file(path, zones, items, keys, qids, mids, npcs)
        rel = str(path.relative_to(root))
        if rec is None:
            # A file with no constructor is not a quest. One we cannot name still counts.
            if why.startswith("no Quest"):
                missed += 1
            else:
                if "Mission" in why:
                    m_total += 1
                else:
                    q_total += 1
            notes.append(f"unparsed: {rel}: {why}")
            continue
        mission = rec.kind == "m"
        if mission:
            m_total += 1
        else:
            q_total += 1
        key = (rec.kind, rec.log, rec.qid)
        if rec.bare or not rec.steps:
            bare += 1
            notes.append(f"unparsed: {rel}: {why or 'no step data'}")
        else:
            parsed += 1
            if mission:
                m_parsed += 1
            else:
                q_parsed += 1
        if key in seen:
            prev = records[seen[key]]
            if len(rec.steps) > len(prev.steps):
                records[seen[key]] = rec
            continue
        seen[key] = len(records)
        records.append(rec)
    if chronicle is not None:
        apply_chronicle(records, load_chronicle(chronicle))
    records.sort(key=lambda r: (r.kind, r.log, r.qid, r.name))
    total = q_total + m_total
    summary = (
        f"coverage parsed {parsed}/{total} "
        f"(quests {q_parsed}/{q_total}, missions {m_parsed}/{m_total}), "
        f"no steps {bare}, not a framework file {missed}"
    )
    return emit(records), summary + "\n" + "\n".join(notes)


def self_check() -> None:
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        enum = root / "scripts" / "enum"
        enum.mkdir(parents=True)
        (enum / "zone.codegen.lua").write_text("xi.zone =\n{\n    BASTOK_MINES = 234,\n    METALWORKS = 237,\n}\n", encoding="utf-8")
        (enum / "quest_log.codegen.lua").write_text("xi.questLog =\n{\n    BASTOK = 1,\n}\n", encoding="utf-8")
        (enum / "item.lua").write_text("xi.item =\n{\n    ZINC_ORE = 90,\n}\n", encoding="utf-8")
        (enum / "key_item.codegen.lua").write_text("xi.keyItem =\n{\n    ZERUHN_REPORT = 1,\n}\n", encoding="utf-8")
        glob = root / "scripts" / "globals"
        glob.mkdir()
        (glob / "quests.lua").write_text(
            """
xi.quest.area =
{
    [xi.questLog.BASTOK] = 'bastok',
}
xi.quest.id =
{
    [xi.quest.area[xi.questLog.BASTOK]] =
    {
        TRADE_ONE = 1,
        KEY_ONE = 2,
        BROKEN_ONE = 3,
    },
}
""",
            encoding="utf-8",
        )
        (glob / "missions.lua").write_text("xi.mission.id = {}\n", encoding="utf-8")
        (root / "sql").mkdir()
        (root / "sql" / "npc_list.sql").write_text(
            "INSERT INTO `npc_list` VALUES (958474,'Talib','Talib',0,10.500,1.000,-20.250,0,40,40,0,0,0,0,0,0x00,0,NULL,1);\n"
            "INSERT INTO `npc_list` VALUES (970762,'Naji','Naji',0,1.000,2.000,3.500,0,40,40,0,0,0,0,0,0x00,0,NULL,1);\n",
            encoding="utf-8",
        )
        qdir = root / "scripts" / "quests" / "bastok"
        qdir.mkdir(parents=True)
        (root / "scripts" / "missions").mkdir()
        (qdir / "Trade_One.lua").write_text(
            """
local quest = Quest:new(xi.questLog.BASTOK, xi.quest.id.bastok.TRADE_ONE)
quest.sections = {
    {
        check = function(player, status, vars)
            return status == xi.questStatus.QUEST_AVAILABLE
        end,
        [xi.zone.BASTOK_MINES] = {
            ['Talib'] = quest:progressEvent(1),
        },
    },
    {
        check = function(player, status, vars)
            return status == xi.questStatus.QUEST_ACCEPTED
        end,
        [xi.zone.BASTOK_MINES] = {
            ['Talib'] = {
                onTrade = function(player, npc, trade)
                    if npcUtil.tradeHasExactly(trade, { { xi.item.ZINC_ORE, 4 } }) then
                        return quest:progressEvent(2)
                    end
                end,
            },
        },
    },
}
return quest
""",
            encoding="utf-8",
        )
        (qdir / "Key_One.lua").write_text(
            """
local quest = Quest:new(xi.questLog.BASTOK, xi.quest.id.bastok.KEY_ONE)
quest.sections = {
    {
        check = function(player, status, vars)
            return status == xi.questStatus.QUEST_ACCEPTED and
                not player:hasKeyItem(xi.keyItem.ZERUHN_REPORT)
        end,
        [xi.zone.METALWORKS] = {
            ['Naji'] = quest:progressEvent(1),
        },
    },
}
return quest
""",
            encoding="utf-8",
        )
        (qdir / "Broken_One.lua").write_text(
            """
local quest = Quest:new(xi.questLog.BASTOK, xi.quest.id.bastok.BROKEN_ONE)
quest.sections = "nope"
return quest
""",
            encoding="utf-8",
        )
        text, summary = build(root, None)
        assert "Q\tq\t1\t1\tBastok\tTrade One\n" in text
        assert "S\t0\ta\n" in text
        assert "N\t234\t10.500\t-20.250\tTalib\tBastok Mines\n" in text
        assert "I\t90\t4\ttrade\tZinc Ore\n" in text
        assert "Trade 4 Zinc Ore to Talib" in text
        assert "S\t0\tc+n1\n" in text or "S\t0\tc+n1" in text
        assert "K\t1\tZeruhn Report\n" in text
        assert "U\tq\t1\t3\tBastok\tBroken One\n" in text
        assert "parsed 2/3" in summary
        chron = root / "chron" / "progress" / "next"
        chron.mkdir(parents=True)
        (chron / "quest_bastok.lua").write_text(
            'return {\n    [1] = {s = {["|1"] = "Speak to Talib.", ["|2"] = "Trade four zinc ore."}},\n}\n',
            encoding="utf-8",
        )
        text, _summary = build(root, root / "chron")
        assert "W\tSpeak to Talib." in text
        assert "W\tTrade four zinc ore." in text
        hinted = comment_positions("-- Perih Vashai: !pos 117 -3 92 241\n")
        assert hinted[(241, "perihvashai")][:2] == (117.0, 92.0)
        negated, _keys, neg_items = gate_of(
            "return status ~= xi.questStatus.QUEST_COMPLETED and not player:hasItem(xi.item.ZINC_ORE)",
            {"ZINC_ORE": 90},
            {},
        )
        assert negated == "c", negated
        assert neg_items == []
        assert lua_unescape("caf\u00e9") == "caf\u00e9"
        assert lua_unescape("line\\nnext") == "line\nnext"
        assert lua_unescape("em\\226\\128\\147dash") == "em\u2013dash"
        (chron / "quest_bastok.lua").write_text(
            'return {\n    [1] = {s = {["|2"] = "Only the trade."}},\n}\n',
            encoding="utf-8",
        )
        keyed, _summary = build(root, root / "chron")
        trade = keyed[keyed.find("Q\tq\t1\t1\t") :]
        trade = trade[: trade.find("\nQ\t", 1)]
        first_s = trade.find("\nS\t0\t")
        second_s = trade.find("\nS\t1\t")
        walked = trade.find("W\tOnly the trade.")
        assert first_s < second_s < walked, trade
        assert "W\t" not in trade[first_s:second_s]
        assert status_atom("return player:hasCompletedMission(mission.areaId, mission.missionId)") == "d"
        assert status_atom("return currentMission >= mission.missionId") == "d"
        assert status_atom("return currentMission == mission.missionId") == "c"
        qty, _k, _items = gate_of(
            "return not player:hasItemQty(xi.item.ZINC_ORE, 4)",
            {"ZINC_ORE": 90},
            {},
        )
        assert qty == "v", qty
        neg_trade, _k, _items = gate_of(
            "return not npcUtil.tradeHas(trade, { { xi.item.ZINC_ORE, 4 } })",
            {"ZINC_ORE": 90},
            {},
        )
        assert neg_trade == "v", neg_trade
        commented, _k, _items = gate_of(
            "return status == xi.questStatus.QUEST_ACCEPTED -- player:hasKeyItem(xi.keyItem.ZERUHN_REPORT)\n",
            {},
            {"ZERUHN_REPORT": 1},
        )
        assert commented == "c", commented
        chips, _k, _items = gate_of(
            "return npcUtil.tradeMatches(trade, { { xi.item.CARMINE_CHIP, 1 }, { xi.item.CYAN_CHIP, 1 }, { xi.item.GRAY_CHIP, 1 } })",
            {"CARMINE_CHIP": 10, "CYAN_CHIP": 11, "GRAY_CHIP": 12},
            {},
        )
        assert chips == "i10:1+i11:1+i12:1", chips
        either, _k, _items = gate_of(
            "return player:hasKeyItem(xi.keyItem.ZERUHN_REPORT) or player:hasKeyItem(xi.keyItem.OTHER)",
            {},
            {"ZERUHN_REPORT": 1, "OTHER": 2},
        )
        assert either == "k1+k2+v", either
        looped = """
        {
            check = function(player, status, vars)
                for i = 1, 3 do
                    if player:getCharVar('X') == i then
                        return status == xi.questStatus.QUEST_ACCEPTED
                    end
                end
            end,
            [xi.zone.BASTOK_MINES] = {
                ['Talib'] = {
                    onTrigger = function(player, npc)
                        if player:hasKeyItem(xi.keyItem.ZERUHN_REPORT) then
                            return 1
                        end
                    end,
                },
            },
        }
        """
        body = check_body(looped)
        assert "ZERUHN" not in body, body
        loop_gate, _k, _items = gate_of(body, {}, {"ZERUHN_REPORT": 1})
        assert loop_gate == "c+v", loop_gate
        helper = """
        {
            check = helperFn,
            [xi.zone.METALWORKS] = {
                ['Naji'] = {
                    onTrigger = function(player, npc)
                        return player:hasKeyItem(xi.keyItem.ZERUHN_REPORT)
                    end,
                },
            },
        }
        """
        assert check_body(helper) == ""
        zoned = """
        {
            check = function(player, status, vars)
                return status == xi.questStatus.QUEST_AVAILABLE
            end,
            [xi.zone.BASTOK_MINES] = somewhere,
            [xi.zone.METALWORKS] = {
                ['Naji'] = quest:progressEvent(1),
                onTrigger = function(player, npc)
                    local prog = vars['Prog']
                end,
            },
        }
        """
        named = npcs_in(zoned, {"BASTOK_MINES": 234, "METALWORKS": 237}, {}, {})
        assert [n[3] for n in named] == ["Naji"], named
        assert named[0][0] == 237
        (root / "sql" / "quote.sql").write_text(
            "INSERT INTO `npc_list` VALUES (1,'Yve\\'noile','Yve\\'noile',0,1.0,2.0,3.0,0,0,0,0,0,0,0,0,0,0,NULL,1);\n",
            encoding="utf-8",
        )
        quoted = load_npcs(root / "sql" / "quote.sql")
        assert quoted[(0, "yvenoile")][2] == "Yve'noile", quoted
        long_c = "--[==[\n{\n]==]\nx"
        assert code_mask(long_c)[long_c.index("{")] == 0
        assert code_mask(long_c)[long_c.index("x")] == 1
        escaped = '"\\{"'
        assert code_mask(escaped)[escaped.index("{")] == 0
        (root / "nation.lua").write_text(
            "xi.mission.id =\n{\n    ['nation']\n    {\n        NONE = 65535,\n    },\n}\n",
            encoding="utf-8",
        )
        assert load_ids(root / "nation.lua").get(("nation", "NONE")) == 65535
        print("gen_questdata: ok")
        print(summary.splitlines()[0])


def main() -> None:
    parser = argparse.ArgumentParser(description="Build quest-data.txt from a LandSandBoat checkout.")
    parser.add_argument("checkout", nargs="?", help="LandSandBoat checkout")
    parser.add_argument("--out", help="write the data file here instead of stdout")
    parser.add_argument("--chronicle", help="optional jintawk/ffxi-chronicle checkout (text stays local)")
    parser.add_argument("--check", action="store_true", help="run the three fixture quests and exit")
    args = parser.parse_args()
    if args.check:
        self_check()
        return
    if not args.checkout:
        parser.error("a LandSandBoat checkout path is required")
    text, summary = build(Path(args.checkout), Path(args.chronicle) if args.chronicle else None)
    print(summary, file=sys.stderr)
    if args.out:
        path = Path(args.out)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        print(summary.splitlines()[0])
    else:
        sys.stdout.write(text)


if __name__ == "__main__":
    main()
