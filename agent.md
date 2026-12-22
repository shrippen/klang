# Working rules for this repository

What is particular to klang. The rules for all projects come from the global `CLAUDE.md`.

## GUI (owner, 29.11.2026)

klang is a set of experiments. Its GUI orients itself on Kante but may stand on its own:

- Only interface elements that could be reused elsewhere go into Kante (a bug fix, a
  general control, a role that other apps need). Everything else stays in klang.
- The shell (window, drawer, settings) uses Kante as it is.
- A mode may leave Kante (colours, type, shapes, motion) where Kante does not fit what it
  is about. The idea of the mode comes first.

## Player (owner, 30.11.2026)

Before work on a mode or on playback, read `docs/PLAYER.md` (what the player offers, how
to test it). A PR that changes what the player offers updates that file.

## Repository

- No CI for now (owner, 30.11.2026): a PR merges after its review without a CI status.
  Run clippy, the tests and `tools/structure-check.py` locally before asking for review.
- Before every review (owner, 22.12.2026) also build the app without the tests' features,
  `cargo build -p klang-ui -p klang-daemon`, then the release demo of both, and open every
  mode once with `tools/modes-check.sh`. The tests switch features on and load QML from its
  folder: a break of the app alone they do not see (#119). One such run at a time.
