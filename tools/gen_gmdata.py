#!/usr/bin/env python3
"""Write a compact gm-data.txt from a LandSandBoat checkout.

The GM tab's zone and monster pickers load this file at run time. It is server data, so it is not
committed. The approach follows Cocien/vana-gmtools tools/gen_nms.py (zone enum, each zone's
mobs.yaml templates and spawns, a notorious type): zone ids, display names, level ranges and every
spawn id, grouped by name. This script is original.

    python3 tools/gen_gmdata.py /path/to/land-sandboat
    python3 tools/gen_gmdata.py /path/to/land-sandboat --out gm-data.txt
    python3 tools/gen_gmdata.py --check

Needs PyYAML. Copy the file to the client's data folder as gm-data.txt (on Android, Download/gm-data.txt
is also read). See the README.
"""

from __future__ import annotations

import argparse
import sys
import tempfile
from pathlib import Path

try:
    import yaml
except ImportError:
    yaml = None


def pretty(name: str) -> str:
    text = name.replace("_", " ").strip()
    parts = []
    for word in text.split(" "):
        if not word:
            continue
        parts.append(word[:1].upper() + word[1:] if word[:1].isalpha() else word)
    return " ".join(parts)


def clean(name: str) -> str:
    return " ".join(name.replace("\t", " ").replace("\r", " ").replace("\n", " ").split())


def type_list(value) -> list[str]:
    if isinstance(value, str):
        text = value.strip()
        return [text] if text else []
    if isinstance(value, list):
        return [item.strip() for item in value if isinstance(item, str) and item.strip()]
    return []


def as_int(value) -> int | None:
    if isinstance(value, bool) or value is None:
        return None
    if isinstance(value, int):
        return value if value >= 0 else None
    if isinstance(value, str) and value.strip().isdigit():
        return int(value.strip())
    return None


# Present, but not a usable range (negative, blank, not a number). Not the same as a missing level.
INVALID_LEVEL = object()


def levels(value) -> tuple[int, int] | None | object:
    """A spawn's level range. None means the spawn did not give one (unknown, not 0)."""
    if value is None:
        return None
    if isinstance(value, list):
        if not value:
            return None
        nums = []
        for item in value:
            n = as_int(item)
            if n is None:
                return INVALID_LEVEL
            nums.append(n)
        lo, hi = (nums[0], nums[0]) if len(nums) == 1 else (nums[0], nums[1])
        if lo > hi:
            lo, hi = hi, lo
        return lo, hi
    one = as_int(value)
    if one is None:
        return INVALID_LEVEL
    return one, one


def merge_levels(cur: tuple[int, int] | None, new: tuple[int, int] | None) -> tuple[int, int] | None:
    if new is None:
        return cur
    if cur is None:
        return new
    lo, hi = min(cur[0], new[0]), max(cur[1], new[1])
    if lo > hi:
        lo, hi = hi, lo
    return lo, hi


def zone_ok(zone_id: int, name: str) -> bool:
    return 0 <= zone_id <= 65535 and bool(clean(name))


def level_ok(span: tuple[int, int] | None | object) -> bool:
    if span is None:
        return True
    if span is INVALID_LEVEL or not isinstance(span, tuple):
        return False
    lo, hi = span
    return 0 <= lo <= hi <= 65535


def mob_ok(mob_id: int) -> bool:
    return 1 <= mob_id <= 0xFFFFFFFF


def load_yaml(path: Path):
    if yaml is None:
        raise SystemExit("PyYAML is not installed")
    return yaml.safe_load(path.read_text(encoding="utf-8"))


def zone_enum(data: Path) -> dict[str, int]:
    path = data / "enums" / "zone.yaml"
    doc = load_yaml(path)
    values = doc.get("values") if isinstance(doc, dict) else None
    if not isinstance(values, dict):
        raise SystemExit(f"{path}: no values table")
    out = {}
    for key, raw in values.items():
        zone_id = as_int(raw)
        if isinstance(key, str) and zone_id is not None:
            out[key] = zone_id
    return out


def zone_identity(folder: str, doc, enum_ids: dict[str, int]) -> tuple[int, str] | None:
    zone_id = None
    name = folder
    if isinstance(doc, dict):
        stated = as_int(doc.get("id"))
        if stated is not None:
            zone_id = stated
        stated_name = doc.get("name")
        if isinstance(stated_name, str) and stated_name.strip():
            name = stated_name.strip()
    if zone_id is None:
        zone_id = enum_ids.get(folder)
    if zone_id is None:
        return None
    return zone_id, pretty(name)


def template_name(key: str, body: dict) -> str:
    shown = body.get("display_name")
    if isinstance(shown, str) and shown.strip():
        return pretty(shown)
    return pretty(key)


