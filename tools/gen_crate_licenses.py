#!/usr/bin/env python3
"""Write the licence list and full licence texts of the Rust crates in the Android build.

    python3 tools/gen_crate_licenses.py

Runs `cargo metadata --offline --locked --filter-platform aarch64-linux-android` (the dependencies must be fetched:
`cargo fetch --target aarch64-linux-android`), keeps the normal and build dependencies reachable from vana-client
(dev-dependencies left out), and writes:

  - docs/THIRD_PARTY_CRATES.md: one row per crate, with its version, declared licence and source
  - licenses/RUST-CRATES.txt: every crate's own licence files (LICENSE*, COPYING*, NOTICE*, ...) from its source
    package, each distinct text once. A crate whose package has no licence file gets the standard text of the
    licence it declares (Apache-2.0 where the crate offers it, else MIT naming the crate's authors).

The Android build copies licenses/RUST-CRATES.txt into the APK under assets/licenses/.
"""

import hashlib
import json
import os
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
DOC = ROOT / "docs" / "THIRD_PARTY_CRATES.md"
TEXTS = ROOT / "licenses" / "RUST-CRATES.txt"
APACHE = ROOT / "licenses" / "Apache-2.0.txt"
LICENSE_FILE = re.compile(r"^(licen[cs]e|copying|notice|unlicense|copyright)", re.I)
# Licence texts that sit below a crate's root rather than beside its Cargo.toml.
EXTRA = {
    "epaint_default_fonts": ["fonts/OFL.txt", "fonts/UFL.txt", "fonts/Hack-Regular.txt",
                             "fonts/emoji-icon-font-mit-license.txt"],
    "unrar_sys": ["vendor/unrar/license.txt"],
}
ZLIB = """zlib License

Copyright (c) {holders}

This software is provided 'as-is', without any express or implied warranty. In no event will the authors be held
liable for any damages arising from the use of this software.

Permission is granted to anyone to use this software for any purpose, including commercial applications, and to alter
it and redistribute it freely, subject to the following restrictions:

1. The origin of this software must not be misrepresented; you must not claim that you wrote the original software. If
   you use this software in a product, an acknowledgment in the product documentation would be appreciated but is not
   required.
2. Altered source versions must be plainly marked as such, and must not be misrepresented as being the original
   software.
3. This notice may not be removed or altered from any source distribution.
"""

MIT = """MIT License

Copyright (c) {holders}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"""


def metadata() -> dict:
    out = subprocess.run(
        ["cargo", "metadata", "--offline", "--locked", "--format-version", "1",
         "--filter-platform", "aarch64-linux-android"],
        cwd=ROOT, check=True, capture_output=True, text=True,
    ).stdout
    return json.loads(out)


def shipped(meta: dict) -> list:
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = next(i for i in meta["workspace_members"] if packages[i]["name"] == "vana-client")
    seen, stack = set(), [root]
    while stack:
        i = stack.pop()
        if i in seen:
            continue
        seen.add(i)
        for dep in nodes[i]["deps"]:
            if any(k["kind"] in (None, "build") for k in dep["dep_kinds"]):
                stack.append(dep["pkg"])
    seen.discard(root)
    return sorted((packages[i] for i in seen), key=lambda p: (p["name"], p["version"]))


def source_kind(p: dict) -> str:
    src = p.get("source")
    if src is None:
        return "path"
    return "git" if src.startswith("git") else "crates.io"


def licence_files(p: dict) -> list:
    d = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in d.iterdir() if f.is_file() and LICENSE_FILE.match(f.name))
    if p.get("license_file"):
        files.append(d / p["license_file"])
    for rel in EXTRA.get(p["name"], []):
        if (d / rel).is_file():
            files.append(d / rel)
    seen, out = set(), []
    for f in files:
        if f.resolve() not in seen:
            seen.add(f.resolve())
            out.append(f)
    return out


def standard_text(p: dict) -> tuple:
    lic = p.get("license") or ""
    if "Apache-2.0" in lic:
        return "Apache-2.0 (standard text)", APACHE.read_text()
    if "MIT" in lic:
        holders = ", ".join(a.split(" <")[0] for a in p.get("authors") or []) or f"the {p['name']} authors"
        return "MIT (standard text)", MIT.format(holders=holders)
    if lic == "Zlib":
        holders = ", ".join(a.split(" <")[0] for a in p.get("authors") or []) or f"the {p['name']} authors"
        return "Zlib (standard text)", ZLIB.format(holders=holders)
    raise SystemExit(f"gen_crate_licenses.py: {p['name']} has no licence file and no known licence ({lic})")


