#!/usr/bin/env python3
"""Moves what klang's window remembered before 0.1 to where it is kept now.

Called by migrate-0.1.py, which also sees to it that klang is closed.

OLD_DIR/klang.conf and OLD_DIR/klang/{bonsai,dieeine,globus}.conf become WINDOW_FILE; the
style, a number there, becomes a word at `theme.style` of SETTINGS_FILE. A Milkdrop favorite, a
preset's path there, becomes the fingerprint of its content while the file is there; else it
stays. The old files stay as
*.bak; SETTINGS_FILE is not copied, as a password may be in it. A second run finds nothing to do.
"""

import json
import os
import re
import shutil
import sys

OLD_FILES = ["klang.conf", "klang/bonsai.conf", "klang/dieeine.conf", "klang/globus.conf"]
# The number the window stored: its place here.
STYLES = ["system", "kante", "kante-light", "own"]
STYLE_SECTION = "ui"
STYLE_KEY = "style"
# What a new klang writes unasked.
DEFAULT = re.compile(rf"(\b{STYLE_KEY}\s*:\s*)kante(?=\s*(?:[,}}#]|$))")
FAVORITES_KEY = "milkFavorites"
# As `Preset::fingerprint` in crates/milkdrop: FNV-1a 64 of a preset's text, CRLF as LF.
FNV_OFFSET = 0xCBF29CE484222325
FNV_PRIME = 0x100000001B3
# A larger file is no preset to klang.
MAX_PRESET_BYTES = 256 * 1024
BACKUP = ".bak"
OWNER_ONLY = 0o600
INDENT = "  "


def read_ini(path, into):
    """Adds `path`'s lines to `into` ({section: {key: line}}). Values stay as Qt wrote them."""
    section = None
    for line in path.read_text(encoding="utf-8").split("\n"):
        if line.startswith("[") and line.endswith("]"):
            section = into.setdefault(line[1:-1], {})
            continue
        if section is None or "=" not in line:
            continue
        section[line.split("=", 1)[0]] = line


def written_ini(sections):
    blocks = ["\n".join([f"[{name}]", *lines.values()]) + "\n" for name, lines in sections.items()]
    return "\n".join(blocks)


def backup(path):
    """Copies `path` beside itself, never over an earlier backup."""
    copy = path.with_name(path.name + BACKUP)
    count = 1
    while copy.exists():
        count += 1
        copy = path.with_name(f"{path.name}{BACKUP}{count}")
    # Made for its owner before anything is in it: it holds song ids.
    os.close(os.open(copy, os.O_WRONLY | os.O_CREAT | os.O_EXCL, OWNER_ONLY))
    shutil.copyfile(path, copy)


def replace(path, text):
    """Writes `text` whole or not at all, for its owner only. A link stays a link."""
    path = path.resolve()
    path.parent.mkdir(parents=True, exist_ok=True)
    new = path.with_name(path.name + ".new")
    handle = os.open(new, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, OWNER_ONLY)
    with os.fdopen(handle, "w", encoding="utf-8") as file:
        file.write(text)
    os.replace(new, path)


def written(lines):
    return "\n".join(lines) + "\n"


def with_style(text, word):
    """`text` of settings.yaml with `theme.style: word`, unless it names a style other than the default."""
    # Not `splitlines`, which parts at more than a line's end.
    lines = text.removesuffix("\n").split("\n") if text else []
    at = next((i for i, line in enumerate(lines) if re.match(r"theme\s*:", line)), None)
    if at is None:
        return written([*lines, "theme:", f"{INDENT}{STYLE_KEY}: {word}"])

    value = lines[at].split(":", 1)[1].split("#")[0].strip()
    if value.startswith("{"):
        return in_braces(lines, at, word)
    # A word where a map belongs read as the default: the block takes its place.
    if value:
        lines[at] = "theme:"
    return in_block(lines, at, word)


def in_braces(lines, at, word):
    """For `theme: {accent: red}` in line `at`."""
    value = lines[at].split(":", 1)[1].strip()
    if re.search(rf"\b{STYLE_KEY}\s*:", value):
        lines[at] = DEFAULT.sub(rf"\g<1>{word}", lines[at])
    else:
        comma = "" if value[1:].strip() == "}" else ", "
        lines[at] = lines[at].replace("{", f"{{{STYLE_KEY}: {word}{comma}", 1)
    return written(lines)


def in_block(lines, at, word):
    """For `theme:` in line `at` with its values indented below."""
    children = []
    for line in lines[at + 1:]:
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if not line.startswith((" ", "\t")):
            break
        children.append(line)

    indent = children[0][: -len(children[0].lstrip())] if children else INDENT
    named = next((line for line in children if line.startswith(f"{indent}{STYLE_KEY}:")), None)
    if named is not None:
        lines[lines.index(named, at)] = DEFAULT.sub(rf"\g<1>{word}", named)
    else:
        lines.insert(at + 1, f"{indent}{STYLE_KEY}: {word}")
    return written(lines)


