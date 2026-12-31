#!/usr/bin/env python3
"""Renames, once, what klang's files said before 0.1. klang itself reads only the new forms, so
`start.sh` runs this before it starts klang.

    migrate-0.1.py [--config FOLDER] [--data FOLDER] [--proc FOLDER]

Names, the times that now say their unit, and a length of the mix that lost its YAML tag.
Line by line, so comments and order stay. A queue that changes is copied to
`<file>.before-0.1` first; settings.yaml is not, as a password may be in it. Only files as
klang writes them, not JSON. A second run changes nothing. While a klangd runs, nothing is
changed: it would write the old forms over the new ones. What the window remembered moves to
one file, its Milkdrop favorites named by content (`migrate_window.py`).
"""

import argparse
import os
import re
import sys
from pathlib import Path

import migrate_window

BACKUP_ENDING = ".before-0.1"
TEMP_ENDING = ".tmp"
OWNER_ONLY = 0o600
SERVICE = "klangd"
EXIT_LEFT = 1
SETTINGS = "settings.yaml"
WINDOW = "window.conf"
# Beside klang's config folder: where Qt kept the window's memory.
OLD_WINDOW = "shrippen"

# Settings names that had an underscore, and the one in German.
KEYS = {
    name: name.replace("_", "-")
    for name in (
        "plain_login preamp_db gain_db threshold_db attack_ms release_ms makeup_db "
        "surround_db surround_delay_ms lfe_hz lfe_db ceiling_db"
    ).split()
}
GERMAN, ENGLISH = "haptik", "haptics"
KEYS[GERMAN] = ENGLISH

# Why the DJ brought a song: now the word its mode has in the settings.
REASONS = {"alike": "similar", "same-era": "same-time"}

# Where a key or a quoted text may begin.
AT_START = r"(?:^|(?<=[\s{\[,]))"
COMMENT = r"(?P<comment>(?:^|(?<=\s))#.*)"
TEXT = AT_START + r"""(?:"(?:\\.|[^"\\])*"|'(?:''|[^'])*')"""


def pattern(wanted):
    """`wanted`, but never inside a comment or a quoted text."""
    return re.compile(f"{COMMENT}|{wanted}|(?P<text>{TEXT})")


KEY = pattern(AT_START + rf"""(?P<quote>["']?)(?P<name>{"|".join(KEYS)})(?P=quote)(?=\s*:(?:\s|$))""")
REASON = pattern(
    AT_START
    + rf"""(?P<lead>why:\s+(?P<quote>["']?))(?P<name>{"|".join(REASONS)})(?P=quote)(?=\s*(?:[,}}#]|$))"""
)


# A length of the mix in bars was a YAML tag.
FIXED_BARS = pattern(AT_START + r"(?P<lead>bars:\s+)!fixed\s+(?=\d)")


def timed(units, indent=""):
    """The keys of `units` that stand at `indent`, not deeper in a song."""
    names = "|".join(units)
    wanted = re.compile(rf"^(?P<lead>{indent})(?P<name>{names})(?=:(?:\s|$))")
    return lambda line: wanted.sub(lambda f: f["lead"] + units[f["name"]], line)


# Times that now say their unit.
CHANGED = {"changed": "changed-s"}
SERVER_TIMES = {"saved": "saved-ms", "seen": "seen-ms"}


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


def untagged(line):
    return replaced(line, FIXED_BARS, lambda f: f["lead"])


# Which file in which folder, and what becomes of each of its lines.
STEPS = (
    ("config", SETTINGS, (renamed_keys, untagged)),
    ("data", "queue.yaml", (renamed_reasons, timed(CHANGED))),
    # A list of queues: each key stands behind the dash or under it.
    ("data", "begun.yaml", (renamed_reasons, timed(CHANGED, "- |  "))),
    ("data", "serverqueue.yaml", (timed(SERVER_TIMES),)),
)


def each_line(text, changes):
    # Not `splitlines`: a title may hold the other ends of line it knows.
    lines = text.split("\n")
    for change in changes:
        lines = [change(line) for line in lines]
    return "\n".join(lines)


def has_both(text):
    """Whether the section has its old and its new name: klang could not read it renamed."""
    return all(re.search(rf"^{name}:", text, re.MULTILINE) for name in (GERMAN, ENGLISH))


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
    for folder, name, changes in STEPS:
        path = folders[folder] / name
        try:
            text = path.read_bytes().decode("utf-8")
        except FileNotFoundError:
            continue
        except UnicodeDecodeError:
            print(f"{path}: not text, left as it is", file=sys.stderr)
            continue
        new = each_line(text, changes)
        if new != text:
            found.append((path, text, new))
    return found


def migrate(path, old, new):
    copied = path.name != SETTINGS
    backup = path.with_name(path.name + BACKUP_ENDING)
    # The first copy is the one from before; a later run does not replace it.
    older = backup.exists()
    if copied and not older:
        put(backup, old)
    # A link (dotfiles) stays a link: what it points to is written.
    put(path.resolve(), new)
    said = f"{path}: renamed"
    if copied:
        said += f"; {backup.name} is from an earlier run and stays" if older else f", as before in {backup.name}"
    print(said)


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
    old_window = given.config.parent / OLD_WINDOW
    window = given.config / WINDOW
    moving = migrate_window.due(old_window, window)
    if not found and not moving:
        return 0
    if runs(given.proc):
        names = ", ".join(str(path) for path in [*(path for path, _, _ in found), *moving])
        print(
            f"klang's service ({SERVICE}) runs, and {names} must change first.\n"
            "Quit klang (Ctrl+Q in its window), then start it again.",
            file=sys.stderr,
        )
        return EXIT_LEFT
    for path, old, _ in found:
        if path.name == SETTINGS and has_both(old):
            print(f"{path}: has {GERMAN} and {ENGLISH}; remove one of them.", file=sys.stderr)
            return EXIT_LEFT
    for path, old, new in found:
        migrate(path, old, new)
    if moving:
        migrate_window.migrate(old_window, window, given.config / SETTINGS)
        print(f"{window}: what the window remembered moved, as before in *.bak")
    return 0


if __name__ == "__main__":
    sys.exit(main())
