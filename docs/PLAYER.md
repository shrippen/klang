# The player: what it can do

For agents building a mode or changing playback. Where things live and who may call whom:
`ARCHITECTURE.md`. Keep this file true in every PR that changes what the player offers.

A mode (QML page under `crates/ui/qml/modes`) only talks to `app` (`KlangApp`,
`crates/ui/src/app.rs`). `KlangApp` talks only over the wire (`crates/wire`) to the core, which
talks to `klang_player::Player`. Nothing else. What a call without a return value changes (also
`start()`, `reconnect()`, `connectHaptik`: `ready`, `connection`, `trouble`) is in the properties after a next
`poll()`, not when the call returns. Only `setSetting` and `setSound` have `settings` ready at once, except for
addresses, user, password and token, which may wait for the key store.

`start()` (each window as it opens) asks the servers and opens the player, unless that is done
or under way, or a song is heard. `reconnect()` (the settings page's button) always does, reads
file and key store anew before, and what plays stops. When a window goes, its mode's scene blends back to the queue and the queue
plays on (`docs/SERVICE.md`).

## Topics

Read the file of what you touch, under `docs/player/`.

| Topic | File | Read it when |
|---|---|---|
| Playing | `docs/player/play.md` | You start, stop or seek music, change the tempo or the sleep timer. |
| Queue and DJ | `docs/player/queue.md` | You touch the queue, the DJ or what is kept of them. |
| What plays, and who hears of it | `docs/player/status.md` | You read `status`, hearts, MPRIS or notifications. |
| Modes and sound | `docs/player/modes.md` | You build a mode: its scene, its ambience, how it opens. |
| Stations | `docs/player/stations.md` | You touch the stations of the library or their tab. |
| Internet radio | `docs/player/radio.md` | You touch internet radio or its tape. |
| Radios of the world | `docs/player/globe.md` | You touch the globe, its list or the kept stations. |
| Albums and artists | `docs/player/library.md` | You show albums, artists or suggestions of what to put on. |
| Search and picking songs | `docs/player/search.md` | You search, pick songs by sound or plan a way or a time. |
| Playlists | `docs/player/playlists.md` | You list, edit or make playlists. |
| Looking back | `docs/player/lookback.md` | You show what was heard. |
| Data of a song | `docs/player/songdata.md` | You need covers, lyrics, waveforms, bars, the signal path or the booklet. |
| Displays and Milkdrop | `docs/player/displays.md` | You touch the visualizers, the running waveform, Milkdrop or the frame rate. |
| Sound and outputs | `docs/player/sound.md` | You touch outputs, the equalizer or ReplayGain. |
| Settings and files | `docs/player/settings.md` | You add a setting or a file klang keeps. |
| Window, keys and look | `docs/player/window.md` | You touch the window, the miniplayer, keys, scrolling or the look. |
| Failures | `docs/player/errors.md` | You handle what can fail. |
| The player in Rust | `docs/player/rust.md` | You work on `klang-player`. |
| Engine | `docs/player/engine.md` | You work on `klang-engine` or need to know what it does. |

## Loads

Every `load…` call, `find` and `describe` return an integer id. When that load ends, the signal
`loaded(id, kind, outcome, reason)` fires once, after the property is set. `kind` is `catalog`,
`shelf`, `album`, `history`, `heard`, `onDay`, `diary`, `describe`, `find`, `albums`, `genres`, `artist`, `playlists`, `playlist`, `rules`, `smooth`, `suggestions`, `toPlaylist`, `picks`, `lately`, `later`, `unheard`, `lyrics`, `albumNotes`, `wave`, `waveFine`, `grid`, `radio`, `stations`, `tune`, `radios`, `outputs`, `way`, `places`, `place`, `findPlaces`, `findHeadphones` or `kept`. `outcome` is `ok`, `empty` (ok, nothing came),
`failed` (`reason` is the error text) or `replaced` (a newer load of the same kind took its
place while it still waited for the player; for `find`, `albums`, `genres`, `artist`, `playlists`, `playlist`, `rules`, `smooth`, `suggestions`, `picks`, `lately`, `later`, `unheard`, `heard`, `onDay`, `diary`, `lyrics`, `albumNotes`, `wave`, `grid`, `radio`, `stations`, `tune`, `radios`, `outputs`, `way`, `places`, `place`, `findPlaces` and `findHeadphones` also while it ran). `outputs` never waits. Every other load asked for before `ready` waits for the
server check and runs once the player is open and Navidrome answered. The player opens after
the check whatever its outcome, but `ready` is true only when it is open and Navidrome answered
(`muse` likewise): if Navidrome did not
answer, or is not set up, or no player could open (no output device), the load fails with the
reason `trouble` gave, keeps waiting, and reports a second time if a player opens later (the
server set up meanwhile), or `replaced` if a newer load of its kind takes its place first. A failed
load leaves the property as it was: read it only after `ok` or `empty`. A mode shows
loading, empty and failed with `LoadState` (`qml/LoadState.qml`): set its `request` to the id,
read `phase` (`loading`, `ok`, `empty`, `failed`), react in `finished`; `blank` says the
mode has nothing to show though the load was ok (empty state); `museText` words a missing
AudioMuse-AI.
`nearest`, `nearestMany`, `byTempo` and `bridgePath` answer at once, from the catalog.

## Test it

- **Decisions:** the player's core takes inputs (a command, an engine event, a download
  that arrived) and returns effects (the scene, downloads, events), no thread or clock:
  `crates/player/src/core/tests.rs`. A playback decision gets a test there first.
