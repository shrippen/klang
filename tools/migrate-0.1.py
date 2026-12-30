#!/usr/bin/env python3
"""Renames, once, what klang's files are called in them before 0.1. klang itself reads only
the new names, so `start.sh` runs this before it starts klang.

    migrate-0.1.py [--config FOLDER] [--data FOLDER] [--proc FOLDER]

Line by line, so comments and order stay. A file that changes is copied to
`<file>.before-0.1` first, unless it holds a password: that is to lie nowhere twice. A second run changes nothing. While a klangd runs, nothing is
changed: it would write the old names over the new ones.
"""

import argparse
import os
import re
import sys
from pathlib import Path

BACKUP_ENDING = ".before-0.1"
TEMP_ENDING = ".tmp"
OWNER_ONLY = 0o600
SERVICE = "klangd"
EXIT_LEFT = 1

# Settings names that had an underscore, and the one in German.
KEYS = {
    name: name.replace("_", "-")
    for name in (
        "plain_login preamp_db gain_db threshold_db attack_ms release_ms makeup_db "
        "surround_db surround_delay_ms lfe_hz lfe_db ceiling_db"
    ).split()
}
KEYS["haptik"] = "haptics"

# Why the DJ brought a song: now the word its mode has in the settings.
REASONS = {"alike": "similar", "same-era": "same-time"}

# What klang moves from the file to the key store; a file with one gets no copy.
SECRET = re.compile(r"""(?:^|[\s{,])["']?(?:password|token)["']?\s*:""", re.MULTILINE)

# Where a key or a quoted text may begin.
AT_START = r"(?:^|(?<=[\s{\[,]))"
COMMENT = r"(?P<comment>(?:^|(?<=\s))#.*)"
TEXT = AT_START + r"""(?:"(?:\\.|[^"\\])*"|'(?:''|[^'])*')"""


def pattern(wanted):
    """`wanted`, but never inside a comment or a quoted text."""
    return re.compile(f"{COMMENT}|{wanted}|(?P<text>{TEXT})")


def key_pattern(names):
    either = "|".join(map(re.escape, names))
    return pattern(AT_START + rf"""(?P<quote>["']?)(?P<name>{either})(?P=quote)(?=\s*:(?:\s|$)|(?<=["'])\s*:)""")


KEY = key_pattern(KEYS)
REASON = pattern(
    AT_START
    + rf"""(?P<lead>(?:why:\s+|["']why["']\s*:\s*)(?P<quote>["']?))(?P<name>{"|".join(REASONS)})(?P=quote)(?=\s*(?:[,}}#]|$))"""
)


def replaced(line, wanted, new):
    """`line` with every match of `wanted` given to `new`; comments and texts stay."""

    def one(found):
        kept = found.group("comment") or found.group("text")
        return kept if kept is not None else new(found)

    return wanted.sub(one, line)


def renamed_keys(line):
    return replaced(line, KEY, lambda f: f["quote"] + KEYS[f["name"]] + f["quote"])


def renamed_reasons(line):
    return replaced(line, REASON, lambda f: f["lead"] + REASONS[f["name"]] + f["quote"])


# Which file in which folder, and what becomes of each of its lines.
STEPS = (
    ("config", "settings.yaml", renamed_keys),
    ("data", "queue.yaml", renamed_reasons),
    ("data", "begun.yaml", renamed_reasons),
)


def each_line(text, change):
    return "".join(change(line) for line in text.splitlines(keepends=True))


def names_in(text):
    """The keys of `text` that have, or had, another name."""
    known = key_pattern([*KEYS, *KEYS.values()])
    return {f["name"] for f in known.finditer(text) if f["name"]}


def twice(text):
    """The old names in `text` that stand beside their new one: which counts is not ours to say."""
    names = names_in(text)
    return [old for old, new in KEYS.items() if old in names and new in names]


def put(path, text):
    """Writes the file whole or not at all, readable by its owner only."""
    temp = path.with_name(path.name + TEMP_ENDING)
    handle = os.open(temp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, OWNER_ONLY)
    with os.fdopen(handle, "w", encoding="utf-8", newline="") as file:
        os.fchmod(file.fileno(), OWNER_ONLY)
        file.write(text)
    temp.replace(path)


def due(folders):
    """The files that hold old names: (path, as it is, as it will be)."""
    found = []
    for folder, name, change in STEPS:
        path = folders[folder] / name
        try:
            text = path.read_bytes().decode("utf-8")
        except FileNotFoundError:
            continue
        except UnicodeDecodeError:
            print(f"{path}: not text, left as it is", file=sys.stderr)
            continue
        new = each_line(text, change)
        if new != text:
            found.append((path, text, new))
    return found


def migrate(path, old, new):
    backup = path.with_name(path.name + BACKUP_ENDING)
    secret = SECRET.search(old)
    # The first copy is the one from before; a later run does not replace it.
    if not secret and not backup.exists():
        put(backup, old)
    # A link (dotfiles) stays a link: what it points to is written.
    put(path.resolve(), new)
    copy = "no copy, it holds a password" if secret else f"as before in {backup.name}"
    print(f"{path}: renamed, {copy}")


def runs(proc):
    """Whether a klangd of this user runs."""
    for comm in proc.glob("[0-9]*/comm"):
        try:
            if comm.stat().st_uid == os.getuid() and comm.read_text().strip() == SERVICE:
                return True
        except OSError:
            continue
    return False


def klang_folder(variable, fallback):
    """klang's folder, as the player finds it: a relative variable counts as unset."""
    base = Path(os.environ.get(variable, ""))
    if not base.is_absolute():
        base = Path.home() / fallback
    return base / "klang"


def main():
    args = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    args.add_argument("--config", type=Path, default=klang_folder("XDG_CONFIG_HOME", ".config"))
    args.add_argument("--data", type=Path, default=klang_folder("XDG_DATA_HOME", ".local/share"))
    args.add_argument("--proc", type=Path, default=Path("/proc"))
    given = args.parse_args()

    found = due({"config": given.config, "data": given.data})
    if not found:
        return 0
    if runs(given.proc):
        names = ", ".join(str(path) for path, _, _ in found)
        print(
            f"klang's service ({SERVICE}) runs, and {names} must be renamed first.\n"
            "Quit klang (Ctrl+Q in its window), then start it again.",
            file=sys.stderr,
        )
        return EXIT_LEFT
    both = [(path, old) for path, text, _ in found for old in twice(text)]
    if both:
        for path, old in both:
            print(f"{path}: has {old} and {KEYS[old]}; remove one of them.", file=sys.stderr)
        return EXIT_LEFT
    for path, old, new in found:
        migrate(path, old, new)
    return 0


if __name__ == "__main__":
    sys.exit(main())
