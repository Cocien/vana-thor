#!/usr/bin/env python3
"""Turn an NM catalog (nm_catalog.lua) into crates/vana-client/src/client/nmcat_data.rs.

The catalog lists notable monsters from a LandSandBoat server's mob data (data/zones/*/mobs.yaml):
zone id, name and server entity id, one Lua table row per line, for example

    { zone_id = 100, zone_name = "West_Ronfaure", name = "Jaggedy-Eared Jack", id = 17187111 },

Only `zone_id`, `name` and `id` are read. Rows named "Macro Test" (LandSandBoat test mobs) are left out. The companion matches mobs by entity id, so regenerate it
from the same server data your server runs after its zone data changes. The tool that writes the
catalog is not part of this repository; any script that emits rows in the form above works.

    python3 tools/gen_nmcat.py path/to/nm_catalog.lua
    NM_CATALOG=path/to/nm_catalog.lua python3 tools/gen_nmcat.py
    python3 tools/gen_nmcat.py --check      # self-test of the string handling

The source is required: there is no default path.
"""

import argparse
import os
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "crates" / "vana-client" / "src" / "client" / "nmcat_data.rs"
# Test mobs in LandSandBoat's data, not notable monsters players meet.
SKIP_NAMES = {"Macro Test"}
# `, name =` so `zone_name` is not the mob's name. One row per line.
ROW = re.compile(r'zone_id\s*=\s*(\d+).*?,\s*name\s*=\s*"((?:\\.|[^"])*)".*?,\s*id\s*=\s*(\d+)')


def source_label(src: pathlib.Path) -> str:
    """A name that does not embed a home directory. Relative to this repo when the file is inside it."""
    try:
        return src.resolve().relative_to(ROOT).as_posix()
    except ValueError:
        return src.name


def lua_unescape(s: str) -> str:
    """Lua short-string escapes. \\xNN and \\ddd are raw bytes; the result is then UTF-8.

    chr() on those bytes is mojibake (\\xC3\\xA9 would become U+00C3 U+00A9, not é).
    """
    raw = bytearray()
    i = 0
    n = len(s)
    while i < n:
        if s[i] != "\\" or i + 1 >= n:
            raw.extend(s[i].encode("utf-8"))
            i += 1
            continue
        c = s[i + 1]
        simple = {
            "n": b"\n",
            "r": b"\r",
            "t": b"\t",
            "\\": b"\\",
            '"': b'"',
            "'": b"'",
            "a": b"\a",
            "b": b"\b",
            "f": b"\f",
            "v": b"\v",
        }
        if c in simple:
            raw.extend(simple[c])
            i += 2
        elif c == "x" and i + 3 < n:
            try:
                raw.append(int(s[i + 2 : i + 4], 16) & 0xFF)
                i += 4
            except ValueError:
                raw.extend(c.encode("utf-8"))
                i += 2
        elif c == "u" and i + 2 < n and s[i + 2] == "{":
            end = s.find("}", i + 3)
            if end != -1:
                try:
                    raw.extend(chr(int(s[i + 3 : end], 16)).encode("utf-8"))
                    i = end + 1
                    continue
                except ValueError:
                    pass
            raw.extend(c.encode("utf-8"))
            i += 2
        elif c.isdigit():
            j = i + 1
            while j < n and j < i + 4 and s[j].isdigit():
                j += 1
            value = int(s[i + 1 : j])
            # Lua rejects a decimal escape above 255. Keep those characters as written.
            if value <= 255:
                raw.append(value)
            else:
                raw.extend(s[i:j].encode("utf-8"))
            i = j
        elif c == "z":
            i += 2
            while i < n and s[i] in " \t\r\n":
                i += 1
        elif c in "\r\n":
            i += 2
            if c == "\r" and i < n and s[i] == "\n":
                i += 1
        else:
            raw.extend(c.encode("utf-8"))
            i += 2
    return raw.decode("utf-8", errors="replace")


def rust_string(s: str) -> str:
    out = ['"']
    for ch in s:
        if ch == "\\":
            out.append("\\\\")
        elif ch == '"':
            out.append('\\"')
        elif ch == "\n":
            out.append("\\n")
        elif ord(ch) < 32:
            out.append("\\u{%x}" % ord(ch))
        else:
            out.append(ch)
    out.append('"')
    return "".join(out)


def _check() -> None:
    assert lua_unescape(r"a\"b") == 'a"b'
    assert lua_unescape(r"a\nb") == "a\nb"
    assert lua_unescape(r"a\\b") == "a\\b"
    assert rust_string(lua_unescape(r"a\"b")) == '"a\\"b"'
    assert lua_unescape(r"\xC3\xA9") == "é"
    assert lua_unescape(r"\195\169") == "é"
    assert source_label(pathlib.Path("/tmp/nm_catalog.lua")) == "nm_catalog.lua"
    print("ok")


def parse_args() -> argparse.Namespace:
    ap = argparse.ArgumentParser(
        description="Write nmcat_data.rs from an NM catalog (nm_catalog.lua) built from LandSandBoat mob data.",
    )
    ap.add_argument(
        "source",
        nargs="?",
        default=os.environ.get("NM_CATALOG"),
        help="path to nm_catalog.lua (or set NM_CATALOG); required, there is no default",
    )
    ap.add_argument("--check", action="store_true", help="run the self-test and exit")
    args = ap.parse_args()
    if not args.check and not args.source:
        ap.error("give the path to nm_catalog.lua, or set NM_CATALOG")
    return args


def main() -> None:
    args = parse_args()
    if args.check:
        _check()
        return
    src = pathlib.Path(args.source).expanduser()
    if not src.is_file():
        raise SystemExit(f"gen_nmcat.py: {src} is not a file")
    text = src.read_text(encoding="utf-8", errors="replace")
    rows = []
    seen = set()
    for line in text.splitlines():
        found = ROW.search(line)
        if not found:
            continue
        zone, name, eid = found.groups()
        eid_i = int(eid)
        name = lua_unescape(name)
        if eid_i in seen or name in SKIP_NAMES:
            continue
        seen.add(eid_i)
        rows.append((eid_i, int(zone), name))
    rows.sort()
    lines = [
        "// Generated by tools/gen_nmcat.py. Do not edit.",
        f"// Source: {source_label(src)}",
        "#[derive(Clone, Copy)]",
        "pub struct Nm {",
        "    pub id: u32,",
        "    pub zone: u16,",
        "    pub name: &'static str,",
        "}",
        "",
        "pub static NMS: &[Nm] = &[",
    ]
    for eid, zone, name in rows:
        lines.append(f"    Nm {{ id: {eid}, zone: {zone}, name: {rust_string(name)} }},")
    lines.append("];")
    lines.append("")
    OUT.write_text("\n".join(lines), encoding="utf-8")
    print(f"wrote {len(rows)} notables to {OUT}")


if __name__ == "__main__":
    main()
