#!/usr/bin/env python3
"""Print the licences of every Rust crate that goes into the Mac app, from their own files.

    tools/macos/licenses.py > THIRD-PARTY-LICENSES.txt

Fails if a crate has neither a licence file nor a named licence.
"""
import json
import pathlib
import subprocess
import sys

meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "aarch64-apple-darwin"],
    check=True, capture_output=True, text=True).stdout)
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}

# What is linked in: normal dependencies only, not tests or build scripts.
wanted, todo = set(), [meta["resolve"]["root"]]
while todo:
    for d in nodes[todo.pop()]["deps"]:
        if d["pkg"] not in wanted and any(k["kind"] is None for k in d["dep_kinds"]):
            wanted.add(d["pkg"])
            todo.append(d["pkg"])

print("CoreTrigger contains the following open-source packages.\n")
bad = []
for p in sorted((packages[i] for i in wanted), key=lambda p: p["name"]):
    here = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in here.iterdir()
                   if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")))
    if not files and not p["license"]:
        bad.append(p["name"])
    print("=" * 78)
    print(f"{p['name']} {p['version']}  ({p['license'] or 'see below'})")
    if p["authors"]:
        print("By " + ", ".join(a.split(" <")[0] for a in p["authors"]))
    if p["repository"]:
        print(p["repository"])
    for f in files:
        print(f"\n--- {f.name}\n")
        print(f.read_text(errors="replace").strip())
    print()
if bad:
    sys.exit("no licence found for: " + ", ".join(bad))
