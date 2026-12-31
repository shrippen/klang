#!/usr/bin/env python3
"""Names what tools/modes-check.sh has to open for the diff against a base (--changed).

modes_changed.py <base>   e.g. modes_changed.py origin/main

Prints one id a line: the player (jetzt), then each mode whose page is changed or uses a
changed file, also through further files:

    noise.glsl <- sky.frag <- Wetter.qml                  -> wetter
    EcholotEmpty.qml <- Echolot.qml                       -> echolot
    ModeBar.qml <- ModePage.qml <- every mode's page      -> all modes
    stage/globe.rs (the 3D)                               -> globus, linie, ride
    build.rs, app.rs, Kante, whatever else is in crates/ui -> all modes

Files outside crates/ui and the 3D engine open the player alone: whether every page still
loads with them, the full check before the merge tells.
"""
import pathlib
import re
import subprocess
import sys

QML = "crates/ui/qml/"
MODES_FILE = QML + "modes/modes.yaml"
UI = "crates/ui/"
# Not in the trace: every page uses Kante, none uses the tests.
UNTRACED = (QML + "Kante/", QML + "tests/")
TRACED = (".qml", ".js", ".frag", ".vert", ".glsl")
# These open every mode, and are used by none.
SHELL = tuple(QML + name for name in ("App.qml", "Main.qml", "ShellWindow.qml", "Windows.qml"))
TESTS = re.compile(r"(/|_)tests?(/|\.rs$)")
# What draws in 3D outside the QML: Linie with its ride, and the globe.
STAGE_PATHS = ("crates/buehne/", *(UI + "src/" + name for name in (
    "atlas", "globe_item", "journey", "pictures", "stage", "train_ride", "vulkan_item", "worlds")))
STAGE_MODES = {"linie", "globus"}
# Milkdrop is the player's, not a mode's.
MILK_PATHS = tuple(UI + "src/" + name for name in ("milkdrop_item", "preset_folder", "stage/milk"))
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
    if path.suffix in TRACED:
        return rf"(?<![\w-]){name}\b"
    return None


def sources():
    """The text of every QML, JavaScript and shader file, without comments."""
    root = pathlib.Path(QML)
    return {
        path.as_posix(): COMMENTS.sub("", path.read_text(encoding="utf-8"))
        for path in root.rglob("*")
        if path.suffix in TRACED and not path.as_posix().startswith(UNTRACED)
    }


def affected(changed):
    """The changed files and all that use one of them, directly or not."""
    texts = sources()
    found = {path for path in changed if not path.startswith(UNTRACED)}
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


def is_open(path):
    """Whether a changed file may break any mode: in crates/ui, and nothing here places it."""
    if not path.startswith(UI) or TESTS.search(path) or path.endswith(".md"):
        return False
    if path.startswith((*STAGE_PATHS, *MILK_PATHS)):
        return False
    traced = path.startswith(QML) and path.endswith(TRACED) and not path.startswith(UNTRACED)
    return path in SHELL or not traced


def main(base):
    changed = changed_files(base)
    modes = re.findall(r"^- \{id: (\w+), file: (\w+),",
                       pathlib.Path(MODES_FILE).read_text(encoding="utf-8"), re.MULTILINE)
    if any(is_open(path) for path in changed):
        print("\n".join(["jetzt", *(mode for mode, _ in modes), "ride"]))
        return

    hit = affected({path for path in changed if path.startswith(QML)})
    picked = {mode for mode, file in modes if f"{QML}modes/{file}.qml" in hit}
    if any(path.startswith(STAGE_PATHS) and not path.startswith(MILK_PATHS) for path in changed):
        picked |= STAGE_MODES
    in_order = [mode for mode, _ in modes if mode in picked]
    if "linie" in picked:
        in_order.append("ride")
    print("\n".join(["jetzt", *in_order]))


if __name__ == "__main__":
    main(sys.argv[1])
