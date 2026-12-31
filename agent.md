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

Before work on a mode or on playback, read `docs/PLAYER.md` (the ground rules, how to test)
and from its table only the files of your topic under `docs/player/`. A PR that changes what
the player offers updates the file of that topic.

## Repository

- A real server (owner, 31.12.2026): run `tools/navidrome.sh check` (a throwaway Navidrome in
  Docker) on main every 10 to 20 merged PRs and before every release, and add a line to the
  table of #357. It is due from 10 merged PRs on since the commit named there last:
  `git fetch origin; git rev-list --count --first-parent --merges --grep='^Merge pull request' <commit>..origin/main`.
- CI (owner, 30.12.2026): GitHub Actions on the mirror test every push (clippy, all Rust and
  QML tests, structure limits) and report to Gitea as `github / test`; a PR merges when that
  is green. What needs a graphics card or a sound device they cannot run: run it locally, the
  card at the latest in the full check, a sound device before the review.
- Before a review (owner, 31.12.2026): clippy and the tests of the crates and QML files you
  changed, `tools/structure-check.py`, and the modes you touched:
  `cargo build --profile quick -p klang-ui -p klang-daemon --features demo`, then
  `tools/modes-check.sh --changed`.
- The full check, once, right before the merge, for several finished PRs together (skill
  `pr-review`, "Wann was läuft"). It holds what CI cannot see:
  - `cargo build -p klang-ui -p klang-daemon`, the app without the tests' features: the tests
    switch features on and load QML from its folder, a break of the app alone they do not
    see (#119);
  - the quick build above, then every mode with `tools/modes-check.sh`;
  - where the PRs touch `crates/buehne`, `crates/milkdrop`, anything in `crates/ui/src` but
    `app*`, or a QML file named `Globus.qml`, `*Stage.qml` or `*Ride.qml`, the tests that need a
    graphics card (the mode check draws the globe without its 3D, the QML tests take a fake
    one). `unseen` needs the package `vulkan-validation-layers`; a test that measures time wants
    a free machine:

    ```bash
    cargo test -p klang-buehne -p klang-milkdrop
    cargo test -p klang-ui -- --ignored stage::
    KLANG_RHI=vulkan tools/headless.sh cargo test -p klang-ui -- --ignored unseen globe
    ```

  One such run at a time.
