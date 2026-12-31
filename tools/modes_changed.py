#!/usr/bin/env python3
"""Names what tools/modes-check.sh has to open for the diff against a base (--changed).

modes_changed.py <base>   e.g. modes_changed.py origin/main

Prints one id a line: the player (jetzt), then each mode whose page is changed or uses a
changed file, also through further files:

    noise.glsl <- sky.frag <- Wetter.qml                  -> wetter
    EcholotEmpty.qml <- Echolot.qml                       -> echolot
    ModeBar.qml <- ModePage.qml <- every mode's page      -> all modes
"""
import pathlib
import re
import subprocess
import sys

QML = "crates/ui/qml/"
MODES_FILE = QML + "modes/modes.yaml"
# Copies and test files: no mode loads them from here.
IGNORED = (QML + "Kante/", QML + "tests/")
# The 3D ride's own code outside the QML.
RIDE_PATHS = ("crates/buehne/", "crates/ui/src/stage", "crates/ui/src/train_ride")
COMMENTS = re.compile(r"/\*.*?\*/|(?<![:\\])//[^\n]*", re.DOTALL)


def git(*args):
    return subprocess.check_output(["git", *args], text=True).splitlines()


def changed_files(base):
    """Committed, uncommitted and new files since the branch left `base`."""
    fork = git("merge-base", base, "HEAD")[0]
    return set(git("diff", "--name-only", "--no-renames", fork)) | set(
        git("ls-files", "--others", "--exclude-standard"))


def use_of(path):
    """What a file says that uses the file at `path`, or None if nothing can."""
    name = re.escape(path.name)
    if path.suffix == ".qml":
        stem = re.escape(path.stem)
        return rf"\b{stem}\s*\{{|\b{name}\b"
    if path.suffix in (".js", ".frag", ".vert", ".glsl"):
        return rf"(?<![\w-]){name}\b"
    return None


def sources():
    """The text of every QML, JavaScript and shader file, without comments."""
    root = pathlib.Path(QML)
    return {
        path.as_posix(): COMMENTS.sub("", path.read_text(encoding="utf-8"))
        for path in root.rglob("*")
        if path.suffix in (".qml", ".js", ".frag", ".vert", ".glsl")
        and not path.as_posix().startswith(IGNORED)
    }


def affected(changed):
    """The changed files and all that use one of them, directly or not."""
    texts = sources()
    found = {path for path in changed if not path.startswith(IGNORED)}
    queue = list(found)
    while queue:
        pattern = use_of(pathlib.Path(queue.pop()))
        if pattern is None:
            continue
        users = [path for path, text in texts.items()
                 if path not in found and re.search(pattern, text)]
        found.update(users)
        queue.extend(users)
    return found


def main(base):
    changed = changed_files(base)
    modes = re.findall(r"^- \{id: (\w+), file: (\w+),",
                       pathlib.Path(MODES_FILE).read_text(encoding="utf-8"), re.MULTILINE)
    if MODES_FILE in changed:
        print("\n".join(["jetzt", *(mode for mode, _ in modes), "ride"]))
        return

    hit = affected({path for path in changed if path.startswith(QML)})
    picked = [mode for mode, file in modes if f"{QML}modes/{file}.qml" in hit]
    if "linie" in picked or any(path.startswith(RIDE_PATHS) for path in changed):
        picked.append("ride")
    print("\n".join(["jetzt", *picked]))


if __name__ == "__main__":
    main(sys.argv[1])
