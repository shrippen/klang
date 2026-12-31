# Working rules for this repository

What is particular to klang. The rules for all projects come from the global `CLAUDE.md`.

## GUI (owner, 29.11.2026)

klang is a set of experiments. Its GUI orients itself on Kante but may stand on its own:

- Only interface elements that could be reused elsewhere go into Kante (a bug fix, a
  general control, a role that other apps need). Everything else stays in klang.
- The shell (window, settings) uses Kante as it is.
- A mode may leave Kante (colours, type, shapes, motion) where Kante does not fit what it
  is about. The idea of the mode comes first.

## Player (owner, 30.11.2026)

Before work on a mode or on playback, read `docs/PLAYER.md` (what the player offers, how
to test it). A PR that changes what the player offers updates that file.

## Repository

- A real server (owner, 31.12.2026): run `tools/navidrome.sh check` (a throwaway Navidrome in
  Docker) on main every 10 to 20 merged PRs and before every release, and add a line to the
  table of #357. It is due from 10 merged PRs on since the commit named there last:
  `git fetch origin; git rev-list --count --first-parent --merges --grep='^Merge pull request' <commit>..origin/main`.

- CI (owner, 30.12.2026): GitHub Actions on the mirror test every push and report to Gitea as
  `github / test`; a PR merges when that is green. What needs a graphics card or a sound
  device they cannot run: run it locally before asking for review.
- Before every review (owner, 22.12.2026) also build the app without the tests' features,
  `cargo build -p klang-ui -p klang-daemon`, then the release demo of both, and open every
  mode once with `tools/modes-check.sh`. The tests switch features on and load QML from its
  folder: a break of the app alone they do not see (#119). One such run at a time.
