#!/usr/bin/env python3
"""Moves what klang's window remembered before 0.1 to where it is kept now.

Called by migrate-0.1.py, which also sees to it that klang is closed.

OLD_DIR/klang.conf and OLD_DIR/klang/{bonsai,dieeine,globus}.conf become WINDOW_FILE; the
style, a number there, becomes a word at `theme.style` of SETTINGS_FILE. The old files stay as
*.bak; SETTINGS_FILE is not copied, as a password may be in it. A second run finds nothing to do.
"""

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
    shutil.copy2(path, copy)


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


def is_text(path):
    try:
        path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        return False
    return True


def old_files(old_dir):
    """The files that are still where they were before 0.1, without any that is not text."""
    found = (old_dir / name for name in OLD_FILES)
    return [path for path in found if path.is_file() and is_text(path)]


def due(old_dir):
    """As `old_files`; says which file is left where it is."""
    for path in (old_dir / name for name in OLD_FILES):
        if path.is_file() and not is_text(path):
            print(f"{path}: not text, left as it is", file=sys.stderr)
    return old_files(old_dir)


def put_aside(old):
    for path in old:
        backup(path)
        path.unlink()


def migrate(old_dir, window_file, settings_file):
    old = old_files(old_dir)
    if not old:
        return
    # Moved before: an older build has written its defaults since.
    if any(path.with_name(path.name + BACKUP).exists() for path in (old_dir / name for name in OLD_FILES)):
        put_aside(old)
        return

    # What was there before wins over a new klang's defaults: the person made it.
    kept = {}
    if window_file.exists():
        read_ini(window_file, kept)
    for path in old:
        read_ini(path, kept)

    style = kept.get(STYLE_SECTION, {}).pop(STYLE_KEY, None)
    if style is not None:
        move_style(style.split("=", 1)[1], settings_file)

    if window_file.exists():
        backup(window_file)
    replace(window_file, written_ini(kept))

    # Last: interrupted before this, the next run does it all again.
    put_aside(old)