def main() -> None:
    crates = shipped(metadata())
    texts = {}  # sha -> (label, text)
    order = []
    entries = []
    for p in crates:
        refs = []
        files = licence_files(p)
        items = [(f.name, f.read_text(errors="replace")) for f in files]
        note = ""
        extra = set(pathlib.PurePath(r).name for r in EXTRA.get(p["name"], []))
        if all(f.name in extra for f in files):
            # No licence file for the crate's own code (only for what it bundles): its declared licence's text.
            items.insert(0, standard_text(p))
            note = " (the package has no licence file of its own; standard text of its declared licence)"
        for name, text in items:
            sha = hashlib.sha256(text.strip().encode()).hexdigest()[:12]
            if sha not in texts:
                texts[sha] = text
                order.append(sha)
            refs.append(f"{name} [text {sha}]")
        entries.append((p, refs, note))

    lines = [
        "Licence texts of the Rust crates compiled into vana-thor's native library (Android, aarch64).",
        "Generated by tools/gen_crate_licenses.py. Each crate lists its licence files; each distinct text",
        "appears once, after the list, under its [text id]. Where a crate offers a choice of licences",
        "(MIT OR Apache-2.0), vana-thor uses it under any one of them.",
        "",
        "=" * 78,
        "CRATES",
        "=" * 78,
    ]
    for p, refs, note in entries:
        lines.append(f"{p['name']} {p['version']}: {p.get('license') or 'see licence file'}{note}")
        for r in refs:
            lines.append(f"    {r}")
    lines += ["", "=" * 78, "TEXTS", "=" * 78]
    for sha in order:
        lines += ["", "-" * 78, f"[text {sha}]", "-" * 78, texts[sha].rstrip()]
    TEXTS.parent.mkdir(exist_ok=True)
    TEXTS.write_text("\n".join(lines) + "\n")

    doc = [
        "# Rust crates in the Android build",
        "",
        "The Rust crates compiled into the vana-thor APK (`libvana_client.so`), with the licence each crate declares",
        "in its `Cargo.toml`. Where a crate offers a choice (`MIT OR Apache-2.0`), vana-thor uses it under any one of",
        "them. The full licence texts are in [licenses/RUST-CRATES.txt](../licenses/RUST-CRATES.txt), which the APK",
        "carries under `assets/licenses/`.",
        "",
        "Both files are generated offline from `Cargo.lock` by `python3 tools/gen_crate_licenses.py` (after",
        "`cargo fetch --target aarch64-linux-android`), which keeps the normal and build dependencies reachable from",
        "`vana-client` (dev-dependencies left out). Run it again after a dependency change.",
        "",
        "Four crates are patched copies: `winit` and `unrar_sys` are vendored under `patches/`, and `gpu-allocator`",
        "and `cpal` come from forks pinned in the workspace `Cargo.toml`. `unrar_sys` builds RARLAB's UnRAR source,",
        "which is under the UnRAR licence (`patches/unrar_sys/vendor/unrar/license.txt`): it may be used to extract",
        "RAR archives but not to re-create the RAR compression algorithm.",
        "",
        "`epaint_default_fonts` embeds egui's fallback fonts: Ubuntu Light (Ubuntu Font Licence 1.0), Noto Emoji (SIL",
        "OFL 1.1), Hack (MIT plus the Bitstream Vera licence) and a subset of emoji-icon-font (MIT).",
        "",
        f"{len(crates)} crates.",
        "",
        "| Crate | Version | Licence | Source |",
        "|---|---|---|---|",
    ]
    for p, _, _ in entries:
        name = f"[{p['name']}]({p['repository']})" if p.get("repository") else p["name"]
        lic = (p.get("license") or "see licence file").replace("|", "/")
        doc.append(f"| {name} | {p['version']} | {lic} | {source_kind(p)} |")
    DOC.write_text("\n".join(doc) + "\n")
    print(f"wrote {DOC} and {TEXTS} ({len(crates)} crates, {len(order)} distinct texts)", file=sys.stderr)


if __name__ == "__main__":
    main()