def move_style(number, settings_file):
    if number not in {str(i) for i in range(len(STYLES))}:
        return
    try:
        before = settings_file.read_text(encoding="utf-8")
    except FileNotFoundError:
        before = ""
    except UnicodeDecodeError:
        # klang cannot read it either, and says so.
        return
    after = with_style(before, STYLES[int(number)])
    if after != before:
        replace(settings_file, after)


def fingerprint(path):
    """Of the preset at `path`; None where klang would not read one there."""
    try:
        if not os.path.isfile(path) or not 0 < os.path.getsize(path) <= MAX_PRESET_BYTES:
            return None
        with open(path, "rb") as file:
            text = file.read().replace(b"\r\n", b"\n")
    except (OSError, ValueError):
        return None
    value = FNV_OFFSET
    for byte in text:
        value = ((value ^ byte) * FNV_PRIME) % 2**64
    return f"{value:016x}"


def unquoted(value):
    """The text of a value as Qt writes it into an INI file."""
    if len(value) < 2 or not (value.startswith('"') and value.endswith('"')):
        return value
    text = re.sub(
        r"\\(x[0-9a-fA-F]+|.)",
        lambda found: chr(int(found[1][1:], 16)) if len(found[1]) > 1 else found[1],
        value[1:-1],
    )
    # A sign beyond 16 bits is spelled as its two halves: `\xd83c\xdfb5`.
    return text.encode("utf-16", "surrogatepass").decode("utf-16", "surrogatepass")


def quoted(text):
    escaped = text.replace("\\", "\\\\").replace('"', '\\"')
    return f'"{escaped}"'


def named(kept):
    """`kept` with each path that leads to a preset as its fingerprint."""
    new = []
    for entry in kept:
        if isinstance(entry, str) and entry.startswith("/"):
            entry = fingerprint(entry) or entry
        if entry not in new:
            new.append(entry)
    return new


def with_fingerprints(line):
    """The favorites' `line`, renamed; as it is where it cannot be read, which stops nothing else."""
    try:
        kept = json.loads(unquoted(line.split("=", 1)[1]))
        new = named(kept) if isinstance(kept, list) else kept
    except (ValueError, OverflowError, RecursionError):
        return line
    if new == kept:
        return line
    # ASCII: half a sign alone cannot be written as text.
    return f"{FAVORITES_KEY}={quoted(json.dumps(new, separators=(',', ':')))}"


def move_favorites(sections):
    """Whether a favorite in `sections` could be named by its content."""
    ui = sections.get(STYLE_SECTION, {})
    if FAVORITES_KEY not in ui:
        return False
    before = ui[FAVORITES_KEY]
    ui[FAVORITES_KEY] = with_fingerprints(before)
    return ui[FAVORITES_KEY] != before


def is_text(path):
    try:
        path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return False
    return True


def old_files(old_dir):
    """The files that are still where they were before 0.1."""
    found = (old_dir / name for name in OLD_FILES)
    return [path for path in found if path.is_file()]


def unreadable(old_dir):
    return [path for path in old_files(old_dir) if not is_text(path)]


def put_aside(old):
    for path in old:
        backup(path)
        path.unlink()


def due(old_dir, window_file):
    """The files that hold what was remembered as before 0.1. None while one of them cannot be
    read: they move together, so that a later run still takes a repaired one."""
    left = unreadable(old_dir)
    for path in left:
        print(
            f"{path}: not text; repair it in place (no .bak beside it) or delete it, until then "
            "nothing the window remembered moves",
            file=sys.stderr,
        )
    if window_file.is_file() and not is_text(window_file):
        print(f"{window_file}: not text, left as it is", file=sys.stderr)
        return []
    if left:
        return []

    old = old_files(old_dir)
    if old or not window_file.is_file():
        return old

    kept = {}
    read_ini(window_file, kept)
    return [window_file] if move_favorites(kept) else []


def migrate(old_dir, window_file, settings_file):
    if unreadable(old_dir):
        return
    # Moved before: an older build has written its defaults since.
    if any((old_dir / (name + BACKUP)).exists() for name in OLD_FILES):
        put_aside(old_files(old_dir))
    if not due(old_dir, window_file):
        return

    # What was there before wins over a new klang's defaults: the person made it.
    old = old_files(old_dir)
    kept = {}
    if window_file.exists():
        read_ini(window_file, kept)
    for path in old:
        read_ini(path, kept)

    style = kept.get(STYLE_SECTION, {}).pop(STYLE_KEY, None)
    if style is not None:
        move_style(style.split("=", 1)[1], settings_file)
    move_favorites(kept)

    if window_file.exists():
        backup(window_file)
    replace(window_file, written_ini(kept))

    # Last: interrupted before this, the next run does it all again.
    put_aside(old)