- **Scenes:** `crates/player/tests/scenes.rs` drives the real player on the demo library
  into the silent device `alsa:null`:
  `cargo test -p klang-player --features demo --test scenes`. Add a scene for every
  playback bug, failing first.
- **Engine, offline:** `Engine::offline(config, rate)` renders on request, no device, no
  clock, decks decoding inline: the same samples every run. `crates/engine/src/behaviour.rs`
  gives each track its own pitch (`testwav::tone_at`) and measures it in the output
  (`testwav::heard`). Engine behaviour gets a test there.
- **A real server:** `tools/navidrome.sh up` starts a Navidrome of our own in Docker on
  127.0.0.1:4633 with made-up music (one album of 400 songs); `test` runs the live tests of the
  client (`crates/navidrome/tests/live.rs`) against it, `down` and `reset` clear it away.
- **Look:** `tools/headless.sh` runs the app on its own Xvfb, so shaders render; it takes
  `--shot` and `--perf` (demo builds only; `--mini --shot` pictures the miniplayer; neither shows a mode's bar unless
  `--shot` has `--bar`). `tools/perf.sh` measures fps and CPU per mode.
  `tools/modes-check.sh` opens every mode (and `ride`: Linie's 3D ride on Vulkan with a song, which
  must come up) and fails, naming the ones that do not load
  (a QML error shows on the page, in the log, and ends `--shot`/`--perf` runs with exit 1).
  With `--changed` it opens only what the branch may have broken. It needs
  `cargo build --profile quick -p klang-ui -p klang-daemon --features demo`; when to run which:
  `agent.md`.
- **Service:** `crates/daemon/tests/process.rs` starts the real `klangd` (feature `demo`):
  `cargo test -p klang-daemon --features demo --test process`. A `klangd` or `klang`
  started by hand for a test takes `--demo`, a `KLANG_SOCKET` of its own and
  `KLANG_LINGER_S=0`, so it ends with its window. `tools/window-check.sh` closes and reopens
  the real window on Xvfb and watches the klangd behind it.
- Never a visible window, never audible output (`KLANG_DEVICE=alsa:null`). The service's
  core opens its player on `alsa:null`, whatever the test says, and keeps cache and history
  beside its settings (`Player::open_in`, `Player::demo_in`), unless `Core::new` made it: that
  is the person's. A test in another crate takes `klang_daemon::serve_scratch` (feature
  `testing`), never `serve`.

## Coming (rework, `ARCHITECTURE.md`)

What is still open stands under "Known deviations" in `ARCHITECTURE.md`. Update this
file with each step.
