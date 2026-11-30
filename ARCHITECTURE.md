# Architecture

How this repository is meant to be built: the target the owner confirmed on 30.11.2026.
Where the code differs today is listed under "Known deviations". Change this file in the
PR that changes the structure.

## What it does

klang is an experimental music player for Linux: Navidrome is the library, AudioMuse-AI says
what sounds like what. Every mode is its own idea of listening; all modes share one player
and one engine.

## Building blocks

| Path | Its one task |
|---|---|
| `crates/dsp` | Pure signal maths (EQ, limiter, upmix, analysis, mix curves, the panner): no I/O, no threads, no clock. Its value types (plan, levels, sound settings, layout) are the vocabulary every crate shares. |
| `crates/engine` | Plays one **scene**: a list of sources, each with its own id (not the track's), gain, speed, effects strip, place (flat or at a position), begin (now, at a time, after another source ends) and automation curves. `set(scene)` reconciles by source id. Knows nothing of songs, servers or modes. |
| `crates/navidrome` | Subsonic client: songs, albums, files, scrobbles. |
| `crates/audiomuse` | AudioMuse-AI client: similar songs, text search, paths, scores, server mix plans. |
| `crates/smartmix` | Plans a beat-matched transition from the analysed ends of two tracks. Pure. |
| `crates/haptik` | Drives buttplug.io devices through Intiface Central, following the levels. |
| `crates/player` | Decides what is heard: settings, library, what comes next, the transition, scrobbles, haptics. The only crate that knows servers and engine together. |
| `crates/ui/src` | `KlangApp`: the player as one object for QML (commands in, JSON properties out). |
| `crates/ui/qml` | The shell: window, drawer, `ModePage`, settings page. Uses Kante as it is. |
| `crates/ui/qml/modes`, `shaders` | One page per mode and its shaders. A mode may leave Kante (`agent.md`). |
| `crates/ui/qml/Kante` | Synced copy of Kante (`tools/sync-kante.sh`). Never edited here. |
| `crates/klang` | Command line front end for trying player and engine. |
| `demo/`, `crates/player/src/demo` | The made-up library for screenshots and tests, only with the feature `demo`. |
| `skizzen/`, `tools/` | Finished HTML sketches of the modes; scripts for sync, checks and measuring. |

## Layers

```text
 modes, shell (QML)        talk only to KlangApp
        │
 KlangApp (ui/src)         klang (CLI) stands beside it, under the same rule
        │
 klang-player   API:   start / choose / voices / scene, events, status, levels
   runner:      one thread, a bounded job pool, the clock; carries out effects
   core:        step(input) -> effects. Wanted + facts -> scene + job requests. Pure.
   Library:     one trait, two implementations (servers, demo)
        │            ├── klang-navidrome, klang-audiomuse   (only behind Library)
        │            ├── klang-smartmix
        │            └── klang-haptik
 klang-engine   handle: set(scene), events, status, levels
   shell:       output device and pace; `Engine::offline` has neither
   mixer core:  render(frames): sources -> flat stereo bus + spatial bus -> chain
   decode pool: files to frames; up to 255 sources, the inaudible ones virtual
   spatial:     the one seam to audionimbus (Steam Audio): binaural, ambisonics
        │
 klang-dsp      vocabulary of all crates; depends on none of them
```

- Each layer talks only to the one directly below. QML never reaches past `KlangApp`;
  `KlangApp` and the CLI never name a server client, the engine or the haptics.
- The app sees the library only as the player hands it out; it never builds one.
- The player re-exports the value types a mode needs (song, album, levels, devices),
  never a whole crate.
- Server clients, smartmix and haptik know neither each other, nor engine, nor player.
- Any crate may use `klang-dsp` types. That is the one allowed skip.
- The mixer core never touches device, clock, file or lock, and does not allocate while
  rendering. Only the engine's shell knows the device; only the decode pool reads files.
- The player's core has no thread, clock or I/O: time and results come in as input,
  everything it wants done goes out as effects. A smart mix is automation on two sources.
- Only `engine/src/spatial` names audionimbus.
- Demo code is reachable only with the feature `demo`.

## Where new things go

| Change | Touch |
|---|---|
| A new mode | `crates/ui/qml/modes/<Name>.qml` (a `ModePage`), its entry in `Main.qml` (`modes`), `crates/ui/build.rs` (`MODES`) and `tools/perf.sh` (`MODES`). Data it lacks: a command or property on `KlangApp` (`app.rs`, `core.rs`, `views.rs`). |
| A new chooser (what comes next) | `crates/player/src/chooser.rs`, exported in the player's `lib.rs`. Picking by sound (energy, mood, tempo): `catalog.rs`. |
| A new DSP effect | `crates/dsp/src/<effect>.rs`, its place in `chain.rs`, its values in `dsp/src/settings.rs`. Per source: also the effects strip of the scene. |
| A new source property (place, automation) | The scene type in `crates/engine`, the mixer core that applies it, the maths in `crates/dsp`. The player passes it through `Player::scene`; its core changes only if the player must decide it. |
| A new server or library feature | The client (`crates/navidrome` or `crates/audiomuse`, with a fixture), then the `Library` trait and both implementations in `crates/player`. |
| A new setting | `crates/player/src/settings.rs` (the YAML file) and a row in `SettingsPage.qml`. |
| A new shader | `crates/ui/qml/shaders/<mode>-<what>.frag`; the build compiles the folder. |
| A new Kante component | The Kante repo, then `tools/sync-kante.sh`. What only one mode needs stays in `qml/modes`. |
| A test of playback behaviour | What the player decides: a test of its core (inputs in, effects out). What is heard: an offline engine test (render frames, check samples). The whole path: `crates/player/tests/scenes.rs` on the demo library. |
| A new CLI command | `crates/klang/src/main.rs`, through `klang-player` only. |

## Known deviations

Numbers are findings of the audit of 30.11.2026 (`AUDIT.md`). Steps: 1 offline engine,
2 player seams, 3 scene in engine, 4 player core, 5 scale, 6 place, 7 audionimbus. No PR
changes the engine's render path and the player's worker together.

- The engine has two decks and a choir of at most six voices, driven by commands (play,
  queue, voices); a source is named by its track id. No scene, automation or effects
  strip (step 3), no decode pool or virtual voices (step 5).
- Render thread and device are one (`engine/src/render.rs` opens the output and paces
  itself); there is no `Engine::offline` and the render path has no test (step 1, #7).
- No place, no spatial bus, no panner (step 6); no audionimbus (step 7).
- The player is one worker thread (`player/src/worker.rs`) that decides, reads the clock
  and starts a thread per job without limit (step 2: clock and job pool; step 4: core; #7).
- `Library` is one struct that branches by hand between servers and demo (step 2, #5).
- The app builds the demo library itself and reads the haptic devices through the
  re-exported haptik crate (`ui/src/core.rs`, `ui/src/views.rs`) (step 2, #6).
- The settings live twice, in the app and in the player; the app pushes volume, sound and
  mix, not loudness. A new setting needs three places (#1).
- The servers are checked on two ways: `connect::check` (app), `Library::check` (CLI) (#2).
- Calendar maths exists three times: `player/src/history.rs`, `ui/src/views.rs`,
  `player/src/demo/world.rs` (#3).
- Transition planning is written twice in `player/src/mixer.rs`, "head/tail" is two enums
  (engine, smartmix), the output config is built twice (#4; goes with steps 3 and 4).
- smartmix and haptik are copies from the kopuz repos; only `kopuz-beat` is shared (#8).
- Playback is tested only in real time on a silent device (`tests/scenes.rs`) (steps 1, 4).
