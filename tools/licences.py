#!/usr/bin/env python3
"""Writes the licences of all foreign code in klang's programs, for the package.

    python3 -I tools/licences.py out/THIRD-PARTY.txt

Reads `cargo metadata` for what klang-ui and klangd link (no build or test tools), then each
crate's own licence files. Equal texts are written once, with all crates they belong to.
What is no crate stands in `packaging/notices/`. Ends with 1 if a crate has no text and no
entry in `packaging/notices/crates.yaml` says where its text is.
"""

import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NOTICES = ROOT / "packaging" / "notices"
PROGRAMS = {"klang-ui", "klang-daemon"}
TARGET = "x86_64-unknown-linux-gnu"
TEXT = re.compile(r"^(licen[sc]e|copying|copyright|notice|unlicense)", re.IGNORECASE)
RULE = "=" * 78


def metadata():
    """Everything cargo knows for this target."""
    command = ["cargo", "metadata", "--format-version", "1", "--locked"]
    command += ["--filter-platform", TARGET]
    return json.loads(subprocess.check_output(command, cwd=ROOT))


def linked(data):
    """The foreign packages the programs link, by way of normal dependencies."""
    packages = {package["id"]: package for package in data["packages"]}
    nodes = {node["id"]: node for node in data["resolve"]["nodes"]}
    todo = [i for i, package in packages.items() if package["name"] in PROGRAMS]
    seen = set(todo)
    while todo:
        for dep in nodes[todo.pop()]["deps"]:
            normal = any(kind["kind"] is None for kind in dep["dep_kinds"])
            if normal and dep["pkg"] not in seen:
                seen.add(dep["pkg"])
                todo.append(dep["pkg"])
    foreign = (packages[i] for i in seen if packages[i]["source"])
    return sorted(foreign, key=lambda package: (package["name"], package["version"]))


def texts(package):
    """The licence files a crate carries, also in a folder of their own."""
    folder = Path(package["manifest_path"]).parent
    found = [path for path in folder.iterdir() if TEXT.match(path.name)]
    files = [path for path in found if path.is_file()]
    for inner in (path for path in found if path.is_dir()):
        files += [path for path in inner.iterdir() if path.is_file()]
    return [path.read_text(errors="replace").strip() for path in sorted(files)]


def borrowed():
    """`name: file` lines: crates without a text, and the file here that is theirs."""
    lines = (NOTICES / "crates.yaml").read_text().splitlines()
    pairs = (line.split(":", 1) for line in lines if line and not line.startswith("#"))
    return {name.strip(): file.strip() for name, file in pairs}


def main():
    """Gathers, writes, and names what is missing."""
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    owners, lacking, instead = defaultdict(list), [], borrowed()
    for package in linked(metadata()):
        label = f"{package['name']} {package['version']} ({package['license']})"
        own = texts(package)
        if not own and package["name"] in instead:
            own = [(NOTICES / instead[package["name"]]).read_text().strip()]
        if not own:
            lacking.append(label)
        for text in own:
            owners[text].append(label)

    parts = [path.read_text().strip() for path in sorted(NOTICES.glob("*.txt"))]
    for text, labels in sorted(owners.items(), key=lambda item: item[1][0]):
        parts.append("\n".join(labels) + "\n\n" + text)
    out = Path(sys.argv[1])
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(f"\n\n{RULE}\n\n".join(parts) + "\n")
    print(f"{sum(map(len, owners.values()))} texts of crates, {len(owners)} different")
    if lacking:
        sys.exit("without a text:\n  " + "\n  ".join(lacking))


if __name__ == "__main__":
    main()