def build(data: Path) -> str:
    enum_ids = zone_enum(data)
    zones_dir = data / "zones"
    if not zones_dir.is_dir():
        raise SystemExit(f"{zones_dir} is not a directory")
    # Every enum zone, then a folder whose zone.yaml states its own id or name.
    by_id: dict[int, str] = {zone_id: pretty(key) for key, zone_id in enum_ids.items()}
    # (zone, name) -> nm, lo, hi, ids
    groups: dict[tuple[int, str], list] = {}
    for folder in sorted(p for p in zones_dir.iterdir() if p.is_dir()):
        zone_path = folder / "zone.yaml"
        doc = load_yaml(zone_path) if zone_path.is_file() else {}
        ident = zone_identity(folder.name, doc, enum_ids)
        if ident is None:
            print(f"{folder.name}: no zone id", file=sys.stderr)
            continue
        zone_id, zone_name = ident
        zone_name = clean(zone_name)
        if not zone_ok(zone_id, zone_name):
            print(f"{folder.name}: zone {zone_id} {zone_name!r} is out of range", file=sys.stderr)
            continue
        by_id[zone_id] = zone_name
        mobs_path = folder / "mobs.yaml"
        if not mobs_path.is_file():
            continue
        mobs = load_yaml(mobs_path)
        if not isinstance(mobs, dict):
            continue
        templates = mobs.get("templates") if isinstance(mobs.get("templates"), dict) else {}
        named = {}
        species = {}
        notorious = set()
        for key, body in templates.items():
            if not isinstance(key, str) or not isinstance(body, dict):
                continue
            name = clean(template_name(key, body))
            if not name or name == "Macro Test":
                continue
            named[key] = name
            raw = body.get("species")
            species[key] = pretty(clean(raw)) if isinstance(raw, str) and raw.strip() else ""
            if "notorious" in type_list(body.get("type")):
                notorious.add(key)
        spawns = mobs.get("spawns") if isinstance(mobs.get("spawns"), dict) else {}
        for key, body in spawns.items():
            if not isinstance(body, dict):
                continue
            template = body.get("template")
            if not isinstance(template, str) or template not in named:
                continue
            mob_id = as_int(key)
            if mob_id is None or not mob_ok(mob_id):
                continue
            name = named[template]
            if not name:
                continue
            span = levels(body.get("level"))
            if not level_ok(span):
                print(f"{folder.name}: spawn {mob_id} level is out of range", file=sys.stderr)
                continue
            slot = groups.setdefault((zone_id, name), [False, None, [], ""])
            slot[0] = slot[0] or template in notorious
            slot[1] = merge_levels(slot[1], span)
            slot[2].append(mob_id)
            fam = species.get(template, "")
            if fam and not slot[3]:
                slot[3] = fam
    lines = ["# vana-thor gm-data 1", "V1"]
    for zone_id, name in sorted(by_id.items(), key=lambda z: (z[1].lower(), z[0])):
        if zone_ok(zone_id, name):
            lines.append(f"Z\t{zone_id}\t{clean(name)}")
    for (zone_id, name), (nm, span, ids, family) in sorted(
        groups.items(), key=lambda item: (item[0][0], item[0][1].lower())
    ):
        if not zone_ok(zone_id, name) or not level_ok(span) or not ids:
            continue
        uniq = sorted(set(i for i in ids if mob_ok(i)))
        if not uniq:
            continue
        if span is None:
            lo, hi = "?", "?"
        else:
            lo, hi = span
        flag = 1 if nm else 0
        extra = f"\t{family}" if family else ""
        lines.append(f"M\t{zone_id}\t{flag}\t{lo}\t{hi}\t{','.join(str(i) for i in uniq)}\t{name}{extra}")
    return "\n".join(lines) + "\n"


def self_check() -> None:
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        data = root / "data"
        (data / "enums").mkdir(parents=True)
        (data / "enums" / "zone.yaml").write_text(
            "values:\n  west_ronfaure: 100\n  east_ronfaure: 101\n  nowhere: 70000\n  negative: -1\n",
            encoding="utf-8",
        )
        west = data / "zones" / "west_ronfaure"
        west.mkdir(parents=True)
        (west / "zone.yaml").write_text("type: [outdoors]\n", encoding="utf-8")
        (west / "mobs.yaml").write_text(
            """
templates:
  Jaggedy-Eared_Jack:
    type: [notorious]
  Wild_Rabbit:
    type: normal
    species: rabbit
  Shade:
    type: normal
  Macro_Test:
    type: normal
spawns:
  9:
    template: Jaggedy-Eared_Jack
    level: [3, 5]
  2:
    template: Wild_Rabbit
    level: 2
  1:
    template: Wild_Rabbit
    level: [1, 4]
  8:
    template: Wild_Rabbit
  7:
    template: Shade
  99:
    template: Wild_Rabbit
    level: [-3, 9]
  3:
    template: Macro_Test
    level: 1
""",
            encoding="utf-8",
        )
        text = build(data)
    assert pretty(clean("rabbit\n")) == "Rabbit"
    assert "\n" not in pretty(clean("cave\nhare"))
    assert text.startswith("# vana-thor gm-data 1\nV1\n")
    assert "Z\t101\tEast Ronfaure\n" in text
    assert "Z\t100\tWest Ronfaure\n" in text
    assert "M\t100\t1\t3\t5\t9\tJaggedy-Eared Jack\n" in text
    # The spawn with no level does not drag the range to 0. The negative level is left out.
    assert "M\t100\t0\t1\t4\t1,2,8\tWild Rabbit\tRabbit\n" in text
    assert "M\t100\t0\t?\t?\t7\tShade\n" in text
    assert "\t0\t4\t" not in text
    assert "\t0\t0\t" not in text
    assert "99" not in text
    assert "70000" not in text
    assert "Nowhere" not in text
    assert "Macro" not in text
    print("gen_gmdata: ok")


def main() -> None:
    parser = argparse.ArgumentParser(description="Build gm-data.txt from a LandSandBoat checkout.")
    parser.add_argument("checkout", nargs="?", help="LandSandBoat checkout (the directory that contains data/)")
    parser.add_argument("--out", help="write here instead of stdout")
    parser.add_argument("--check", action="store_true", help="run the built-in fixture and exit")
    args = parser.parse_args()
    if args.check:
        self_check()
        return
    if not args.checkout:
        parser.error("a LandSandBoat checkout path is required")
    root = Path(args.checkout)
    data = root / "data" if (root / "data" / "zones").is_dir() else root
    text = build(data)
    if args.out:
        path = Path(args.out)
        path.write_text(text, encoding="utf-8")
        print(f"wrote {path} ({text.count(chr(10))} lines)", file=sys.stderr)
    else:
        sys.stdout.write(text)


if __name__ == "__main__":
    main()
