# Review guide

Every PR is reviewed before it is merged (skill `pr-review`): by PR-Agent on `/review`
(`.gitea/workflows/pr-agent.yml`); a new Claude agent (`reviewer`, or `reviewer-leicht` for
short text changes) checks the **Wichtig** of earlier rounds, and reviews when PR-Agent
fails. The reviewer gets the PR's
intent, its diff, the repository and this file. The owner does not read code; this review
is the second reader.

## What failure looks like here

- **The sound breaks:** a click, a gap or a jump between songs, a mix off the beat, audio
  that races or stalls, a level above 0 dBFS after the limiter, a render thread that blocks
  (allocation, lock or I/O in `klang-engine`'s render path).
- **The person cannot tell what is wrong:** a server or device problem that shows no
  reason, or a mode that stays empty without saying why.
- **A secret leaks:** a password, token or server address in a log, an error text, the
  history file or the settings file with wider rights than 0600.
- **The demo ships:** demo code or data reachable without the `demo` feature.
- **Haptics run on:** a device that keeps moving after pause, stop or a lost connection.
- **The GUI breaks a rule:** a hard-coded colour in the shell, a visible window in a test
  run, a chart without axis labels or legend. Modes may leave Kante (`agent.md`).

## What to check in particular

- A bug fix comes with a test that failed before it.
- Layers: modes talk only to `KlangApp`; `KlangApp` only over the wire (`klang-wire`) to the
  service and never names the player; the service and the CLI only to `klang-player`;
  nothing above the player calls a server client or the engine directly.

## Skip

- `crates/ui/qml/Kante/` (synced copy of Kante), `demo/world.json` (synced demo world),
  `skizzen/` (finished sketches), `tools/structure-check.py` (synced copy).

## How to report

- Every finding names file and line and what goes wrong. No guess without evidence.
- Each finding gets one label: **Wichtig** (one of the failures above, or a broken rule),
  **Kleinigkeit** (worth fixing, does not block) or **Bestand** (was there before).
