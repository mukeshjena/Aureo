"""Writes the licences of every Rust package in the Android app into one text file.

    python scripts/licenses.py release/THIRD_PARTY_LICENSES.txt

The texts come from the packages themselves, as Cargo has downloaded them. A text that several
packages share is written once.
"""

import json
import subprocess
import sys
from pathlib import Path

TARGET = "aarch64-linux-android"
NAMES = ("licen", "copying", "notice", "unlicense", "copyright")
ROOT = Path(__file__).resolve().parent.parent


def packages():
    """The packages that are compiled into the app, without tools that only run while building."""
    text = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET,
         "--no-default-features", "--features", "mobile"],
        cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout
    data = json.loads(text)
    nodes = {node["id"]: node for node in data["resolve"]["nodes"]}
    seen, todo = set(), [data["resolve"]["root"]]
    while todo:
        name = todo.pop()
        if name in seen:
            continue
        seen.add(name)
        for dep in nodes[name]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                todo.append(dep["pkg"])
    seen.discard(data["resolve"]["root"])
    found = [package for package in data["packages"] if package["id"] in seen]
    return sorted(found, key=lambda package: (package["name"], package["version"]))


def texts(package):
    folder = Path(package["manifest_path"]).parent
    for path in sorted(folder.iterdir()):
        if path.is_file() and path.name.lower().startswith(NAMES):
            yield "\n".join(line.rstrip() for line in path.read_text("utf-8", "replace").strip().splitlines())


def main():
    out = Path(sys.argv[1])
    found = packages()
    shared, missing = {}, []
    for package in found:
        label = f"{package['name']} {package['version']}"
        own = list(texts(package))
        if not own:
            missing.append(label)
        for text in own:
            shared.setdefault(text, []).append(label)

    lines = ["Rust packages in Aureo", "=" * 22, "",
             "Everything else in the app is listed in THIRD_PARTY_NOTICES.md.", ""]
    for package in found:
        licence = package["license"] or "see its licence file"
        lines.append(f"{package['name']} {package['version']}  {licence}  {package['repository'] or ''}".rstrip())
    if missing:
        lines += ["", "These packages come without a licence file; the licence named above applies:",
                  ", ".join(missing)]
    for text, users in sorted(shared.items(), key=lambda item: -len(item[1])):
        lines += ["", "-" * 80, ", ".join(users), "-" * 80, "", text]
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(lines) + "\n", "utf-8", newline="\n")
    print(f"{len(found)} packages, {len(shared)} texts, {len(missing)} without a file: {out}")


if __name__ == "__main__":
    main()
