#!/usr/bin/env python3
"""Collects the licence texts of all crates linked into lr2lc and lr2lc-gui.

Usage: scripts/third-party-licenses.py <target triple>... > THIRD-PARTY-LICENSES.txt
"""

import json
import pathlib
import subprocess
import sys

ROOTS = {"lr2lc", "lr2lc-gui"}
NAMES = ("licen", "copying", "notice", "unlicense", "copyright")


def linked(target):
    """Yields every third-party package reachable over normal dependencies."""
    command = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target]
    data = json.loads(subprocess.run(command, check=True, stdout=subprocess.PIPE).stdout)
    packages = {p["id"]: p for p in data["packages"]}
    nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
    todo = [i for i, p in packages.items() if p["name"] in ROOTS and p["source"] is None]
    seen = set()
    while todo:
        current = todo.pop()
        if current in seen:
            continue
        seen.add(current)
        for dep in nodes[current]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                todo.append(dep["pkg"])
    for current in seen:
        if packages[current]["source"] is not None:
            yield packages[current]


def main():
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    found = {(p["name"], p["version"]): p for target in sys.argv[1:] for p in linked(target)}
    if not found:
        sys.exit("usage: third-party-licenses.py <target triple>...")
    print("Third-party software in the lr2lc programs\n")
    texts = {}
    for (name, version), package in sorted(found.items()):
        folder = pathlib.Path(package["manifest_path"]).parent
        print("=" * 78)
        print(f"{name} {version} - {package['license'] or 'see licence text'}")
        print(package["repository"] or f"https://crates.io/crates/{name}")
        files = sorted(f for f in folder.rglob("*") if f.is_file() and f.name.lower().startswith(NAMES))
        if not files:
            print(f"warning: {name} {version} ships no licence file", file=sys.stderr)
        for file in files:
            text = file.read_text(encoding="utf-8", errors="replace").strip()
            number = texts.setdefault(text, len(texts) + 1)
            print(f"  {file.relative_to(folder).as_posix()}: text {number}")
    for text, number in texts.items():
        print("=" * 78)
        print(f"Text {number}\n\n{text}\n")


if __name__ == "__main__":
    main()
